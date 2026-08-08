//! AtlasStudio ASR crate (TODOs 91–104).
//!
//! `AsrEngine` is the pluggable seam: the Shenava ONNX adapter (feature
//! `shenava`), the feature-gated VoskAdapter and future adapters
//! (whisper.cpp, sherpa-onnx, faster-whisper) implement it. Capability flags
//! let the UI show what each engine can do (TODO 92).

pub mod engine;
pub mod models;
pub mod partial_stabilize;
pub mod shenava;

#[cfg(feature = "sidecar")]
pub mod sidecar;
#[cfg(feature = "vosk")]
pub mod vosk;
#[cfg(feature = "whisper")]
pub mod whisper;

pub use engine::{AsrEngine, CapabilityFlags};
pub use models::{known_models, ModelInfo, ModelStatus};

#[cfg(feature = "shenava")]
pub use shenava::ShenavaAdapter;
#[cfg(feature = "whisper")]
pub use whisper::WhisperAdapter;
