//! Shenava model directory layout and discovery (TODOs 95, 239–245).
//!
//! An installed Shenava model is a directory containing exactly one embedded
//! ONNX graph plus its three JSON sidecars:
//!
//! ```text
//! <models_root>/shenava-rizeh/
//!   *_embedded.onnx                    (self-contained; no external .data)
//!   tokens.json
//!   mel_filters_slaney_80x257.json
//!   preprocessor.json
//! ```
//!
//! Path validation is model-free so it runs in default CI.

use std::path::{Path, PathBuf};

/// Model ids this adapter can load, in preference order.
///
/// Rizeh is first: measured on the golden fixtures it matches Koochik's output
/// at ~1/4 the size and ~1/3 the latency (see `tests/golden/transcripts.json`).
/// Koochik stays selectable until a larger corpus proves an accuracy edge.
pub const PREFERRED_MODEL_IDS: [&str; 3] =
    ["shenava-rizeh", "shenava-koochik", "shenava-rizeh-pizeh"];

pub const TOKENS_FILE: &str = "tokens.json";
pub const MEL_FILE: &str = "mel_filters_slaney_80x257.json";
pub const PREPROCESSOR_FILE: &str = "preprocessor.json";

#[derive(Debug, thiserror::Error)]
pub enum LayoutError {
    #[error("model directory not found: {0}")]
    MissingDir(PathBuf),
    #[error("missing required file: {0}")]
    MissingFile(PathBuf),
    #[error("no *_embedded.onnx in {0}")]
    NoOnnx(PathBuf),
    #[error("ambiguous model directory {0}: {1} *_embedded.onnx files")]
    MultipleOnnx(PathBuf, usize),
    #[error("cannot read {0}: {1}")]
    Io(PathBuf, String),
}

/// Resolved, existence-checked paths for one installed model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelLayout {
    pub id: String,
    pub dir: PathBuf,
    pub onnx: PathBuf,
    pub tokens: PathBuf,
    pub mel_filters: PathBuf,
    pub preprocessor: PathBuf,
}

impl ModelLayout {
    /// Validate a model directory and resolve its files.
    pub fn discover(dir: impl AsRef<Path>) -> Result<Self, LayoutError> {
        let dir = dir.as_ref().to_path_buf();
        if !dir.is_dir() {
            return Err(LayoutError::MissingDir(dir));
        }
        let id = dir
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();

        let mut onnx: Vec<PathBuf> = Vec::new();
        let entries =
            std::fs::read_dir(&dir).map_err(|e| LayoutError::Io(dir.clone(), e.to_string()))?;
        for entry in entries {
            let entry = entry.map_err(|e| LayoutError::Io(dir.clone(), e.to_string()))?;
            let path = entry.path();
            if is_embedded_onnx(&path) {
                onnx.push(path);
            }
        }
        onnx.sort();
        match onnx.len() {
            0 => return Err(LayoutError::NoOnnx(dir)),
            1 => {}
            n => return Err(LayoutError::MultipleOnnx(dir, n)),
        }

        let require = |name: &str| -> Result<PathBuf, LayoutError> {
            let p = dir.join(name);
            if p.is_file() {
                Ok(p)
            } else {
                Err(LayoutError::MissingFile(p))
            }
        };

        Ok(Self {
            id,
            onnx: onnx.remove(0),
            tokens: require(TOKENS_FILE)?,
            mel_filters: require(MEL_FILE)?,
            preprocessor: require(PREPROCESSOR_FILE)?,
            dir,
        })
    }

    /// Find the first installed model under `root`, in [`PREFERRED_MODEL_IDS`]
    /// order. Returns `None` when no model is installed (the caller should tell
    /// the user to install one, not fail silently).
    pub fn discover_preferred(root: impl AsRef<Path>) -> Option<Self> {
        let root = root.as_ref();
        PREFERRED_MODEL_IDS
            .iter()
            .filter_map(|id| Self::discover(root.join(id)).ok())
            .next()
    }
}

fn is_embedded_onnx(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    let name = match path.file_name().and_then(|s| s.to_str()) {
        Some(n) => n,
        None => return false,
    };
    name.ends_with("_embedded.onnx")
}

/// Default models root: `<data_dir>/shenvis/models`.
///
/// Override with `SHENVIS_MODELS_DIR` (used by the golden tests and the CLI).
pub fn models_root() -> PathBuf {
    if let Ok(dir) = std::env::var("SHENVIS_MODELS_DIR") {
        if !dir.trim().is_empty() {
            return PathBuf::from(dir);
        }
    }
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("shenvis")
        .join("models")
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let mut p = std::env::temp_dir();
            p.push(format!(
                "shenvis-layout-{tag}-{}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            std::fs::create_dir_all(&p).unwrap();
            Self(p)
        }
        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn write(dir: &Path, name: &str) {
        std::fs::write(dir.join(name), b"x").unwrap();
    }

    fn complete_model(root: &Path, id: &str) -> PathBuf {
        let dir = root.join(id);
        std::fs::create_dir_all(&dir).unwrap();
        write(&dir, "model_embedded.onnx");
        write(&dir, TOKENS_FILE);
        write(&dir, MEL_FILE);
        write(&dir, PREPROCESSOR_FILE);
        dir
    }

    #[test]
    fn discovers_a_complete_model_directory() {
        let tmp = TempDir::new("ok");
        let dir = complete_model(tmp.path(), "shenava-rizeh");
        let layout = ModelLayout::discover(&dir).unwrap();
        assert_eq!(layout.id, "shenava-rizeh");
        assert_eq!(layout.onnx, dir.join("model_embedded.onnx"));
        assert_eq!(layout.tokens, dir.join(TOKENS_FILE));
    }

    #[test]
    fn missing_sidecar_is_an_error_naming_the_file() {
        let tmp = TempDir::new("missing");
        let dir = tmp.path().join("shenava-rizeh");
        std::fs::create_dir_all(&dir).unwrap();
        write(&dir, "model_embedded.onnx");
        write(&dir, TOKENS_FILE);
        let err = ModelLayout::discover(&dir).unwrap_err();
        assert!(err.to_string().contains(MEL_FILE), "{err}");
    }

    #[test]
    fn missing_onnx_is_an_error() {
        let tmp = TempDir::new("noonnx");
        let dir = tmp.path().join("shenava-rizeh");
        std::fs::create_dir_all(&dir).unwrap();
        write(&dir, TOKENS_FILE);
        assert!(matches!(
            ModelLayout::discover(&dir),
            Err(LayoutError::NoOnnx(_))
        ));
    }

    #[test]
    fn two_onnx_files_are_ambiguous_not_a_coin_flip() {
        let tmp = TempDir::new("dup");
        let dir = complete_model(tmp.path(), "shenava-rizeh");
        write(&dir, "other_embedded.onnx");
        assert!(matches!(
            ModelLayout::discover(&dir),
            Err(LayoutError::MultipleOnnx(_, 2))
        ));
    }

    #[test]
    fn nonexistent_directory_is_an_error() {
        let tmp = TempDir::new("nodir");
        assert!(matches!(
            ModelLayout::discover(tmp.path().join("nope")),
            Err(LayoutError::MissingDir(_))
        ));
    }

    #[test]
    fn preferred_discovery_prefers_rizeh_over_koochik() {
        let tmp = TempDir::new("pref");
        complete_model(tmp.path(), "shenava-koochik");
        complete_model(tmp.path(), "shenava-rizeh");
        let found = ModelLayout::discover_preferred(tmp.path()).unwrap();
        assert_eq!(found.id, "shenava-rizeh");
    }

    #[test]
    fn preferred_discovery_returns_none_when_nothing_is_installed() {
        let tmp = TempDir::new("empty");
        assert!(ModelLayout::discover_preferred(tmp.path()).is_none());
    }
}
