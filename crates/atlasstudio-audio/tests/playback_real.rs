//! Real playback of a real speech WAV (TODO 66, F-AUD-066).
//!
//! `#[ignore]` because it needs an audio output device and occupies it for the
//! length of the clip: correct for a developer machine, wrong for headless CI.
//! Run with:
//!
//! ```text
//! cargo test -p atlasstudio-audio --test playback_real -- --ignored --nocapture
//! ```
//!
//! What it proves that the unit tests cannot: the rodio 0.22 device-sink →
//! Player → WAV-decoder chain actually opens the default output, decodes a real
//! 16 kHz mono Persian speech file, and plays it to completion.

use std::path::Path;
use std::time::Instant;

/// The Silero golden speech fixture: real Persian speech, 16 kHz mono.
const SPEECH: &str = "tests/golden/silero/wav/speech.wav";

#[test]
#[ignore = "needs an audio output device"]
fn plays_a_real_speech_file_to_completion() {
    let path = Path::new(SPEECH);
    assert!(path.is_file(), "fixture missing: {}", path.display());

    // Independently read the header, so the assertion below compares playback
    // against the file's real length rather than against itself.
    let reader = hound::WavReader::open(path).expect("fixture must be a readable WAV");
    let spec = reader.spec();
    let frames = reader.len() as f64 / spec.channels as f64;
    let expected = frames / spec.sample_rate as f64;
    println!(
        "fixture: {} Hz, {} ch, {:.3} s",
        spec.sample_rate, spec.channels, expected
    );

    let started = Instant::now();
    let reported = atlasstudio_audio::play_file(path).expect("playback must succeed");
    let wall = started.elapsed();

    println!(
        "reported {:.3} s, blocked for {:.3} s",
        reported.as_secs_f64(),
        wall.as_secs_f64()
    );

    // The decoder's own duration must match the header.
    let drift = (reported.as_secs_f64() - expected).abs();
    assert!(
        drift < 0.05,
        "decoder reported {:.3} s for a {:.3} s file",
        reported.as_secs_f64(),
        expected
    );

    // `sleep_until_end` must actually block for the clip: returning instantly
    // would mean nothing was heard even though the call succeeded.
    assert!(
        wall.as_secs_f64() >= expected * 0.8,
        "playback returned after {:.3} s for a {:.3} s clip — it did not play",
        wall.as_secs_f64(),
        expected
    );
}

#[test]
#[ignore = "needs an audio output device"]
fn playing_a_deleted_file_is_an_actionable_error_not_a_hang() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("never-existed.wav");
    let started = Instant::now();
    let err = atlasstudio_audio::play_file(&path).unwrap_err();
    assert_eq!(err.code(), "playback.missing");
    assert!(
        started.elapsed().as_secs_f64() < 1.0,
        "a missing file must fail immediately"
    );
}
