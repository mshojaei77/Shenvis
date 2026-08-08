//! Recorder fixtures and soak coverage (TODOs 68, 69, 270).
//!
//! Every case drives the **real** sink and drain loop; only the audio source is
//! synthetic. That keeps the suite deterministic and microphone-free while still
//! exercising resampling, gain, clipping, cancellation, writer failure and
//! device-disconnect handling.
//!
//! The long soak is `#[ignore]`d so `cargo test` stays fast:
//!
//! ```text
//! cargo test -p atlasstudio-audio --all-features -- --ignored soak
//! ```

use std::sync::atomic::AtomicBool;
use std::sync::mpsc::channel;
use std::time::Duration;

use atlasstudio_audio::capture::CaptureError;
use atlasstudio_audio::gain::GainMode;
use atlasstudio_audio::record::{
    FailingSink, MemoryRecordingSink, RecordingError, RecordingSink, RecordingSummary,
    WavRecordingSink,
};
use atlasstudio_audio::recorder::{drain_quiet, RecordingOptions, TARGET_RATE};
use atlasstudio_audio::ring::{AudioRingBuffer, RingProducer};

// ---------------------------------------------------------------------------
// Fixture generators — deterministic, so failures are reproducible.
// ---------------------------------------------------------------------------

fn silence(rate: u32, secs: f64) -> Vec<f32> {
    vec![0.0; (rate as f64 * secs) as usize]
}

/// Speech-like signal: a few formant-ish partials with an amplitude envelope.
/// Not real speech — it stands in for "a signal with structure and pauses".
fn speech_like(rate: u32, secs: f64, amplitude: f32) -> Vec<f32> {
    let n = (rate as f64 * secs) as usize;
    (0..n)
        .map(|i| {
            let t = i as f32 / rate as f32;
            let env = if (t * 3.0) as i32 % 2 == 0 {
                1.0
            } else {
                0.15 // inter-word pause
            };
            let s = (t * 180.0 * std::f32::consts::TAU).sin() * 0.6
                + (t * 720.0 * std::f32::consts::TAU).sin() * 0.3
                + (t * 2_400.0 * std::f32::consts::TAU).sin() * 0.1;
            s * env * amplitude
        })
        .collect()
}

/// Deliberately over-driven: a signal that exceeds full scale.
fn clipped(rate: u32, secs: f64) -> Vec<f32> {
    speech_like(rate, secs, 2.0)
}

/// Interleaved stereo, to be downmixed by the capture path.
fn stereo(rate: u32, secs: f64) -> Vec<f32> {
    let left = speech_like(rate, secs, 0.4);
    let mut out = Vec::with_capacity(left.len() * 2);
    for (i, l) in left.iter().enumerate() {
        out.push(*l);
        // Right channel inverted-ish so a broken downmix is visible.
        out.push(-l * 0.5 + (i % 7) as f32 * 0.001);
    }
    out
}

// ---------------------------------------------------------------------------
// Harness
// ---------------------------------------------------------------------------

fn ring_with(samples: &[f32]) -> atlasstudio_audio::ring::AudioRingBuffer {
    let mut rb = AudioRingBuffer::new(samples.len().max(64) + 64);
    let pushed = rb.push(samples);
    assert_eq!(pushed, samples.len(), "fixture must fit the ring");
    rb
}

fn opts(secs: f64, rate_in: u32) -> RecordingOptions {
    let _ = rate_in;
    RecordingOptions {
        duration: Some(Duration::from_secs_f64(secs)),
        gain: GainMode::Neutral,
        idle_sleep: Duration::from_millis(1),
        silence_timeout: Some(Duration::from_millis(400)),
        resample_to_16k: true,
        wait_for_audio: None,
    }
}

/// Run a fixture through the drain loop into an in-memory sink.
fn run(samples: &[f32], device_rate: u32, secs: f64) -> Result<RecordingSummary, RecordingError> {
    run_with(samples, device_rate, opts(secs, device_rate), None, None)
}

fn run_with(
    samples: &[f32],
    device_rate: u32,
    options: RecordingOptions,
    sink: Option<Box<dyn RecordingSink>>,
    err: Option<CaptureError>,
) -> Result<RecordingSummary, RecordingError> {
    let rb = ring_with(samples);
    let (_producer, mut consumer) = rb.into_parts();
    let output_rate = if options.resample_to_16k && device_rate != TARGET_RATE {
        TARGET_RATE
    } else {
        device_rate
    };
    let sink = sink.unwrap_or_else(|| Box::new(MemoryRecordingSink::new(output_rate, 1)));

    let (tx, rx) = channel();
    if let Some(e) = err {
        tx.send(e).unwrap();
    }
    drain_quiet(
        &mut consumer,
        Some(&rx),
        sink,
        device_rate,
        &options,
        &AtomicBool::new(false),
    )
}

fn tmp_wav(name: &str) -> std::path::PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!(
        "atlasstudio-fixture-{name}-{}.wav",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    p
}

// ---------------------------------------------------------------------------
// Fixture cases
// ---------------------------------------------------------------------------

#[test]
fn silence_records_but_reports_no_signal() {
    // Silence is written when it arrives as real frames — the NoAudio error is
    // for a device that delivers *nothing*, which is a different failure.
    let summary = run(&silence(16_000, 2.0), 16_000, 1.0).unwrap();
    assert_eq!(summary.samples_written, 16_000);
    assert_eq!(summary.peak, 0.0);
    assert_eq!(summary.peak_dbfs, None);
    assert_eq!(summary.peak_label(), "-inf dBFS");
    assert_eq!(summary.clipped_samples, 0);
}

#[test]
fn quiet_speech_is_recorded_and_measurable() {
    let summary = run(&speech_like(16_000, 2.0, 0.05), 16_000, 1.0).unwrap();
    assert_eq!(summary.samples_written, 16_000);
    let db = summary.peak_dbfs.expect("quiet speech is not silence");
    assert!(db < -20.0 && db > -40.0, "quiet peak was {db} dBFS");
    assert_eq!(summary.clipped_samples, 0);
}

#[test]
fn normal_speech_lands_in_a_healthy_range() {
    let summary = run(&speech_like(16_000, 2.0, 0.4), 16_000, 1.0).unwrap();
    let db = summary.peak_dbfs.unwrap();
    assert!(db < 0.0 && db > -20.0, "normal peak was {db} dBFS");
    assert_eq!(summary.clipped_samples, 0);
}

#[test]
fn quiet_gain_lifts_quiet_speech_without_clipping() {
    let mut options = opts(1.0, 16_000);
    options.gain = GainMode::Quiet;
    let summary = run_with(&speech_like(16_000, 2.0, 0.05), 16_000, options, None, None).unwrap();
    let db = summary.peak_dbfs.unwrap();
    // Bounded boost: louder than the raw -26 dBFS, still short of full scale.
    assert!(db > -20.0, "boosted peak was {db} dBFS");
    assert_eq!(
        summary.clipped_samples, 0,
        "bounded boost must not drive the signal into clipping"
    );
}

#[test]
fn clipped_input_is_counted_and_written_clamped() {
    let path = tmp_wav("clipped");
    let sink = Box::new(WavRecordingSink::create(&path, 16_000, 1).unwrap());
    let summary = run_with(
        &clipped(16_000, 2.0),
        16_000,
        opts(1.0, 16_000),
        Some(sink),
        None,
    )
    .unwrap();
    assert!(
        summary.clipped_samples > 100,
        "expected many clipped samples, got {}",
        summary.clipped_samples
    );
    assert!(summary.peak > 1.0, "peak reports the pre-clamp magnitude");

    // The file itself must be clamped, not wrapped.
    let mut reader = hound::WavReader::open(&path).unwrap();
    let worst = reader
        .samples::<i16>()
        .map(|s| s.unwrap())
        .fold(0i32, |acc, s| acc.max((s as i32).abs()));
    assert_eq!(worst, 32767, "clamped to full scale");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn stereo_input_is_downmixed_before_it_reaches_the_sink() {
    // The capture callback downmixes, so the recorder sees mono. This asserts the
    // contract the drain loop relies on rather than re-testing the downmix.
    let interleaved = stereo(16_000, 1.0);
    let mono = atlasstudio_audio::convert::downmix_to_mono(&interleaved, 2);
    assert_eq!(mono.len(), interleaved.len() / 2);

    let summary = run(&mono, 16_000, 0.5).unwrap();
    assert_eq!(summary.channels, 1, "sink is always mono");
    assert_eq!(summary.samples_written, 8_000);
}

#[test]
fn a_44100_hz_device_is_resampled_to_16khz() {
    let summary = run(&speech_like(44_100, 2.0, 0.3), 44_100, 1.0).unwrap();
    assert_eq!(summary.samples_written, 16_000, "1 s at the output rate");
    assert_eq!(summary.sample_rate, TARGET_RATE);
    assert!(summary.peak > 0.05, "signal survived resampling");
}

#[test]
fn a_48000_hz_device_is_resampled_to_16khz() {
    let summary = run(&speech_like(48_000, 2.0, 0.3), 48_000, 1.0).unwrap();
    assert_eq!(summary.samples_written, 16_000);
    assert_eq!(summary.sample_rate, TARGET_RATE);
    assert!(summary.peak > 0.05);
}

#[test]
fn device_disconnect_is_reported_as_an_actionable_error() {
    let err = run_with(
        &speech_like(16_000, 2.0, 0.3),
        16_000,
        opts(1.0, 16_000),
        None,
        Some(CaptureError::Cpal("device was unplugged".into())),
    )
    .unwrap_err();
    match err {
        RecordingError::Capture(msg) => {
            assert!(msg.contains("device was unplugged"), "{msg}");
        }
        other => panic!("expected Capture, got {other}"),
    }
}

#[test]
fn writer_failure_propagates_and_does_not_report_success() {
    let sink = Box::new(FailingSink::new(1, 16_000));
    let err = run_with(
        &speech_like(16_000, 2.0, 0.3),
        16_000,
        opts(1.0, 16_000),
        Some(sink),
        None,
    )
    .unwrap_err();
    assert!(matches!(err, RecordingError::Io(_, _)), "{err}");
}

#[test]
fn a_cancelled_recording_yields_no_summary() {
    let rb = ring_with(&speech_like(16_000, 2.0, 0.3));
    let (_p, mut consumer) = rb.into_parts();
    let sink = Box::new(MemoryRecordingSink::new(16_000, 1));
    let err = drain_quiet(
        &mut consumer,
        None,
        sink,
        16_000,
        &opts(1.0, 16_000),
        &AtomicBool::new(true),
    )
    .unwrap_err();
    assert!(matches!(err, RecordingError::Cancelled), "{err}");
}

#[test]
fn a_device_that_never_delivers_frames_fails_instead_of_writing_silence() {
    let rb = AudioRingBuffer::new(1_024);
    let (_p, mut consumer) = rb.into_parts();
    let sink = Box::new(MemoryRecordingSink::new(16_000, 1));
    let err = drain_quiet(
        &mut consumer,
        None,
        sink,
        16_000,
        &opts(0.5, 16_000),
        &AtomicBool::new(false),
    )
    .unwrap_err();
    assert!(matches!(err, RecordingError::NoAudio), "{err}");
}

// ---------------------------------------------------------------------------
// Soak
// ---------------------------------------------------------------------------

/// Long-running soak: 20 minutes of generated audio through the real pipeline.
///
/// **This is 20 minutes of audio, not 20 minutes of wall time.** The feeder
/// pushes as fast as the ring drains, so the run completes in ~2 s. That still
/// exercises what matters — 19,200,000 samples through the real gain, sink and
/// finalise path, producing a valid WAV — but it is *not* a real-time endurance
/// test of the audio device. A live 20-minute capture is a manual step.
///
/// Bounded memory is structural rather than measured: the ring is a fixed 1 s
/// buffer and the sink streams to disk, so if the drain loop accumulated, the
/// feeder would block on a full ring instead of growing the heap.
///
/// ```text
/// cargo test -p atlasstudio-audio --all-features -- --ignored soak_twenty_minutes
/// ```
#[test]
#[ignore = "20 minutes of audio (~2 s wall); run explicitly with --ignored"]
fn soak_twenty_minutes_of_generated_audio() {
    soak_for(Duration::from_secs(20 * 60));
}

/// The same soak shape, 20 seconds long, so CI keeps the code path covered.
#[test]
fn soak_shape_is_exercised_briefly() {
    soak_for(Duration::from_secs(20));
}

fn soak_for(total: Duration) {
    const RATE: u32 = 16_000;
    let target_samples = (total.as_secs_f64() * RATE as f64) as u64;

    // Fixed 1 s ring: if the drain loop leaked, this would overflow rather than
    // grow, so bounded memory is structural.
    let rb = AudioRingBuffer::new(RATE as usize);
    let (producer, mut consumer) = rb.into_parts();
    let mut producer = RingProducer::new(producer);

    let feeder = std::thread::spawn(move || {
        let block = RATE as usize / 50; // 20 ms
        let mut written = 0u64;
        while written < target_samples {
            let take = block.min((target_samples - written) as usize);
            let samples: Vec<f32> = (0..take)
                .map(|i| {
                    let t = (written as usize + i) as f32 / RATE as f32;
                    // Alternate speech-like bursts and silence.
                    let env = if (t as i32) % 4 < 2 { 0.35 } else { 0.0 };
                    (t * 200.0 * std::f32::consts::TAU).sin() * env
                })
                .collect();
            let mut pushed = 0usize;
            while pushed < samples.len() {
                let n = producer.push(&samples[pushed..]);
                if n == 0 {
                    std::thread::sleep(Duration::from_millis(1));
                    continue;
                }
                pushed += n;
            }
            written += take as u64;
        }
    });

    let path = tmp_wav("soak");
    let sink = Box::new(WavRecordingSink::create(&path, RATE, 1).unwrap());
    let mut options = RecordingOptions::for_duration(total);
    options.idle_sleep = Duration::from_millis(1);
    options.silence_timeout = Some(Duration::from_secs(5));

    let summary = drain_quiet(
        &mut consumer,
        None,
        sink,
        RATE,
        &options,
        &AtomicBool::new(false),
    )
    .expect("soak recording must complete");
    let _ = feeder.join();

    assert_eq!(summary.samples_written, target_samples);
    assert!(
        (summary.duration_secs - total.as_secs_f64()).abs() < 0.01,
        "duration {} vs {}",
        summary.duration_secs,
        total.as_secs_f64()
    );

    // The file must be valid and complete, not just present.
    let reader = hound::WavReader::open(&path).expect("soak wav must be readable");
    assert_eq!(reader.len() as u64, target_samples, "header length");
    assert_eq!(reader.spec().sample_rate, RATE);
    assert_eq!(reader.spec().channels, 1);
    // 16-bit mono: two bytes per sample plus a 44-byte canonical header.
    let on_disk = std::fs::metadata(&path).unwrap().len();
    assert_eq!(on_disk, target_samples * 2 + 44, "unexpected file size");
    let _ = std::fs::remove_file(&path);
}
