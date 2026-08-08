//! Background partial-inference worker for the Shenava adapter (TODO 110, 115).
//!
//! Design constraints this satisfies:
//!
//! * **One inference in flight.** The ONNX session lives behind a `Mutex`, and
//!   `PartialPolicy` refuses to submit while `in_flight` is set. Nothing can
//!   queue a second concurrent decode.
//! * **Stale requests are discarded, not queued.** The worker drains its channel
//!   and keeps only the newest snapshot, so a slow decode can never make the
//!   adapter replay a backlog of obsolete audio.
//! * **Cancellable.** `ort::RunOptions::terminate()` halts a running decode from
//!   another thread, which is how `stop()`/cancel return the CPU promptly
//!   instead of waiting out a ~600 ms inference.
//! * **`push_audio` stays non-blocking.** Submitting is a channel send of an
//!   already-owned snapshot; the fbank and ONNX work happen on this thread.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;

use ort::session::RunOptions;

use super::ctc::Vocabulary;
use super::fbank::Fbank;
use super::session::ShenavaSession;

/// A partial-inference request: an owned snapshot plus its generation.
struct Request {
    samples: Vec<f32>,
    generation: u64,
}

/// The most recent partial hypothesis, with the generation that produced it.
#[derive(Debug, Clone, Default)]
struct Published {
    generation: u64,
    text: Option<String>,
}

/// Shared handles the worker thread and the adapter both touch.
pub struct PartialWorker {
    tx: Option<Sender<Request>>,
    handle: Option<JoinHandle<()>>,
    published: Arc<Mutex<Published>>,
    in_flight: Arc<AtomicBool>,
    /// Bumped on every submission; also used to invalidate results from a
    /// previous utterance so a stale partial never leaks across `start()`.
    generation: Arc<AtomicU64>,
    /// Generation at the current utterance's start; results older than this are
    /// discarded on read.
    epoch: Arc<AtomicU64>,
    run_options: Arc<RunOptions>,
}

impl PartialWorker {
    /// Spawn the worker. The session is shared with the adapter's final decode,
    /// which is what makes "one inference in flight" structural.
    pub fn spawn(
        session: Arc<Mutex<ShenavaSession>>,
        fbank: Arc<Fbank>,
        vocab: Arc<Vocabulary>,
    ) -> Result<Self, String> {
        let run_options: Arc<RunOptions> =
            Arc::new(RunOptions::new().map_err(|e| format!("RunOptions: {e}"))?);
        let (tx, rx) = mpsc::channel::<Request>();
        let published = Arc::new(Mutex::new(Published::default()));
        let in_flight = Arc::new(AtomicBool::new(false));

        let worker = WorkerCtx {
            rx,
            session,
            fbank,
            vocab,
            published: Arc::clone(&published),
            in_flight: Arc::clone(&in_flight),
            run_options: Arc::clone(&run_options),
        };
        let handle = std::thread::Builder::new()
            .name("shenava-partial".into())
            .spawn(move || worker.run())
            .map_err(|e| format!("spawn shenava-partial: {e}"))?;

        Ok(Self {
            tx: Some(tx),
            handle: Some(handle),
            published,
            in_flight,
            generation: Arc::new(AtomicU64::new(0)),
            epoch: Arc::new(AtomicU64::new(0)),
            run_options,
        })
    }

    pub fn in_flight(&self) -> bool {
        self.in_flight.load(Ordering::SeqCst)
    }

    /// Submit a snapshot for partial inference. Returns false when the worker
    /// thread is gone (the adapter then simply stops offering partials).
    pub fn submit(&self, samples: Vec<f32>) -> bool {
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        // Mark in flight *before* sending so a fast worker cannot race a second
        // submission in between.
        self.in_flight.store(true, Ordering::SeqCst);
        match self.tx.as_ref().map(|tx| {
            tx.send(Request {
                samples,
                generation,
            })
        }) {
            Some(Ok(())) => true,
            _ => {
                self.in_flight.store(false, Ordering::SeqCst);
                false
            }
        }
    }

    /// Latest partial text for the current utterance, if any.
    pub fn latest(&self) -> Option<String> {
        let published = self.published.lock().ok()?;
        if published.generation <= self.epoch.load(Ordering::SeqCst) {
            return None; // belongs to a previous utterance
        }
        published.text.clone()
    }

    /// Begin a new utterance: invalidate everything published so far and clear
    /// any pending termination flag.
    pub fn reset(&self) {
        self.epoch
            .store(self.generation.load(Ordering::SeqCst), Ordering::SeqCst);
        self.run_options.unterminate().ok();
    }

    /// Halt a running decode. Safe to call when nothing is in flight.
    pub fn cancel(&self) {
        if self.in_flight.load(Ordering::SeqCst) {
            self.run_options.terminate().ok();
        }
    }
}

impl Drop for PartialWorker {
    fn drop(&mut self) {
        // Stop any running decode, then close the channel so the thread exits.
        self.cancel();
        self.tx.take();
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl std::fmt::Debug for PartialWorker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PartialWorker")
            .field("in_flight", &self.in_flight())
            .field("generation", &self.generation.load(Ordering::SeqCst))
            .finish_non_exhaustive()
    }
}

struct WorkerCtx {
    rx: Receiver<Request>,
    session: Arc<Mutex<ShenavaSession>>,
    fbank: Arc<Fbank>,
    vocab: Arc<Vocabulary>,
    published: Arc<Mutex<Published>>,
    in_flight: Arc<AtomicBool>,
    run_options: Arc<RunOptions>,
}

impl WorkerCtx {
    fn run(self) {
        while let Ok(first) = self.rx.recv() {
            // Drain: only the newest snapshot matters. Everything older is
            // obsolete audio we must not spend a decode on.
            let mut request = first;
            loop {
                match self.rx.try_recv() {
                    Ok(newer) => request = newer,
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => break,
                }
            }

            let text = self.transcribe(&request.samples);
            {
                let mut published = self.published.lock().unwrap_or_else(|e| e.into_inner());
                // Never let an out-of-order result overwrite a newer one.
                if request.generation >= published.generation {
                    published.generation = request.generation;
                    published.text = text;
                }
            }
            self.in_flight.store(false, Ordering::SeqCst);
        }
    }

    /// Returns `None` on any failure (including deliberate termination): a
    /// partial is best-effort and must never surface an error to the user.
    fn transcribe(&self, samples: &[f32]) -> Option<String> {
        let features = self.fbank.compute(samples).ok()?;
        let mut session = self.session.lock().unwrap_or_else(|e| e.into_inner());
        let logits = session.infer_with(&features, &self.run_options).ok()?;
        let ids = super::ctc::greedy_argmax(&logits.values, logits.steps, logits.classes);
        let text = self.vocab.decode_ids(&ids);
        if text.is_empty() {
            None
        } else {
            Some(text)
        }
    }
}
