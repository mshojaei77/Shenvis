//! Model service: the **single** implementation shared by the CLI and the
//! desktop shell (TODOs 239–245).
//!
//! Both front ends call this; there is no second downloader in the webview.
//! Everything here is thin composition over `manifest` + `install`, so the
//! install/verify/remove semantics cannot drift between surfaces.

use std::path::{Path, PathBuf};

use serde::Serialize;

use super::install::{
    never_cancelled, no_progress, InstallError, InstallStatus, ModelInstaller, ProgressFn,
    ReuseExisting,
};
// Only the download-enabled install path returns a report.
#[cfg(feature = "download")]
use super::install::InstallReport;
use super::manifest::{all_manifests, manifest_for, ManifestError, ModelManifest};
use super::model::models_root;

/// One row of the model catalogue, with a status that was actually checked.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelEntry {
    pub id: String,
    pub name: String,
    pub license: String,
    pub commercial_use: bool,
    pub engine: String,
    pub repo_id: String,
    pub revision: String,
    pub total_bytes: u64,
    pub size_label: String,
    /// Kebab-case status label: not-installed / downloading / incomplete /
    /// installed / corrupted / incompatible.
    pub status: String,
    pub status_detail: InstallStatus,
    /// Absolute path where the model lives (or would live).
    pub path: String,
    /// True for the model new installs should prefer.
    pub is_default: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum ServiceError {
    #[error(transparent)]
    Manifest(#[from] ManifestError),
    #[error(transparent)]
    Install(#[from] InstallError),
    #[error("model {0} is not installed")]
    NotInstalled(String),
    #[error("this build cannot download models (rebuild with --features download)")]
    DownloadUnavailable,
}

/// Facade over one models root.
pub struct ModelService {
    installer: ModelInstaller,
}

impl Default for ModelService {
    fn default() -> Self {
        Self::new(models_root())
    }
}

impl ModelService {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            installer: ModelInstaller::new(root),
        }
    }

    pub fn root(&self) -> &Path {
        self.installer.root()
    }

    pub fn installer(&self) -> &ModelInstaller {
        &self.installer
    }

    /// Default model id for new installs (first manifest = Koochik).
    pub fn default_model_id(&self) -> String {
        all_manifests()
            .first()
            .map(|m| m.id.clone())
            .unwrap_or_default()
    }

    /// Catalogue with real, checked statuses.
    ///
    /// `deep` re-hashes installed models; the cheap path still validates the
    /// manifest, required files and exact sizes, and always hashes a directory
    /// that has no install receipt.
    pub fn list(&self, deep: bool) -> Vec<ModelEntry> {
        let default_id = self.default_model_id();
        all_manifests()
            .into_iter()
            .map(|m| self.entry(&m, deep, &default_id))
            .collect()
    }

    /// One catalogue row by id.
    pub fn entry_for(&self, id: &str, deep: bool) -> Result<ModelEntry, ServiceError> {
        let manifest = manifest_for(id)?;
        let default_id = self.default_model_id();
        Ok(self.entry(&manifest, deep, &default_id))
    }

    fn entry(&self, manifest: &ModelManifest, deep: bool, default_id: &str) -> ModelEntry {
        let status = self.installer.status(manifest, deep);
        ModelEntry {
            id: manifest.id.clone(),
            name: manifest.name.clone(),
            license: manifest.license.clone(),
            commercial_use: manifest.commercial_use,
            engine: manifest.engine.clone(),
            repo_id: manifest.repo_id.clone(),
            revision: manifest.revision.clone(),
            total_bytes: manifest.total_bytes(),
            size_label: manifest.total_size_label(),
            status: status.label().to_string(),
            status_detail: status,
            path: self
                .installer
                .install_dir(&manifest.id)
                .display()
                .to_string(),
            is_default: manifest.id == default_id,
        }
    }

    /// Path of an installed model, verified to exist.
    pub fn path_of(&self, id: &str) -> Result<PathBuf, ServiceError> {
        let manifest = manifest_for(id)?;
        let dir = self.installer.install_dir(&manifest.id);
        if !dir.is_dir() {
            return Err(ServiceError::NotInstalled(id.to_string()));
        }
        Ok(dir)
    }

    /// Re-hash every file of an installed model against its manifest.
    pub fn verify(&self, id: &str) -> Result<(), ServiceError> {
        let manifest = manifest_for(id)?;
        if !self.installer.install_dir(&manifest.id).is_dir() {
            return Err(ServiceError::NotInstalled(id.to_string()));
        }
        self.installer.verify(&manifest)?;
        Ok(())
    }

    /// Remove an installed model plus any staging leftovers.
    pub fn remove(&self, id: &str) -> Result<bool, ServiceError> {
        let manifest = manifest_for(id)?;
        Ok(self.installer.remove(&manifest.id)?)
    }

    /// Install with real HTTP downloads (feature `download`).
    ///
    /// Reuses verified files from an existing installation, so repairing a
    /// corrupted model only re-fetches the broken files.
    #[cfg(feature = "download")]
    pub fn install(
        &self,
        id: &str,
        progress: ProgressFn<'_>,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<PathBuf, ServiceError> {
        self.install_with(id, progress, cancelled, ReuseExisting::Verified)
    }

    /// Install with explicit control over reuse of the existing installation.
    ///
    /// `atlasstudio model install --force` passes [`ReuseExisting::None`]: the user
    /// asked for fresh bytes, so an already-matching file must not be reused.
    #[cfg(feature = "download")]
    pub fn install_with(
        &self,
        id: &str,
        progress: ProgressFn<'_>,
        cancelled: &dyn Fn() -> bool,
        reuse: ReuseExisting,
    ) -> Result<PathBuf, ServiceError> {
        self.install_reporting(id, progress, cancelled, reuse)
            .map(|(dir, _)| dir)
    }

    /// Install and return an [`InstallReport`] naming the files that were
    /// downloaded versus reused.
    #[cfg(feature = "download")]
    pub fn install_reporting(
        &self,
        id: &str,
        progress: ProgressFn<'_>,
        cancelled: &dyn Fn() -> bool,
        reuse: ReuseExisting,
    ) -> Result<(PathBuf, InstallReport), ServiceError> {
        let manifest = manifest_for(id)?;
        let fetcher = super::install::UreqFetcher::new();
        Ok(self
            .installer
            .install_reporting(&manifest, &fetcher, progress, cancelled, reuse)?)
    }

    #[cfg(not(feature = "download"))]
    pub fn install(
        &self,
        _id: &str,
        _progress: ProgressFn<'_>,
        _cancelled: &dyn Fn() -> bool,
    ) -> Result<PathBuf, ServiceError> {
        Err(ServiceError::DownloadUnavailable)
    }

    #[cfg(not(feature = "download"))]
    pub fn install_with(
        &self,
        _id: &str,
        _progress: ProgressFn<'_>,
        _cancelled: &dyn Fn() -> bool,
        _reuse: ReuseExisting,
    ) -> Result<PathBuf, ServiceError> {
        Err(ServiceError::DownloadUnavailable)
    }

    /// Convenience install with no progress reporting and no cancellation.
    pub fn install_quiet(&self, id: &str) -> Result<PathBuf, ServiceError> {
        let mut p = no_progress();
        self.install(id, &mut p, &never_cancelled())
    }

    /// The installed model a new engine should load, in manifest preference
    /// order, considering only models whose status is `installed`.
    pub fn preferred_installed(&self, deep: bool) -> Option<ModelEntry> {
        self.list(deep)
            .into_iter()
            .find(|e| e.status_detail.is_installed())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_root(tag: &str) -> PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!(
            "atlasstudio-service-{tag}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn empty_root_lists_every_model_as_not_installed() {
        let root = tmp_root("empty");
        let svc = ModelService::new(&root);
        let list = svc.list(false);
        assert_eq!(list.len(), 6);
        for e in &list {
            assert_eq!(e.status, "not-installed");
            assert!(!e.status_detail.is_installed());
            assert!(e.path.starts_with(&root.display().to_string()));
        }
        assert!(svc.preferred_installed(false).is_none());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn default_model_is_koochik_and_flagged_once() {
        let root = tmp_root("default");
        let svc = ModelService::new(&root);
        assert_eq!(svc.default_model_id(), "shenava-koochik");
        let defaults: Vec<_> = svc
            .list(false)
            .into_iter()
            .filter(|e| e.is_default)
            .collect();
        assert_eq!(defaults.len(), 1);
        assert_eq!(defaults[0].id, "shenava-koochik");
        assert_eq!(defaults[0].size_label, "230 MB");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_bare_directory_is_not_reported_installed() {
        let root = tmp_root("bare");
        // The classic false positive: an empty directory with the right name.
        std::fs::create_dir_all(root.join("shenava-rizeh")).unwrap();
        let svc = ModelService::new(&root);
        let entry = svc.entry_for("shenava-rizeh", false).unwrap();
        assert_eq!(entry.status, "corrupted", "{:?}", entry.status_detail);
        assert!(svc.preferred_installed(false).is_none());
        // path_of only checks existence, so it still resolves; verify must not.
        assert!(svc.path_of("shenava-rizeh").is_ok());
        assert!(svc.verify("shenava-rizeh").is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn unknown_ids_are_rejected_everywhere() {
        let root = tmp_root("unknown");
        let svc = ModelService::new(&root);
        assert!(svc.entry_for("nope", false).is_err());
        assert!(svc.path_of("nope").is_err());
        assert!(svc.verify("nope").is_err());
        assert!(svc.remove("nope").is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn verify_and_path_require_an_installed_model() {
        let root = tmp_root("notinstalled");
        let svc = ModelService::new(&root);
        assert!(matches!(
            svc.path_of("shenava-rizeh"),
            Err(ServiceError::NotInstalled(_))
        ));
        assert!(matches!(
            svc.verify("shenava-rizeh"),
            Err(ServiceError::NotInstalled(_))
        ));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(not(feature = "download"))]
    #[test]
    fn install_without_the_download_feature_reports_why() {
        let root = tmp_root("nodl");
        let svc = ModelService::new(&root);
        assert!(matches!(
            svc.install_quiet("shenava-rizeh"),
            Err(ServiceError::DownloadUnavailable)
        ));
        let _ = std::fs::remove_dir_all(&root);
    }
}
