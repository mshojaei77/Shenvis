//! Model management for the desktop shell (TODO 239, F-MODEL-239).
//!
//! The Models screen could previously only *list* the catalogue; installing a
//! model meant dropping to `atlasstudio model install` on the command line, which is
//! a dead end for a first-run user who has no engine yet.
//!
//! This module owns the desktop side of install / remove / verify:
//!
//! * a **live catalogue** that reports real on-disk status per model (not just a
//!   boolean `installed`), including partially-downloaded and corrupted states;
//! * **install with progress**, run on a worker thread and reported to the UI as
//!   `model-progress` events, so a model download does not freeze the window;
//! * **cancellation**, because a user on a slow link must be able to stop;
//! * **activation** — after an install the engine is (re)discovered so dictation
//!   works without restarting the app.
//!
//! All model logic lives in `atlasstudio-asr`; this is wiring plus the progress
//! plumbing Tauri needs.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use atlasstudio_asr::shenava::{models_root, ModelService};
use serde::Serialize;

/// Event name for install progress. One event per file chunk, throttled.
pub const EVENT_MODEL_PROGRESS: &str = "model-progress";
/// Event name for "the catalogue changed" (install finished, model removed).
pub const EVENT_MODELS_CHANGED: &str = "models-changed";

/// One model as the Models screen sees it.
///
/// Richer than `RegistryModel`: the screen needs the real status string to tell
/// "not installed" from "half-downloaded" from "corrupted", and needs the byte
/// total to render a progress bar.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ModelCard {
    pub id: String,
    pub name: String,
    pub license: String,
    pub commercial_use: bool,
    /// Human size, e.g. "59 MB".
    pub size_label: String,
    pub total_bytes: u64,
    /// not-installed | downloading | incomplete | installed | corrupted |
    /// incompatible
    pub status: String,
    /// Absolute path where the model lives (or would live).
    pub path: String,
    /// Hugging Face repo, for the "view source" link.
    pub repo_id: String,
    pub revision: String,
    pub is_default: bool,
    /// True when this is the model the engine is currently using.
    pub is_active: bool,
}

/// Progress payload for `model-progress`.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ModelProgress {
    pub id: String,
    /// File currently being fetched.
    pub file: String,
    pub received_bytes: u64,
    pub total_bytes: u64,
    /// 0-100 across the whole model, not just the current file.
    pub percent: u8,
    /// Set once the install finishes or fails; `None` while in flight.
    pub done: Option<ModelOutcome>,
}

/// Terminal state of an install.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", tag = "kind", content = "detail")]
pub enum ModelOutcome {
    Installed { path: String },
    Cancelled,
    Failed { message: String },
}

/// Tracks the in-flight install so a second one cannot start and so the user can
/// cancel.
#[derive(Default)]
pub struct InstallGuard {
    inner: Mutex<Option<InFlight>>,
}

struct InFlight {
    id: String,
    cancel: Arc<AtomicBool>,
}

impl InstallGuard {
    /// Claim the slot for `id`. Returns the cancel flag, or an error naming the
    /// install already running — two concurrent installs would race on the same
    /// staging directory.
    pub fn claim(&self, id: &str) -> Result<Arc<AtomicBool>, String> {
        let mut slot = self.inner.lock().unwrap();
        if let Some(active) = slot.as_ref() {
            return Err(format!(
                "{} is already downloading; wait for it to finish or cancel it",
                active.id
            ));
        }
        let cancel = Arc::new(AtomicBool::new(false));
        *slot = Some(InFlight {
            id: id.to_string(),
            cancel: Arc::clone(&cancel),
        });
        Ok(cancel)
    }

    /// Release the slot. Safe to call twice.
    pub fn release(&self) {
        *self.inner.lock().unwrap() = None;
    }

    /// Ask the in-flight install to stop. Returns false when nothing is running.
    pub fn cancel(&self, id: Option<&str>) -> bool {
        let slot = self.inner.lock().unwrap();
        match slot.as_ref() {
            // `is_none_or` is stable only from 1.82; the workspace MSRV is 1.81.
            Some(active) if id.map(|want| want == active.id).unwrap_or(true) => {
                active.cancel.store(true, Ordering::SeqCst);
                true
            }
            _ => false,
        }
    }

    /// Id of the install in flight, if any.
    pub fn active(&self) -> Option<String> {
        self.inner.lock().unwrap().as_ref().map(|a| a.id.clone())
    }
}

/// Percent complete across a whole model download.
///
/// Clamped to 0-99 while bytes are still arriving: reporting 100 before the
/// install actually finishes (hashing and promotion still to come) makes the UI
/// look stuck at "100%".
pub fn overall_percent(received: u64, total: u64) -> u8 {
    if total == 0 {
        return 0;
    }
    let pct = (received.saturating_mul(100) / total).min(100);
    if pct == 100 && received < total {
        99
    } else {
        pct as u8
    }
}

/// Build the catalogue with real on-disk status.
///
/// `deep = false` uses the receipt file rather than re-hashing every model, so
/// opening the screen is instant; the Verify button does the deep check.
pub fn catalogue(active_id: Option<&str>, deep: bool) -> Vec<ModelCard> {
    let service = ModelService::new(models_root());
    service
        .list(deep)
        .into_iter()
        .map(|e| ModelCard {
            is_active: active_id == Some(e.id.as_str()),
            id: e.id,
            name: e.name,
            license: e.license,
            commercial_use: e.commercial_use,
            size_label: e.size_label,
            total_bytes: e.total_bytes,
            status: e.status,
            path: e.path,
            repo_id: e.repo_id,
            revision: e.revision,
            is_default: e.is_default,
        })
        .collect()
}

/// Resolve the models root once, so every command agrees on it.
pub fn root() -> PathBuf {
    models_root()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_is_clamped_and_never_reports_a_premature_hundred() {
        assert_eq!(overall_percent(0, 100), 0);
        assert_eq!(overall_percent(50, 100), 50);
        assert_eq!(overall_percent(100, 100), 100);
        // Rounding could otherwise hit 100 with bytes still outstanding.
        assert_eq!(overall_percent(9_999, 10_000), 99);
        // A zero total must not divide by zero.
        assert_eq!(overall_percent(0, 0), 0);
        // More received than promised (bad manifest) still clamps.
        assert_eq!(overall_percent(200, 100), 100);
    }

    #[test]
    fn the_guard_refuses_a_second_concurrent_install() {
        let guard = InstallGuard::default();
        let _first = guard.claim("shenava-rizeh").unwrap();
        let err = guard.claim("shenava-koochik").unwrap_err();
        assert!(err.contains("shenava-rizeh"), "{err}");
        assert!(
            err.contains("cancel"),
            "the error must say what to do: {err}"
        );
        assert_eq!(guard.active().as_deref(), Some("shenava-rizeh"));
    }

    #[test]
    fn releasing_the_guard_allows_the_next_install() {
        let guard = InstallGuard::default();
        let _ = guard.claim("a").unwrap();
        guard.release();
        assert!(guard.claim("b").is_ok());
        assert_eq!(guard.active().as_deref(), Some("b"));
    }

    #[test]
    fn cancel_sets_the_flag_the_installer_polls() {
        let guard = InstallGuard::default();
        let cancel = guard.claim("shenava-rizeh").unwrap();
        assert!(!cancel.load(Ordering::SeqCst));
        assert!(guard.cancel(Some("shenava-rizeh")));
        assert!(cancel.load(Ordering::SeqCst));
    }

    #[test]
    fn cancel_ignores_a_mismatched_id() {
        // Cancelling "the other download" must not stop this one.
        let guard = InstallGuard::default();
        let cancel = guard.claim("shenava-rizeh").unwrap();
        assert!(!guard.cancel(Some("shenava-koochik")));
        assert!(!cancel.load(Ordering::SeqCst));
        // No id means "whatever is running".
        assert!(guard.cancel(None));
        assert!(cancel.load(Ordering::SeqCst));
    }

    #[test]
    fn cancel_with_nothing_running_is_not_an_error() {
        let guard = InstallGuard::default();
        assert!(!guard.cancel(None));
        assert_eq!(guard.active(), None);
    }

    #[test]
    fn the_catalogue_marks_exactly_one_default_and_flags_the_active_model() {
        let cards = catalogue(Some("shenava-rizeh"), false);
        assert!(!cards.is_empty(), "the catalogue must not be empty");
        assert_eq!(cards.iter().filter(|c| c.is_default).count(), 1);
        let active: Vec<_> = cards.iter().filter(|c| c.is_active).collect();
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].id, "shenava-rizeh");
        // Every card carries what the UI needs to render a row.
        for c in &cards {
            assert!(!c.status.is_empty(), "{} has no status", c.id);
            assert!(!c.size_label.is_empty(), "{} has no size label", c.id);
            assert!(!c.repo_id.is_empty(), "{} has no repo", c.id);
        }
    }

    #[test]
    fn no_active_model_means_no_card_is_flagged() {
        let cards = catalogue(None, false);
        assert!(cards.iter().all(|c| !c.is_active));
    }
}
