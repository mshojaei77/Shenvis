//! Model metadata registry (TODOs 4–5, 95–104).
//!
//! Code licences and model licences are separate legal objects
//! (MODEL_LICENSE_POLICY.md). Every downloadable model records its licence,
//! commercial-use status and size. Shenava models are CC-BY-NC-4.0
//! (non-commercial) — flagged so the UI never presents them as free for
//! commercial use.
//!
//! Shenava-1 is a NeMo FastConformer (CTC) distillation cascade (VisualEars):
//!   - Koochik v1.0 (114M)  — teacher / flagship, on-device WER record
//!   - Rizeh v1.0 (32M)     — mid-tier student
//!   - Rizeh Pizeh v1.0 (6.9M) — tiniest, real-time on a 2015 Cortex-A7
//!     Sizes are the canonical `.nemo` weights; ONNX fp16 deployment
//!     exports live in sibling repos (`...-ONNX-fp16`) and are much smaller.

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    pub license: String,
    pub commercial_use: bool,
    pub size_mb: Option<u32>,
    pub status: ModelStatus,
    /// HF repo this model is downloadable from.
    pub source_url: String,
    /// True for the model selected by default in new installs.
    pub is_default: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ModelStatus {
    Installed,
    NotInstalled,
}

pub fn known_models() -> Vec<ModelInfo> {
    vec![
        ModelInfo {
            id: "shenava-koochik".into(),
            name: "Shenava Koochik v1.0 (114M, CC-BY-NC-4.0)".into(),
            license: "CC-BY-NC-4.0".into(),
            commercial_use: false,
            size_mb: Some(438),
            status: ModelStatus::NotInstalled,
            source_url: "https://huggingface.co/Reza2kn/Shenava-Koochik-v1.0".into(),
            is_default: true,
        },
        ModelInfo {
            id: "shenava-rizeh".into(),
            name: "Shenava Rizeh v1.0 (32M, CC-BY-NC-4.0)".into(),
            license: "CC-BY-NC-4.0".into(),
            commercial_use: false,
            size_mb: Some(121),
            status: ModelStatus::NotInstalled,
            source_url: "https://huggingface.co/Reza2kn/Shenava-Rizeh-v1.0".into(),
            is_default: false,
        },
        ModelInfo {
            id: "shenava-rizeh-pizeh".into(),
            name: "Shenava Rizeh Pizeh v1.0 (6.9M, CC-BY-NC-4.0)".into(),
            license: "CC-BY-NC-4.0".into(),
            commercial_use: false,
            size_mb: Some(26),
            status: ModelStatus::NotInstalled,
            source_url: "https://huggingface.co/Reza2kn/Shenava-Rizeh-Pizeh-v1.0".into(),
            is_default: false,
        },
        ModelInfo {
            id: "vosk-persian-small".into(),
            name: "Vosk Persian Small (0.4 GB, Apache-2.0)".into(),
            license: "Apache-2.0".into(),
            commercial_use: true,
            size_mb: Some(430),
            status: ModelStatus::NotInstalled,
            source_url: "https://alphacephei.com/vosk/models".into(),
            is_default: false,
        },
        ModelInfo {
            id: "vosk-persian-large".into(),
            name: "Vosk Persian Large (1.7 GB, Apache-2.0)".into(),
            license: "Apache-2.0".into(),
            commercial_use: true,
            size_mb: Some(1700),
            status: ModelStatus::NotInstalled,
            source_url: "https://alphacephei.com/vosk/models".into(),
            is_default: false,
        },
        ModelInfo {
            id: "vosk-english-small".into(),
            name: "Vosk English Small (0.04 GB, Apache-2.0)".into(),
            license: "Apache-2.0".into(),
            commercial_use: true,
            size_mb: Some(41),
            status: ModelStatus::NotInstalled,
            source_url: "https://alphacephei.com/vosk/models".into(),
            is_default: false,
        },
        ModelInfo {
            id: "whisper-english-tiny".into(),
            name: "whisper.cpp tiny.en (0.07 GB, MIT)".into(),
            license: "MIT".into(),
            commercial_use: true,
            size_mb: Some(74),
            status: ModelStatus::NotInstalled,
            source_url: "https://huggingface.co/ggerganov/whisper.cpp".into(),
            is_default: false,
        },
        ModelInfo {
            id: "whisper-english-base".into(),
            name: "whisper.cpp base.en (0.14 GB, MIT)".into(),
            license: "MIT".into(),
            commercial_use: true,
            size_mb: Some(141),
            status: ModelStatus::NotInstalled,
            source_url: "https://huggingface.co/ggerganov/whisper.cpp".into(),
            is_default: false,
        },
        ModelInfo {
            id: "whisper-english-small".into(),
            name: "whisper.cpp small.en (0.46 GB, MIT)".into(),
            license: "MIT".into(),
            commercial_use: true,
            size_mb: Some(465),
            status: ModelStatus::NotInstalled,
            source_url: "https://huggingface.co/ggerganov/whisper.cpp".into(),
            is_default: false,
        },
        ModelInfo {
            id: "whisper-small-fa".into(),
            name: "whisper.cpp small Persian (0.5 GB, MIT)".into(),
            license: "MIT".into(),
            commercial_use: true,
            size_mb: Some(466),
            status: ModelStatus::NotInstalled,
            source_url: "https://huggingface.co/ggerganov/whisper.cpp".into(),
            is_default: false,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shenava_family_is_marked_non_commercial() {
        let shenava: Vec<_> = known_models()
            .into_iter()
            .filter(|m| m.id.starts_with("shenava"))
            .collect();
        assert_eq!(shenava.len(), 3);
        assert!(shenava.iter().all(|m| !m.commercial_use));
        assert!(shenava.iter().all(|m| m.license.contains("CC-BY-NC")));
        assert!(shenava
            .iter()
            .all(|m| m.source_url.starts_with("https://huggingface.co/Reza2kn/")));
    }

    #[test]
    fn shenava_koochik_is_default() {
        let default: Vec<_> = known_models()
            .into_iter()
            .filter(|m| m.is_default)
            .collect();
        assert_eq!(default.len(), 1);
        assert_eq!(default[0].id, "shenava-koochik");
        assert_eq!(default[0].size_mb, Some(438));
    }

    #[test]
    fn vosk_models_are_commercial_safe() {
        let vosk: Vec<_> = known_models()
            .into_iter()
            .filter(|m| m.id.starts_with("vosk"))
            .collect();
        assert_eq!(vosk.len(), 3);
        assert!(vosk.iter().all(|m| m.commercial_use));
        assert!(vosk
            .iter()
            .all(|m| m.source_url.starts_with("https://alphacephei.com/")));
    }

    #[test]
    fn english_models_are_present_and_commercial_safe() {
        // The English-support story requires at least one Vosk English and one
        // whisper.cpp English model in the catalogue.
        let english: Vec<_> = known_models()
            .into_iter()
            .filter(|m| m.id.contains("english"))
            .collect();
        assert!(!english.is_empty());
        assert!(english.iter().all(|m| m.commercial_use));
        assert!(english.iter().any(|m| m.id == "vosk-english-small"));
        for id in [
            "whisper-english-tiny",
            "whisper-english-base",
            "whisper-english-small",
        ] {
            assert!(
                english.iter().any(|m| m.id == id),
                "missing {id} in the catalogue"
            );
        }
    }
}
