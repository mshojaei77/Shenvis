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

/// The rate everything downstream expects: Shenava, Silero, and the goldens.
pub const TARGET_RATE: u32 = 16_000;

/// Amplitude above which `wait_for_audio` considers a frame to carry signal.
///
/// Two LSBs at 16-bit (≈ -84 dBFS). Above digital zero and single-bit dither, far
/// below anything audible, so a warming-up device does not arm the recorder and
/// the faintest real sound does.
const WAIT_ARM_LEVEL: f32 = 2.0 / 32768.0;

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
    /// Resample to 16 kHz before writing.
    ///
    /// On by default: the ASR path, the golden fixtures and Silero all require
    /// 16 kHz mono, and a device recording at its native 48 kHz produces a file
    /// `atlasstudio transcribe` correctly refuses. Set false to keep device rate.
    pub resample_to_16k: bool,
    /// Discard leading silence, and don't start the duration clock until real
    /// audio arrives. `None` (the default) records from the first frame.
    ///
    /// Some devices deliver frames of exact zeros for a long time after a capture
    /// stream opens — a Realtek array on the dev machine takes ~20 s. A fixed
    /// five-second recording on such a device captures nothing but zeros, so this
    /// arms on first signal instead and gives up after the timeout.
    ///
    /// The cost is latency the caller must show: waiting 20 s with no UI feedback
    /// looks like a hang, which is why this is opt-in rather than the default.
    pub wait_for_audio: Option<Duration>,
}

impl Default for RecordingOptions {
    fn default() -> Self {
        Self {
            duration: None,
            gain: GainMode::Neutral,
            idle_sleep: Duration::from_millis(5),
            silence_timeout: Some(Duration::from_secs(5)),
            resample_to_16k: true,
            wait_for_audio: None,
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

/// Shared runtime controls for a recording in flight (TODO 67).
///
/// [`RecordingOptions`] is configuration fixed before the loop starts; these two
/// flags are flipped by another thread *during* it. Pause is its own flag rather
/// than cancel-and-restart because restarting discards the audio already
/// written — keeping it is the point.
#[derive(Debug, Clone, Default)]
pub struct RecordingControl {
    cancel: Arc<AtomicBool>,
    pause: Arc<AtomicBool>,
}

impl RecordingControl {
    pub fn new() -> Self {
        Self::default()
    }

    /// Stop and discard. Terminal: a cancelled recording cannot be resumed.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }

    /// Stop consuming the ring without ending the recording.
    pub fn pause(&self) {
        self.set_paused(true);
    }

    pub fn resume(&self) {
        self.set_paused(false);
    }

    pub fn set_paused(&self, paused: bool) {
        self.pause.store(paused, Ordering::SeqCst);
    }

    pub fn is_paused(&self) -> bool {
        self.pause.load(Ordering::SeqCst)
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
/// The two cancellation sources the drain loop honours.
///
/// One parameter rather than two, because the loop already takes seven and
/// clippy is right that an eighth is where a signature stops being readable.
struct Controls<'a> {
    control: &'a RecordingControl,
    /// The pre-`RecordingControl` flag, still used by the CLI and mic test.
    external_cancel: Option<&'a AtomicBool>,
}

impl Controls<'_> {
    fn is_cancelled(&self) -> bool {
        self.control.is_cancelled()
            || self
                .external_cancel
                .is_some_and(|c| c.load(Ordering::SeqCst))
    }

    fn is_paused(&self) -> bool {
        self.control.is_paused()
    }
}

/// Drain `consumer` into `sink` until the duration elapses, the ring closes, or
/// cancellation is requested.
///
/// Samples are counted from what the sink accepted, so the reported duration is
/// the file's real length rather than wall-clock time.
pub fn drain_to_sink(
    consumer: &mut HeapCons<f32>,
    err_rx: Option<&Receiver<CaptureError>>,
    sink: Box<dyn RecordingSink>,
    sample_rate: u32,
    options: &RecordingOptions,
    cancel: &AtomicBool,
    progress: ProgressFn<'_>,
) -> Result<RecordingSummary, RecordingError> {
    let control = RecordingControl::new();
    drain_inner(
        consumer,
        err_rx,
        sink,
        sample_rate,
        options,
        &Controls {
            control: &control,
            external_cancel: Some(cancel),
        },
        progress,
    )
}

/// Drain with pause/resume as well as cancellation (TODO 67).
pub fn drain_controlled(
    consumer: &mut HeapCons<f32>,
    err_rx: Option<&Receiver<CaptureError>>,
    sink: Box<dyn RecordingSink>,
    sample_rate: u32,
    options: &RecordingOptions,
    control: &RecordingControl,
    progress: ProgressFn<'_>,
) -> Result<RecordingSummary, RecordingError> {
    drain_inner(
        consumer,
        err_rx,
        sink,
        sample_rate,
        options,
        &Controls {
            control,
            external_cancel: None,
        },
        progress,
    )
}

fn drain_inner(
    consumer: &mut HeapCons<f32>,
    err_rx: Option<&Receiver<CaptureError>>,
    mut sink: Box<dyn RecordingSink>,
    sample_rate: u32,
    options: &RecordingOptions,
    controls: &Controls<'_>,
    progress: ProgressFn<'_>,
) -> Result<RecordingSummary, RecordingError> {
    // When resampling, the target count is in *output* frames, so the written
    // file lasts what the user asked for regardless of the device's native rate.
    let resample = options.resample_to_16k && sample_rate != TARGET_RATE;
    let output_rate = if resample { TARGET_RATE } else { sample_rate };
    let target_samples = options
        .duration
        .map(|d| (d.as_secs_f64() * output_rate as f64).round() as u64);
    let gain = InputGain::new(options.gain);

    // Fixed input chunk for the resampler: 20 ms at the device rate.
    let chunk = (sample_rate as usize / 50).max(1);
    let mut resampler = if resample {
        Some(
            crate::resample::Resampler16k::new(sample_rate as usize, chunk)
                .map_err(RecordingError::Capture)?,
        )
    } else {
        None
    };
    let mut pending: Vec<f32> = Vec::with_capacity(chunk * 2);

    let mut buf = vec![0.0f32; 4_096];
    let mut written: u64 = 0;
    let mut peak = 0.0f32;
    let started = Instant::now();
    let mut last_audio = Instant::now();
    // Time spent deliberately paused, excluded from the stall guard below.
    let mut paused_for = Duration::ZERO;
    // While armed, frames are read and discarded until one carries signal. The
    // duration clock and the stall guard only begin once this clears.
    let mut waiting_for_audio = options.wait_for_audio.is_some();
    let mut waited_for = Duration::ZERO;

    loop {
        if controls.is_cancelled() {
            // Cancellation discards the recording: finalise nothing, delete
            // nothing here (the caller owns the path), just report.
            return Err(RecordingError::Cancelled);
        }

        // Paused: keep the stream open and the file intact, but stop consuming.
        // The ring keeps overwriting its oldest frames, which is what "pause"
        // means for live input — the audio during the pause is not wanted.
        //
        // `continue` happens before the silence-timeout and stall checks below,
        // so neither can fire *while* paused. `paused_for` is what keeps them
        // honest **after** a resume: the stall guard measures wall time from
        // `started`, and without subtracting the pause a long pause would make it
        // fire immediately on resume and truncate the recording.
        if controls.is_paused() {
            paused_for += options.idle_sleep;
            std::thread::sleep(options.idle_sleep);
            continue;
        }

        // A device unplugged mid-recording surfaces here, not as silence.
        if let Some(rx) = err_rx {
            match rx.try_recv() {
                Ok(e) => return Err(RecordingError::Capture(e.to_string())),
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {}
            }
        }

        let mut n = consumer.pop_slice(&mut buf);

        // Armed: drop frames until one carries signal, so the duration clock
        // starts at the first real audio rather than at stream open.
        if waiting_for_audio {
            let timeout = options.wait_for_audio.unwrap_or_default();
            match buf[..n].iter().position(|s| s.abs() > WAIT_ARM_LEVEL) {
                Some(first) => {
                    waiting_for_audio = false;
                    last_audio = Instant::now();
                    // Trim *within* the arming block too. Scanning the block for
                    // signal but writing it from index 0 would keep the leading
                    // zeros, which for a short target duration is the whole file.
                    buf.copy_within(first..n, 0);
                    n -= first;
                }
                None => {
                    if waited_for >= timeout {
                        // Nothing ever arrived. Distinct from a device that
                        // delivered no frames at all, but the caller sees the same
                        // error: there is no audio to record.
                        return Err(RecordingError::NoAudio);
                    }
                    waited_for += options.idle_sleep;
                    std::thread::sleep(options.idle_sleep);
                    continue;
                }
            }
        }

        if n == 0 {
            if let Some(timeout) = options.silence_timeout {
                if written == 0 && last_audio.elapsed() >= timeout {
                    return Err(RecordingError::NoAudio);
                }
            }
            if options.duration.is_some() {
                // Guard against a stalled device holding the loop open forever:
                // allow at most 2x the requested duration in wall time, plus any
                // time the user paused or we spent armed waiting for first audio.
                // Both are deliberate holds, not a stall.
                if started
                    .elapsed()
                    .saturating_sub(paused_for)
                    .saturating_sub(waited_for)
                    > options.duration.unwrap_or_default() * 2 + Duration::from_secs(1)
                {
                    if written == 0 {
                        return Err(RecordingError::NoAudio);
                    }
                    break;
                }
            }
            std::thread::sleep(options.idle_sleep);
            continue;
        }
        last_audio = Instant::now();

        // Resample in fixed chunks when the device rate is not 16 kHz.
        let mut blocks: Vec<Vec<f32>> = Vec::new();
        if let Some(rs) = resampler.as_mut() {
            pending.extend_from_slice(&buf[..n]);
            while pending.len() >= chunk {
                let input: Vec<f32> = pending.drain(..chunk).collect();
                blocks.push(rs.process(&input).map_err(RecordingError::Capture)?);
            }
        } else {
            blocks.push(buf[..n].to_vec());
        }

        let mut reached_target = false;
        for mut block in blocks {
            // Trim the final block so the file is exactly the requested length
            // instead of one ring-read too long.
            if let Some(target) = target_samples {
                let remaining = target.saturating_sub(written) as usize;
                block.truncate(remaining);
                if block.is_empty() {
                    reached_target = true;
                    break;
                }
            }
            let report = gain.apply(&mut block);
            if report.output_peak > peak {
                peak = report.output_peak;
            }
            sink.write(&block)?;
            written += block.len() as u64;
            progress(written, peak);
        }

        if reached_target {
            break;
        }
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
) -> Result<(RecordingSummary, u32, crate::capture::OpenedDevice), RecordingError> {
    // Ring sized for ~2 s at 48 kHz so a slow disk cannot drop frames.
    let ring = AudioRingBuffer::new(48_000 * 2);
    let (producer, mut consumer) = ring.into_parts();
    // Fall back to the default input when the saved device is absent, rather than
    // refusing to record at all.
    let (stream, err_rx, sample_rate, opened) =
        crate::capture::open_capture_stream_with_fallback(device_name, producer)
            .map_err(|e| RecordingError::Capture(e.to_string()))?;

    // The sink is built for the *output* rate, which is 16 kHz whenever
    // resampling is on — writing the device rate into the WAV header while
    // feeding it resampled audio is how you get a file that plays at the wrong
    // speed.
    let output_rate = if options.resample_to_16k && sample_rate != TARGET_RATE {
        TARGET_RATE
    } else {
        sample_rate
    };
    let sink = sink_factory(output_rate)?;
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
    result.map(|s| (s, output_rate, opened))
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

    /// Options for a 16 kHz source, so resampling is a no-op and the tests
    /// assert on exact sample counts.
    fn opts(duration_secs: f64) -> RecordingOptions {
        RecordingOptions {
            duration: Some(Duration::from_secs_f64(duration_secs)),
            gain: GainMode::Neutral,
            idle_sleep: Duration::from_millis(1),
            silence_timeout: Some(Duration::from_millis(200)),
            resample_to_16k: true,
            wait_for_audio: None,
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

    /// A 48 kHz device must produce a 16 kHz file of the requested duration.
    ///
    /// This is the bug the live mic run exposed: without resampling the CLI wrote
    /// a 48 kHz WAV that `atlasstudio transcribe` correctly refused with
    /// "need 16 kHz mono, got 1 ch @ 48000 Hz" — a recorder whose output the ASR
    /// path cannot consume.
    #[test]
    fn a_48khz_device_is_resampled_to_16khz_with_the_right_duration() {
        // 2 s of 48 kHz audio.
        let input: Vec<f32> = (0..96_000)
            .map(|i| ((i as f32 / 48_000.0) * 440.0 * std::f32::consts::TAU).sin() * 0.3)
            .collect();
        let (mut consumer, _) = ring_with(&input);

        let mut options = opts(1.0);
        options.silence_timeout = Some(Duration::from_millis(500));
        let sink = Box::new(MemoryRecordingSink::new(TARGET_RATE, 1));
        let summary = drain_quiet(
            &mut consumer,
            None,
            sink,
            48_000,
            &options,
            &AtomicBool::new(false),
        )
        .unwrap();

        // 1 s at the *output* rate, not 1 s of 48 kHz frames.
        assert_eq!(summary.samples_written, 16_000);
        assert!((summary.duration_secs - 1.0).abs() < 1e-9);
        // Signal survived: a real tone, not silence.
        assert!(summary.peak > 0.2, "peak {}", summary.peak);
    }

    #[test]
    fn resampling_can_be_disabled_to_keep_the_device_rate() {
        let input: Vec<f32> = vec![0.1; 96_000];
        let (mut consumer, _) = ring_with(&input);
        let mut options = opts(1.0);
        options.resample_to_16k = false;
        let sink = Box::new(MemoryRecordingSink::new(48_000, 1));
        let summary = drain_quiet(
            &mut consumer,
            None,
            sink,
            48_000,
            &options,
            &AtomicBool::new(false),
        )
        .unwrap();
        // 1 s at 48 kHz.
        assert_eq!(summary.samples_written, 48_000);
    }

    #[test]
    fn a_16khz_device_is_not_resampled() {
        // Identity check: a 16 kHz source must pass through untouched, so the
        // resampler is not silently applied at a 1:1 ratio.
        let input: Vec<f32> = (0..32_000).map(|i| (i % 100) as f32 / 1000.0).collect();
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
        assert_eq!(summary.samples_written, 16_000);
        assert_eq!(summary.sample_rate, 16_000);
    }

    // ---- pause / resume / cancel via RecordingControl (TODO 67) ----

    /// Pause must not end the recording, and must not be mistaken for a stalled
    /// or silent device.
    ///
    /// The pause here is deliberately longer than BOTH guards it has to survive:
    /// the 200 ms silence timeout and the `duration * 2 + 1 s` stall guard (1.2 s
    /// at `opts(0.1)`). A shorter pause passes even with the protections removed,
    /// which is exactly what mutation-testing an earlier 120 ms version exposed.
    #[test]
    fn pausing_holds_the_recording_open_without_writing() {
        use std::sync::mpsc::sync_channel;

        let ring = AudioRingBuffer::new(64_000);
        let (mut producer, mut consumer) = ring.into_parts();

        let control = RecordingControl::new();
        control.pause();

        let (tx, rx) = sync_channel::<u64>(64);
        let ctl = control.clone();
        let handle = std::thread::spawn(move || {
            let sink = Box::new(MemoryRecordingSink::new(16_000, 1));
            let mut progress = move |written: u64, _peak: f32| {
                let _ = tx.try_send(written);
            };
            drain_controlled(
                &mut consumer,
                None,
                sink,
                16_000,
                &opts(0.1),
                &ctl,
                &mut progress,
            )
        });

        // Hold the pause past both the silence timeout (200 ms) and the stall
        // guard (1.2 s). Audio is available the whole time and must not be taken.
        producer.push_slice(&[0.25; 1_600]);
        std::thread::sleep(Duration::from_millis(1_400));
        assert!(
            rx.try_recv().is_err(),
            "a paused recording must not write samples"
        );
        assert!(control.is_paused());

        // Resume: the recording completes normally rather than having died.
        producer.push_slice(&[0.25; 1_600]);
        control.resume();
        let summary = handle
            .join()
            .unwrap()
            .expect("a paused recording must survive both guards and finish");
        assert_eq!(summary.samples_written, 1_600, "0.1 s at 16 kHz");
        assert!(summary.peak > 0.2, "peak {}", summary.peak);
    }

    /// A long pause must not truncate the recording once resumed.
    ///
    /// This is the `paused_for` subtraction under test: the stall guard measures
    /// wall time from `started`, so a pause longer than `duration * 2 + 1 s`
    /// would trip it the instant the loop resumes and cut the file short. Removing
    /// `paused_for += ...` makes this test fail with 800 of 1,600 samples.
    #[test]
    fn a_long_pause_does_not_truncate_the_resumed_recording() {
        let ring = AudioRingBuffer::new(64_000);
        let (mut producer, mut consumer) = ring.into_parts();

        let control = RecordingControl::new();
        control.pause();
        // Only half the audio up front, so the loop MUST keep running after the
        // pause to reach the target — a truncating stall guard is then visible.
        producer.push_slice(&[0.25; 800]);

        let ctl = control.clone();
        let handle = std::thread::spawn(move || {
            let sink = Box::new(MemoryRecordingSink::new(16_000, 1));
            drain_controlled(
                &mut consumer,
                None,
                sink,
                16_000,
                &opts(0.1), // stall guard = 0.1 s * 2 + 1 s = 1.2 s
                &ctl,
                &mut no_progress(),
            )
        });

        // Pause for longer than the stall guard.
        std::thread::sleep(Duration::from_millis(1_500));
        control.resume();
        // Feed the rest only after resuming, so the loop has to survive.
        std::thread::sleep(Duration::from_millis(20));
        producer.push_slice(&[0.25; 800]);

        let summary = handle
            .join()
            .unwrap()
            .expect("a long pause must not kill the recording");
        assert_eq!(
            summary.samples_written, 1_600,
            "the full 0.1 s must be written; a truncated file means the stall \
             guard counted the pause"
        );
    }

    /// A device that starts silent must not burn the recording on its warm-up.
    ///
    /// The dev machine's Realtek array emits ~20 s of exact zeros after a capture
    /// stream opens, so a fixed five-second recording captures nothing but zeros.
    /// Armed with `wait_for_audio`, the clock starts at the first real frame:
    /// the leading zeros are discarded and the file is still a full 0.1 s.
    #[test]
    fn wait_for_audio_discards_a_silent_warm_up() {
        let ring = AudioRingBuffer::new(64_000);
        let (mut producer, mut consumer) = ring.into_parts();

        // 1 s of warm-up zeros, then 0.1 s of real signal.
        producer.push_slice(&[0.0; 16_000]);
        producer.push_slice(&[0.25; 1_600]);

        let mut options = opts(0.1);
        options.wait_for_audio = Some(Duration::from_secs(5));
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

        assert_eq!(summary.samples_written, 1_600, "0.1 s of real audio");
        assert!(
            summary.peak > 0.2,
            "the warm-up zeros must not be in the file: peak {}",
            summary.peak
        );
        assert!(!summary.is_effectively_silent());
    }

    /// Without arming, the same input records the warm-up and nothing else.
    ///
    /// This is the complement that makes the test above mean something: it pins
    /// the *old* behaviour, so the option is demonstrably what changed the result.
    #[test]
    fn without_waiting_the_warm_up_fills_the_recording() {
        let ring = AudioRingBuffer::new(64_000);
        let (mut producer, mut consumer) = ring.into_parts();
        producer.push_slice(&[0.0; 16_000]);
        producer.push_slice(&[0.25; 1_600]);

        let sink = Box::new(MemoryRecordingSink::new(16_000, 1));
        let summary = drain_quiet(
            &mut consumer,
            None,
            sink,
            16_000,
            &opts(0.1), // wait_for_audio: None
            &AtomicBool::new(false),
        )
        .unwrap();

        assert_eq!(summary.samples_written, 1_600);
        assert_eq!(summary.peak, 0.0, "all zeros — the warm-up");
        assert!(summary.is_effectively_silent());
    }

    /// Dither must not arm the recorder: ±1 LSB is not audio.
    #[test]
    fn dither_does_not_arm_the_wait() {
        let ring = AudioRingBuffer::new(64_000);
        let (mut producer, mut consumer) = ring.into_parts();
        let one_lsb = 1.0 / 32768.0;
        // A warm-up that is not exactly zero, but carries no signal.
        producer.push_slice(&vec![one_lsb; 16_000]);
        producer.push_slice(&[0.25; 1_600]);

        let mut options = opts(0.1);
        options.wait_for_audio = Some(Duration::from_secs(5));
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
            summary.peak > 0.2,
            "dither must be discarded like silence: peak {}",
            summary.peak
        );
    }

    /// A device that is silent forever fails rather than hanging.
    #[test]
    fn wait_for_audio_times_out_on_a_permanently_silent_device() {
        let ring = AudioRingBuffer::new(64_000);
        let (mut producer, mut consumer) = ring.into_parts();
        producer.push_slice(&[0.0; 32_000]);

        let mut options = opts(0.1);
        options.wait_for_audio = Some(Duration::from_millis(200));
        let sink = Box::new(MemoryRecordingSink::new(16_000, 1));
        let err = drain_quiet(
            &mut consumer,
            None,
            sink,
            16_000,
            &options,
            &AtomicBool::new(false),
        )
        .unwrap_err();
        assert!(matches!(err, RecordingError::NoAudio), "{err}");
    }

    /// Cancelling while armed must be honoured immediately.
    #[test]
    fn cancel_works_while_waiting_for_audio() {
        let ring = AudioRingBuffer::new(64_000);
        let (mut producer, mut consumer) = ring.into_parts();
        producer.push_slice(&[0.0; 32_000]);

        let mut options = opts(0.1);
        options.wait_for_audio = Some(Duration::from_secs(30));
        let control = RecordingControl::new();
        control.cancel();
        let sink = Box::new(MemoryRecordingSink::new(16_000, 1));
        let err = drain_controlled(
            &mut consumer,
            None,
            sink,
            16_000,
            &options,
            &control,
            &mut no_progress(),
        )
        .unwrap_err();
        assert!(matches!(err, RecordingError::Cancelled), "{err}");
    }

    #[test]
    fn cancelling_through_the_control_is_honoured() {
        let (mut consumer, _) = ring_with(&[0.1; 16_000]);
        let control = RecordingControl::new();
        control.cancel();
        let sink = Box::new(MemoryRecordingSink::new(16_000, 1));
        let err = drain_controlled(
            &mut consumer,
            None,
            sink,
            16_000,
            &opts(1.0),
            &control,
            &mut no_progress(),
        )
        .unwrap_err();
        assert!(matches!(err, RecordingError::Cancelled), "{err}");
        assert!(control.is_cancelled());
    }

    /// A cancel arriving while paused must win: pause is not a way to block it.
    #[test]
    fn cancel_beats_pause() {
        let (mut consumer, _) = ring_with(&[0.1; 16_000]);
        let control = RecordingControl::new();
        control.pause();
        control.cancel();
        let sink = Box::new(MemoryRecordingSink::new(16_000, 1));
        let err = drain_controlled(
            &mut consumer,
            None,
            sink,
            16_000,
            &opts(1.0),
            &control,
            &mut no_progress(),
        )
        .unwrap_err();
        assert!(matches!(err, RecordingError::Cancelled), "{err}");
    }

    /// The pre-existing `&AtomicBool` API must keep working unchanged.
    #[test]
    fn the_external_cancel_flag_still_works() {
        let (mut consumer, _) = ring_with(&[0.1; 16_000]);
        let sink = Box::new(MemoryRecordingSink::new(16_000, 1));
        let external = AtomicBool::new(true);
        let err = drain_to_sink(
            &mut consumer,
            None,
            sink,
            16_000,
            &opts(1.0),
            &external,
            &mut no_progress(),
        )
        .unwrap_err();
        assert!(matches!(err, RecordingError::Cancelled), "{err}");
    }

    #[test]
    fn a_fresh_control_is_neither_paused_nor_cancelled() {
        let control = RecordingControl::new();
        assert!(!control.is_paused());
        assert!(!control.is_cancelled());
        // Resume on a non-paused control is a no-op, not a state flip.
        control.resume();
        assert!(!control.is_paused());
    }

    /// Clones share state: the UI thread's handle and the worker's are one flag.
    #[test]
    fn control_clones_share_the_same_flags() {
        let a = RecordingControl::new();
        let b = a.clone();
        a.pause();
        assert!(b.is_paused(), "clone must observe the pause");
        b.resume();
        assert!(!a.is_paused(), "original must observe the resume");
        b.cancel();
        assert!(a.is_cancelled(), "cancel must be shared too");
    }
}
