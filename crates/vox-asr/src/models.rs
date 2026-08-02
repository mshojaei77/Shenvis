//! Model metadata registry (TODOs 4–5, 95–104).
//!
//! Code licences and model licences are separate legal objects
//! (MODEL_LICENSE_POLICY.md). Every downloadable model records its licence,
//! commercial-use status and size. Shenava models are CC-BY-NC-4.0
//! (non-commercial) — flagged so the UI never presents them as free for
//! commercial use.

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
            id: "vosk-persian-small".into(),
            name: "Vosk Persian Small (0.4 GB, Apache-2.0)".into(),
            license: "Apache-2.0".into(),
            commercial_use: true,
            size_mb: Some(430),
            status: ModelStatus::NotInstalled,
        },
        ModelInfo {
            id: "vosk-persian-large".into(),
            name: "Vosk Persian Large (1.7 GB, Apache-2.0)".into(),
            license: "Apache-2.0".into(),
            commercial_use: true,
            size_mb: Some(1700),
            status: ModelStatus::NotInstalled,
        },
        ModelInfo {
            id: "shenava-koochik".into(),
            name: "Shenava Koochik v1.0 (CC-BY-NC-4.0, non-commercial)".into(),
            license: "CC-BY-NC-4.0".into(),
            commercial_use: false,
            size_mb: Some(100),
            status: ModelStatus::NotInstalled,
        },
        ModelInfo {
            id: "whisper-small-fa".into(),
            name: "whisper.cpp small (MIT model weights)".into(),
            license: "MIT".into(),
            commercial_use: true,
            size_mb: Some(460),
            status: ModelStatus::NotInstalled,
        },
        ModelInfo {
            id: "mock".into(),
            name: "Mock engine (built-in demo, no model)".into(),
            license: "GPL-3.0-or-later (Vox code)".into(),
            commercial_use: true,
            size_mb: None,
            status: ModelStatus::Installed,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shenava_is_marked_non_commercial() {
        let shenava = known_models()
            .into_iter()
            .find(|m| m.id == "shenava-koochik")
            .unwrap();
        assert!(!shenava.commercial_use);
        assert!(shenava.license.contains("CC-BY-NC"));
    }

    #[test]
    fn vosk_models_are_commercial_safe() {
        let vosk: Vec<_> = known_models()
            .into_iter()
            .filter(|m| m.id.starts_with("vosk"))
            .collect();
        assert_eq!(vosk.len(), 2);
        assert!(vosk.iter().all(|m| m.commercial_use));
    }
}
