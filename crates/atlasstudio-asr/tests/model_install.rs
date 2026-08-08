//! Installer integration tests against a **local** HTTP server.
//!
//! Normal CI must never download a Hugging Face model, so these tests serve
//! synthetic model files from `tiny_http` on 127.0.0.1 and drive the installer
//! through the `HttpFetcher` seam. Scenarios cover the failure modes that would
//! otherwise only show up in the field: interrupted downloads, servers that
//! ignore `Range`, truncated bodies, lying `Content-Length`, wrong SHA-256, a
//! missing required file, and pre-existing valid / corrupted installations.
//!
//! The real HF path is exercised separately by the model-gated golden test.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use atlasstudio_asr::shenava::install::{
    never_cancelled, no_progress, sha256_file, HttpBody, HttpFetcher, InstallError, InstallStatus,
    ModelInstaller, ReuseExisting, RECEIPT_FILE, STAGING_SUFFIX,
};
use atlasstudio_asr::shenava::manifest::{ModelFile, ModelManifest};
use sha2::{Digest, Sha256};

// ---------------------------------------------------------------------------
// Test scaffolding
// ---------------------------------------------------------------------------

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let mut p = std::env::temp_dir();
        p.push(format!(
            "atlasstudio-install-{tag}-{}",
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

fn sha256_bytes(b: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(b);
    let out = h.finalize();
    out.iter().map(|x| format!("{x:02x}")).collect()
}

/// Synthetic model payloads: an "ONNX" blob plus the three JSON sidecars the
/// layout requires. Content is deterministic so hashes are stable.
fn payloads() -> Vec<(String, Vec<u8>)> {
    let onnx: Vec<u8> = (0..40_000u32).map(|i| (i % 251) as u8).collect();
    vec![
        ("model_embedded.onnx".to_string(), onnx),
        (
            "tokens.json".to_string(),
            br#"{"blank_id":2,"unk_id":0,"pad_id":0,"language_id":2,"tokens":["<unk>","a","<blank>"]}"#
                .to_vec(),
        ),
        (
            "mel_filters_slaney_80x257.json".to_string(),
            b"[[0.0]]".to_vec(),
        ),
        ("preprocessor.json".to_string(), b"{\"n_mels\":80}".to_vec()),
    ]
}

fn manifest_from(payloads: &[(String, Vec<u8>)]) -> ModelManifest {
    ModelManifest {
        id: "shenava-test".into(),
        name: "Shenava Test".into(),
        engine: "shenava-onnx-ctc".into(),
        license: "CC-BY-NC-4.0".into(),
        commercial_use: false,
        repo_id: "local/test".into(),
        revision: "0123456789abcdef0123456789abcdef01234567".into(),
        files: payloads
            .iter()
            .map(|(path, body)| ModelFile {
                path: path.clone(),
                size_bytes: body.len() as u64,
                sha256: sha256_bytes(body),
            })
            .collect(),
    }
}

/// How the fake server should misbehave.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Misbehaviour {
    None,
    /// Close the connection after N bytes of the ONNX file, once.
    TruncateOnce {
        after: usize,
    },
    /// Never honour `Range`: always reply 200 with the whole body.
    IgnoreRange,
    /// Send a `Content-Length` larger than the body actually sent.
    LyingContentLength,
    /// Serve a body whose bytes do not match the manifest hash.
    WrongBytes,
    /// Reply 404 for the ONNX file.
    MissingFile,
}

/// In-process fetcher that emulates an HTTP server, including Range semantics.
///
/// A real socket server adds no coverage here — the seam under test is the
/// installer's handling of status codes, `Content-Length`, `Range`, and
/// truncation — and keeping it in-process makes the tests deterministic and
/// fast on Windows CI.
struct FakeServer {
    files: Vec<(String, Vec<u8>)>,
    misbehaviour: Mutex<Misbehaviour>,
    requests: Mutex<Vec<(String, Option<u64>)>>,
    truncations_left: AtomicUsize,
}

impl FakeServer {
    fn new(files: Vec<(String, Vec<u8>)>, misbehaviour: Misbehaviour) -> Self {
        Self {
            files,
            misbehaviour: Mutex::new(misbehaviour),
            requests: Mutex::new(Vec::new()),
            truncations_left: AtomicUsize::new(1),
        }
    }

    fn set(&self, m: Misbehaviour) {
        *self.misbehaviour.lock().unwrap() = m;
    }

    fn requests(&self) -> Vec<(String, Option<u64>)> {
        self.requests.lock().unwrap().clone()
    }

    fn body_for(&self, url: &str) -> Option<&Vec<u8>> {
        self.files
            .iter()
            .find(|(name, _)| url.ends_with(name.as_str()))
            .map(|(_, body)| body)
    }
}

impl HttpFetcher for FakeServer {
    fn fetch(&self, url: &str, range_from: Option<u64>) -> Result<HttpBody, InstallError> {
        self.requests
            .lock()
            .unwrap()
            .push((url.to_string(), range_from));
        let m = *self.misbehaviour.lock().unwrap();
        let is_onnx = url.ends_with("_embedded.onnx");

        if m == Misbehaviour::MissingFile && is_onnx {
            return Ok(HttpBody {
                status: 404,
                content_length: Some(0),
                partial: false,
                reader: Box::new(std::io::empty()),
            });
        }

        let full = self
            .body_for(url)
            .ok_or_else(|| InstallError::Http(url.to_string(), "404".into()))?
            .clone();

        let full = if m == Misbehaviour::WrongBytes && is_onnx {
            let mut b = full.clone();
            b[0] ^= 0xff; // same length, different content -> hash mismatch
            b
        } else {
            full
        };

        // Range handling.
        let (status, partial, body) = match range_from {
            Some(from) if m != Misbehaviour::IgnoreRange => {
                let from = (from as usize).min(full.len());
                (206u16, true, full[from..].to_vec())
            }
            Some(_) => (200u16, false, full), // server ignores Range
            None => (200u16, false, full),
        };

        let declared = body.len() as u64;
        let (sent, declared) = match m {
            Misbehaviour::TruncateOnce { after } if is_onnx => {
                if self.truncations_left.load(Ordering::SeqCst) > 0 {
                    self.truncations_left.fetch_sub(1, Ordering::SeqCst);
                    let cut = after.min(body.len());
                    // Declares the full length but sends less: the classic
                    // silent-truncation failure.
                    (body[..cut].to_vec(), declared)
                } else {
                    (body, declared)
                }
            }
            Misbehaviour::LyingContentLength if is_onnx => (body, declared + 1_000),
            _ => (body, declared),
        };

        Ok(HttpBody {
            status,
            content_length: Some(declared),
            partial,
            reader: Box::new(std::io::Cursor::new(sent)),
        })
    }
}

/// The fixtures are synthetic bytes, not real ONNX graphs, so model smoke
/// validation is switched off here. Everything these tests exercise — transfer,
/// resume, size/hash verification, staging, atomic publish, receipts — is
/// independent of the payload being a loadable model. The load-and-infer gate is
/// covered by the model-gated golden test against a real installed model.
fn installer(root: &Path) -> ModelInstaller {
    ModelInstaller::without_smoke_validation(root)
}

fn install(
    inst: &ModelInstaller,
    manifest: &ModelManifest,
    server: &FakeServer,
) -> Result<PathBuf, InstallError> {
    let mut p = no_progress();
    inst.install(manifest, server, &mut p, &never_cancelled())
}

/// Install with explicit reuse policy: `ReuseExisting::None` is what
/// `--force` passes, and is required by tests that must observe real transfers.
fn install_reuse(
    inst: &ModelInstaller,
    manifest: &ModelManifest,
    server: &FakeServer,
    reuse: ReuseExisting,
) -> Result<PathBuf, InstallError> {
    let mut p = no_progress();
    inst.install_with(manifest, server, &mut p, &never_cancelled(), reuse)
}

// ---------------------------------------------------------------------------
// Scenarios
// ---------------------------------------------------------------------------

#[test]
fn fresh_successful_installation() {
    let tmp = TempDir::new("fresh");
    let files = payloads();
    let manifest = manifest_from(&files);
    let server = FakeServer::new(files.clone(), Misbehaviour::None);
    let inst = installer(tmp.path());

    assert_eq!(inst.status(&manifest, false), InstallStatus::NotInstalled);

    let dir = install(&inst, &manifest, &server).expect("install");
    assert_eq!(dir, inst.install_dir(&manifest.id));

    // Every file present with the right bytes, plus a receipt.
    for (name, body) in &files {
        let p = dir.join(name);
        assert!(p.is_file(), "{name} missing");
        assert_eq!(sha256_file(&p).unwrap(), sha256_bytes(body));
    }
    assert!(dir.join(RECEIPT_FILE).is_file(), "receipt not written");

    // Staging is gone; status is installed with the pinned revision.
    assert!(!inst.staging_dir(&manifest.id).exists());
    assert_eq!(
        inst.status(&manifest, true),
        InstallStatus::Installed {
            revision: manifest.revision.clone()
        }
    );
    inst.verify(&manifest).expect("verify");
}

#[test]
fn interrupted_download_resumes_with_range() {
    let tmp = TempDir::new("resume");
    let files = payloads();
    let manifest = manifest_from(&files);
    let server = FakeServer::new(files.clone(), Misbehaviour::TruncateOnce { after: 12_345 });
    let inst = installer(tmp.path());

    // First attempt fails on the truncated ONNX body.
    let err = install(&inst, &manifest, &server).unwrap_err();
    assert!(
        matches!(err, InstallError::SizeMismatch { .. }),
        "expected size mismatch, got {err}"
    );

    // Staging survives with the partial prefix -> resumable, not installed.
    let staging = inst.staging_dir(&manifest.id);
    assert!(staging.is_dir(), "staging should survive for resume");
    let partial = staging.join("model_embedded.onnx");
    assert_eq!(std::fs::metadata(&partial).unwrap().len(), 12_345);
    assert!(!inst.install_dir(&manifest.id).exists());
    let status = inst.status(&manifest, false);
    assert!(
        matches!(
            status,
            InstallStatus::Downloading { .. } | InstallStatus::Incomplete { .. }
        ),
        "unexpected status {status:?}"
    );

    // Second attempt: the server behaves, and the installer must resume.
    let after = install(&inst, &manifest, &server).expect("resume install");
    assert!(after.join("model_embedded.onnx").is_file());
    assert!(inst.status(&manifest, true).is_installed());

    // Proof it actually used Range rather than restarting from zero.
    let ranged: Vec<_> = server
        .requests()
        .into_iter()
        .filter(|(url, from)| url.ends_with("_embedded.onnx") && from.is_some())
        .collect();
    assert!(!ranged.is_empty(), "no Range request was made");
    assert_eq!(ranged[0].1, Some(12_345));
}

#[test]
fn server_ignoring_range_still_installs_correctly() {
    let tmp = TempDir::new("norange");
    let files = payloads();
    let manifest = manifest_from(&files);
    let server = FakeServer::new(files.clone(), Misbehaviour::TruncateOnce { after: 9_000 });
    let inst = installer(tmp.path());

    install(&inst, &manifest, &server).unwrap_err(); // leaves a 9 000-byte prefix
    assert_eq!(
        std::fs::metadata(inst.staging_dir(&manifest.id).join("model_embedded.onnx"))
            .unwrap()
            .len(),
        9_000
    );

    // Now the server replies 200 with the whole body despite the Range header.
    server.set(Misbehaviour::IgnoreRange);
    let dir = install(&inst, &manifest, &server).expect("install despite ignored Range");

    // The file must be exactly right — not the prefix plus a second full copy.
    let onnx = dir.join("model_embedded.onnx");
    let expected = &files[0].1;
    assert_eq!(
        std::fs::metadata(&onnx).unwrap().len(),
        expected.len() as u64
    );
    assert_eq!(sha256_file(&onnx).unwrap(), sha256_bytes(expected));
}

#[test]
fn truncated_response_is_rejected_and_nothing_is_published() {
    let tmp = TempDir::new("trunc");
    let files = payloads();
    let manifest = manifest_from(&files);
    let server = FakeServer::new(files, Misbehaviour::TruncateOnce { after: 100 });
    let inst = installer(tmp.path());

    let err = install(&inst, &manifest, &server).unwrap_err();
    assert!(matches!(err, InstallError::SizeMismatch { .. }), "{err}");
    assert!(
        !inst.install_dir(&manifest.id).exists(),
        "a failed install must not publish the model directory"
    );
}

#[test]
fn lying_content_length_is_rejected_before_hashing() {
    let tmp = TempDir::new("badlen");
    let files = payloads();
    let manifest = manifest_from(&files);
    let server = FakeServer::new(files, Misbehaviour::LyingContentLength);
    let inst = installer(tmp.path());

    let err = install(&inst, &manifest, &server).unwrap_err();
    match err {
        InstallError::SizeMismatch { ref path, .. } => {
            assert!(path.contains("Content-Length"), "{path}");
        }
        other => panic!("expected Content-Length mismatch, got {other}"),
    }
    assert!(!inst.install_dir(&manifest.id).exists());
}

#[test]
fn wrong_sha256_is_rejected_even_when_the_length_is_right() {
    let tmp = TempDir::new("badhash");
    let files = payloads();
    let manifest = manifest_from(&files);
    let server = FakeServer::new(files, Misbehaviour::WrongBytes);
    let inst = installer(tmp.path());

    let err = install(&inst, &manifest, &server).unwrap_err();
    match err {
        InstallError::HashMismatch { ref path, .. } => {
            assert!(path.ends_with("_embedded.onnx"), "{path}");
        }
        other => panic!("expected hash mismatch, got {other}"),
    }
    assert!(
        !inst.install_dir(&manifest.id).exists(),
        "Content-Length passing must not be enough to install"
    );
}

#[test]
fn missing_required_file_fails_the_install() {
    let tmp = TempDir::new("missing");
    let files = payloads();
    let manifest = manifest_from(&files);
    let server = FakeServer::new(files, Misbehaviour::MissingFile);
    let inst = installer(tmp.path());

    let err = install(&inst, &manifest, &server).unwrap_err();
    assert!(
        matches!(err, InstallError::Http(_, _)),
        "expected an HTTP error for the 404, got {err}"
    );
    assert!(!inst.install_dir(&manifest.id).exists());
}

#[test]
fn existing_valid_installation_is_reported_installed_and_reinstall_is_idempotent() {
    let tmp = TempDir::new("existing-ok");
    let files = payloads();
    let manifest = manifest_from(&files);
    let server = FakeServer::new(files.clone(), Misbehaviour::None);
    let inst = installer(tmp.path());

    install(&inst, &manifest, &server).expect("first install");
    let before = server.requests().len();

    // Re-installing with `--force` semantics re-downloads everything and
    // republishes without corrupting anything.
    install_reuse(&inst, &manifest, &server, ReuseExisting::None).expect("second install");
    assert!(inst.status(&manifest, true).is_installed());
    assert!(
        server.requests().len() > before,
        "forced reinstall must actually re-download"
    );
    for (name, body) in &files {
        assert_eq!(
            sha256_file(&inst.install_dir(&manifest.id).join(name)).unwrap(),
            sha256_bytes(body)
        );
    }

    // The default (reuse-verified) path is a no-op transfer: everything already
    // matches the manifest, so nothing is fetched.
    let before = server.requests().len();
    install(&inst, &manifest, &server).expect("reuse install");
    assert_eq!(
        server.requests().len(),
        before,
        "a fully valid install should need no downloads"
    );
    assert!(inst.status(&manifest, true).is_installed());
}

#[test]
fn existing_corrupted_installation_is_detected_not_trusted() {
    let tmp = TempDir::new("existing-bad");
    let files = payloads();
    let manifest = manifest_from(&files);
    let server = FakeServer::new(files, Misbehaviour::None);
    let inst = installer(tmp.path());
    let dir = install(&inst, &manifest, &server).expect("install");

    // Flip one byte, keeping the length identical, and keep the receipt.
    let onnx = dir.join("model_embedded.onnx");
    let mut bytes = std::fs::read(&onnx).unwrap();
    bytes[10] ^= 0xff;
    std::fs::write(&onnx, &bytes).unwrap();

    // A same-size corruption is invisible to the size check. The receipt
    // records each file's mtime at verification time, so the fast path notices
    // the edit and falls through to re-hashing.
    assert!(matches!(
        inst.status(&manifest, false),
        InstallStatus::Corrupted { .. }
    ));
    assert!(matches!(
        inst.status(&manifest, true),
        InstallStatus::Corrupted { .. }
    ));
    assert!(matches!(
        inst.verify(&manifest),
        Err(InstallError::HashMismatch { .. })
    ));

    // Truncating it is caught even by the cheap size check.
    std::fs::write(&onnx, &bytes[..100]).unwrap();
    match inst.status(&manifest, false) {
        InstallStatus::Corrupted { reason } => assert!(reason.contains("bytes"), "{reason}"),
        other => panic!("expected corrupted, got {other:?}"),
    }
}

/// Repairing a corrupted file must re-download **only** that file: staging is
/// seeded from the still-valid installed files, verified by hash before reuse.
#[test]
fn repair_redownloads_only_the_corrupted_file() {
    let tmp = TempDir::new("repair");
    let files = payloads();
    let manifest = manifest_from(&files);
    let server = FakeServer::new(files.clone(), Misbehaviour::None);
    let inst = installer(tmp.path());

    let dir = install(&inst, &manifest, &server).expect("first install");

    // Corrupt one small sidecar, keeping its length identical.
    let victim = "tokens.json";
    let path = dir.join(victim);
    let mut bytes = std::fs::read(&path).unwrap();
    bytes[3] ^= 0xff;
    std::fs::write(&path, &bytes).unwrap();
    assert!(matches!(
        inst.status(&manifest, true),
        InstallStatus::Corrupted { .. }
    ));

    // Repair.
    let before = server.requests().len();
    install(&inst, &manifest, &server).expect("repair install");
    let fetched: Vec<String> = server
        .requests()
        .into_iter()
        .skip(before)
        .map(|(url, _)| url)
        .collect();

    assert_eq!(
        fetched.len(),
        1,
        "repair should fetch exactly one file, fetched {fetched:?}"
    );
    assert!(
        fetched[0].ends_with(victim),
        "repair fetched {:?}, expected {victim}",
        fetched[0]
    );
    assert!(inst.status(&manifest, true).is_installed());
    inst.verify(&manifest).expect("verify after repair");
}

/// A *truncated* installed file must not be carried forward by the seeding step.
#[test]
fn repair_does_not_reuse_a_truncated_installed_file() {
    let tmp = TempDir::new("repair-trunc");
    let files = payloads();
    let manifest = manifest_from(&files);
    let server = FakeServer::new(files.clone(), Misbehaviour::None);
    let inst = installer(tmp.path());

    let dir = install(&inst, &manifest, &server).expect("first install");
    let victim = "model_embedded.onnx";
    let path = dir.join(victim);
    let bytes = std::fs::read(&path).unwrap();
    std::fs::write(&path, &bytes[..64]).unwrap();

    let before = server.requests().len();
    install(&inst, &manifest, &server).expect("repair install");
    let fetched: Vec<String> = server
        .requests()
        .into_iter()
        .skip(before)
        .map(|(url, _)| url)
        .collect();
    assert_eq!(fetched.len(), 1, "fetched {fetched:?}");
    assert!(fetched[0].ends_with(victim));
    let expected = files
        .iter()
        .find(|(n, _)| n == victim)
        .map(|(_, b)| b)
        .expect("victim is in the payload set");
    assert_eq!(
        sha256_file(&path).unwrap(),
        sha256_bytes(expected),
        "truncated file must be replaced with the correct bytes"
    );
}

#[test]
fn directory_without_a_receipt_is_hashed_before_being_called_installed() {
    let tmp = TempDir::new("noreceipt");
    let files = payloads();
    let manifest = manifest_from(&files);
    let inst = installer(tmp.path());

    // Hand-copied model: right bytes, no receipt.
    let dir = inst.install_dir(&manifest.id);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, body) in &files {
        std::fs::write(dir.join(name), body).unwrap();
    }
    assert!(!dir.join(RECEIPT_FILE).exists());
    // Accepted only after hashing — and the proof is then recorded.
    assert!(inst.status(&manifest, false).is_installed());
    assert!(
        dir.join(RECEIPT_FILE).is_file(),
        "status should record the proof it computed"
    );

    // Same shape but wrong content must NOT be reported installed.
    let tmp2 = TempDir::new("noreceipt-bad");
    let inst2 = installer(tmp2.path());
    let dir2 = inst2.install_dir(&manifest.id);
    std::fs::create_dir_all(&dir2).unwrap();
    for (name, body) in &files {
        let mut b = body.clone();
        if name.ends_with("_embedded.onnx") {
            b[0] ^= 0xff;
        }
        std::fs::write(dir2.join(name), b).unwrap();
    }
    assert!(matches!(
        inst2.status(&manifest, false),
        InstallStatus::Corrupted { .. }
    ));
}

#[test]
fn atomic_rollback_leaves_the_previous_installation_untouched() {
    let tmp = TempDir::new("rollback");
    let files = payloads();
    let manifest = manifest_from(&files);
    let good = FakeServer::new(files.clone(), Misbehaviour::None);
    let inst = installer(tmp.path());

    let dir = install(&inst, &manifest, &good).expect("first install");
    let good_hash = sha256_file(&dir.join("model_embedded.onnx")).unwrap();

    // A second install that fails verification must not damage what is there.
    let bad = FakeServer::new(files.clone(), Misbehaviour::WrongBytes);
    // Clear staging and disable reuse so the failing attempt really re-downloads
    // (with reuse on, the valid installed bytes would be adopted and nothing
    // would be fetched).
    let _ = std::fs::remove_dir_all(inst.staging_dir(&manifest.id));
    let err = install_reuse(&inst, &manifest, &bad, ReuseExisting::None).unwrap_err();
    assert!(matches!(err, InstallError::HashMismatch { .. }), "{err}");

    assert!(dir.is_dir(), "previous install was removed on failure");
    assert_eq!(
        sha256_file(&dir.join("model_embedded.onnx")).unwrap(),
        good_hash,
        "previous install was modified by a failed attempt"
    );
    assert!(inst.status(&manifest, true).is_installed());
}

#[test]
fn staging_directory_name_is_predictable_and_separate() {
    let tmp = TempDir::new("staging-name");
    let inst = installer(tmp.path());
    let staging = inst.staging_dir("shenava-rizeh");
    assert_eq!(
        staging.file_name().unwrap().to_string_lossy(),
        format!("shenava-rizeh{STAGING_SUFFIX}")
    );
    assert_ne!(staging, inst.install_dir("shenava-rizeh"));
}

#[test]
fn cancellation_stops_the_transfer_and_keeps_staging_for_resume() {
    let tmp = TempDir::new("cancel");
    let files = payloads();
    let manifest = manifest_from(&files);
    let server = FakeServer::new(files, Misbehaviour::None);
    let inst = installer(tmp.path());

    let calls = Arc::new(AtomicUsize::new(0));
    let c = Arc::clone(&calls);
    // Cancel after the first few progress polls.
    let cancelled = move || c.fetch_add(1, Ordering::SeqCst) > 2;
    let mut p = no_progress();
    let err = inst
        .install(&manifest, &server, &mut p, &cancelled)
        .unwrap_err();
    assert!(matches!(err, InstallError::Cancelled), "{err}");
    assert!(!inst.install_dir(&manifest.id).exists());
    assert!(
        inst.staging_dir(&manifest.id).is_dir(),
        "staging should be kept so the next attempt resumes"
    );
}

#[test]
fn remove_deletes_both_installed_and_staging_directories() {
    let tmp = TempDir::new("remove");
    let files = payloads();
    let manifest = manifest_from(&files);
    let server = FakeServer::new(files, Misbehaviour::None);
    let inst = installer(tmp.path());

    install(&inst, &manifest, &server).expect("install");
    std::fs::create_dir_all(inst.staging_dir(&manifest.id)).unwrap();

    assert!(inst.remove(&manifest.id).expect("remove"));
    assert!(!inst.install_dir(&manifest.id).exists());
    assert!(!inst.staging_dir(&manifest.id).exists());
    assert_eq!(inst.status(&manifest, false), InstallStatus::NotInstalled);

    // Removing again is a no-op, not an error.
    assert!(!inst.remove(&manifest.id).expect("second remove"));
}

#[test]
fn progress_reports_monotonic_bytes_up_to_each_file_size() {
    let tmp = TempDir::new("progress");
    let files = payloads();
    let manifest = manifest_from(&files);
    let server = FakeServer::new(files.clone(), Misbehaviour::None);
    let inst = installer(tmp.path());

    let seen: Arc<Mutex<Vec<(String, u64, u64)>>> = Arc::new(Mutex::new(Vec::new()));
    let s = Arc::clone(&seen);
    let mut progress = move |path: &str, done: u64, total: u64| {
        s.lock().unwrap().push((path.to_string(), done, total));
    };
    inst.install(&manifest, &server, &mut progress, &never_cancelled())
        .expect("install");

    let seen = seen.lock().unwrap().clone();
    assert!(!seen.is_empty(), "no progress reported");
    for (path, done, total) in &seen {
        assert!(done <= total, "{path}: {done} > {total}");
    }
    // Each file reported its completion.
    for (name, body) in &files {
        assert!(
            seen.iter().any(|(p, d, t)| p == name
                && d == &(body.len() as u64)
                && t == &(body.len() as u64)),
            "{name} never reported completion"
        );
    }
}

/// The `HttpFetcher` seam must work against a real socket too, not just the
/// in-process fake — otherwise the abstraction could be hiding an I/O
/// assumption. One end-to-end install over loopback `tiny_http`.
///
/// The client below speaks **HTTP/1.0 deliberately**: `tiny_http` replies to
/// HTTP/1.1 with `Transfer-Encoding: chunked`, and writing a chunked decoder
/// into test scaffolding would be testing the scaffolding. Production uses
/// `UreqFetcher`, and `ureq` decodes chunked responses itself. (Verified: an
/// HTTP/1.1 request here returns 40 045 bytes for a 40 000-byte body — the
/// chunk framing — which is exactly the corruption the SHA-256 gate catches.)
#[test]
fn install_over_a_real_local_socket() {
    let files = payloads();
    let manifest = manifest_from(&files);
    let server = tiny_http::Server::http("127.0.0.1:0").expect("bind loopback");
    let port = server.server_addr().to_ip().unwrap().port();
    let served = files.clone();

    let handle = std::thread::spawn(move || {
        // One request per manifest file.
        for _ in 0..served.len() {
            let Ok(req) = server.recv() else { return };
            let url = req.url().to_string();
            let body = served
                .iter()
                .find(|(name, _)| url.ends_with(name.as_str()))
                .map(|(_, b)| b.clone());
            match body {
                Some(b) => {
                    let len = b.len();
                    let resp = tiny_http::Response::new(
                        tiny_http::StatusCode(200),
                        vec![],
                        std::io::Cursor::new(b),
                        Some(len),
                        None,
                    );
                    let _ = req.respond(resp);
                }
                None => {
                    let _ = req.respond(tiny_http::Response::empty(404));
                }
            }
        }
    });

    /// Minimal blocking HTTP/1.1 GET client — keeps the test dependency-free
    /// on the client side so it exercises our own `HttpFetcher` contract.
    struct SocketFetcher {
        port: u16,
    }

    impl HttpFetcher for SocketFetcher {
        fn fetch(&self, url: &str, range_from: Option<u64>) -> Result<HttpBody, InstallError> {
            use std::io::{BufRead, BufReader, Write};
            use std::net::TcpStream;

            let path = url.rsplit('/').next().unwrap_or("");
            let mut stream = TcpStream::connect(("127.0.0.1", self.port))
                .map_err(|e| InstallError::Http(url.into(), e.to_string()))?;
            let mut req = format!("GET /{path} HTTP/1.0\r\nHost: localhost\r\n");
            if let Some(from) = range_from {
                req.push_str(&format!("Range: bytes={from}-\r\n"));
            }
            req.push_str("\r\n");
            stream
                .write_all(req.as_bytes())
                .map_err(|e| InstallError::Http(url.into(), e.to_string()))?;

            let mut reader = BufReader::new(stream);
            let mut status_line = String::new();
            reader
                .read_line(&mut status_line)
                .map_err(|e| InstallError::Http(url.into(), e.to_string()))?;
            let status: u16 = status_line
                .split_whitespace()
                .nth(1)
                .and_then(|s| s.parse().ok())
                .ok_or_else(|| {
                    InstallError::Http(url.into(), format!("bad status {status_line:?}"))
                })?;

            let mut content_length = None;
            loop {
                let mut line = String::new();
                reader
                    .read_line(&mut line)
                    .map_err(|e| InstallError::Http(url.into(), e.to_string()))?;
                if line.trim().is_empty() {
                    break;
                }
                if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    content_length = v.trim().parse::<u64>().ok();
                }
            }
            let mut body = Vec::new();
            reader
                .read_to_end(&mut body)
                .map_err(|e| InstallError::Http(url.into(), e.to_string()))?;
            Ok(HttpBody {
                status,
                content_length,
                partial: status == 206,
                reader: Box::new(std::io::Cursor::new(body)),
            })
        }
    }

    let tmp = TempDir::new("socket");
    let inst = installer(tmp.path());
    let fetcher = SocketFetcher { port };
    let mut p = no_progress();
    let dir = inst
        .install(&manifest, &fetcher, &mut p, &never_cancelled())
        .expect("install over loopback");
    let _ = handle.join();

    for (name, body) in &files {
        assert_eq!(sha256_file(&dir.join(name)).unwrap(), sha256_bytes(body));
    }
    assert!(inst.status(&manifest, true).is_installed());
}
