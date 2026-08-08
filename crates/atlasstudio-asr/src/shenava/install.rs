//! Verified, resumable model installation (TODOs 239–245).
//!
//! Install flow — nothing is exposed as installed until every check passes:
//!
//! ```text
//! manifest
//!    -> <models_root>/<id>.staging/        (partial files live here)
//!    -> Range-resumed downloads
//!    -> verify Content-Length              (catches truncation early)
//!    -> verify SHA-256                     (the integrity gate)
//!    -> verify required files present
//!    -> model smoke validation             (feature `shenava`)
//!    -> atomic rename to <models_root>/<id>/
//! ```
//!
//! **Content-Length is not an integrity check.** It detects a truncated or
//! over-long transfer, but only SHA-256 proves the bytes are the pinned ones.
//! Installation is committed exclusively on SHA-256.
//!
//! Status is never inferred from directory existence. A successful install
//! writes a receipt (`.atlasstudio-install.json`) recording the manifest revision
//! and the hashes that were verified. A directory with no receipt is hashed
//! once before it may be called installed, so a hand-copied folder is proven,
//! not assumed.
//!
//! Networking lives behind the `download` feature so the default build has no
//! socket-capable dependency (privacy gate).

use std::io::Read;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::manifest::{ModelFile, ModelManifest, ENGINE_SHENAVA_ONNX_CTC};

/// Receipt written after a verified install.
pub const RECEIPT_FILE: &str = ".atlasstudio-install.json";
/// Suffix for the staging directory of an in-progress install.
pub const STAGING_SUFFIX: &str = ".staging";
/// Read/hash buffer size.
const CHUNK: usize = 1 << 16;

/// Observable state of one model in the models root.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", tag = "state", content = "detail")]
pub enum InstallStatus {
    /// Nothing on disk.
    NotInstalled,
    /// A staging directory exists and was touched recently by a live install.
    Downloading { bytes_done: u64, bytes_total: u64 },
    /// A staging directory exists but no install is running — resumable.
    Incomplete { bytes_done: u64, bytes_total: u64 },
    /// Verified against the manifest.
    Installed { revision: String },
    /// Present but failed verification; the reason names the failing file.
    Corrupted { reason: String },
    /// Present but this build cannot load it (engine mismatch / no manifest).
    Incompatible { reason: String },
}

impl InstallStatus {
    /// Stable kebab-case label for CLI and UI.
    pub fn label(&self) -> &'static str {
        match self {
            InstallStatus::NotInstalled => "not-installed",
            InstallStatus::Downloading { .. } => "downloading",
            InstallStatus::Incomplete { .. } => "incomplete",
            InstallStatus::Installed { .. } => "installed",
            InstallStatus::Corrupted { .. } => "corrupted",
            InstallStatus::Incompatible { .. } => "incompatible",
        }
    }

    pub fn is_installed(&self) -> bool {
        matches!(self, InstallStatus::Installed { .. })
    }
}

#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("io error at {0}: {1}")]
    Io(String, String),
    #[error("http error for {0}: {1}")]
    Http(String, String),
    #[error("{path}: expected {expected} bytes, got {actual}")]
    SizeMismatch {
        path: String,
        expected: u64,
        actual: u64,
    },
    #[error("{path}: sha256 mismatch (expected {expected}, got {actual})")]
    HashMismatch {
        path: String,
        expected: String,
        actual: String,
    },
    #[error("{0}: required file missing after download")]
    MissingFile(String),
    #[error("server ignored Range request for {0} (restarting from zero)")]
    RangeIgnored(String),
    #[error("model smoke validation failed: {0}")]
    SmokeFailed(String),
    #[error("install cancelled")]
    Cancelled,
    #[error("{0}")]
    Other(String),
}

/// Receipt recorded on disk after a verified install.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallReceipt {
    pub id: String,
    pub repo_id: String,
    pub revision: String,
    pub engine: String,
    pub verified_files: Vec<VerifiedFile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifiedFile {
    pub path: String,
    pub size_bytes: u64,
    pub sha256: String,
    /// Modification time (ms since the Unix epoch) when the hash was verified.
    ///
    /// Cheap tamper signal: a same-size byte flip is invisible to the size
    /// check, but almost any edit bumps mtime, so the fast status path can
    /// notice and fall through to re-hashing. `None` for receipts written
    /// before this field existed, or where the platform withheld the time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modified_ms: Option<u64>,
}

/// File mtime as milliseconds since the Unix epoch.
fn modified_ms(path: &Path) -> Option<u64> {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
}

/// One HTTP response body plus the metadata the verifier needs.
pub struct HttpBody {
    /// HTTP status code.
    pub status: u16,
    /// `Content-Length` of *this* response, when the server sent one.
    pub content_length: Option<u64>,
    /// True when the server honoured `Range` (status 206).
    pub partial: bool,
    pub reader: Box<dyn Read + Send>,
}

/// Minimal HTTP seam so tests can drive a local server (no HF access in CI).
pub trait HttpFetcher: Send + Sync {
    /// GET `url`, optionally resuming from `range_from` bytes.
    fn fetch(&self, url: &str, range_from: Option<u64>) -> Result<HttpBody, InstallError>;
}

/// Progress callback: `(file_path, bytes_done_for_file, bytes_total_for_file)`.
///
/// Taken as a plain `&mut dyn FnMut` rather than an `Option<&mut dyn …>` so it
/// can be reborrowed inside the per-file loop; callers with nothing to report
/// pass [`no_progress`].
pub type ProgressFn<'a> = &'a mut dyn FnMut(&str, u64, u64);

/// A progress sink that discards everything.
pub fn no_progress() -> impl FnMut(&str, u64, u64) {
    |_: &str, _: u64, _: u64| {}
}

/// A cancellation probe that never cancels.
pub fn never_cancelled() -> impl Fn() -> bool {
    || false
}

/// Lowercase hex SHA-256 of a file's contents.
pub fn sha256_file(path: &Path) -> Result<String, InstallError> {
    let mut f = std::fs::File::open(path)
        .map_err(|e| InstallError::Io(path.display().to_string(), e.to_string()))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; CHUNK];
    loop {
        let n = f
            .read(&mut buf)
            .map_err(|e| InstallError::Io(path.display().to_string(), e.to_string()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex(&hasher.finalize()))
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(s, "{b:02x}");
    }
    s
}

fn file_len(path: &Path) -> u64 {
    std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

/// Whether an install may reuse files from an existing installation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReuseExisting {
    /// Seed staging with installed files whose size **and** SHA-256 match the
    /// manifest. This is the repair path: only broken or missing files are
    /// fetched.
    Verified,
    /// Ignore the existing installation entirely and re-fetch every file. This
    /// is what `--force` means: the user asked for fresh bytes, so "everything
    /// already matches" must not silently short-circuit the transfer.
    None,
}

/// What an install actually did, so "only the broken file was re-downloaded" is
/// an observable fact rather than an inference from wall-clock time.
///
/// Progress callbacks cannot carry this: a reused file reports 100% exactly like
/// a freshly downloaded one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallReport {
    /// Relative paths fetched over the network, in manifest order.
    pub downloaded: Vec<String>,
    /// Relative paths adopted from staging or a previous installation.
    pub reused: Vec<String>,
    pub downloaded_bytes: u64,
    pub reused_bytes: u64,
}

impl InstallReport {
    /// Human-readable one-liner for the CLI.
    pub fn summary(&self) -> String {
        format!(
            "downloaded {} file(s) / {} bytes; reused {} file(s) / {} bytes",
            self.downloaded.len(),
            self.downloaded_bytes,
            self.reused.len(),
            self.reused_bytes
        )
    }
}

/// Installer for one models root.
pub struct ModelInstaller {
    root: PathBuf,
    /// When true (default), a freshly staged model must load and run one
    /// inference before it is published as installed.
    ///
    /// Disabled only by tests that serve **synthetic** files over a local
    /// socket: those exercise the transfer/verify/publish machinery, which is
    /// independent of whether the bytes are a real ONNX graph. The real-model
    /// path keeps validation on and is covered by the model-gated golden test.
    smoke_validation: bool,
}

impl ModelInstaller {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            smoke_validation: true,
        }
    }

    /// Build an installer that skips model smoke validation.
    ///
    /// Structural checks (files present, exact sizes, SHA-256, layout) still
    /// gate the install; only the load-and-infer step is skipped.
    pub fn without_smoke_validation(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            smoke_validation: false,
        }
    }

    /// True when a staged model must load and infer before publication.
    pub fn smoke_validation(&self) -> bool {
        self.smoke_validation
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn install_dir(&self, id: &str) -> PathBuf {
        self.root.join(id)
    }

    pub fn staging_dir(&self, id: &str) -> PathBuf {
        self.root.join(format!("{id}{STAGING_SUFFIX}"))
    }

    fn receipt_path(&self, id: &str) -> PathBuf {
        self.install_dir(id).join(RECEIPT_FILE)
    }

    /// Read the receipt of an installed model, if present and parseable.
    pub fn receipt(&self, id: &str) -> Option<InstallReceipt> {
        let raw = std::fs::read_to_string(self.receipt_path(id)).ok()?;
        serde_json::from_str(&raw).ok()
    }

    /// Bytes already present in staging, per the manifest's file list.
    fn staged_bytes(&self, manifest: &ModelManifest) -> u64 {
        let staging = self.staging_dir(&manifest.id);
        manifest
            .files
            .iter()
            .map(|f| file_len(&staging.join(&f.path)).min(f.size_bytes))
            .sum()
    }

    /// Current status of one model.
    ///
    /// `deep` forces re-hashing of an installed directory. When `deep` is false
    /// a receipt matching the manifest revision, plus exact file sizes, is
    /// accepted as proof; a directory **without** a receipt is always hashed
    /// before it may be reported as installed.
    pub fn status(&self, manifest: &ModelManifest, deep: bool) -> InstallStatus {
        if manifest.engine != ENGINE_SHENAVA_ONNX_CTC
            && manifest.engine != super::manifest::ENGINE_WHISPER_CLI_GGML
        {
            return InstallStatus::Incompatible {
                reason: format!("unsupported engine {:?}", manifest.engine),
            };
        }
        let dir = self.install_dir(&manifest.id);
        if !dir.is_dir() {
            let staging = self.staging_dir(&manifest.id);
            if staging.is_dir() {
                let done = self.staged_bytes(manifest);
                let total = manifest.total_bytes();
                return if staging_is_live(&staging) {
                    InstallStatus::Downloading {
                        bytes_done: done,
                        bytes_total: total,
                    }
                } else {
                    InstallStatus::Incomplete {
                        bytes_done: done,
                        bytes_total: total,
                    }
                };
            }
            return InstallStatus::NotInstalled;
        }

        // Every manifest file must exist with the exact expected size.
        for f in &manifest.files {
            let p = dir.join(&f.path);
            if !p.is_file() {
                return InstallStatus::Corrupted {
                    reason: format!("{} is missing", f.path),
                };
            }
            let actual = file_len(&p);
            if actual != f.size_bytes {
                return InstallStatus::Corrupted {
                    reason: format!(
                        "{}: expected {} bytes, found {actual}",
                        f.path, f.size_bytes
                    ),
                };
            }
        }

        let receipt = self.receipt(&manifest.id);
        let receipt_ok = receipt.as_ref().is_some_and(|r| {
            r.revision == manifest.revision
                && r.id == manifest.id
                // Every manifest file must have a receipt entry whose recorded
                // hash still matches, and whose mtime is unchanged. The mtime
                // check is what stops a same-size byte flip from riding through
                // the fast path: hashing 230 MB on every listing is too slow to
                // do unconditionally (~1.0 s measured), but a tampered file
                // almost always has a newer mtime.
                && manifest.files.iter().all(|f| {
                    r.verified_files.iter().any(|v| {
                        v.path == f.path
                            && v.sha256 == f.sha256
                            && v.size_bytes == f.size_bytes
                            && match v.modified_ms {
                                Some(recorded) => {
                                    modified_ms(&dir.join(&f.path)) == Some(recorded)
                                }
                                // Legacy receipt without an mtime: cannot be
                                // trusted on the fast path.
                                None => false,
                            }
                    })
                })
        });

        if !deep && receipt_ok {
            return InstallStatus::Installed {
                revision: manifest.revision.clone(),
            };
        }

        // No trustworthy receipt (or an explicit deep check): hash everything.
        for f in &manifest.files {
            let p = dir.join(&f.path);
            match sha256_file(&p) {
                Ok(actual) if actual == f.sha256 => {}
                Ok(actual) => {
                    return InstallStatus::Corrupted {
                        reason: format!("{}: sha256 {actual} != {}", f.path, f.sha256),
                    }
                }
                Err(e) => {
                    return InstallStatus::Corrupted {
                        reason: format!("{}: {e}", f.path),
                    }
                }
            }
        }
        // Self-heal: record the proof so the next listing is cheap.
        let _ = self.write_receipt(&dir, manifest);
        InstallStatus::Installed {
            revision: manifest.revision.clone(),
        }
    }

    fn write_receipt(&self, dir: &Path, manifest: &ModelManifest) -> Result<(), InstallError> {
        let receipt = InstallReceipt {
            id: manifest.id.clone(),
            repo_id: manifest.repo_id.clone(),
            revision: manifest.revision.clone(),
            engine: manifest.engine.clone(),
            verified_files: manifest
                .files
                .iter()
                .map(|f| VerifiedFile {
                    path: f.path.clone(),
                    size_bytes: f.size_bytes,
                    sha256: f.sha256.clone(),
                    modified_ms: modified_ms(&dir.join(&f.path)),
                })
                .collect(),
        };
        let json = serde_json::to_string_pretty(&receipt)
            .map_err(|e| InstallError::Other(e.to_string()))?;
        let path = dir.join(RECEIPT_FILE);
        std::fs::write(&path, json)
            .map_err(|e| InstallError::Io(path.display().to_string(), e.to_string()))
    }

    /// Verify an installed model by re-hashing every file.
    pub fn verify(&self, manifest: &ModelManifest) -> Result<(), InstallError> {
        let dir = self.install_dir(&manifest.id);
        for f in &manifest.files {
            let p = dir.join(&f.path);
            if !p.is_file() {
                return Err(InstallError::MissingFile(f.path.clone()));
            }
            verify_file(&p, f)?;
        }
        self.write_receipt(&dir, manifest)?;
        Ok(())
    }

    /// Copy still-valid files from an existing installation into staging, so a
    /// repair only re-downloads what is actually broken.
    ///
    /// This is what makes "repair one corrupted 15 KB sidecar" cost 15 KB rather
    /// than re-downloading the full model: each candidate is accepted only if its size **and**
    /// SHA-256 match the manifest, so a corrupted or truncated file is never
    /// carried forward. Copy failures are ignored — the file simply gets
    /// downloaded, which is the pre-existing behaviour.
    fn seed_staging_from_install(&self, manifest: &ModelManifest, staging: &Path) {
        let installed = self.install_dir(&manifest.id);
        if !installed.is_dir() {
            return;
        }
        for f in &manifest.files {
            let src = installed.join(&f.path);
            let dst = staging.join(&f.path);
            if dst.is_file() || !src.is_file() {
                continue;
            }
            if file_len(&src) != f.size_bytes || verify_file(&src, f).is_err() {
                continue; // corrupted or wrong revision: must be re-fetched
            }
            if let Some(parent) = dst.parent() {
                if std::fs::create_dir_all(parent).is_err() {
                    continue;
                }
            }
            let _ = std::fs::copy(&src, &dst);
        }
    }

    /// Remove an installed model and any staging leftovers.
    ///
    /// Returns true when something was removed. Callers must release the engine
    /// first; on Windows an open ONNX file cannot be deleted, and that surfaces
    /// as an `Io` error rather than a partial delete.
    pub fn remove(&self, id: &str) -> Result<bool, InstallError> {
        let mut removed = false;
        for dir in [self.install_dir(id), self.staging_dir(id)] {
            if dir.is_dir() {
                std::fs::remove_dir_all(&dir)
                    .map_err(|e| InstallError::Io(dir.display().to_string(), e.to_string()))?;
                removed = true;
            }
        }
        Ok(removed)
    }

    /// Download, verify, and atomically install one model, reusing verified
    /// files from an existing installation (the repair path).
    ///
    /// `cancelled` is polled between chunks so a UI cancel drops the transfer
    /// promptly; staging is left in place so the next attempt resumes.
    pub fn install(
        &self,
        manifest: &ModelManifest,
        fetcher: &dyn HttpFetcher,
        progress: ProgressFn<'_>,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<PathBuf, InstallError> {
        self.install_with(
            manifest,
            fetcher,
            progress,
            cancelled,
            ReuseExisting::Verified,
        )
    }

    /// Install with explicit control over reuse of an existing installation.
    ///
    /// With [`ReuseExisting::Verified`], staging is seeded from installed files
    /// whose size and SHA-256 both match the manifest, so repairing one
    /// corrupted sidecar costs that file's bytes rather than the whole model.
    /// With [`ReuseExisting::None`] every file is re-fetched.
    pub fn install_with(
        &self,
        manifest: &ModelManifest,
        fetcher: &dyn HttpFetcher,
        progress: ProgressFn<'_>,
        cancelled: &dyn Fn() -> bool,
        reuse: ReuseExisting,
    ) -> Result<PathBuf, InstallError> {
        self.install_reporting(manifest, fetcher, progress, cancelled, reuse)
            .map(|(dir, _)| dir)
    }

    /// Like [`ModelInstaller::install_with`], but also returns an
    /// [`InstallReport`] describing which files were downloaded and which were
    /// reused.
    pub fn install_reporting(
        &self,
        manifest: &ModelManifest,
        fetcher: &dyn HttpFetcher,
        progress: ProgressFn<'_>,
        cancelled: &dyn Fn() -> bool,
        reuse: ReuseExisting,
    ) -> Result<(PathBuf, InstallReport), InstallError> {
        let staging = self.staging_dir(&manifest.id);
        std::fs::create_dir_all(&staging)
            .map_err(|e| InstallError::Io(staging.display().to_string(), e.to_string()))?;

        if reuse == ReuseExisting::Verified {
            self.seed_staging_from_install(manifest, &staging);
        }

        let mut report = InstallReport::default();

        for f in &manifest.files {
            if cancelled() {
                return Err(InstallError::Cancelled);
            }
            let dest = staging.join(&f.path);
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| InstallError::Io(parent.display().to_string(), e.to_string()))?;
            }

            // A staged file that already verifies is skipped (resume across runs).
            if dest.is_file() && file_len(&dest) == f.size_bytes && verify_file(&dest, f).is_ok() {
                progress(&f.path, f.size_bytes, f.size_bytes);
                report.reused.push(f.path.clone());
                report.reused_bytes += f.size_bytes;
                continue;
            }

            download_one(
                fetcher,
                &manifest.file_url(f),
                &dest,
                f,
                &mut *progress,
                cancelled,
            )?;
            verify_file(&dest, f)?;
            report.downloaded.push(f.path.clone());
            report.downloaded_bytes += f.size_bytes;
        }

        // Required-file check: nothing missing before we expose the directory.
        for f in &manifest.files {
            if !staging.join(&f.path).is_file() {
                return Err(InstallError::MissingFile(f.path.clone()));
            }
        }

        // Model smoke validation before the atomic rename.
        if self.smoke_validation {
            smoke_validate(&staging, manifest)?;
        }

        self.write_receipt(&staging, manifest)?;

        // Atomic-as-possible publish: remove any previous directory, then
        // rename staging into place. Failure leaves staging intact for retry.
        let final_dir = self.install_dir(&manifest.id);
        if final_dir.exists() {
            std::fs::remove_dir_all(&final_dir)
                .map_err(|e| InstallError::Io(final_dir.display().to_string(), e.to_string()))?;
        }
        std::fs::rename(&staging, &final_dir).map_err(|e| {
            InstallError::Io(
                format!("{} -> {}", staging.display(), final_dir.display()),
                e.to_string(),
            )
        })?;
        Ok((final_dir, report))
    }
}

/// True when the staging directory was modified in the last 60 s, i.e. an
/// install is plausibly still running. Used only to distinguish the
/// `downloading` and `incomplete` labels, never to gate correctness.
fn staging_is_live(staging: &Path) -> bool {
    let newest = walk_mtimes(staging).into_iter().max();
    match newest {
        Some(t) => t.elapsed().map(|d| d.as_secs() < 60).unwrap_or(false),
        None => false,
    }
}

fn walk_mtimes(dir: &Path) -> Vec<std::time::SystemTime> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            if let Ok(md) = e.metadata() {
                if md.is_dir() {
                    out.extend(walk_mtimes(&e.path()));
                } else if let Ok(t) = md.modified() {
                    out.push(t);
                }
            }
        }
    }
    out
}

/// Size then hash. Size is the cheap truncation signal; hash is the gate.
fn verify_file(path: &Path, expected: &ModelFile) -> Result<(), InstallError> {
    let actual = file_len(path);
    if actual != expected.size_bytes {
        return Err(InstallError::SizeMismatch {
            path: expected.path.clone(),
            expected: expected.size_bytes,
            actual,
        });
    }
    let digest = sha256_file(path)?;
    if digest != expected.sha256 {
        return Err(InstallError::HashMismatch {
            path: expected.path.clone(),
            expected: expected.sha256.clone(),
            actual: digest,
        });
    }
    Ok(())
}

/// Download one file into `dest`, resuming when bytes are already present.
fn download_one(
    fetcher: &dyn HttpFetcher,
    url: &str,
    dest: &Path,
    expected: &ModelFile,
    progress: ProgressFn<'_>,
    cancelled: &dyn Fn() -> bool,
) -> Result<(), InstallError> {
    use std::io::{Seek, SeekFrom, Write};

    let mut have = file_len(dest);
    // A staged file longer than expected is wrong (bad Content-Length, wrong
    // revision, or a resumed write against a changed file): start over.
    if have > expected.size_bytes {
        have = 0;
    }
    let resume = if have > 0 && have < expected.size_bytes {
        Some(have)
    } else {
        None
    };

    let body = fetcher.fetch(url, resume)?;
    if body.status != 200 && body.status != 206 {
        return Err(InstallError::Http(
            url.to_string(),
            format!("status {}", body.status),
        ));
    }

    // Resume requested but the server ignored Range: rewrite from zero rather
    // than appending a second copy of the prefix.
    let mut written = if resume.is_some() && body.partial {
        have
    } else {
        0
    };

    // Content-Length sanity: this response should carry exactly the bytes we
    // still need. Truncation is caught below; an over-long body is rejected
    // as soon as it exceeds the expected size.
    let remaining = expected.size_bytes - written;
    if let Some(len) = body.content_length {
        if len != remaining {
            return Err(InstallError::SizeMismatch {
                path: format!("{} (Content-Length)", expected.path),
                expected: remaining,
                actual: len,
            });
        }
    }

    let mut file = if written > 0 {
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .open(dest)
            .map_err(|e| InstallError::Io(dest.display().to_string(), e.to_string()))?;
        f.seek(SeekFrom::Start(written))
            .map_err(|e| InstallError::Io(dest.display().to_string(), e.to_string()))?;
        f
    } else {
        std::fs::File::create(dest)
            .map_err(|e| InstallError::Io(dest.display().to_string(), e.to_string()))?
    };

    let mut reader = body.reader;
    let mut buf = vec![0u8; CHUNK];
    loop {
        if cancelled() {
            let _ = file.flush();
            return Err(InstallError::Cancelled);
        }
        let n = reader
            .read(&mut buf)
            .map_err(|e| InstallError::Http(url.to_string(), e.to_string()))?;
        if n == 0 {
            break;
        }
        if written + n as u64 > expected.size_bytes {
            return Err(InstallError::SizeMismatch {
                path: expected.path.clone(),
                expected: expected.size_bytes,
                actual: written + n as u64,
            });
        }
        file.write_all(&buf[..n])
            .map_err(|e| InstallError::Io(dest.display().to_string(), e.to_string()))?;
        written += n as u64;
        progress(&expected.path, written, expected.size_bytes);
    }
    file.flush()
        .map_err(|e| InstallError::Io(dest.display().to_string(), e.to_string()))?;

    if written != expected.size_bytes {
        return Err(InstallError::SizeMismatch {
            path: expected.path.clone(),
            expected: expected.size_bytes,
            actual: written,
        });
    }
    Ok(())
}

/// Load the model and run one tiny inference so a byte-perfect but unloadable
/// model cannot be published as installed.
#[cfg(feature = "shenava")]
fn smoke_validate(dir: &Path, manifest: &ModelManifest) -> Result<(), InstallError> {
    if manifest.engine != super::manifest::ENGINE_SHENAVA_ONNX_CTC {
        // Whisper GGML is validated structurally by the hash/size gate; the
        // CLI binary is an independently installed runtime and is probed by
        // WhisperAdapter::start.
        return Ok(());
    }
    use super::adapter::ShenavaAdapter;
    use super::fbank::SAMPLE_RATE;
    use super::model::ModelLayout;

    let layout = ModelLayout::discover(dir)
        .map_err(|e| InstallError::SmokeFailed(format!("{}: {e}", manifest.id)))?;
    let mut adapter = ShenavaAdapter::from_layout(&layout, 2)
        .map_err(|e| InstallError::SmokeFailed(format!("load {}: {e}", manifest.id)))?;
    // 0.5 s of silence: exercises fbank -> ONNX -> CTC without asserting text.
    let silence = vec![0.0f32; (SAMPLE_RATE / 2) as usize];
    adapter
        .transcribe_samples(&silence)
        .map_err(|e| InstallError::SmokeFailed(format!("inference {}: {e}", manifest.id)))?;
    Ok(())
}

/// Without the `shenava` feature there is no engine to smoke-test; the
/// structural checks (files present, sizes, hashes) still gate the install.
#[cfg(not(feature = "shenava"))]
fn smoke_validate(dir: &Path, manifest: &ModelManifest) -> Result<(), InstallError> {
    if manifest.engine != super::manifest::ENGINE_SHENAVA_ONNX_CTC {
        return Ok(());
    }
    use super::model::ModelLayout;
    ModelLayout::discover(dir)
        .map_err(|e| InstallError::SmokeFailed(format!("{}: {e}", manifest.id)))?;
    Ok(())
}

/// `ureq`-backed fetcher (feature `download`).
#[cfg(feature = "download")]
pub struct UreqFetcher {
    agent: ureq::Agent,
}

#[cfg(feature = "download")]
impl Default for UreqFetcher {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "download")]
impl UreqFetcher {
    pub fn new() -> Self {
        Self {
            agent: ureq::Agent::new_with_defaults(),
        }
    }
}

#[cfg(feature = "download")]
impl HttpFetcher for UreqFetcher {
    fn fetch(&self, url: &str, range_from: Option<u64>) -> Result<HttpBody, InstallError> {
        let mut req = self.agent.get(url);
        if let Some(from) = range_from {
            req = req.header("Range", &format!("bytes={from}-"));
        }
        let resp = req
            .call()
            .map_err(|e| InstallError::Http(url.to_string(), e.to_string()))?;
        let status = resp.status().as_u16();
        let content_length = resp
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok());
        let partial = status == 206;
        let reader = resp.into_body().into_reader();
        Ok(HttpBody {
            status,
            content_length,
            partial,
            reader: Box::new(reader),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_of_known_bytes() {
        let dir = std::env::temp_dir().join(format!(
            "atlasstudio-sha-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("abc.txt");
        std::fs::write(&p, b"abc").unwrap();
        assert_eq!(
            sha256_file(&p).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let empty = dir.join("empty");
        std::fs::write(&empty, b"").unwrap();
        assert_eq!(
            sha256_file(&empty).unwrap(),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn status_labels_are_stable_kebab_case() {
        let cases = [
            (InstallStatus::NotInstalled, "not-installed"),
            (
                InstallStatus::Downloading {
                    bytes_done: 1,
                    bytes_total: 2,
                },
                "downloading",
            ),
            (
                InstallStatus::Incomplete {
                    bytes_done: 1,
                    bytes_total: 2,
                },
                "incomplete",
            ),
            (
                InstallStatus::Installed {
                    revision: "x".into(),
                },
                "installed",
            ),
            (InstallStatus::Corrupted { reason: "x".into() }, "corrupted"),
            (
                InstallStatus::Incompatible { reason: "x".into() },
                "incompatible",
            ),
        ];
        for (status, label) in cases {
            assert_eq!(status.label(), label);
            assert_eq!(status.is_installed(), label == "installed");
        }
    }
}
