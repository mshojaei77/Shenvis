//! Shenvis ASR crate (TODOs 91–104).
//!
//! `AsrEngine` is the pluggable seam: the feature-gated VoskAdapter and future
//! adapters (Shenava ONNX, whisper.cpp, sherpa-onnx, faster-whisper) implement
//! it. Capability flags let the UI show what each engine can do (TODO 92).
//!
//! `shenava` currently holds the log-mel frontend the Shenava `full_io` ONNX
//! exports require; the ONNX session and adapter land in the next commit.

pub mod engine;
pub mod models;
pub mod shenava;

#[cfg(feature = "vosk")]
pub mod vosk;

pub use engine::{AsrEngine, CapabilityFlags};
pub use models::{known_models, ModelInfo, ModelStatus};
