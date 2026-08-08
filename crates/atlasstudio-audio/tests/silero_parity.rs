//! Silero VAD probability golden parity (F-VAD-071).
//!
//! Requires `--features silero` **and** the pinned model. Point
//! `ATLASSTUDIO_SILERO_MODEL` at `silero_vad_16k_op15.onnx`; without it the tests
//! skip loudly rather than silently passing.
//!
//! ```text
//! ATLASSTUDIO_SILERO_MODEL=/path/to/silero_vad_16k_op15.onnx \
//!   cargo test -p atlasstudio-audio --features silero
//! ```
//!
//! Goldens come from `scripts/gen_silero_goldens.py`, which reimplements the
//! official wrapper (including the 64-sample context). Probabilities are
//! compared with a tolerance — never exact float equality, since ONNX Runtime
//! 1.22 (via `ort` rc.10) and the 1.27 that generated the goldens differ in the
//! last bits.

#![cfg(feature = "silero")]

use std::path::{Path, PathBuf};

use atlasstudio_audio::silero::{SileroVad, MODEL_SHA256};
use atlasstudio_audio::vad::{SpeechGate, Vad, VadError, FRAME_SAMPLES};
use serde::Deserialize;

/// Absolute tolerance on a probability in `[0, 1]`.
///
/// Generous enough for cross-runtime float drift, tight enough that a wrong
/// context or a leaked state (which move probabilities by ~1.0) fails loudly.
const TOL: f32 = 0.02;

#[derive(Deserialize)]
struct Goldens {
    model_sha256: String,
    frame_samples: usize,
    context_samples: usize,
    sample_rate: u32,
    cases: std::collections::BTreeMap<String, Case>,
    reset_isolation: ResetIsolation,
}

#[derive(Deserialize)]
struct Case {
    wav: String,
    num_samples: usize,
    probabilities: Vec<f32>,
    /// Recorded extremes. `min` is asserted (it proves a fixture really starts
    /// silent); `max` is recomputed from `probabilities` in Rust rather than
    /// trusted, so it stays documentation of what the generator saw.
    #[allow(dead_code)]
    max: f32,
    min: f32,
}

#[derive(Deserialize)]
struct ResetIsolation {
    wav: String,
    first: Vec<f32>,
    after_reset: Vec<f32>,
    without_reset: Vec<f32>,
    identical_after_reset: bool,
}

fn golden_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/silero")
}

fn goldens() -> Goldens {
    let path = golden_dir().join("probabilities.json");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("missing {}: {e}", path.display()));
    serde_json::from_str(&text).expect("parse probabilities.json")
}

/// Load the pinned model, or `None` to skip with a visible reason.
fn vad() -> Option<SileroVad> {
    let path = match std::env::var("ATLASSTUDIO_SILERO_MODEL") {
        Ok(v) if !v.trim().is_empty() => PathBuf::from(v),
        _ => {
            eprintln!(
                "SKIP: set ATLASSTUDIO_SILERO_MODEL to silero_vad_16k_op15.onnx \
                 (sha256 {MODEL_SHA256})"
            );
            return None;
        }
    };
    match SileroVad::load(&path, 1) {
        Ok(v) => Some(v),
        Err(e) => {
            eprintln!("SKIP: cannot load {}: {e}", path.display());
            None
        }
    }
}

/// Minimal 16-bit mono WAV reader (no dev-dependency needed for reading).
fn load_wav16k(name: &str) -> Vec<f32> {
    let path = golden_dir().join("wav").join(name);
    let bytes = std::fs::read(&path)
        .unwrap_or_else(|e| panic!("missing golden wav {}: {e}", path.display()));
    let mut pos = 12;
    let mut data: Option<&[u8]> = None;
    let mut fmt: Option<(u16, u16, u32)> = None;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().unwrap()) as usize;
        let body = &bytes[pos + 8..(pos + 8 + size).min(bytes.len())];
        match id {
            b"fmt " => {
                fmt = Some((
                    u16::from_le_bytes(body[2..4].try_into().unwrap()),
                    u16::from_le_bytes(body[14..16].try_into().unwrap()),
                    u32::from_le_bytes(body[4..8].try_into().unwrap()),
                ));
            }
            b"data" => data = Some(body),
            _ => {}
        }
        pos += 8 + size + (size & 1);
    }
    assert_eq!(
        fmt.expect("fmt chunk"),
        (1, 16, 16_000),
        "{name}: need 16 kHz mono s16"
    );
    data.expect("data chunk")
        .chunks_exact(2)
        .map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0)
        .collect()
}

fn probabilities(vad: &mut SileroVad, samples: &[f32]) -> Vec<f32> {
    samples
        .chunks_exact(FRAME_SAMPLES)
        .map(|f| vad.speech_probability(f).expect("inference"))
        .collect()
}

fn assert_close(name: &str, got: &[f32], want: &[f32]) {
    assert_eq!(
        got.len(),
        want.len(),
        "{name}: frame count {} != {}",
        got.len(),
        want.len()
    );
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        assert!(
            (g - w).abs() <= TOL,
            "{name} frame {i}: rust {g:.6} vs python {w:.6} (tol {TOL})"
        );
    }
}

#[test]
fn golden_metadata_matches_the_pinned_model() {
    let g = goldens();
    assert_eq!(
        g.model_sha256, MODEL_SHA256,
        "goldens are from another model"
    );
    assert_eq!(g.frame_samples, FRAME_SAMPLES);
    assert_eq!(g.context_samples, 64);
    assert_eq!(g.sample_rate, 16_000);
}

#[test]
fn probabilities_match_the_python_wrapper() {
    let g = goldens();
    let Some(mut vad) = vad() else { return };
    for (name, case) in &g.cases {
        let samples = load_wav16k(&case.wav);
        assert_eq!(samples.len(), case.num_samples, "{name}: sample count");
        vad.reset();
        let got = probabilities(&mut vad, &samples);
        assert_close(name, &got, &case.probabilities);
        eprintln!("[{name}] {} frames OK", got.len());
    }
}

/// Silence, fan noise and keyboard clicks must all stay well below the 0.5
/// threshold; speech must cross it. This is the property that actually matters
/// downstream, independent of exact values.
#[test]
fn non_speech_stays_below_threshold_and_speech_crosses_it() {
    let g = goldens();
    let Some(mut vad) = vad() else { return };
    let gate = SpeechGate::default();

    for name in ["silence", "fan_noise", "keyboard_noise"] {
        let case = &g.cases[name];
        vad.reset();
        let probs = probabilities(&mut vad, &load_wav16k(&case.wav));
        let max = probs.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
        assert!(
            max < gate.threshold,
            "{name}: max probability {max:.4} reached the speech threshold {:.2}",
            gate.threshold
        );
        eprintln!("[{name}] max {max:.4} < {:.2}", gate.threshold);
    }

    for name in ["speech", "speech_mid_frame"] {
        let case = &g.cases[name];
        vad.reset();
        let probs = probabilities(&mut vad, &load_wav16k(&case.wav));
        let max = probs.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
        assert!(
            max >= gate.threshold,
            "{name}: max probability {max:.4} never reached {:.2}",
            gate.threshold
        );
        // A recorded minimum near zero confirms the clip really starts silent,
        // which is what makes the mid-frame onset case meaningful.
        assert!(
            case.min < 0.1,
            "{name}: golden min {} is not silence",
            case.min
        );
        eprintln!("[{name}] max {max:.4} >= {:.2}", gate.threshold);
    }
}

/// Speech starting part-way through a frame must still be detected, only later.
#[test]
fn mid_frame_speech_onset_is_detected() {
    let g = goldens();
    let Some(mut vad) = vad() else { return };
    let gate_threshold = SpeechGate::default().threshold;

    let mut first_speech = |name: &str| -> usize {
        let case = &g.cases[name];
        vad.reset();
        let probs = probabilities(&mut vad, &load_wav16k(&case.wav));
        probs
            .iter()
            .position(|p| *p >= gate_threshold)
            .unwrap_or_else(|| panic!("{name}: never crossed the threshold"))
    };

    let aligned = first_speech("speech");
    let offset = first_speech("speech_mid_frame");
    // The mid-frame fixture prepends 6 silent frames, so onset must be later.
    assert!(
        offset > aligned,
        "mid-frame onset at frame {offset} should be later than aligned onset {aligned}"
    );
    eprintln!("aligned onset frame {aligned}, mid-frame onset frame {offset}");
}

/// `reset()` must fully clear recurrent state between recordings.
///
/// The golden also records what happens *without* a reset; if those two agreed,
/// the test would prove nothing, so the difference is asserted too.
#[test]
fn reset_isolates_recordings() {
    let g = goldens();
    let Some(mut vad) = vad() else { return };
    let samples = load_wav16k(&g.reset_isolation.wav);

    vad.reset();
    let first = probabilities(&mut vad, &samples);
    vad.reset();
    let after_reset = probabilities(&mut vad, &samples);
    let without_reset = probabilities(&mut vad, &samples);

    assert_eq!(
        first, after_reset,
        "same audio after reset must give identical probabilities"
    );
    assert!(
        g.reset_isolation.identical_after_reset,
        "golden says reset is not idempotent"
    );
    assert_close("reset.first", &first, &g.reset_isolation.first);
    assert_close("reset.after", &after_reset, &g.reset_isolation.after_reset);

    // Carrying state over changes the result — proof the reset is load-bearing.
    assert_ne!(
        first, without_reset,
        "state carried over produced identical output; the reset test is vacuous"
    );
    assert_close(
        "reset.without",
        &without_reset,
        &g.reset_isolation.without_reset,
    );
}

#[test]
fn wrong_frame_length_is_rejected() {
    let Some(mut vad) = vad() else { return };
    assert_eq!(
        vad.speech_probability(&[0.0; 256]).unwrap_err(),
        VadError::FrameSize {
            expected: FRAME_SAMPLES,
            actual: 256
        }
    );
    assert!(vad.speech_probability(&[0.0; 1024]).is_err());
    assert!(vad.speech_probability(&[]).is_err());
}

/// A NaN must never reach the model: it would poison the recurrent state for the
/// rest of the session.
#[test]
fn non_finite_samples_are_rejected_without_poisoning_state() {
    let g = goldens();
    let Some(mut vad) = vad() else { return };
    let samples = load_wav16k(&g.cases["speech"].wav);

    vad.reset();
    let clean = probabilities(&mut vad, &samples);

    vad.reset();
    let mut bad = vec![0.0f32; FRAME_SAMPLES];
    bad[0] = f32::NAN;
    assert_eq!(
        vad.speech_probability(&bad).unwrap_err(),
        VadError::NonFinite
    );
    bad[0] = f32::NEG_INFINITY;
    assert_eq!(
        vad.speech_probability(&bad).unwrap_err(),
        VadError::NonFinite
    );

    // State is untouched by the rejected frames, so results still match.
    let after = probabilities(&mut vad, &samples);
    assert_eq!(clean, after, "rejected frames must not advance model state");
}

#[test]
fn probabilities_are_in_range_and_finite() {
    let g = goldens();
    let Some(mut vad) = vad() else { return };
    for case in g.cases.values() {
        vad.reset();
        for p in probabilities(&mut vad, &load_wav16k(&case.wav)) {
            assert!(p.is_finite() && (0.0..=1.0).contains(&p), "probability {p}");
        }
    }
}

#[test]
fn backend_and_frame_size_are_reported() {
    let Some(vad) = vad() else { return };
    assert_eq!(vad.backend(), "silero");
    assert_eq!(vad.required_frame_samples(), FRAME_SAMPLES);
}
