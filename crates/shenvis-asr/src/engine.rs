//! ASR engine trait and capability flags (TODOs 91–92).

use serde::Serialize;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct CapabilityFlags {
    pub streaming: bool,
    pub persian: bool,
    pub english: bool,
    pub gpu: bool,
    pub quantized: bool,
    pub wake_word: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum AsrError {
    #[error("engine not started")]
    NotStarted,
    #[error("engine failed: {0}")]
    Engine(String),
    #[error("model not loaded: {0}")]
    Model(String),
}

/// A pluggable streaming ASR engine (TODO 91).
pub trait AsrEngine: Send {
    fn id(&self) -> &str;
    fn name(&self) -> &str;
    fn capabilities(&self) -> CapabilityFlags;

    /// Hard limit on utterance length this engine can transcribe, if any.
    ///
    /// Fixed-input graphs (e.g. the Shenava `full_io` exports, whose 2005-frame
    /// window at a 10 ms hop is ~20 s) must report their limit so the endpoint
    /// caps utterances instead of feeding audio the engine will silently drop.
    /// `None` means "no engine-imposed limit".
    fn max_utterance_ms(&self) -> Option<u64> {
        None
    }

    fn start(&mut self) -> Result<(), AsrError>;
    /// Push mono 16 kHz f32 frames.
    fn push_audio(&mut self, frames: &[f32]) -> Result<(), AsrError>;
    /// Best current partial hypothesis (None when idle).
    fn partial_result(&self) -> Option<String>;
    /// Final hypothesis for the current utterance.
    fn final_result(&mut self) -> Result<String, AsrError>;
    fn stop(&mut self);
}
