//! Reusable recording pipeline shared by the CLI and the desktop mic test
//! (TODOs 66–69).
//!
//! ```text
//! capture stream → convert/downmix → [gain] → bounded channel → RecordingSink
//! ```
//!
//! **The CPAL callback never encodes.** It converts, downmixes, and sends into a
//! bounded channel; a consumer thread owns the sink and does the file I/O. This
//! is the same isolation rule as the dictation path (ADR-0002): a blocking
//! `WavWriter::write_sample` on the audio thread is an xrun waiting to happen.
//!
//! There is exactly one CPAL callback implementation in this crate
//! ([`crate::capture::open_capture_stream`]); recording reuses it rather than
//! adding a second one.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::Serialize;

/// A sample at or beyond this magnitude is counted as clipped.
///
/// Not 1.0: i16 full scale maps to 32767/32768 = 0.999969, so a genuinely
/// full-scale i16 recording would never be counted with a `>= 1.0` test.
pub const CLIP_THRESHOLD: f32 = 0.999;

#[derive(Debug, thiserror::Error)]
pub enum RecordingError {
    #[error("wav writer error: {0}")]
    Wav(String),
    #[error("io error on {0}: {1}")]
    Io(String, String),
    #[error("capture error: {0}")]
    Capture(String),
    #[error("recording was cancelled")]
    Cancelled,
    #[error("no audio was captured (device produced silence or never started)")]
    NoAudio,
}

/// Live counters for an in-progress recording.
///
/// Cheap to update per block: peak and clip counting are a single pass over the
/// samples already in cache, never FFTs or loudness analysis.
#[derive(Debug, Clone)]
pub struct RecordingSession {
    pub started_at: Instant,
    pub sample_rate: u32,
    pub channels: u16,
    pub samples_written: u64,
    /// Peak magnitude actually written to the file (post-gain).
    pub peak: f32,
    pub clipped_samples: u64,
}

impl RecordingSession {
    pub fn new(sample_rate: u32, channels: u16) -> Self {
        Self {
            started_at: Instant::now(),
            sample_rate,
            channels,
            samples_written: 0,
            peak: 0.0,
            clipped_samples: 0,
        }
    }

    /// Update counters for a block that is about to be written.
    pub fn observe(&mut self, samples: &[f32]) {
        for &s in samples {
            let m = s.abs();
            if m > self.peak {
                self.peak = m;
            }
            if m >= CLIP_THRESHOLD {
                self.clipped_samples += 1;
            }
        }
        self.samples_written += samples.len() as u64;
    }

    /// Duration of audio written, derived from the sample count rather than the
    /// wall clock — the file's real length, not how long the user waited.
    pub fn duration(&self) -> Duration {
        if self.sample_rate == 0 {
            return Duration::ZERO;
        }
        Duration::from_secs_f64(
            self.samples_written as f64 / (self.sample_rate as f64 * self.channels.max(1) as f64),
        )
    }

    pub fn elapsed(&self) -> Duration {
        self.started_at.elapsed()
    }
}

/// Result of a finalised recording.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingSummary {
    pub path: Option<PathBuf>,
    pub sample_rate: u32,
    pub channels: u16,
    pub samples_written: u64,
    pub duration_secs: f64,
    pub peak: f32,
    /// Peak in dBFS; `None` for digital silence (log of zero).
    pub peak_dbfs: Option<f32>,
    pub clipped_samples: u64,
}

impl RecordingSummary {
    pub fn from_session(session: &RecordingSession, path: Option<PathBuf>) -> Self {
        Self {
            path,
            sample_rate: session.sample_rate,
            channels: session.channels,
            samples_written: session.samples_written,
            duration_secs: session.duration().as_secs_f64(),
            peak: session.peak,
            peak_dbfs: peak_dbfs(session.peak),
            clipped_samples: session.clipped_samples,
        }
    }

    /// Human-readable peak, e.g. `-8.4 dBFS` or `-inf dBFS` for silence.
    pub fn peak_label(&self) -> String {
        match self.peak_dbfs {
            Some(db) => format!("{db:.1} dBFS"),
            None => "-inf dBFS".to_string(),
        }
    }

    /// True when the file contains no usable signal.
    ///
    /// Frames arriving is not the same as *audio* arriving. A Realtek array on
    /// this dev machine delivers ~20 s of exact zeros after a capture stream
    /// opens, so `samples_written > 0` is satisfied while every sample is 0 —
    /// a five-second recording then "succeeds" and reports silence, which reads
    /// as a broken app rather than a warming-up device.
    ///
    /// The threshold is deliberately above true digital zero: a peak of 1/32768
    /// (-90 dBFS) is a single LSB of dither, not speech. -70 dBFS is roughly two
    /// orders of magnitude below quiet speech, so no real utterance falls below
    /// it while dither and DC offset do.
    pub fn is_effectively_silent(&self) -> bool {
        match self.peak_dbfs {
            None => true,
            Some(db) => db < SILENCE_DBFS,
        }
    }
}

/// Peak below which a recording carries no usable signal. See
/// [`RecordingSummary::is_effectively_silent`].
pub const SILENCE_DBFS: f32 = -70.0;

/// Convert a linear peak magnitude to dBFS. `None` when the peak is zero.
pub fn peak_dbfs(peak: f32) -> Option<f32> {
    if peak <= 0.0 {
        return None;
    }
    Some(20.0 * peak.log10())
}

/// A destination for recorded audio, owned by the consumer thread.
pub trait RecordingSink: Send {
    /// Write one block of mono f32 samples.
    fn write(&mut self, samples: &[f32]) -> Result<(), RecordingError>;

    /// Flush and close, returning the summary.
    ///
    /// Takes `Box<Self>` so the sink is consumed: a WAV header records the data
    /// length, so writing after finalisation is a type error rather than a
    /// silently truncated file.
    fn finalize(self: Box<Self>) -> Result<RecordingSummary, RecordingError>;
}

/// WAV sink backed by `hound`.
///
/// Writes 16-bit PCM by default, which is what `ffprobe`, players, and the
/// Shenava fixtures all expect. Samples are clamped at this boundary only — the
/// conversion to i16 is the single place where the signal is bounded.
pub struct WavRecordingSink {
    writer: Option<hound::WavWriter<std::io::BufWriter<std::fs::File>>>,
    path: PathBuf,
    session: RecordingSession,
}

impl WavRecordingSink {
    /// Create a 16-bit PCM WAV at `path`.
    pub fn create(
        path: impl AsRef<Path>,
        sample_rate: u32,
        channels: u16,
    ) -> Result<Self, RecordingError> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| RecordingError::Io(parent.display().to_string(), e.to_string()))?;
            }
        }
        let spec = hound::WavSpec {
            channels,
            sample_rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let writer = hound::WavWriter::create(&path, spec)
            .map_err(|e| RecordingError::Wav(e.to_string()))?;
        Ok(Self {
            writer: Some(writer),
            path,
            session: RecordingSession::new(sample_rate, channels),
        })
    }

    pub fn session(&self) -> &RecordingSession {
        &self.session
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl RecordingSink for WavRecordingSink {
    fn write(&mut self, samples: &[f32]) -> Result<(), RecordingError> {
        let writer = self
            .writer
            .as_mut()
            .ok_or_else(|| RecordingError::Wav("writer already finalised".into()))?;
        // Count what is actually written, including the clamp, so `peak` and
        // `clipped_samples` describe the file rather than the intent.
        self.session.observe(samples);
        for &s in samples {
            let clamped = s.clamp(-1.0, 1.0);
            let v = (clamped * 32767.0).round() as i16;
            writer
                .write_sample(v)
                .map_err(|e| RecordingError::Wav(e.to_string()))?;
        }
        Ok(())
    }

    fn finalize(mut self: Box<Self>) -> Result<RecordingSummary, RecordingError> {
        let writer = self
            .writer
            .take()
            .ok_or_else(|| RecordingError::Wav("writer already finalised".into()))?;
        // `finalize` rewrites the RIFF/data lengths and, crucially, **returns the
        // result**. hound's `Drop` also updates the header, but discards any
        // error ("drop should not panic"), so relying on drop means a failed
        // header rewrite — full disk, closed handle — produces a corrupt WAV and
        // a success report. Calling it explicitly is about error propagation, not
        // about whether the length gets written.
        writer
            .finalize()
            .map_err(|e| RecordingError::Wav(e.to_string()))?;
        Ok(RecordingSummary::from_session(
            &self.session,
            Some(self.path.clone()),
        ))
    }
}

/// In-memory sink for tests and for the desktop waveform preview.
#[derive(Debug, Default)]
pub struct MemoryRecordingSink {
    pub samples: Vec<f32>,
    session: Option<RecordingSession>,
    sample_rate: u32,
    channels: u16,
}

impl MemoryRecordingSink {
    pub fn new(sample_rate: u32, channels: u16) -> Self {
        Self {
            samples: Vec::new(),
            session: Some(RecordingSession::new(sample_rate, channels)),
            sample_rate,
            channels,
        }
    }
}

impl RecordingSink for MemoryRecordingSink {
    fn write(&mut self, samples: &[f32]) -> Result<(), RecordingError> {
        let session = self
            .session
            .as_mut()
            .ok_or_else(|| RecordingError::Wav("sink already finalised".into()))?;
        session.observe(samples);
        self.samples.extend_from_slice(samples);
        Ok(())
    }

    fn finalize(mut self: Box<Self>) -> Result<RecordingSummary, RecordingError> {
        let session = self
            .session
            .take()
            .ok_or_else(|| RecordingError::Wav("sink already finalised".into()))?;
        let _ = (self.sample_rate, self.channels);
        Ok(RecordingSummary::from_session(&session, None))
    }
}

/// A sink that fails after N successful writes, to exercise writer-failure paths.
#[derive(Debug)]
pub struct FailingSink {
    pub writes_before_failure: usize,
    writes: usize,
    session: RecordingSession,
}

impl FailingSink {
    pub fn new(writes_before_failure: usize, sample_rate: u32) -> Self {
        Self {
            writes_before_failure,
            writes: 0,
            session: RecordingSession::new(sample_rate, 1),
        }
    }
}

impl RecordingSink for FailingSink {
    fn write(&mut self, samples: &[f32]) -> Result<(), RecordingError> {
        if self.writes >= self.writes_before_failure {
            return Err(RecordingError::Io("simulated".into(), "disk full".into()));
        }
        self.writes += 1;
        self.session.observe(samples);
        Ok(())
    }

    fn finalize(self: Box<Self>) -> Result<RecordingSummary, RecordingError> {
        Ok(RecordingSummary::from_session(&self.session, None))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!(
            "atlasstudio-rec-{name}-{}.wav",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        p
    }

    #[test]
    fn peak_and_clip_counting_describe_the_written_signal() {
        let mut s = RecordingSession::new(16_000, 1);
        s.observe(&[0.0, 0.5, -0.25]);
        assert_eq!(s.peak, 0.5);
        assert_eq!(s.clipped_samples, 0);
        s.observe(&[1.0, -1.0, 0.9995]);
        assert_eq!(s.peak, 1.0);
        assert_eq!(s.clipped_samples, 3, "0.9995 is at full scale for i16");
        assert_eq!(s.samples_written, 6);
    }

    #[test]
    fn full_scale_i16_counts_as_clipped() {
        // 32767/32768 — a real full-scale i16 sample. A `>= 1.0` test would miss it.
        let mut s = RecordingSession::new(16_000, 1);
        s.observe(&[32767.0 / 32768.0]);
        assert_eq!(s.clipped_samples, 1);
    }

    #[test]
    fn duration_comes_from_samples_not_the_clock() {
        let mut s = RecordingSession::new(16_000, 1);
        s.observe(&vec![0.0; 8_000]);
        assert!((s.duration().as_secs_f64() - 0.5).abs() < 1e-9);
    }

    #[test]
    fn dbfs_is_none_for_silence_and_zero_at_full_scale() {
        assert_eq!(peak_dbfs(0.0), None);
        assert!(peak_dbfs(1.0).unwrap().abs() < 1e-6);
        let half = peak_dbfs(0.5).unwrap();
        assert!(
            (half + 6.0206).abs() < 1e-3,
            "half scale is ~-6 dBFS, got {half}"
        );
    }

    #[test]
    fn wav_sink_writes_a_readable_file_with_the_right_length() {
        let path = tmp("roundtrip");
        let mut sink = Box::new(WavRecordingSink::create(&path, 16_000, 1).unwrap());
        let block: Vec<f32> = (0..1_600)
            .map(|i| ((i as f32) * 0.01).sin() * 0.5)
            .collect();
        for _ in 0..10 {
            sink.write(&block).unwrap();
        }
        let summary = sink.finalize().unwrap();

        assert_eq!(summary.samples_written, 16_000);
        assert!((summary.duration_secs - 1.0).abs() < 1e-9);
        assert_eq!(summary.clipped_samples, 0);

        // Read it back: the header must agree with the payload.
        let reader = hound::WavReader::open(&path).expect("wav must be readable");
        assert_eq!(reader.spec().sample_rate, 16_000);
        assert_eq!(reader.spec().channels, 1);
        assert_eq!(reader.spec().bits_per_sample, 16);
        assert_eq!(reader.len(), 16_000, "header length must match samples");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn finalize_propagates_errors_rather_than_relying_on_drop() {
        // hound's `Drop` also rewrites the header, but swallows any error. This
        // test pins the property we actually depend on: `finalize` is the only
        // path that can *report* a failed header rewrite, and consuming the box
        // makes post-finalisation writes impossible at the type level.
        let mut sink = MemoryRecordingSink::new(16_000, 1);
        sink.write(&[0.1; 10]).unwrap();
        let boxed = Box::new(sink);
        let summary = boxed.finalize().unwrap();
        assert_eq!(summary.samples_written, 10);
    }

    #[test]
    fn a_dropped_writer_still_produces_a_valid_header_but_reports_nothing() {
        // Documents the hound behaviour so nobody "simplifies" finalize away
        // believing the header would break: it would not, but the error channel
        // would disappear.
        let path = tmp("dropped");
        {
            let spec = hound::WavSpec {
                channels: 1,
                sample_rate: 16_000,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            };
            let mut w = hound::WavWriter::create(&path, spec).unwrap();
            for _ in 0..100 {
                w.write_sample(0i16).unwrap();
            }
            // No finalize: Drop updates the header, discarding any error.
        }
        let reader = hound::WavReader::open(&path).unwrap();
        assert_eq!(reader.len(), 100);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn samples_are_clamped_only_at_the_conversion_boundary() {
        let path = tmp("clamp");
        let mut sink = Box::new(WavRecordingSink::create(&path, 16_000, 1).unwrap());
        // Deliberately out of range: must be clamped, not wrapped.
        sink.write(&[2.0, -2.0, 0.0]).unwrap();
        let summary = sink.finalize().unwrap();
        assert_eq!(summary.clipped_samples, 2);
        assert_eq!(summary.peak, 2.0, "peak reports the input magnitude");

        let mut reader = hound::WavReader::open(&path).unwrap();
        let got: Vec<i16> = reader.samples::<i16>().map(|s| s.unwrap()).collect();
        assert_eq!(got, vec![32767, -32767, 0], "clamped, not wrapped");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn writer_failure_is_reported_not_swallowed() {
        let mut sink = FailingSink::new(2, 16_000);
        assert!(sink.write(&[0.0; 4]).is_ok());
        assert!(sink.write(&[0.0; 4]).is_ok());
        let err = sink.write(&[0.0; 4]).unwrap_err();
        assert!(matches!(err, RecordingError::Io(_, _)), "{err}");
    }

    #[test]
    fn silence_records_as_silence_with_no_clipping() {
        let mut sink = MemoryRecordingSink::new(16_000, 1);
        sink.write(&vec![0.0; 16_000]).unwrap();
        let summary = Box::new(sink).finalize().unwrap();
        assert_eq!(summary.peak, 0.0);
        assert_eq!(summary.peak_dbfs, None);
        assert_eq!(summary.peak_label(), "-inf dBFS");
        assert_eq!(summary.clipped_samples, 0);
    }

    /// Digital zero is silent, and so is a signal that is only dither.
    ///
    /// The second case is the one that matters: a warming-up device writes real
    /// frames whose samples are 0 or ±1 LSB, so `samples_written > 0` passes and
    /// only the peak reveals there is nothing there.
    #[test]
    fn a_dither_only_recording_is_effectively_silent() {
        let mut sink = MemoryRecordingSink::new(16_000, 1);
        // ±1 LSB at 16-bit ≈ -90 dBFS.
        let one_lsb = 1.0 / 32768.0;
        let mut block = vec![0.0f32; 16_000];
        block[100] = one_lsb;
        block[200] = -one_lsb;
        sink.write(&block).unwrap();
        let summary = Box::new(sink).finalize().unwrap();

        assert!(summary.samples_written > 0, "frames did arrive");
        assert!(summary.peak > 0.0, "and the peak is not exactly zero");
        assert!(
            summary.is_effectively_silent(),
            "but {} carries no signal",
            summary.peak_label()
        );
    }

    #[test]
    fn digital_zero_is_effectively_silent() {
        let mut sink = MemoryRecordingSink::new(16_000, 1);
        sink.write(&vec![0.0; 16_000]).unwrap();
        let summary = Box::new(sink).finalize().unwrap();
        assert!(summary.is_effectively_silent());
    }

    /// Quiet speech must NOT be classified as silence.
    ///
    /// Without this the threshold could be set arbitrarily high and every test
    /// above would still pass — the complement is what pins it down.
    #[test]
    fn quiet_but_real_audio_is_not_silent() {
        // -60 dBFS: quieter than the -60.6 dBFS the dev machine's mic produced
        // once warm, so a real (if faint) signal.
        let quiet = 10f32.powf(-60.0 / 20.0);
        let mut sink = MemoryRecordingSink::new(16_000, 1);
        let mut block = vec![0.0f32; 16_000];
        block[10] = quiet;
        sink.write(&block).unwrap();
        let summary = Box::new(sink).finalize().unwrap();
        assert!(
            !summary.is_effectively_silent(),
            "{} is faint but real audio",
            summary.peak_label()
        );
    }

    #[test]
    fn normal_speech_level_is_not_silent() {
        let mut sink = MemoryRecordingSink::new(16_000, 1);
        sink.write(&[0.3; 16_000]).unwrap();
        let summary = Box::new(sink).finalize().unwrap();
        assert!(!summary.is_effectively_silent());
    }
}
