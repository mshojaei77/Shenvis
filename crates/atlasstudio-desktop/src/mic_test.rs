//! Five-second microphone test (TODO 66, F-AUD-066).
//!
//! A self-contained diagnostic: three-second countdown, five seconds of capture
//! through the **persisted** device and gain settings, then Play / Record again /
//! Save / Delete. Deliberately separate from the dictation worker:
//!
//! * the recording never reaches the ASR engine, the NLP pipeline, the clipboard,
//!   or history — it is not a dictation and must not look like one;
//! * it writes to a temp file owned by [`TempRecording`], so closing the dialog
//!   cannot leave a WAV behind;
//! * it reuses the same capture → gain → WAV path as `atlasstudio record`, so what
//!   the user hears is what dictation would have heard.
//!
//! Events emitted to the UI:
//!
//! | event | when |
//! |---|---|
//! | `mic-test-countdown` | once per second, 3 → 1 |
//! | `mic-test-level` | ~20 Hz while recording (level, peak, clipping) |
//! | `mic-test-finished` | once, with the summary or an actionable error |

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use atlasstudio_audio::record::RecordingSummary;
use atlasstudio_audio::TempRecording;
use serde::Serialize;

/// Countdown before capture starts. Long enough to get a finger off the mouse
/// and start speaking.
pub const COUNTDOWN_SECS: u8 = 3;
/// Fixed capture length.
pub const TEST_DURATION: Duration = Duration::from_secs(5);

pub const EVENT_COUNTDOWN: &str = "mic-test-countdown";
pub const EVENT_LEVEL: &str = "mic-test-level";
pub const EVENT_FINISHED: &str = "mic-test-finished";

/// Countdown tick.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CountdownPayload {
    /// Seconds remaining; 0 means "recording now".
    pub remaining: u8,
}

/// Live meter while recording.
///
/// Peak-only: an instantaneous `level` alongside `peak` would be the same number
/// (the drain loop reports a running peak, not an RMS window), and a clipping
/// count is not available until the sink finalises — the final summary carries it.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LevelPayload {
    /// Peak so far, 0.0–1.0, for the bar.
    pub peak: f32,
    /// Peak so far in dBFS; `None` for digital silence.
    pub peak_dbfs: Option<f32>,
    /// Elapsed fraction of the five seconds, 0.0–1.0.
    pub progress: f32,
}

/// Terminal state of a test run.
///
/// Not `PartialEq`: `RecordingSummary` is a plain serialisation payload and does
/// not implement it, and comparing float peaks for equality would be wrong
/// anyway.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FinishedPayload {
    /// Absolute path of the temporary WAV, when the run succeeded.
    pub path: Option<String>,
    pub summary: Option<RecordingSummary>,
    /// Device actually used — may differ from the saved preference.
    pub device: Option<String>,
    /// True when the saved device was unavailable and the default was used.
    /// The saved preference is *not* overwritten in that case.
    pub fell_back: bool,
    /// Stable error code, e.g. `mic_test.permission_denied`.
    pub error_code: Option<String>,
    /// Actionable message; `None` on success.
    pub error: Option<String>,
}

/// Why a test run failed, with a message that tells the user what to do.
///
/// Permission denial is called out separately from a generic capture failure: on
/// Windows the fix is a specific Settings page, and a generic "could not open the
/// microphone" sends the user hunting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MicTestError {
    PermissionDenied {
        detail: String,
    },
    NoDevice,
    DeviceLost {
        detail: String,
    },
    NoAudio {
        device: String,
    },
    /// Frames arrived but carried no signal — a warming-up or muted device.
    ///
    /// Distinct from [`Self::NoAudio`], which means the device delivered nothing
    /// at all: here the recording is a valid WAV full of zeros, so only the peak
    /// distinguishes it from a successful test.
    SilentAudio {
        device: String,
        peak: String,
    },
    WriteFailed {
        detail: String,
    },
    Cancelled,
}

impl MicTestError {
    pub fn code(&self) -> &'static str {
        match self {
            MicTestError::PermissionDenied { .. } => "mic_test.permission_denied",
            MicTestError::NoDevice => "mic_test.no_device",
            MicTestError::DeviceLost { .. } => "mic_test.device_lost",
            MicTestError::NoAudio { .. } => "mic_test.no_audio",
            MicTestError::SilentAudio { .. } => "mic_test.silent_audio",
            MicTestError::WriteFailed { .. } => "mic_test.write_failed",
            MicTestError::Cancelled => "mic_test.cancelled",
        }
    }

    pub fn message(&self) -> String {
        match self {
            MicTestError::PermissionDenied { detail } => format!(
                "Windows blocked microphone access ({detail}). Open Settings → Privacy & security \
                 → Microphone and allow desktop apps to use the microphone, then try again."
            ),
            MicTestError::NoDevice => {
                "No microphone was found. Connect one, then reopen this dialog.".into()
            }
            MicTestError::DeviceLost { detail } => format!(
                "The microphone was disconnected during the test ({detail}). Reconnect it or pick \
                 another device in Settings, then record again."
            ),
            MicTestError::NoAudio { device } => format!(
                "{device} opened but delivered no audio. Check that it is not muted in Windows and \
                 that the right input is selected, then record again."
            ),
            MicTestError::SilentAudio { device, peak } => format!(
                "{device} recorded {peak}, which is silence. Some microphones need up to half a \
                 minute after the app opens them before they deliver sound — wait a moment and \
                 record again. If it stays silent, check that the device is not muted and that \
                 Settings → Privacy & security → Microphone allows desktop apps."
            ),
            MicTestError::WriteFailed { detail } => {
                format!("Could not write the test recording ({detail}). Check free disk space.")
            }
            MicTestError::Cancelled => "Test cancelled.".into(),
        }
    }
}

/// Classify a capture-layer error string into an actionable cause.
///
/// CPAL surfaces permission denial as a backend-specific string rather than a
/// typed error, so this matches on the substrings Windows/WASAPI actually
/// produces. Anything unrecognised stays a device-lost error, which is the
/// honest default: the device was there and now the stream is not working.
pub fn classify_capture_error(raw: &str) -> MicTestError {
    let lower = raw.to_ascii_lowercase();
    if lower.contains("access is denied")
        || lower.contains("access denied")
        || lower.contains("permission")
        || lower.contains("0x80070005")
    {
        return MicTestError::PermissionDenied {
            detail: raw.to_string(),
        };
    }
    if lower.contains("no input device")
        || lower.contains("no device")
        || lower.contains("devicenotavailable")
    {
        return MicTestError::NoDevice;
    }
    MicTestError::DeviceLost {
        detail: raw.to_string(),
    }
}

/// The current test recording, shared between the worker thread and the Save /
/// Delete / Play commands.
///
/// Holding it in one place is what makes "delete the temp file when the dialog
/// closes" enforceable: `close()` drops the [`TempRecording`], whose `Drop`
/// removes the file unless it was explicitly kept.
#[derive(Default)]
pub struct MicTestState {
    current: Mutex<Option<TempRecording>>,
    running: Arc<AtomicBool>,
    cancel: Arc<AtomicBool>,
}

impl MicTestState {
    /// True while a capture is in progress.
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    /// Claim the run slot. Fails when a test is already recording, so two
    /// captures cannot fight over the microphone.
    pub fn begin(&self) -> Result<Arc<AtomicBool>, String> {
        if self.running.swap(true, Ordering::SeqCst) {
            return Err("a microphone test is already running".into());
        }
        self.cancel.store(false, Ordering::SeqCst);
        Ok(Arc::clone(&self.cancel))
    }

    pub fn finish(&self) {
        self.running.store(false, Ordering::SeqCst);
    }

    pub fn request_cancel(&self) -> bool {
        if self.running.load(Ordering::SeqCst) {
            self.cancel.store(true, Ordering::SeqCst);
            true
        } else {
            false
        }
    }

    /// Adopt a finished recording, dropping (and so deleting) any previous one.
    ///
    /// This is the "record again" path: the earlier temp file must not survive.
    pub fn adopt(&self, recording: TempRecording) {
        let mut slot = self.current.lock().unwrap();
        *slot = Some(recording); // previous value drops here → old temp deleted
    }

    /// Path of the current recording, if any.
    pub fn path(&self) -> Option<PathBuf> {
        self.current
            .lock()
            .unwrap()
            .as_ref()
            .map(|r| r.path().to_path_buf())
    }

    /// Delete the current recording now.
    pub fn delete(&self) -> Result<bool, String> {
        let mut slot = self.current.lock().unwrap();
        match slot.take() {
            Some(mut rec) => {
                rec.delete_now().map_err(|e| e.to_string())?;
                Ok(true)
            }
            None => Ok(false),
        }
    }

    /// Copy the recording to `target`. The temp file is still cleaned up later.
    pub fn save_to(&self, target: &std::path::Path) -> Result<u64, String> {
        let slot = self.current.lock().unwrap();
        match slot.as_ref() {
            Some(rec) => rec.save_copy_to(target).map_err(|e| e.to_string()),
            None => Err("there is no recording to save".into()),
        }
    }

    /// Dialog closed: drop the recording so its temp file is removed.
    pub fn close(&self) {
        self.cancel.store(true, Ordering::SeqCst);
        *self.current.lock().unwrap() = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stub_wav(path: &std::path::Path) {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 16_000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut w = hound::WavWriter::create(path, spec).unwrap();
        w.write_sample(0i16).unwrap();
        w.finalize().unwrap();
    }

    #[test]
    fn permission_denial_is_distinguished_from_a_lost_device() {
        // The string WASAPI actually produces when privacy settings block access.
        let err =
            classify_capture_error("The device cannot be opened: Access is denied. (0x80070005)");
        assert_eq!(err.code(), "mic_test.permission_denied");
        // The message must name the fix, not just the failure.
        let msg = err.message();
        assert!(msg.contains("Privacy"), "{msg}");
        assert!(msg.contains("Microphone"), "{msg}");
    }

    #[test]
    fn a_missing_device_is_its_own_cause() {
        assert_eq!(
            classify_capture_error("no input device available"),
            MicTestError::NoDevice
        );
    }

    #[test]
    fn an_unknown_capture_failure_defaults_to_device_lost_not_permission() {
        // Claiming "permission denied" for an unrecognised error would send the
        // user to the wrong Settings page.
        let err = classify_capture_error("stream error: buffer underrun");
        assert_eq!(err.code(), "mic_test.device_lost");
    }

    #[test]
    fn every_error_code_is_namespaced_and_distinct() {
        let cases = [
            MicTestError::PermissionDenied { detail: "x".into() },
            MicTestError::NoDevice,
            MicTestError::DeviceLost { detail: "x".into() },
            MicTestError::NoAudio {
                device: "Mic".into(),
            },
            MicTestError::SilentAudio {
                device: "Mic".into(),
                peak: "-90.0 dBFS".into(),
            },
            MicTestError::WriteFailed { detail: "x".into() },
            MicTestError::Cancelled,
        ];
        let codes: Vec<&str> = cases.iter().map(|c| c.code()).collect();
        assert!(codes.iter().all(|c| c.starts_with("mic_test.")));
        assert_eq!(
            codes
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            7
        );
        // Every *failure* message must be actionable, not a bare restatement.
        // `Cancelled` is exempt: the user did it on purpose and there is nothing
        // to act on, so "Test cancelled." is the correct length.
        assert!(cases
            .iter()
            .filter(|c| **c != MicTestError::Cancelled)
            .all(|c| c.message().len() > 20));
        assert_eq!(MicTestError::Cancelled.message(), "Test cancelled.");
    }

    #[test]
    fn recording_again_deletes_the_previous_temp_file() {
        let dir = tempfile::tempdir().unwrap();
        let first = dir.path().join("first.wav");
        let second = dir.path().join("second.wav");
        stub_wav(&first);
        stub_wav(&second);

        let state = MicTestState::default();
        state.adopt(TempRecording::new(&first));
        assert_eq!(state.path().as_deref(), Some(first.as_path()));

        // "Record again": the new take replaces the old one, which must go.
        state.adopt(TempRecording::new(&second));
        assert!(!first.exists(), "the previous take must be deleted");
        assert!(second.exists());
        assert_eq!(state.path().as_deref(), Some(second.as_path()));
    }

    #[test]
    fn closing_the_dialog_deletes_an_unsaved_recording() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("unsaved.wav");
        stub_wav(&path);

        let state = MicTestState::default();
        state.adopt(TempRecording::new(&path));
        state.close();
        assert!(
            !path.exists(),
            "closing the dialog must not leave a temp WAV behind"
        );
        assert_eq!(state.path(), None);
    }

    #[test]
    fn saving_keeps_the_copy_and_still_cleans_up_the_temp_file() {
        let dir = tempfile::tempdir().unwrap();
        let temp = dir.path().join("temp.wav");
        let saved = dir.path().join("keep").join("mic-test.wav");
        stub_wav(&temp);

        let state = MicTestState::default();
        state.adopt(TempRecording::new(&temp));
        let bytes = state.save_to(&saved).unwrap();
        assert!(bytes > 0);
        assert!(saved.exists());

        // The acceptance path: after saving one copy, the temporary copy is gone.
        state.close();
        assert!(saved.exists(), "the saved copy must survive");
        assert!(!temp.exists(), "the temporary copy must not");
    }

    #[test]
    fn deleting_twice_is_not_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gone.wav");
        stub_wav(&path);
        let state = MicTestState::default();
        state.adopt(TempRecording::new(&path));

        assert!(state.delete().unwrap(), "first delete removes the file");
        assert!(!path.exists());
        assert!(!state.delete().unwrap(), "second delete is a no-op");
    }

    #[test]
    fn saving_without_a_recording_is_an_error_not_a_panic() {
        let dir = tempfile::tempdir().unwrap();
        let state = MicTestState::default();
        let err = state.save_to(&dir.path().join("x.wav")).unwrap_err();
        assert!(err.contains("no recording"), "{err}");
    }

    #[test]
    fn a_second_concurrent_run_is_refused() {
        let state = MicTestState::default();
        let _first = state.begin().unwrap();
        assert!(state.is_running());
        assert!(state.begin().is_err(), "two captures must not overlap");
        state.finish();
        assert!(!state.is_running());
        assert!(state.begin().is_ok(), "a new run is allowed after finish");
    }

    /// The silent-audio message must name the warm-up, not just repeat the peak.
    ///
    /// This is the difference between a user waiting ten seconds and retrying, and
    /// a user concluding the app is broken — the dev machine's Realtek array
    /// delivers ~20 s of zeros before any signal arrives.
    #[test]
    fn the_silent_audio_message_explains_the_warm_up() {
        let err = MicTestError::SilentAudio {
            device: "Microphone Array".into(),
            peak: "-90.0 dBFS".into(),
        };
        let msg = err.message();
        assert!(msg.contains("Microphone Array"), "names the device: {msg}");
        assert!(
            msg.contains("-90.0 dBFS"),
            "quotes the measured peak: {msg}"
        );
        assert!(
            msg.contains("need up to half a minute") || msg.contains("wait"),
            "tells the user to wait and retry: {msg}"
        );
        assert!(msg.contains("muted"), "and covers the other cause: {msg}");
        assert_ne!(
            err.code(),
            MicTestError::NoAudio {
                device: "Microphone Array".into()
            }
            .code(),
            "silent audio and no audio are different failures"
        );
    }

    #[test]
    fn cancel_only_fires_while_running() {
        let state = MicTestState::default();
        assert!(!state.request_cancel(), "nothing to cancel when idle");
        let cancel = state.begin().unwrap();
        assert!(!cancel.load(Ordering::SeqCst));
        assert!(state.request_cancel());
        assert!(cancel.load(Ordering::SeqCst));
    }

    #[test]
    fn begin_clears_a_stale_cancel_flag() {
        // Otherwise a cancelled run would make the *next* run abort instantly.
        let state = MicTestState::default();
        let first = state.begin().unwrap();
        state.request_cancel();
        assert!(first.load(Ordering::SeqCst));
        state.finish();

        let second = state.begin().unwrap();
        assert!(
            !second.load(Ordering::SeqCst),
            "a fresh run must start uncancelled"
        );
    }

    #[test]
    fn the_countdown_and_duration_match_the_specification() {
        assert_eq!(COUNTDOWN_SECS, 3);
        assert_eq!(TEST_DURATION, Duration::from_secs(5));
    }
}
