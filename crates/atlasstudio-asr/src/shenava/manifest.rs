//! Versioned model manifests (TODOs 239–245).
//!
//! A manifest is the **install contract** for one model: an exact Hugging Face
//! repo revision (commit SHA, never a branch like `main`) plus every required
//! file with its byte size and SHA-256. Pinning the revision means a repo
//! update cannot silently change what users install; pinning SHA-256 means a
//! truncated, corrupted, or substituted download cannot be installed.
//!
//! Manifests are compiled in (`include_str!`) so `atlasstudio model install` works
//! without a network round-trip to discover what to fetch, and so the hashes
//! are covered by code review and by tests in normal CI.
//!
//! Content-Length is checked during download to catch truncation early, but it
//! is **not** an integrity check — SHA-256 is what gates installation.

use serde::{Deserialize, Serialize};

/// One required file inside a model directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelFile {
    /// Path relative to the model directory (also the path within the HF repo).
    pub path: String,
    pub size_bytes: u64,
    /// Lowercase hex SHA-256 of the file's bytes.
    pub sha256: String,
}

/// Install contract for one model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelManifest {
    pub id: String,
    pub name: String,
    /// Engine that can load this model (`shenava-onnx-ctc`).
    pub engine: String,
    pub license: String,
    pub commercial_use: bool,
    pub repo_id: String,
    /// Exact HF commit SHA — never a branch name.
    pub revision: String,
    pub files: Vec<ModelFile>,
}

/// Engine id the Shenava adapter can load.
pub const ENGINE_SHENAVA_ONNX_CTC: &str = "shenava-onnx-ctc";
pub const ENGINE_WHISPER_CLI_GGML: &str = "whisper-cli-ggml";

#[derive(Debug, thiserror::Error)]
pub enum ManifestError {
    #[error("unknown model id: {0}")]
    UnknownModel(String),
    #[error("manifest {0} is invalid: {1}")]
    Invalid(String, String),
}

const MANIFEST_RIZEH: &str = include_str!("../../manifests/shenava-rizeh.json");
const MANIFEST_KOOCHIK: &str = include_str!("../../manifests/shenava-koochik.json");
const MANIFEST_RIZEH_PIZEH: &str = include_str!("../../manifests/shenava-rizeh-pizeh.json");
const MANIFEST_WHISPER_TINY: &str = include_str!("../../manifests/whisper-english-tiny.json");
const MANIFEST_WHISPER_BASE: &str = include_str!("../../manifests/whisper-english-base.json");
const MANIFEST_WHISPER_SMALL: &str = include_str!("../../manifests/whisper-english-small.json");

/// Every manifest shipped with this build, in preference order.
pub fn all_manifests() -> Vec<ModelManifest> {
    [
        MANIFEST_KOOCHIK,
        MANIFEST_RIZEH,
        MANIFEST_RIZEH_PIZEH,
        MANIFEST_WHISPER_TINY,
        MANIFEST_WHISPER_BASE,
        MANIFEST_WHISPER_SMALL,
    ]
    .iter()
    .map(|raw| serde_json::from_str(raw).expect("bundled manifest must parse"))
    .collect()
}

/// Look up one manifest by model id.
pub fn manifest_for(id: &str) -> Result<ModelManifest, ManifestError> {
    all_manifests()
        .into_iter()
        .find(|m| m.id == id)
        .ok_or_else(|| ManifestError::UnknownModel(id.to_string()))
}

impl ModelManifest {
    /// Total download size in bytes.
    pub fn total_bytes(&self) -> u64 {
        self.files.iter().map(|f| f.size_bytes).sum()
    }

    /// Human-friendly download size, e.g. `59 MB`.
    pub fn total_size_label(&self) -> String {
        let mb = (self.total_bytes() as f64) / 1_000_000.0;
        if mb >= 1000.0 {
            format!("{:.1} GB", mb / 1000.0)
        } else {
            format!("{mb:.0} MB")
        }
    }

    /// Resolve one file's pinned download URL.
    ///
    /// Uses `/resolve/<commit-sha>/<path>`, so the bytes cannot change under us
    /// the way `/resolve/main/...` can.
    pub fn file_url(&self, file: &ModelFile) -> String {
        format!(
            "https://huggingface.co/{}/resolve/{}/{}",
            self.repo_id, self.revision, file.path
        )
    }

    /// The single ONNX graph this manifest installs.
    pub fn onnx_file(&self) -> Option<&ModelFile> {
        self.files
            .iter()
            .find(|f| f.path.ends_with("_embedded.onnx"))
    }

    /// Structural self-check: catches a hand-edited or generated-wrong manifest
    /// before it can drive a download.
    pub fn validate(&self) -> Result<(), ManifestError> {
        let bad = |msg: String| ManifestError::Invalid(self.id.clone(), msg);
        if self.id.trim().is_empty() {
            return Err(bad("empty id".into()));
        }
        if self.engine != ENGINE_SHENAVA_ONNX_CTC && self.engine != ENGINE_WHISPER_CLI_GGML {
            return Err(bad(format!("unsupported engine {:?}", self.engine)));
        }
        // A 40-hex commit SHA, never a branch name.
        if self.revision.len() != 40 || !self.revision.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(bad(format!(
                "revision {:?} is not a 40-char commit SHA",
                self.revision
            )));
        }
        if self.files.is_empty() {
            return Err(bad("no files".into()));
        }
        for f in &self.files {
            if f.sha256.len() != 64 || !f.sha256.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(bad(format!("{}: sha256 is not 64 hex chars", f.path)));
            }
            if f.sha256 != f.sha256.to_ascii_lowercase() {
                return Err(bad(format!("{}: sha256 must be lowercase", f.path)));
            }
            if f.size_bytes == 0 {
                return Err(bad(format!("{}: zero size", f.path)));
            }
            // Path traversal / absolute paths would let a manifest write
            // outside the model directory.
            if f.path.contains("..")
                || f.path.starts_with('/')
                || f.path.starts_with('\\')
                || f.path.contains(':')
            {
                return Err(bad(format!("{}: unsafe path", f.path)));
            }
        }
        let mut paths: Vec<&str> = self.files.iter().map(|f| f.path.as_str()).collect();
        paths.sort_unstable();
        let before = paths.len();
        paths.dedup();
        if paths.len() != before {
            return Err(bad("duplicate file paths".into()));
        }
        // Shenava requires exactly one graph plus its three sidecars. Other
        // engines validate their own file contract at adapter startup.
        if self.engine == ENGINE_SHENAVA_ONNX_CTC && self.onnx_file().is_none() {
            return Err(bad("no *_embedded.onnx file".into()));
        }
        if self.engine == ENGINE_SHENAVA_ONNX_CTC
            && self
                .files
                .iter()
                .filter(|f| f.path.ends_with("_embedded.onnx"))
                .count()
                > 1
        {
            return Err(bad("more than one *_embedded.onnx file".into()));
        }
        if self.engine == ENGINE_SHENAVA_ONNX_CTC {
            for required in [
                "tokens.json",
                "mel_filters_slaney_80x257.json",
                "preprocessor.json",
            ] {
                if !self.files.iter().any(|f| f.path == required) {
                    return Err(bad(format!("missing required file {required}")));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_manifests_parse_and_validate() {
        let all = all_manifests();
        assert_eq!(all.len(), 6);
        for m in &all {
            m.validate()
                .unwrap_or_else(|e| panic!("manifest {} invalid: {e}", m.id));
        }
    }

    #[test]
    fn manifest_ids_match_the_model_registry() {
        let registry: Vec<String> = crate::models::known_models()
            .into_iter()
            .filter(|m| m.id.starts_with("shenava"))
            .map(|m| m.id)
            .collect();
        let mut manifest_ids: Vec<String> = all_manifests()
            .into_iter()
            .filter(|m| m.engine == ENGINE_SHENAVA_ONNX_CTC)
            .map(|m| m.id)
            .collect();
        manifest_ids.sort();
        let mut registry = registry;
        registry.sort();
        assert_eq!(
            manifest_ids, registry,
            "every Shenava registry entry needs a manifest and vice versa"
        );
    }

    #[test]
    fn koochik_is_first_and_pinned_to_a_commit() {
        let all = all_manifests();
        assert_eq!(all[0].id, "shenava-koochik");
        assert_eq!(all[0].revision, "b0e85120c90d2993ef93909bac98b8b1e12deb7a");
        // 230075609 + 15490 + 91115 + 1064
        assert_eq!(all[0].total_bytes(), 230_183_278);
        assert_eq!(all[0].total_size_label(), "230 MB");
    }

    #[test]
    fn urls_pin_the_commit_not_a_branch() {
        let m = manifest_for("shenava-rizeh").unwrap();
        let url = m.file_url(m.onnx_file().unwrap());
        assert!(url.contains(&m.revision), "{url}");
        assert!(!url.contains("/main/"), "{url}");
        assert!(url.starts_with("https://huggingface.co/"), "{url}");
    }

    #[test]
    fn unknown_model_is_an_error() {
        assert!(matches!(
            manifest_for("whisper-tiny"),
            Err(ManifestError::UnknownModel(_))
        ));
    }

    fn valid() -> ModelManifest {
        manifest_for("shenava-rizeh").unwrap()
    }

    #[test]
    fn branch_revision_is_rejected() {
        let mut m = valid();
        m.revision = "main".into();
        assert!(m.validate().is_err());
    }

    #[test]
    fn short_or_uppercase_hash_is_rejected() {
        let mut m = valid();
        m.files[0].sha256 = "deadbeef".into();
        assert!(m.validate().is_err());
        let mut m = valid();
        m.files[0].sha256 = m.files[0].sha256.to_ascii_uppercase();
        assert!(m.validate().is_err());
    }

    #[test]
    fn traversal_paths_are_rejected() {
        for bad in ["../evil.onnx", "/etc/passwd", "C:\\evil", "sub/../../x"] {
            let mut m = valid();
            m.files[0].path = bad.into();
            assert!(m.validate().is_err(), "accepted unsafe path {bad}");
        }
    }

    #[test]
    fn missing_sidecar_is_rejected() {
        let mut m = valid();
        m.files.retain(|f| f.path != "tokens.json");
        let err = m.validate().unwrap_err();
        assert!(err.to_string().contains("tokens.json"), "{err}");
    }

    #[test]
    fn duplicate_paths_are_rejected() {
        let mut m = valid();
        let dup = m.files[1].clone();
        m.files.push(dup);
        assert!(m.validate().is_err());
    }

    #[test]
    fn unsupported_engine_is_rejected() {
        let mut m = valid();
        m.engine = "whisper-cpp".into();
        assert!(m.validate().is_err());
    }

    #[test]
    fn size_label_scales_to_gb() {
        let m = manifest_for("shenava-koochik").unwrap();
        assert_eq!(m.total_size_label(), "230 MB");
    }
}
