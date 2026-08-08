//! First-phoneme retention: energy VAD vs Silero + pre-roll (F-VAD-071, 57).
//!
//! The acceptance claim is that the energy VAD clips the start of a sharply
//! onsetting word while Silero plus pre-roll retains it. This measures that on
//! **real Persian audio** (`قیمت این کتاب…`, the committed golden fixture)
//! rather than asserting it.
//!
//! Requires `--features silero` and `ATLASSTUDIO_SILERO_MODEL`; skips loudly
//! otherwise. A real microphone test is a separate manual step — this is the
//! reproducible part.

#![cfg(feature = "silero")]

use std::path::{Path, PathBuf};

use atlasstudio_audio::endpoint::{EndpointConfig, EndpointPhase, EndpointStateMachine};
use atlasstudio_audio::preroll::PreRoll;
use atlasstudio_audio::silero::SileroVad;
use atlasstudio_audio::vad::{EnergyVad, SpeechGate, Vad, FRAME_MS, FRAME_SAMPLES};

fn wav_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../atlasstudio-asr/tests/golden/wav/test2_16k.wav")
}

fn load_wav16k(path: &Path) -> Vec<f32> {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut pos = 12;
    let mut data: Option<&[u8]> = None;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().unwrap()) as usize;
        let body = &bytes[pos + 8..(pos + 8 + size).min(bytes.len())];
        if id == b"data" {
            data = Some(body);
        }
        pos += 8 + size + (size & 1);
    }
    data.expect("data chunk")
        .chunks_exact(2)
        .map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0)
        .collect()
}

fn silero() -> Option<SileroVad> {
    let path = match std::env::var("ATLASSTUDIO_SILERO_MODEL") {
        Ok(v) if !v.trim().is_empty() => PathBuf::from(v),
        _ => {
            eprintln!("SKIP: set ATLASSTUDIO_SILERO_MODEL to silero_vad_16k_op15.onnx");
            return None;
        }
    };
    match SileroVad::load(&path, 1) {
        Ok(v) => Some(v),
        Err(e) => {
            eprintln!("SKIP: {e}");
            None
        }
    }
}

/// What a backend + pre-roll combination captured.
#[derive(Debug)]
struct Capture {
    /// Index of the first *sample* handed to ASR.
    first_sample: usize,
    /// Frame index at which the endpoint accepted onset.
    onset_frame: usize,
    /// Samples of audio preceding onset that were retained.
    retained_before_onset: usize,
}

fn capture(vad: &mut dyn Vad, samples: &[f32], pre_roll_ms: u64) -> Option<Capture> {
    let cfg = EndpointConfig {
        pre_roll_ms,
        ..EndpointConfig::default()
    };
    let mut endpoint = EndpointStateMachine::new(cfg);
    let mut gate = SpeechGate::default();
    let mut pre_roll = PreRoll::from_ms(pre_roll_ms);
    vad.reset();

    for (i, frame) in samples.chunks_exact(FRAME_SAMPLES).enumerate() {
        pre_roll.push(frame);
        let p = vad.speech_probability(frame).expect("inference");
        endpoint.feed(gate.update(p), FRAME_MS);
        if matches!(
            endpoint.phase(),
            EndpointPhase::PreRoll | EndpointPhase::Speech
        ) {
            let onset_sample = i * FRAME_SAMPLES;
            let retained = pre_roll.take_before(FRAME_SAMPLES).len();
            return Some(Capture {
                first_sample: onset_sample - retained,
                onset_frame: i,
                retained_before_onset: retained,
            });
        }
    }
    None
}

#[test]
fn silero_plus_pre_roll_retains_more_of_the_first_word_than_energy_vad() {
    let Some(mut silero_vad) = silero() else {
        return;
    };
    let samples = load_wav16k(&wav_path());
    assert!(samples.len() > 16_000, "fixture too short");

    let mut energy = EnergyVad::default();
    let energy_no_preroll =
        capture(&mut energy, &samples, 0).expect("energy VAD must detect speech");
    let silero_with_preroll =
        capture(&mut silero_vad, &samples, 200).expect("Silero must detect speech");

    eprintln!(
        "energy VAD, no pre-roll : onset frame {}, first sample {}, retained {} samples before onset",
        energy_no_preroll.onset_frame,
        energy_no_preroll.first_sample,
        energy_no_preroll.retained_before_onset
    );
    eprintln!(
        "Silero + 200 ms pre-roll: onset frame {}, first sample {}, retained {} samples before onset",
        silero_with_preroll.onset_frame,
        silero_with_preroll.first_sample,
        silero_with_preroll.retained_before_onset
    );

    // Pre-roll is the mechanism that recovers pre-onset audio; the energy VAD
    // without it starts exactly at its own detection point.
    assert_eq!(energy_no_preroll.retained_before_onset, 0);
    // Silero fires at frame 6, so only 6 x 512 = 3,072 samples of history exist
    // at that moment. Retention is therefore bounded by available history, not
    // by the 3,200-sample capacity — asserting a flat 3,200 here would demand
    // audio from before the recording started.
    let available = silero_with_preroll.onset_frame * FRAME_SAMPLES;
    assert_eq!(
        silero_with_preroll.retained_before_onset,
        available.min(3_200),
        "expected min(available history, 200 ms), available was {available}"
    );

    // The measurable claim: the utterance handed to ASR begins earlier in the
    // recording, so leading audio is not clipped.
    assert!(
        silero_with_preroll.first_sample < energy_no_preroll.first_sample,
        "Silero + pre-roll starts at sample {} which is not earlier than energy VAD's {}",
        silero_with_preroll.first_sample,
        energy_no_preroll.first_sample
    );
}

/// Pre-roll benefits the energy VAD too — the gain is the ring, not the model.
/// Keeping the comparison honest matters: `EnergyVad` stays as the A/B baseline.
///
/// The recovered amount is `min(pre_roll_ms, history available at onset)`. On
/// this fixture speech starts within the first ~200 ms, so a backend that fires
/// earlier necessarily has less history to recover — which is why the two gains
/// differ (3,200 vs 3,072) rather than being equal.
#[test]
fn pre_roll_recovers_min_of_configured_and_available_history() {
    let Some(mut silero_vad) = silero() else {
        return;
    };
    let samples = load_wav16k(&wav_path());
    let mut energy = EnergyVad::default();

    let e0 = capture(&mut energy, &samples, 0).expect("energy");
    let e200 = capture(&mut energy, &samples, 200).expect("energy + pre-roll");
    let s0 = capture(&mut silero_vad, &samples, 0).expect("silero");
    let s200 = capture(&mut silero_vad, &samples, 200).expect("silero + pre-roll");

    eprintln!(
        "energy: first sample {} -> {} (recovered {})",
        e0.first_sample,
        e200.first_sample,
        e0.first_sample - e200.first_sample
    );
    eprintln!(
        "silero: first sample {} -> {} (recovered {})",
        s0.first_sample,
        s200.first_sample,
        s0.first_sample - s200.first_sample
    );

    for (name, zero, two_hundred) in [("energy", &e0, &e200), ("silero", &s0, &s200)] {
        let available = zero.onset_frame * FRAME_SAMPLES;
        assert_eq!(
            zero.first_sample - two_hundred.first_sample,
            available.min(3_200),
            "{name}: recovered audio must be min(200 ms, {available} available)"
        );
        assert!(
            two_hundred.first_sample < zero.first_sample,
            "{name}: pre-roll must move the start earlier"
        );
    }
}

/// Silero's advantage is *when* it fires, measured on the same audio.
#[test]
fn report_onset_frames_for_both_backends() {
    let Some(mut silero_vad) = silero() else {
        return;
    };
    let samples = load_wav16k(&wav_path());
    let mut energy = EnergyVad::default();

    let e = capture(&mut energy, &samples, 0).expect("energy");
    let s = capture(&mut silero_vad, &samples, 0).expect("silero");
    eprintln!(
        "onset frame: energy {} ({} ms), silero {} ({} ms)",
        e.onset_frame,
        e.onset_frame as u64 * FRAME_MS,
        s.onset_frame,
        s.onset_frame as u64 * FRAME_MS
    );
    // Both must find the speech; which fires first is data, not a requirement,
    // so this test records rather than asserts an ordering.
    assert!(e.onset_frame < 200 && s.onset_frame < 200);
}
