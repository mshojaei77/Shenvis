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

    fn start(&mut self) -> Result<(), AsrError>;
    /// Push mono 16 kHz f32 frames.
    fn push_audio(&mut self, frames: &[f32]) -> Result<(), AsrError>;
    /// Best current partial hypothesis (None when idle).
    fn partial_result(&self) -> Option<String>;
    /// Final hypothesis for the current utterance.
    fn final_result(&mut self) -> Result<String, AsrError>;
    fn stop(&mut self);
}
