//! VAD backend selection and diagnostics (F-VAD-071).
//!
//! Startup policy:
//!
//! | condition                            | outcome                             |
//! |--------------------------------------|-------------------------------------|
//! | Silero model present and valid       | `SileroVad`                         |
//! | model missing / incompatible         | `EnergyVad` + a visible warning     |
//! | Silero inference fails mid-session   | cancel safely, never swap backends  |
//!
//! The third rule is the important one: switching backends mid-utterance would
//! change the meaning of every probability the endpoint has already seen, so the
//! worker reports `vad.inference` and stops instead.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use atlasstudio_audio::vad::{EnergyVad, SpeechGate, Vad, FRAME_MS, FRAME_SAMPLES};
use serde::Serialize;

/// Environment override for the Silero model path (absolute).
pub const SILERO_MODEL_ENV: &str = "ATLASSTUDIO_SILERO_MODEL";

/// File name inside the models root.
pub const SILERO_MODEL_FILE: &str = "silero_vad_16k_op15.onnx";

/// Sub-directory of the models root holding VAD models.
pub const SILERO_MODEL_DIR: &str = "silero-vad";

/// Why the energy fallback is in use, for a visible diagnostic.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum FallbackReason {
    /// The build has no `silero` feature, so no ONNX VAD exists.
    NotCompiled,
    /// No model file at the resolved path.
    ModelMissing { path: String },
    /// The file exists but failed to load or failed the I/O contract check.
    ModelInvalid { path: String, error: String },
}

impl FallbackReason {
    /// One-line, user-facing warning.
    pub fn warning(&self) -> String {
        match self {
            Self::NotCompiled => {
                "Silero VAD is not compiled into this build; using the energy VAD. \
                 Endpoint accuracy and first-phoneme retention will be lower."
                    .into()
            }
            Self::ModelMissing { path } => format!(
                "Silero VAD model not found at {path}; using the energy VAD. \
                 Endpoint accuracy and first-phoneme retention will be lower."
            ),
            Self::ModelInvalid { path, error } => format!(
                "Silero VAD model at {path} could not be used ({error}); using the energy VAD."
            ),
        }
    }
}

/// What the Diagnostics screen shows about the active VAD.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VadDiagnostics {
    /// `silero` or `energy`.
    pub backend: String,
    /// Full upstream commit SHA the model is pinned to (Silero only).
    pub model_revision: Option<String>,
    /// Expected SHA-256 of the pinned artifact (Silero only).
    pub model_sha256: Option<String>,
    pub model_path: Option<String>,
    pub frame_samples: usize,
    pub frame_ms: u64,
    pub threshold: f32,
    pub negative_threshold: f32,
    pub pre_roll_ms: u64,
    /// Median inference time in microseconds; `None` until frames have run.
    pub inference_p50_us: Option<u64>,
    pub inference_p95_us: Option<u64>,
    pub frames_processed: u64,
    /// Present only when running on the fallback.
    pub fallback_reason: Option<FallbackReason>,
    pub warning: Option<String>,
}

/// Rolling latency recorder.
///
/// Keeps a bounded sample window so percentiles reflect recent behaviour and
/// memory cannot grow across a long session.
#[derive(Debug, Default)]
pub struct LatencyStats {
    samples: Vec<u64>,
    total: u64,
}

impl LatencyStats {
    const WINDOW: usize = 512;

    pub fn record(&mut self, elapsed: Duration) {
        self.total += 1;
        let us = elapsed.as_micros().min(u128::from(u64::MAX)) as u64;
        if self.samples.len() == Self::WINDOW {
            self.samples.remove(0);
        }
        self.samples.push(us);
    }

    pub fn frames(&self) -> u64 {
        self.total
    }

    pub fn percentile(&self, p: f64) -> Option<u64> {
        if self.samples.is_empty() {
            return None;
        }
        let mut sorted = self.samples.clone();
        sorted.sort_unstable();
        // Nearest-rank percentile; exact enough for a diagnostics panel.
        let idx = (((sorted.len() as f64) * p).ceil() as usize).saturating_sub(1);
        Some(sorted[idx.min(sorted.len() - 1)])
    }
}

/// The selected backend plus everything needed to describe it.
pub struct SelectedVad {
    pub vad: Box<dyn Vad>,
    pub model_path: Option<PathBuf>,
    pub fallback_reason: Option<FallbackReason>,
}

/// Static description of the active backend, cheap to clone.
///
/// The worker owns the `Box<dyn Vad>` for the whole session, so diagnostics are
/// built from this snapshot rather than from a borrow of the VAD. Taking
/// `&SelectedVad` here would force the caller to fabricate one and could report
/// the wrong backend.
#[derive(Debug, Clone)]
pub struct VadIdentity {
    pub backend: &'static str,
    pub model_path: Option<PathBuf>,
    pub fallback_reason: Option<FallbackReason>,
}

impl SelectedVad {
    pub fn backend(&self) -> &'static str {
        self.vad.backend()
    }

    /// Snapshot the identity before the VAD is moved into the worker loop.
    pub fn identity(&self) -> VadIdentity {
        VadIdentity {
            backend: self.vad.backend(),
            model_path: self.model_path.clone(),
            fallback_reason: self.fallback_reason.clone(),
        }
    }
}

/// Resolve the Silero model path from an explicit override, else the models root.
///
/// Split from [`silero_model_path`] so it is testable without mutating process
/// environment — env-mutating tests race each other under the default parallel
/// test runner and fail intermittently.
pub fn resolve_model_path(override_path: Option<&str>, models_root: &Path) -> PathBuf {
    match override_path {
        Some(v) if !v.trim().is_empty() => PathBuf::from(v),
        _ => models_root.join(SILERO_MODEL_DIR).join(SILERO_MODEL_FILE),
    }
}

/// Resolve the Silero model path: `ATLASSTUDIO_SILERO_MODEL`, else the models root.
pub fn silero_model_path(models_root: &Path) -> PathBuf {
    let env = std::env::var(SILERO_MODEL_ENV).ok();
    resolve_model_path(env.as_deref(), models_root)
}

/// Apply the startup policy to an explicit model path (no environment reads).
#[cfg(feature = "silero")]
pub fn select_vad_at(path: &Path) -> SelectedVad {
    use atlasstudio_audio::silero::SileroVad;

    if !path.is_file() {
        return SelectedVad {
            vad: Box::new(EnergyVad::default()),
            model_path: None,
            fallback_reason: Some(FallbackReason::ModelMissing {
                path: path.display().to_string(),
            }),
        };
    }
    match SileroVad::load(path, 1) {
        Ok(v) => SelectedVad {
            vad: Box::new(v),
            model_path: Some(path.to_path_buf()),
            fallback_reason: None,
        },
        Err(e) => SelectedVad {
            vad: Box::new(EnergyVad::default()),
            model_path: None,
            fallback_reason: Some(FallbackReason::ModelInvalid {
                path: path.display().to_string(),
                error: e.to_string(),
            }),
        },
    }
}

#[cfg(not(feature = "silero"))]
pub fn select_vad_at(_path: &Path) -> SelectedVad {
    SelectedVad {
        vad: Box::new(EnergyVad::default()),
        model_path: None,
        fallback_reason: Some(FallbackReason::NotCompiled),
    }
}

/// Apply the startup policy, resolving the model path from the models root.
pub fn select_vad(models_root: &Path) -> SelectedVad {
    select_vad_at(&silero_model_path(models_root))
}

/// Build the diagnostics payload for the active backend.
pub fn diagnostics(
    identity: &VadIdentity,
    gate: &SpeechGate,
    pre_roll_ms: u64,
    stats: &LatencyStats,
) -> VadDiagnostics {
    let backend = identity.backend;
    #[cfg(feature = "silero")]
    let (revision, sha) = if backend == "silero" {
        (
            Some(atlasstudio_audio::silero::MODEL_REVISION.to_string()),
            Some(atlasstudio_audio::silero::MODEL_SHA256.to_string()),
        )
    } else {
        (None, None)
    };
    #[cfg(not(feature = "silero"))]
    let (revision, sha) = (None, None);

    VadDiagnostics {
        backend: backend.to_string(),
        model_revision: revision,
        model_sha256: sha,
        model_path: identity
            .model_path
            .as_ref()
            .map(|p| p.display().to_string()),
        frame_samples: FRAME_SAMPLES,
        frame_ms: FRAME_MS,
        threshold: gate.threshold,
        negative_threshold: gate.negative_threshold,
        pre_roll_ms,
        inference_p50_us: stats.percentile(0.50),
        inference_p95_us: stats.percentile(0.95),
        frames_processed: stats.frames(),
        fallback_reason: identity.fallback_reason.clone(),
        warning: identity.fallback_reason.as_ref().map(|r| r.warning()),
    }
}

/// Latest diagnostics, published by the dictation worker for the UI to read.
///
/// A session-scoped snapshot: the worker owns the VAD, so the panel cannot
/// borrow it and reads this instead.
#[derive(Debug, Default)]
pub struct VadDiagnosticsCell(Mutex<Option<VadDiagnostics>>);

impl VadDiagnosticsCell {
    pub fn publish(&self, d: VadDiagnostics) {
        *self.0.lock().unwrap() = Some(d);
    }

    pub fn get(&self) -> Option<VadDiagnostics> {
        self.0.lock().unwrap().clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_model_falls_back_with_a_visible_warning() {
        // Build the fallback directly rather than through `select_vad`, which
        // reads process environment: env-mutating tests race under the parallel
        // runner.
        let reason = FallbackReason::ModelMissing {
            path: "C:/models/silero-vad/silero_vad_16k_op15.onnx".into(),
        };
        let selected = SelectedVad {
            vad: Box::new(EnergyVad::default()),
            model_path: None,
            fallback_reason: Some(reason.clone()),
        };
        assert_eq!(selected.backend(), "energy");
        let warning = reason.warning();
        assert!(
            warning.contains("energy VAD"),
            "warning must name the fallback: {warning}"
        );
        assert!(
            warning.contains("silero_vad_16k_op15.onnx"),
            "warning must name the missing path: {warning}"
        );
        // Every variant must produce a non-empty, actionable warning.
        for r in [
            FallbackReason::NotCompiled,
            FallbackReason::ModelInvalid {
                path: "x.onnx".into(),
                error: "bad opset".into(),
            },
        ] {
            assert!(r.warning().contains("energy VAD"), "{:?}", r);
        }
    }

    #[test]
    fn a_real_missing_file_selects_the_energy_fallback() {
        let root = std::env::temp_dir().join("atlasstudio-vad-none");
        let selected = select_vad_at(&root.join("definitely-absent.onnx"));
        assert_eq!(selected.backend(), "energy");
        assert!(matches!(
            selected.fallback_reason,
            Some(FallbackReason::ModelMissing { .. }) | Some(FallbackReason::NotCompiled)
        ));
    }

    #[test]
    fn diagnostics_expose_the_documented_fields() {
        let identity = VadIdentity {
            backend: "energy",
            model_path: None,
            fallback_reason: Some(FallbackReason::NotCompiled),
        };
        let d = diagnostics(
            &identity,
            &SpeechGate::default(),
            200,
            &LatencyStats::default(),
        );
        assert_eq!(d.backend, "energy");
        assert_eq!(d.frame_samples, 512);
        assert_eq!(d.frame_ms, 32);
        assert_eq!(d.threshold, 0.50);
        assert_eq!(d.negative_threshold, 0.35);
        assert_eq!(d.pre_roll_ms, 200);
        // No frames yet, so percentiles are absent rather than zero.
        assert_eq!(d.inference_p50_us, None);
        assert_eq!(d.inference_p95_us, None);
        assert_eq!(d.frames_processed, 0);
        assert!(d.warning.is_some());
    }

    #[test]
    fn latency_percentiles_are_ordered_and_bounded() {
        let mut s = LatencyStats::default();
        for us in 1..=100u64 {
            s.record(Duration::from_micros(us));
        }
        let p50 = s.percentile(0.50).unwrap();
        let p95 = s.percentile(0.95).unwrap();
        assert!(p50 <= p95, "p50 {p50} must not exceed p95 {p95}");
        assert_eq!(p50, 50);
        assert_eq!(p95, 95);
        assert_eq!(s.frames(), 100);
    }

    #[test]
    fn latency_window_is_bounded_but_total_keeps_counting() {
        let mut s = LatencyStats::default();
        for _ in 0..(LatencyStats::WINDOW + 200) {
            s.record(Duration::from_micros(10));
        }
        assert_eq!(s.samples.len(), LatencyStats::WINDOW);
        assert_eq!(s.frames() as usize, LatencyStats::WINDOW + 200);
    }

    #[test]
    fn model_path_prefers_the_explicit_override() {
        let p = resolve_model_path(
            Some("C:/elsewhere/custom.onnx"),
            std::path::Path::new("C:/models"),
        );
        assert!(p.ends_with("custom.onnx"), "{}", p.display());
    }

    #[test]
    fn model_path_defaults_under_the_models_root() {
        let p = resolve_model_path(None, std::path::Path::new("C:/models"));
        assert!(p.ends_with(SILERO_MODEL_FILE));
        assert!(p.to_string_lossy().contains(SILERO_MODEL_DIR));
        // A blank override must not be treated as a path.
        let blank = resolve_model_path(Some("   "), std::path::Path::new("C:/models"));
        assert_eq!(blank, p);
    }
}
