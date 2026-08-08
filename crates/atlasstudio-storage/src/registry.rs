//! Model registry: forwards to the atlasstudio-asr known-models table so the UI and
//! CLI can list installable models (TODO 239 model download manager).

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryModel {
    pub id: String,
    pub name: String,
    pub license: String,
    pub commercial_use: bool,
    pub size_mb: Option<u32>,
    pub installed: bool,
    /// HF repo this model is downloadable from.
    pub source_url: String,
    /// True for the model selected by default in new installs.
    pub is_default: bool,
}

/// Snapshot of the known model catalogue. Installation itself (download,
/// checksum, licence acceptance) is TODO 239–242; this slice lists metadata.
pub fn catalogue() -> Vec<RegistryModel> {
    atlasstudio_asr::known_models()
        .into_iter()
        .map(|m| RegistryModel {
            id: m.id,
            name: m.name,
            license: m.license,
            commercial_use: m.commercial_use,
            size_mb: m.size_mb,
            installed: matches!(m.status, atlasstudio_asr::ModelStatus::Installed),
            source_url: m.source_url,
            is_default: m.is_default,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogue_marks_shenava_non_commercial() {
        let list = catalogue();
        let shenava = list.iter().find(|m| m.id == "shenava-koochik").unwrap();
        assert!(!shenava.commercial_use);
        assert!(shenava.source_url.contains("Shenava-Koochik"));
        assert!(list.iter().any(|m| m.source_url.starts_with("https://")));
    }

    #[test]
    fn catalogue_default_is_koochik() {
        let list = catalogue();
        let defaults: Vec<_> = list.iter().filter(|m| m.is_default).collect();
        assert_eq!(defaults.len(), 1);
        assert_eq!(defaults[0].id, "shenava-koochik");
    }
}
