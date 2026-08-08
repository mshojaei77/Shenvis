//! `AsrEngine` adapter for the Shenava ONNX family (TODOs 91, 95, 110).
//!
//! The exports are **full-utterance**: the graph consumes a fixed
//! `[1, 80, 2005]` mel block, so the adapter buffers 16 kHz mono audio rather
//! than streaming frame-by-frame. Partial hypotheses are produced by re-running
//! the whole buffer on a background thread under a strict admission policy:
//!
//! * at most **one inference in flight** (enforced by the shared session mutex
//!   *and* [`PartialPolicy`]);
//! * stale snapshots are **discarded, not queued**;
//! * a running decode is **cancellable** via `RunOptions::terminate`.
//!
//! Capacity is hard-capped at [`fbank::MAX_SAMPLES`] (~20.0 s), the real limit
//! implied by 2005 frames at a 10 ms hop. Audio past the cap is dropped and
//! counted in [`ShenavaAdapter::dropped_samples`] — the endpoint must cap
//! utterances below [`fbank::MAX_INPUT_MS`] so this never fires in practice.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::engine::{AsrEngine, AsrError, CapabilityFlags};

use super::ctc::Vocabulary;
use super::fbank::{self, Fbank, MelFilters};
use super::model::ModelLayout;
use super::partial::{PartialPolicy, PartialState};
use super::session::ShenavaSession;
use super::worker::PartialWorker;

/// Buffering Shenava engine with throttled, cancellable partials.
pub struct ShenavaAdapter {
    id: String,
    name: String,
    fbank: Arc<Fbank>,
    vocab: Arc<Vocabulary>,
    session: Arc<Mutex<ShenavaSession>>,
    /// Background partial inference. `None` when partials are disabled.
    worker: Option<PartialWorker>,
    policy: PartialPolicy,
    partial_state: PartialState,
    /// 16 kHz mono f32 audio for the current utterance.
    buffer: Vec<f32>,
    started: bool,
    dropped_samples: usize,
}

impl ShenavaAdapter {
    /// Load from a validated model directory, with partials enabled.
    pub fn from_layout(layout: &ModelLayout, intra_threads: usize) -> Result<Self, AsrError> {
        Self::build(layout, intra_threads, true)
    }

    /// Load without the partial worker — used by batch transcription (the CLI)
    /// and by tests that assert only on final results.
    pub fn from_layout_final_only(
        layout: &ModelLayout,
        intra_threads: usize,
    ) -> Result<Self, AsrError> {
        Self::build(layout, intra_threads, false)
    }

    fn build(layout: &ModelLayout, intra_threads: usize, partials: bool) -> Result<Self, AsrError> {
        let read = |p: &Path| -> Result<String, AsrError> {
            std::fs::read_to_string(p).map_err(|e| AsrError::Model(format!("{}: {e}", p.display())))
        };
        let vocab = Arc::new(
            Vocabulary::from_json_str(&read(&layout.tokens)?)
                .map_err(|e| AsrError::Model(e.to_string()))?,
        );
        let mel = MelFilters::from_json_str(&read(&layout.mel_filters)?)
            .map_err(|e| AsrError::Model(e.to_string()))?;
        let fbank = Arc::new(Fbank::new(mel));
        let session = Arc::new(Mutex::new(
            ShenavaSession::load(&layout.onnx, intra_threads)
                .map_err(|e| AsrError::Model(e.to_string()))?,
        ));

        let worker = if partials {
            Some(
                PartialWorker::spawn(Arc::clone(&session), Arc::clone(&fbank), Arc::clone(&vocab))
                    .map_err(AsrError::Engine)?,
            )
        } else {
            None
        };

        Ok(Self {
            id: layout.id.clone(),
            name: format!("Shenava ({})", layout.id),
            fbank,
            vocab,
            session,
            worker,
            policy: PartialPolicy::default(),
            partial_state: PartialState::default(),
            buffer: Vec::with_capacity(fbank::MAX_SAMPLES),
            started: false,
            dropped_samples: 0,
        })
    }

    /// Discover and load the preferred installed model under `root`.
    pub fn discover(root: impl AsRef<Path>, intra_threads: usize) -> Result<Self, AsrError> {
        let layout = ModelLayout::discover_preferred(root).ok_or_else(|| {
            AsrError::Model("no Shenava model installed (see `atlasstudio models`)".into())
        })?;
        Self::from_layout(&layout, intra_threads)
    }

    /// Samples discarded because the utterance exceeded the model's window.
    pub fn dropped_samples(&self) -> usize {
        self.dropped_samples
    }

    /// Buffered audio duration in milliseconds.
    pub fn buffered_ms(&self) -> u64 {
        (self.buffer.len() as u64) * 1000 / u64::from(fbank::SAMPLE_RATE)
    }

    /// True while a partial inference is running.
    pub fn partial_in_flight(&self) -> bool {
        self.worker.as_ref().is_some_and(|w| w.in_flight())
    }

    /// Override the partial admission policy (tests, per-app profiles).
    pub fn set_partial_policy(&mut self, policy: PartialPolicy) {
        self.policy = policy;
    }

    /// Transcribe an in-memory 16 kHz mono utterance, bypassing the streaming
    /// lifecycle (used by the golden tests and `atlasstudio transcribe`).
    pub fn transcribe_samples(&mut self, samples: &[f32]) -> Result<String, AsrError> {
        let capped = &samples[..samples.len().min(fbank::MAX_SAMPLES)];
        let features = self
            .fbank
            .compute(capped)
            .map_err(|e| AsrError::Engine(e.to_string()))?;
        let mut session = self.session.lock().unwrap_or_else(|e| e.into_inner());
        session
            .transcribe(&features, &self.vocab)
            .map_err(|e| AsrError::Engine(e.to_string()))
    }

    /// Offer the current buffer for partial inference, respecting the policy.
    /// Returns true when a snapshot was submitted.
    fn maybe_submit_partial(&mut self) -> bool {
        let Some(worker) = self.worker.as_ref() else {
            return false;
        };
        // Keep the policy's view of "in flight" in sync with the worker's.
        self.partial_state.in_flight = worker.in_flight();
        let now = Instant::now();
        if !self
            .policy
            .decide(&self.partial_state, self.buffer.len(), now)
            .is_submit()
        {
            return false;
        }
        // Snapshot: the worker must never observe the live buffer.
        if worker.submit(self.buffer.clone()) {
            self.policy
                .on_submitted(&mut self.partial_state, self.buffer.len(), now);
            true
        } else {
            false
        }
    }
}

impl AsrEngine for ShenavaAdapter {
    fn id(&self) -> &str {
        &self.id
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn capabilities(&self) -> CapabilityFlags {
        CapabilityFlags {
            // Not a streaming graph: partials are whole-buffer re-decodes, and
            // `streaming` is reserved for engines with incremental encoders.
            streaming: false,
            persian: true,
            english: false,
            gpu: false,
            quantized: true,
            wake_word: false,
        }
    }

    /// ~20.0 s: 2005 mel frames at a 10 ms hop. Audio past this is dropped, so
    /// the endpoint must cap utterances below it.
    fn max_utterance_ms(&self) -> Option<u64> {
        Some(fbank::MAX_INPUT_MS)
    }

    fn start(&mut self) -> Result<(), AsrError> {
        self.buffer.clear();
        self.dropped_samples = 0;
        self.partial_state = PartialState::default();
        if let Some(worker) = self.worker.as_ref() {
            worker.reset();
        }
        self.started = true;
        Ok(())
    }

    fn push_audio(&mut self, frames: &[f32]) -> Result<(), AsrError> {
        if !self.started {
            return Err(AsrError::NotStarted);
        }
        let room = fbank::MAX_SAMPLES.saturating_sub(self.buffer.len());
        if room == 0 {
            self.dropped_samples += frames.len();
            return Ok(());
        }
        let take = frames.len().min(room);
        self.buffer.extend_from_slice(&frames[..take]);
        self.dropped_samples += frames.len() - take;

        // Non-blocking: this only clones a snapshot and sends it. The fbank and
        // ONNX work happen on the worker thread.
        self.maybe_submit_partial();
        Ok(())
    }

    fn partial_result(&self) -> Option<String> {
        self.worker.as_ref()?.latest()
    }

    fn final_result(&mut self) -> Result<String, AsrError> {
        if !self.started {
            return Err(AsrError::NotStarted);
        }
        // A partial decode holds the session mutex; terminate it so the final
        // result is not stuck behind an obsolete inference.
        if let Some(worker) = self.worker.as_ref() {
            worker.cancel();
        }
        if self.buffer.len() <= fbank::CENTER_PAD {
            return Ok(String::new()); // too short to feature-extract
        }
        let features = self
            .fbank
            .compute(&self.buffer)
            .map_err(|e| AsrError::Engine(e.to_string()))?;
        let mut session = self.session.lock().unwrap_or_else(|e| e.into_inner());
        session
            .transcribe(&features, &self.vocab)
            .map_err(|e| AsrError::Engine(e.to_string()))
    }

    fn stop(&mut self) {
        // Cancel first: a running decode must release the CPU promptly rather
        // than finishing work nobody will read.
        if let Some(worker) = self.worker.as_ref() {
            worker.cancel();
            worker.reset();
        }
        self.started = false;
        self.buffer.clear();
        self.partial_state = PartialState::default();
    }
}

impl std::fmt::Debug for ShenavaAdapter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ShenavaAdapter")
            .field("id", &self.id)
            .field("buffered_samples", &self.buffer.len())
            .field("dropped_samples", &self.dropped_samples)
            .field("partial_in_flight", &self.partial_in_flight())
            .finish_non_exhaustive()
    }
}
