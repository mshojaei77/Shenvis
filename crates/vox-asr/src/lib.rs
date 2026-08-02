//! Vox ASR crate (TODOs 91–104).
//!
//! `AsrEngine` is the pluggable seam: MockAsr (dev/tests), VoskAdapter
//! (feature-gated), and future adapters (Shenava, whisper.cpp, sherpa-onnx,
//! faster-whisper) implement it. Capability flags let the UI show what each
//! engine can do (TODO 92).

pub mod engine;
pub mod mock;
pub mod models;

#[cfg(feature = "vosk")]
pub mod vosk;

pub use engine::{AsrEngine, CapabilityFlags};
pub use mock::MockAsr;
pub use models::{known_models, ModelInfo, ModelStatus};
