//! ASR engine discovery for the desktop shell (TODO 95, gap G1).
//!
//! Thin wiring only: it resolves an installed model directory and constructs
//! the adapter. All engine logic lives in `atlasstudio-asr`.
//!
//! Without the `shenava` feature (or without an installed model) discovery
//! returns a *reason*, so the UI can say "install a model" instead of the
//! dead-end `engine.missing`.

use atlasstudio_asr::AsrEngine;
use atlasstudio_core::settings::EnginePreference;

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
///
/// Selection order is controlled by `ATLASSTUDIO_ENGINE` (`shenava`, `vosk`,
/// `whisper`, `sidecar`, or `auto`). In `auto`, installed engines are tried
/// in that order. The desktop passes the persisted preference through this
/// environment-compatible seam until the engine selector IPC is fully wired.
pub fn discover_engine() -> Result<Box<dyn AsrEngine>, EngineUnavailable> {
    discover_engine_for_endpoint(EnginePreference::Auto, None)
}

pub fn discover_engine_for(
    preference: EnginePreference,
) -> Result<Box<dyn AsrEngine>, EngineUnavailable> {
    discover_engine_for_endpoint(preference, None)
}

pub fn discover_engine_for_endpoint(
    preference: EnginePreference,
    sidecar_endpoint: Option<&str>,
) -> Result<Box<dyn AsrEngine>, EngineUnavailable> {
    let candidates: &[&str] = match preference {
        EnginePreference::Shenava => &["shenava"],
        EnginePreference::Vosk => &["vosk"],
        EnginePreference::Whisper => &["whisper"],
        EnginePreference::Sidecar => &["sidecar"],
        EnginePreference::Auto => &["shenava", "vosk", "whisper", "sidecar"],
    };
    let mut last = EngineUnavailable::NotCompiledIn;
    for candidate in candidates {
        match discover_named(candidate, sidecar_endpoint) {
            Ok(engine) => return Ok(engine),
            Err(error) => last = error,
        }
    }
    Err(last)
}

fn discover_named(
    name: &str,
    sidecar_endpoint: Option<&str>,
) -> Result<Box<dyn AsrEngine>, EngineUnavailable> {
    match name {
        "shenava" => discover_shenava(),
        "vosk" => discover_vosk(),
        "whisper" => discover_whisper(),
        "sidecar" => discover_sidecar(sidecar_endpoint),
        _ => Err(EngineUnavailable::NotCompiledIn),
    }
}

#[cfg(feature = "shenava")]
fn discover_shenava() -> Result<Box<dyn AsrEngine>, EngineUnavailable> {
    use atlasstudio_asr::shenava::{ModelLayout, ShenavaAdapter};
    let root = atlasstudio_asr::shenava::models_root();
    let layout = ModelLayout::discover_preferred(&root).ok_or_else(|| {
        EngineUnavailable::NoModelInstalled {
            root: root.display().to_string(),
        }
    })?;
    let threads = intra_threads();
    ShenavaAdapter::from_layout(&layout, threads)
        .map(|engine| Box::new(engine) as Box<dyn AsrEngine>)
        .map_err(|e| EngineUnavailable::LoadFailed {
            id: layout.id,
            reason: e.to_string(),
        })
}

#[cfg(not(feature = "shenava"))]
fn discover_shenava() -> Result<Box<dyn AsrEngine>, EngineUnavailable> {
    Err(EngineUnavailable::NotCompiledIn)
}

#[cfg(feature = "vosk")]
fn discover_vosk() -> Result<Box<dyn AsrEngine>, EngineUnavailable> {
    use atlasstudio_asr::vosk::VoskAdapter;
    let root = atlasstudio_asr::shenava::models_root();
    for id in [
        "vosk-english-small",
        "vosk-persian-small",
        "vosk-persian-large",
    ] {
        let dir = root.join(id);
        if dir.is_dir() {
            return Ok(Box::new(
                VoskAdapter::new(dir.display().to_string())
                    .with_language(if id.contains("english") { "en" } else { "fa" }),
            ));
        }
    }
    Err(EngineUnavailable::NoModelInstalled {
        root: root.display().to_string(),
    })
}

#[cfg(not(feature = "vosk"))]
fn discover_vosk() -> Result<Box<dyn AsrEngine>, EngineUnavailable> {
    Err(EngineUnavailable::NotCompiledIn)
}

#[cfg(feature = "whisper")]
fn discover_whisper() -> Result<Box<dyn AsrEngine>, EngineUnavailable> {
    use atlasstudio_asr::whisper::WhisperAdapter;
    let root = atlasstudio_asr::shenava::models_root();
    for (id, file) in [
        ("whisper-english-tiny", "ggml-tiny.en.bin"),
        ("whisper-english-base", "ggml-base.en.bin"),
        ("whisper-english-small", "ggml-small.en.bin"),
        ("whisper-small-fa", "ggml-small.bin"),
    ] {
        let path = root.join(id).join(file);
        if path.is_file() {
            return Ok(Box::new(WhisperAdapter::new(path, None)));
        }
    }
    Err(EngineUnavailable::NoModelInstalled {
        root: root.display().to_string(),
    })
}

#[cfg(not(feature = "whisper"))]
fn discover_whisper() -> Result<Box<dyn AsrEngine>, EngineUnavailable> {
    Err(EngineUnavailable::NotCompiledIn)
}

#[cfg(feature = "sidecar")]
fn discover_sidecar(endpoint: Option<&str>) -> Result<Box<dyn AsrEngine>, EngineUnavailable> {
    use atlasstudio_asr::sidecar::SidecarAdapter;
    Ok(Box::new(SidecarAdapter::new(
        endpoint
            .map(str::to_owned)
            .or_else(|| std::env::var("ATLASSTUDIO_SIDECAR_ENDPOINT").ok())
            .unwrap_or_else(|| "http://127.0.0.1:8765".into()),
    )))
}

#[cfg(not(feature = "sidecar"))]
fn discover_sidecar(_endpoint: Option<&str>) -> Result<Box<dyn AsrEngine>, EngineUnavailable> {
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
