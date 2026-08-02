//! Shenava-1 (VisualEars NeMo FastConformer CTC) ONNX support.
//!
//! The published `*-ONNX-fp16` exports are `full_io`: the graph input is
//! `processed_signal [1, 80, 2005]` float16 — a **log-mel block, not audio** —
//! so an external NeMo-compatible filterbank frontend is mandatory.
//!
//! | module  | feature | role                                           |
//! |---------|---------|------------------------------------------------|
//! | `fbank` | always  | log-mel frontend the `full_io` exports require |
//!
//! Keeping the frontend feature-free means its golden-parity test runs in normal
//! CI without downloading a 60–230 MB model.

pub mod fbank;

pub use fbank::{Fbank, Features, MelFilters, FIXED_FRAMES, MAX_INPUT_MS, MAX_SAMPLES, N_MELS};
