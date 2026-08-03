//! The recording drain loop shared by the CLI and the desktop mic test
//! (TODOs 66, 67).
//!
//! ```text
//! CPAL callback ──push──▶ bounded ring ──pop──▶ drain loop ──▶ gain ──▶ sink
//!   (realtime)                                  (this module, worker thread)
//! ```
//!
//! The loop is written against the ring buffer's consumer half and an error
//! receiver, **not** against CPAL, so every failure path — device disconnect,
//! writer failure, cancellation, silence — is testable without a microphone.
//! [`record_from_device`] is the thin wrapper that opens the one existing capture
//! stream and runs this loop.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ringbuf::traits::Consumer;
use ringbuf::HeapCons;

use crate::capture::CaptureError;
use crate::gain::{GainMode, InputGain};
use crate::record::{RecordingError, RecordingSink, RecordingSummary};
use crate::ring::AudioRingBuffer;

/// How the drain loop should behave.
#[derive(Debug, Clone)]
pub struct RecordingOptions {
    /// Stop after this much audio has been written. `None` records until
    /// cancelled — used by the desktop "record again" flow.
    pub duration: Option<Duration>,
    pub gain: GainMode,
    /// Poll interval when the ring is empty.
    pub idle_sleep: Duration,
    /// Fail with [`RecordingError::NoAudio`] if nothing arrives within this
    /// window. Catches a device that opens but never delivers frames.
    pub silence_timeout: Option<Duration>,
}

impl Default for RecordingOptions {
    fn default() -> Self {
        Self {
            duration: None,
            gain: GainMode::Neutral,
            idle_sleep: Duration::from_millis(5),
            silence_timeout: Some(Duration::from_secs(5)),
        }
    }
}

impl RecordingOptions {
    pub fn for_duration(duration: Duration) -> Self {
        Self {
            duration: Some(duration),
            ..Default::default()
        }
    }
}

/// Progress callback: `(samples_written, peak_so_far)`.
///
/// Called from the worker thread between blocks, never from the audio callback.
pub type ProgressFn<'a> = &'a mut dyn FnMut(u64, f32);

fn no_progress() -> impl FnMut(u64, f32) {
    |_, _| {}
}

/// Drain `consumer` into `sink` until the duration elapses, the ring closes, or
/// cancellation is requested.
///
/// Samples are counted from what the sink accepted, so the reported duration is
/// the file's real length rather than wall-clock time.
pub fn drain_to_sink(
    consumer: &mut HeapCons<f32>,
    err_rx: Option<&Receiver<CaptureError>>,
    mut sink: Box<dyn RecordingSink>,
    sample_rate: u32,
    options: &RecordingOptions,
    cancel: &AtomicBool,
    progress: ProgressFn<'_>,
) -> Result<RecordingSummary, RecordingError> {
    let target_samples = options
        .duration
        .map(|d| (d.as_secs_f64() * sample_rate as f64).round() as u64);
    let gain = InputGain::new(options.gain);

    let mut buf = vec![0.0f32; 4_096];
    let mut written: u64 = 0;
    let mut peak = 0.0f32;
    let started = Instant::now();
    let mut last_audio = Instant::now();

    loop {
        if cancel.load(Ordering::SeqCst) {
            // Cancellation discards the recording: finalise nothing, delete
            // nothing here (the caller owns the path), just report.
            return Err(RecordingError::Cancelled);
        }

        // A device unplugged mid-recording surfaces here, not as silence.
        if let Some(rx) = err_rx {
            match rx.try_recv() {
                Ok(e) => return Err(RecordingError::Capture(e.to_string())),
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {}
            }
        }

        let n = consumer.pop_slice(&mut buf);
        if n == 0 {
            if let Some(timeout) = options.silence_timeout {
                if written == 0 && last_audio.elapsed() >= timeout {
                    return Err(RecordingError::NoAudio);
                }
            }
            if let Some(target) = target_samples {
                // Guard against a stalled device holding the loop open forever:
                // allow at most 2x the requested duration in wall time.
                if started.elapsed()
                    > options.duration.unwrap_or_default() * 2 + Duration::from_secs(1)
                {
                    if written == 0 {
                        return Err(RecordingError::NoAudio);
                    }
                    let _ = target;
                    break;
                }
            }
            std::thread::sleep(options.idle_sleep);
            continue;
        }
        last_audio = Instant::now();

        // Trim the final block so the file is exactly the requested length
        // instead of one ring-read too long.
        let mut take = n;
        if let Some(target) = target_samples {
            let remaining = target.saturating_sub(written) as usize;
            take = take.min(remaining);
            if take == 0 {
                break;
            }
        }

        let block = &mut buf[..take];
        let report = gain.apply(block);
        if report.output_peak > peak {
            peak = report.output_peak;
        }
        sink.write(block)?;
        written += take as u64;
        progress(written, peak);

        if let Some(target) = target_samples {
            if written >= target {
                break;
            }
        }
    }

    if written == 0 {
        return Err(RecordingError::NoAudio);
    }
    sink.finalize()
}

/// Convenience wrapper: open the default (or named) input device and record.
///
/// Uses [`crate::capture::open_capture_stream`] — the crate's single CPAL
/// callback — and drains on this thread.
pub fn record_from_device(
    device_name: Option<&str>,
    sink_factory: impl FnOnce(u32) -> Result<Box<dyn RecordingSink>, RecordingError>,
    options: &RecordingOptions,
    cancel: &AtomicBool,
    progress: ProgressFn<'_>,
) -> Result<(RecordingSummary, u32), RecordingError> {
    // Ring sized for ~2 s at 48 kHz so a slow disk cannot drop frames.
    let ring = AudioRingBuffer::new(48_000 * 2);
    let (producer, mut consumer) = ring.into_parts();
    let (stream, err_rx, sample_rate) = crate::capture::open_capture_stream(device_name, producer)
        .map_err(|e| RecordingError::Capture(e.to_string()))?;

    let sink = sink_factory(sample_rate)?;
    let result = drain_to_sink(
        &mut consumer,
        Some(&err_rx),
        sink,
        sample_rate,
        options,
        cancel,
        progress,
    );
    // Drop the stream before returning so the device is released even on error.
    drop(stream);
    result.map(|s| (s, sample_rate))
}

/// Same as [`drain_to_sink`] with no progress reporting.
pub fn drain_quiet(
    consumer: &mut HeapCons<f32>,
    err_rx: Option<&Receiver<CaptureError>>,
    sink: Box<dyn RecordingSink>,
    sample_rate: u32,
    options: &RecordingOptions,
    cancel: &AtomicBool,
) -> Result<RecordingSummary, RecordingError> {
    let mut p = no_progress();
    drain_to_sink(consumer, err_rx, sink, sample_rate, options, cancel, &mut p)
}

/// Shared cancel flag for UI-driven recordings.
pub fn cancel_flag() -> Arc<AtomicBool> {
    Arc::new(AtomicBool::new(false))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::{FailingSink, MemoryRecordingSink};
    use ringbuf::traits::Producer;
    use std::sync::mpsc::channel;

    fn opts(duration_secs: f64) -> RecordingOptions {
        RecordingOptions {
            duration: Some(Duration::from_secs_f64(duration_secs)),
            gain: GainMode::Neutral,
            idle_sleep: Duration::from_millis(1),
            silence_timeout: Some(Duration::from_millis(200)),
        }
    }

    /// Fill a ring with a ramp and drain it, so sample identity is checkable.
    fn ring_with(samples: &[f32]) -> (HeapCons<f32>, usize) {
        let ring = AudioRingBuffer::new(samples.len().max(16) * 2);
        let (mut producer, consumer) = ring.into_parts();
        let pushed = producer.push_slice(samples);
        (consumer, pushed)
    }

    #[test]
    fn records_exactly_the_requested_duration() {
        let input: Vec<f32> = (0..32_000).map(|i| (i as f32 / 32_000.0) * 0.5).collect();
        let (mut consumer, pushed) = ring_with(&input);
        assert_eq!(pushed, input.len());

        let sink = Box::new(MemoryRecordingSink::new(16_000, 1));
        let summary = drain_quiet(
            &mut consumer,
            None,
            sink,
            16_000,
            &opts(1.0),
            &AtomicBool::new(false),
        )
        .unwrap();

        // 1.0 s at 16 kHz is 16,000 samples, not the 32,000 available.
        assert_eq!(summary.samples_written, 16_000);
        assert!((summary.duration_secs - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_device_error_becomes_an_actionable_capture_error() {
        let (mut consumer, _) = ring_with(&[0.1; 1_000]);
        let (tx, rx) = channel();
        tx.send(CaptureError::Cpal("device disconnected".into()))
            .unwrap();

        let sink = Box::new(MemoryRecordingSink::new(16_000, 1));
        let err = drain_quiet(
            &mut consumer,
            Some(&rx),
            sink,
            16_000,
            &opts(1.0),
            &AtomicBool::new(false),
        )
        .unwrap_err();

        match err {
            RecordingError::Capture(msg) => {
                assert!(msg.contains("device disconnected"), "{msg}");
            }
            other => panic!("expected a capture error, got {other}"),
        }
    }

    #[test]
    fn cancellation_returns_cancelled_and_writes_nothing_further() {
        let (mut consumer, _) = ring_with(&[0.1; 16_000]);
        let sink = Box::new(MemoryRecordingSink::new(16_000, 1));
        let cancel = AtomicBool::new(true);
        let err = drain_quiet(&mut consumer, None, sink, 16_000, &opts(1.0), &cancel).unwrap_err();
        assert!(matches!(err, RecordingError::Cancelled), "{err}");
    }

    #[test]
    fn a_silent_device_fails_instead_of_writing_an_empty_file() {
        // Empty ring, nothing ever pushed: the old stub wrote a silent WAV here.
        let ring = AudioRingBuffer::new(1_024);
        let (_producer, mut consumer) = ring.into_parts();
        let sink = Box::new(MemoryRecordingSink::new(16_000, 1));
        let err = drain_quiet(
            &mut consumer,
            None,
            sink,
            16_000,
            &opts(0.5),
            &AtomicBool::new(false),
        )
        .unwrap_err();
        assert!(matches!(err, RecordingError::NoAudio), "{err}");
    }

    #[test]
    fn writer_failure_aborts_the_recording() {
        let (mut consumer, _) = ring_with(&[0.2; 16_000]);
        // Fails on the first write.
        let sink = Box::new(FailingSink::new(0, 16_000));
        let err = drain_quiet(
            &mut consumer,
            None,
            sink,
            16_000,
            &opts(1.0),
            &AtomicBool::new(false),
        )
        .unwrap_err();
        assert!(matches!(err, RecordingError::Io(_, _)), "{err}");
    }

    #[test]
    fn gain_is_applied_on_the_worker_thread_and_reported_in_the_peak() {
        let (mut consumer, _) = ring_with(&[0.1; 16_000]);
        let mut options = opts(1.0);
        options.gain = GainMode::Manual(2.0);
        let sink = Box::new(MemoryRecordingSink::new(16_000, 1));
        let summary = drain_quiet(
            &mut consumer,
            None,
            sink,
            16_000,
            &options,
            &AtomicBool::new(false),
        )
        .unwrap();
        assert!(
            (summary.peak - 0.2).abs() < 1e-6,
            "peak should reflect post-gain signal, got {}",
            summary.peak
        );
    }

    #[test]
    fn neutral_gain_leaves_the_peak_unchanged() {
        let (mut consumer, _) = ring_with(&[0.1; 16_000]);
        let sink = Box::new(MemoryRecordingSink::new(16_000, 1));
        let summary = drain_quiet(
            &mut consumer,
            None,
            sink,
            16_000,
            &opts(1.0),
            &AtomicBool::new(false),
        )
        .unwrap();
        assert!((summary.peak - 0.1).abs() < 1e-6, "{}", summary.peak);
    }

    #[test]
    fn progress_is_monotonic_and_ends_at_the_sample_count() {
        let (mut consumer, _) = ring_with(&[0.3; 32_000]);
        let sink = Box::new(MemoryRecordingSink::new(16_000, 1));
        let mut seen: Vec<u64> = Vec::new();
        let mut progress = |written: u64, _peak: f32| seen.push(written);
        let summary = drain_to_sink(
            &mut consumer,
            None,
            sink,
            16_000,
            &opts(1.0),
            &AtomicBool::new(false),
            &mut progress,
        )
        .unwrap();
        assert!(!seen.is_empty(), "progress must be reported");
        assert!(seen.windows(2).all(|w| w[1] > w[0]), "{seen:?}");
        assert_eq!(*seen.last().unwrap(), summary.samples_written);
    }

    #[test]
    fn clipped_input_is_counted_not_hidden() {
        let mut input = vec![0.2f32; 16_000];
        input[10] = 1.0;
        input[20] = -1.0;
        let (mut consumer, _) = ring_with(&input);
        let sink = Box::new(MemoryRecordingSink::new(16_000, 1));
        let summary = drain_quiet(
            &mut consumer,
            None,
            sink,
            16_000,
            &opts(1.0),
            &AtomicBool::new(false),
        )
        .unwrap();
        assert_eq!(summary.clipped_samples, 2);
        assert_eq!(summary.peak, 1.0);
    }
}
