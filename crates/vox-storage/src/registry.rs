//! Model registry: forwards to the vox-asr known-models table so the UI and
//! CLI can list installable models (TODO 67 Model manager).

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
}

/// Snapshot of the known model catalogue. Installation itself (download,
/// checksum, licence acceptance) is TODO 67+; this slice lists metadata.
pub fn catalogue() -> Vec<RegistryModel> {
    vox_asr::known_models()
        .into_iter()
        .map(|m| RegistryModel {
            id: m.id,
            name: m.name,
            license: m.license,
            commercial_use: m.commercial_use,
            size_mb: m.size_mb,
            installed: matches!(m.status, vox_asr::ModelStatus::Installed),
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
        assert!(list.iter().any(|m| m.installed)); // mock is installed
    }
}
