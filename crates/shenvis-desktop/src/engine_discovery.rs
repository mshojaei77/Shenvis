//! ASR engine discovery for the desktop shell (TODO 95, gap G1).
//!
//! Thin wiring only: it resolves an installed model directory and constructs
//! the adapter. All engine logic lives in `shenvis-asr`.
//!
//! Without the `shenava` feature (or without an installed model) discovery
//! returns a *reason*, so the UI can say "install a model" instead of the
//! dead-end `engine.missing`.

use shenvis_asr::engine::AsrEngine;

/// Why no engine is available, in user-facing terms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineUnavailable {
    /// Built without the `shenava` feature.
    NotCompiledIn,
    /// No model directory found under the models root.
    NoModelInstalled { root: String },
    /// A model directory exists but could not be loaded.
    LoadFailed { id: String, reason: String },
}

/// Clamp the endpoint's max-utterance cap to what the engine can actually
/// consume, leaving one second of headroom so the last block never straddles
/// the engine's fixed input window.
///
/// The Shenava graph takes 2005 mel frames (~20.0 s) at a 10 ms hop, while the
/// endpoint default is 30 s: without this clamp the tail of a long utterance
/// would be silently dropped.
pub fn cap_utterance_ms(default_ms: u64, engine_limit_ms: Option<u64>) -> u64 {
    match engine_limit_ms {
        Some(limit) => {
            let headroom = limit.saturating_sub(1_000).max(1_000);
            headroom.min(default_ms)
        }
        None => default_ms,
    }
}

impl EngineUnavailable {
    /// Stable error code for the `error` IPC event.
    pub fn code(&self) -> &'static str {
        match self {
            EngineUnavailable::NotCompiledIn => "engine.not_compiled",
            EngineUnavailable::NoModelInstalled { .. } => "engine.model_missing",
            EngineUnavailable::LoadFailed { .. } => "engine.load_failed",
        }
    }

    /// Actionable message (Definition of done: errors are user-visible and
    /// actionable).
    pub fn message(&self) -> String {
        match self {
            EngineUnavailable::NotCompiledIn => {
                "this build has no ASR engine compiled in (build with --features shenava)".into()
            }
            EngineUnavailable::NoModelInstalled { root } => {
                format!("no Shenava model installed in {root} — install one from the Models screen")
            }
            EngineUnavailable::LoadFailed { id, reason } => {
                format!("model {id} failed to load: {reason}")
            }
        }
    }
}

/// Try to build the default ASR engine.
#[cfg(feature = "shenava")]
pub fn discover_engine() -> Result<Box<dyn AsrEngine>, EngineUnavailable> {
    use shenvis_asr::shenava::{ModelLayout, ShenavaAdapter};

    let root = shenvis_asr::shenava::models_root();
    let layout = ModelLayout::discover_preferred(&root).ok_or_else(|| {
        EngineUnavailable::NoModelInstalled {
            root: root.display().to_string(),
        }
    })?;
    let threads = intra_threads();
    match ShenavaAdapter::from_layout(&layout, threads) {
        Ok(engine) => Ok(Box::new(engine)),
        Err(e) => Err(EngineUnavailable::LoadFailed {
            id: layout.id,
            reason: e.to_string(),
        }),
    }
}

#[cfg(not(feature = "shenava"))]
pub fn discover_engine() -> Result<Box<dyn AsrEngine>, EngineUnavailable> {
    Err(EngineUnavailable::NotCompiledIn)
}

/// Inference threads: leave headroom for the audio and UI threads.
#[cfg(feature = "shenava")]
fn intra_threads() -> usize {
    std::thread::available_parallelism()
        .map(|n| (n.get().saturating_sub(2)).clamp(1, 4))
        .unwrap_or(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_distinct_and_messages_are_actionable() {
        let cases = [
            EngineUnavailable::NotCompiledIn,
            EngineUnavailable::NoModelInstalled {
                root: "C:\\models".into(),
            },
            EngineUnavailable::LoadFailed {
                id: "shenava-rizeh".into(),
                reason: "boom".into(),
            },
        ];
        let codes: Vec<&str> = cases.iter().map(|c| c.code()).collect();
        assert_eq!(codes.len(), 3);
        assert!(codes.iter().all(|c| c.starts_with("engine.")));
        assert_eq!(
            codes
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            3,
            "error codes must be distinct"
        );
        // Each message must tell the user what to do or name the failure.
        assert!(cases[1].message().contains("C:\\models"));
        assert!(cases[1].message().contains("Models screen"));
        assert!(cases[2].message().contains("shenava-rizeh"));
    }

    #[cfg(not(feature = "shenava"))]
    #[test]
    fn without_the_feature_discovery_reports_not_compiled_in() {
        assert_eq!(
            discover_engine().err(),
            Some(EngineUnavailable::NotCompiledIn)
        );
    }

    #[test]
    fn utterance_cap_respects_the_engine_limit_with_headroom() {
        // Shenava: ~20.0 s window -> cap at 19.0 s, not the 30 s default.
        assert_eq!(cap_utterance_ms(30_000, Some(20_033)), 19_033);
        // No engine limit -> keep the configured default.
        assert_eq!(cap_utterance_ms(30_000, None), 30_000);
        // An engine limit above the default must not raise the cap.
        assert_eq!(cap_utterance_ms(30_000, Some(120_000)), 30_000);
        // Degenerate limits stay positive.
        assert_eq!(cap_utterance_ms(30_000, Some(500)), 1_000);
    }
}
