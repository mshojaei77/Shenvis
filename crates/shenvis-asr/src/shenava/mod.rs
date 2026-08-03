//! Shenava-1 (VisualEars NeMo FastConformer CTC) ONNX support.
//!
//! The published `*-ONNX-fp16` exports are `full_io`: the graph input is
//! `processed_signal [1, 80, 2005]` float16 — a **log-mel block, not audio** —
//! so an external NeMo-compatible filterbank frontend is mandatory.
//!
//! Module layout mirrors the pipeline, and only the ONNX pieces need the
//! `shenava` feature (which links ONNX Runtime):
//!
//! | module     | feature   | role                                           |
//! |------------|-----------|------------------------------------------------|
//! | `fbank`    | always    | log-mel frontend the `full_io` exports require |
//! | `ctc`      | always    | vocabulary + greedy CTC decode                 |
//! | `manifest` | always    | pinned install contracts (revision + SHA-256)  |
//! | `install`  | always    | resumable, verified model downloader            |
//! | `service`  | always    | one install/verify/remove impl for CLI + shell |
//! | `model`    | always    | model directory layout / discovery             |
//! | `partial`  | always    | partial-inference admission policy             |
//! | `session`  | `shenava` | ONNX Runtime session (CPU)                     |
//! | `worker`   | `shenava` | background, cancellable partial inference      |
//! | `adapter`  | `shenava` | `AsrEngine` implementation                     |
//!
//! Keeping fbank/CTC/layout/manifest/install/policy feature-free means their
//! tests run in normal CI without downloading a 60–230 MB model.

pub mod ctc;
pub mod fbank;
pub mod install;
pub mod manifest;
pub mod model;
pub mod partial;
pub mod service;

#[cfg(feature = "shenava")]
pub mod adapter;
#[cfg(feature = "shenava")]
pub mod session;
#[cfg(feature = "shenava")]
pub mod worker;

pub use ctc::{greedy_argmax, Vocabulary};
pub use fbank::{Fbank, Features, MelFilters, FIXED_FRAMES, MAX_INPUT_MS, MAX_SAMPLES, N_MELS};
pub use install::{InstallError, InstallReport, InstallStatus, ModelInstaller, ReuseExisting};
pub use manifest::{all_manifests, manifest_for, ModelFile, ModelManifest};
pub use model::{models_root, ModelLayout, PREFERRED_MODEL_IDS};
pub use partial::{PartialDecision, PartialPolicy, PartialState};
pub use service::{ModelEntry, ModelService, ServiceError};

#[cfg(feature = "shenava")]
pub use adapter::ShenavaAdapter;
#[cfg(feature = "shenava")]
pub use session::ShenavaSession;
