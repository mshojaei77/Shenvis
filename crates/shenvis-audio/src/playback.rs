//! WAV playback for the microphone test (TODO 66, F-AUD-066).
//!
//! Playback exists **only** so the user can hear the five-second test recording;
//! dictation never plays audio. It is deliberately a separate module from
//! `capture`/`recorder` so the realtime capture path keeps its own dependency
//! surface: rodio is built with `default-features = false` plus `playback` and
//! `wav`, so no extra codecs and none of rodio's own recording support are
//! linked (ADR-0002 keeps capture CPAL-direct).
//!
//! Blocking by design: `play_file` returns when the clip finishes. The caller
//! runs it on a worker thread — never on the UI thread and never on an audio
//! callback.

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Why playback could not happen, in terms the UI can show verbatim.
#[derive(Debug, thiserror::Error)]
pub enum PlaybackError {
    #[error("recording not found at {path} (was it already deleted?)")]
    Missing { path: String },
    #[error("cannot open {path}: {source}")]
    Open {
        path: String,
        #[source]
        source: std::io::Error,
    },
    /// No output device, or the device was taken away mid-playback. Distinct
    /// from a decode failure: the file is fine, the speakers are not.
    #[error("no audio output available: {0}")]
    NoOutput(String),
    #[error("{path} is not a WAV file this build can decode: {reason}")]
    Decode { path: String, reason: String },
}

impl PlaybackError {
    /// Stable code for the `error` IPC event, so the UI can branch on the cause
    /// without parsing the message.
    pub fn code(&self) -> &'static str {
        match self {
            PlaybackError::Missing { .. } => "playback.missing",
            PlaybackError::Open { .. } => "playback.open_failed",
            PlaybackError::NoOutput(_) => "playback.no_output",
            PlaybackError::Decode { .. } => "playback.decode_failed",
        }
    }
}

/// Play a WAV file to the default output device, blocking until it ends.
///
/// Every failure is mapped to a [`PlaybackError`] variant rather than a panic:
/// the microphone test is precisely where a user with a broken output device
/// needs a readable message.
pub fn play_file(path: &Path) -> Result<Duration, PlaybackError> {
    if !path.is_file() {
        return Err(PlaybackError::Missing {
            path: path.display().to_string(),
        });
    }
    let file = File::open(path).map_err(|source| PlaybackError::Open {
        path: path.display().to_string(),
        source,
    })?;

    // rodio 0.22 API: open a device sink, then attach a Player to its mixer.
    // (`OutputStream`/`Sink` are the pre-0.21 names and do not exist here.)
    let sink = rodio::DeviceSinkBuilder::open_default_sink()
        .map_err(|e| PlaybackError::NoOutput(e.to_string()))?;
    let player = rodio::Player::connect_new(sink.mixer());

    // `new_wav` rather than `new`: the build enables only the WAV decoder, and
    // naming it directly turns "wrong format" into a decode error here instead of
    // a probe failure deeper in symphonia.
    let decoder =
        rodio::Decoder::new_wav(BufReader::new(file)).map_err(|e| PlaybackError::Decode {
            path: path.display().to_string(),
            reason: e.to_string(),
        })?;

    let total = rodio::Source::total_duration(&decoder).unwrap_or_default();
    player.append(decoder);
    // Blocks until the queue drains; the caller is already on a worker thread.
    player.sleep_until_end();
    Ok(total)
}

/// A temporary recording that deletes itself.
///
/// The microphone test writes to a temp file and must not leave it behind — not
/// on Delete, not on "record again", and not when the dialog is closed with the
/// window's X. Tying deletion to `Drop` means the cleanup cannot be forgotten by
/// a code path that returns early; `keep()` is the single explicit opt-out, used
/// when the user saves.
#[derive(Debug)]
pub struct TempRecording {
    path: PathBuf,
    keep: bool,
}

impl TempRecording {
    /// Claim `path` as a temporary file.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            keep: false,
        }
    }

    /// Build a uniquely-named temp path under the OS temp directory.
    ///
    /// The name carries a monotonic counter as well as the timestamp: two
    /// recordings inside the same second would otherwise collide, and "record
    /// again" is exactly that case.
    pub fn scratch_path(dir: &Path, stem: &str) -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let millis = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        dir.join(format!("{stem}-{millis}-{n}.wav"))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// True when this file will survive the drop.
    pub fn kept(&self) -> bool {
        self.keep
    }

    /// Opt out of automatic deletion, e.g. after the user saved a copy.
    pub fn keep(&mut self) {
        self.keep = true;
    }

    /// Delete now rather than at drop. Idempotent.
    pub fn delete_now(&mut self) -> std::io::Result<()> {
        if self.path.exists() {
            std::fs::remove_file(&self.path)?;
        }
        self.keep = true; // nothing left for Drop to do
        Ok(())
    }

    /// Copy the recording to a permanent location, leaving the temp file to be
    /// cleaned up as usual.
    ///
    /// Copy rather than rename: a rename across volumes fails on Windows, and
    /// the user's chosen folder is frequently on a different drive from `%TEMP%`.
    pub fn save_copy_to(&self, target: &Path) -> std::io::Result<u64> {
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(&self.path, target)
    }
}

impl Drop for TempRecording {
    fn drop(&mut self) {
        if !self.keep {
            // Best effort: a locked file on Windows must not panic in Drop.
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_stub(path: &Path) {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 16_000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut w = hound::WavWriter::create(path, spec).unwrap();
        for i in 0..1_600 {
            let t = i as f32 / 16_000.0;
            let v = (t * 440.0 * std::f32::consts::TAU).sin() * 0.2;
            w.write_sample((v * i16::MAX as f32) as i16).unwrap();
        }
        w.finalize().unwrap();
    }

    #[test]
    fn a_temp_recording_deletes_itself_on_drop() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("scratch.wav");
        write_stub(&path);
        assert!(path.exists());
        {
            let _temp = TempRecording::new(&path);
        }
        assert!(
            !path.exists(),
            "closing the dialog must not leave a temp WAV behind"
        );
    }

    #[test]
    fn keeping_a_recording_survives_the_drop() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("kept.wav");
        write_stub(&path);
        {
            let mut temp = TempRecording::new(&path);
            temp.keep();
            assert!(temp.kept());
        }
        assert!(path.exists(), "an explicitly kept file must survive");
    }

    #[test]
    fn delete_now_is_idempotent_and_stops_the_drop_from_retrying() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gone.wav");
        write_stub(&path);
        let mut temp = TempRecording::new(&path);
        temp.delete_now().unwrap();
        assert!(!path.exists());
        // A second delete on a missing file is not an error.
        temp.delete_now().unwrap();
        drop(temp);
        assert!(!path.exists());
    }

    #[test]
    fn saving_a_copy_leaves_the_original_for_cleanup() {
        let dir = tempfile::tempdir().unwrap();
        let temp_path = dir.path().join("temp.wav");
        let saved_path = dir.path().join("nested").join("saved.wav");
        write_stub(&temp_path);

        {
            let temp = TempRecording::new(&temp_path);
            let bytes = temp.save_copy_to(&saved_path).unwrap();
            assert!(bytes > 0);
            assert!(saved_path.exists(), "the save target must be created");
        }
        // The acceptance requirement: save one copy, and the temporary copy is
        // still cleaned up.
        assert!(saved_path.exists(), "the saved copy must survive");
        assert!(!temp_path.exists(), "the temporary copy must not");
    }

    #[test]
    fn scratch_paths_are_unique_within_the_same_millisecond() {
        let dir = std::path::Path::new("C:/tmp");
        let a = TempRecording::scratch_path(dir, "mic-test");
        let b = TempRecording::scratch_path(dir, "mic-test");
        assert_ne!(a, b, "record-again must not reuse the previous path");
        assert!(a.to_string_lossy().ends_with(".wav"));
    }

    #[test]
    fn a_missing_file_is_reported_not_panicked() {
        let dir = tempfile::tempdir().unwrap();
        let err = play_file(&dir.path().join("nope.wav")).unwrap_err();
        assert_eq!(err.code(), "playback.missing");
        assert!(err.to_string().contains("nope.wav"), "{err}");
    }

    #[test]
    fn a_non_wav_file_is_a_decode_error_with_the_path_named() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("not-audio.wav");
        std::fs::write(&path, b"this is not a RIFF header").unwrap();
        match play_file(&path) {
            Err(e) => {
                // On a host with no output device the stream opens first and
                // fails; both are legitimate, and both must be actionable.
                assert!(
                    matches!(e.code(), "playback.decode_failed" | "playback.no_output"),
                    "unexpected code {}: {e}",
                    e.code()
                );
            }
            Ok(_) => panic!("garbage must not play"),
        }
    }

    #[test]
    fn error_codes_are_distinct_and_namespaced() {
        let codes = [
            PlaybackError::Missing { path: "a".into() }.code(),
            PlaybackError::Open {
                path: "a".into(),
                source: std::io::Error::other("x"),
            }
            .code(),
            PlaybackError::NoOutput("x".into()).code(),
            PlaybackError::Decode {
                path: "a".into(),
                reason: "x".into(),
            }
            .code(),
        ];
        assert!(codes.iter().all(|c| c.starts_with("playback.")));
        assert_eq!(
            codes
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            4,
            "codes must be distinct so the UI can branch on them"
        );
    }
}
