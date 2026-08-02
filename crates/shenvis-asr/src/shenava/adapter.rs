//! `AsrEngine` adapter for the Shenava ONNX family (TODOs 91, 95).
//!
//! The exports are **full-utterance**: the graph consumes a fixed
//! `[1, 80, 2005]` mel block, so the adapter buffers 16 kHz mono audio and runs
//! inference at finalisation rather than streaming frame-by-frame.
//!
//! Capacity is hard-capped at [`fbank::MAX_SAMPLES`] (~20.0 s), the real limit
//! implied by 2005 frames at a 10 ms hop. Audio past the cap is dropped and
//! counted in [`ShenavaAdapter::dropped_samples`] — the endpoint must cap
//! utterances below [`fbank::MAX_INPUT_MS`] so this never fires in practice.

use std::path::Path;

use crate::engine::{AsrEngine, AsrError, CapabilityFlags};

use super::ctc::Vocabulary;
use super::fbank::{self, Fbank, MelFilters};
use super::model::ModelLayout;
use super::session::ShenavaSession;

/// Buffering, non-streaming Shenava engine.
pub struct ShenavaAdapter {
    id: String,
    name: String,
    fbank: Fbank,
    vocab: Vocabulary,
    session: ShenavaSession,
    /// 16 kHz mono f32 audio for the current utterance.
    buffer: Vec<f32>,
    started: bool,
    dropped_samples: usize,
}

impl ShenavaAdapter {
    /// Load from a validated model directory.
    pub fn from_layout(layout: &ModelLayout, intra_threads: usize) -> Result<Self, AsrError> {
        let read = |p: &Path| -> Result<String, AsrError> {
            std::fs::read_to_string(p).map_err(|e| AsrError::Model(format!("{}: {e}", p.display())))
        };
        let vocab = Vocabulary::from_json_str(&read(&layout.tokens)?)
            .map_err(|e| AsrError::Model(e.to_string()))?;
        let mel = MelFilters::from_json_str(&read(&layout.mel_filters)?)
            .map_err(|e| AsrError::Model(e.to_string()))?;
        let session = ShenavaSession::load(&layout.onnx, intra_threads)
            .map_err(|e| AsrError::Model(e.to_string()))?;

        Ok(Self {
            id: layout.id.clone(),
            name: format!("Shenava ({})", layout.id),
            fbank: Fbank::new(mel),
            vocab,
            session,
            buffer: Vec::with_capacity(fbank::MAX_SAMPLES),
            started: false,
            dropped_samples: 0,
        })
    }

    /// Discover and load the preferred installed model under `root`.
    pub fn discover(root: impl AsRef<Path>, intra_threads: usize) -> Result<Self, AsrError> {
        let layout = ModelLayout::discover_preferred(root).ok_or_else(|| {
            AsrError::Model("no Shenava model installed (see `shenvis models`)".into())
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

    /// Transcribe an in-memory 16 kHz mono utterance (used by the golden tests
    /// and the CLI, bypassing the streaming lifecycle).
    pub fn transcribe_samples(&mut self, samples: &[f32]) -> Result<String, AsrError> {
        let capped = &samples[..samples.len().min(fbank::MAX_SAMPLES)];
        let features = self
            .fbank
            .compute(capped)
            .map_err(|e| AsrError::Engine(e.to_string()))?;
        self.session
            .transcribe(&features, &self.vocab)
            .map_err(|e| AsrError::Engine(e.to_string()))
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
            // Full-utterance graph: no true streaming, no partials in this
            // commit. Reported honestly so the UI degrades instead of lying.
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
        Ok(())
    }

    fn partial_result(&self) -> Option<String> {
        // Partial inference is added in a later commit (throttled, one
        // inference in flight). Returning None keeps the UI honest.
        None
    }

    fn final_result(&mut self) -> Result<String, AsrError> {
        if !self.started {
            return Err(AsrError::NotStarted);
        }
        if self.buffer.len() <= fbank::CENTER_PAD {
            return Ok(String::new()); // too short to feature-extract
        }
        let features = self
            .fbank
            .compute(&self.buffer)
            .map_err(|e| AsrError::Engine(e.to_string()))?;
        self.session
            .transcribe(&features, &self.vocab)
            .map_err(|e| AsrError::Engine(e.to_string()))
    }

    fn stop(&mut self) {
        self.started = false;
        self.buffer.clear();
    }
}

impl std::fmt::Debug for ShenavaAdapter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ShenavaAdapter")
            .field("id", &self.id)
            .field("buffered_samples", &self.buffer.len())
            .field("dropped_samples", &self.dropped_samples)
            .finish_non_exhaustive()
    }
}
