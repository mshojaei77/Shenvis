//! Pre-roll boundary and isolation tests (TODO 57).
//!
//! These assert on **sample indices**, not durations: the audio is a ramp where
//! every sample equals its own index, so any gap, duplication or leak between
//! utterances is directly visible.
//!
//! The harness mirrors the desktop dictation worker's frame loop exactly —
//! pre-roll ring → VAD probability → `SpeechGate` → endpoint, prepending the
//! snapshot once when the endpoint accepts onset. It is deliberately
//! independent of ONNX and of CPAL, so the boundary logic is tested
//! deterministically without a model or a microphone.

use atlasstudio_audio::endpoint::{EndpointConfig, EndpointPhase, EndpointStateMachine};
use atlasstudio_audio::preroll::PreRoll;
use atlasstudio_audio::vad::{SpeechGate, FRAME_MS, FRAME_SAMPLES};

/// Result of running the harness over a scripted signal.
#[derive(Debug, Default)]
struct Session {
    /// Everything handed to the ASR engine, in order.
    fed: Vec<f32>,
    /// Number of separate pre-roll transfers (must never exceed 1).
    transfers: usize,
    /// True when the endpoint fired.
    endpointed: bool,
    /// Samples dropped because the engine's fixed-input cap was hit.
    capped: bool,
}

/// A frame plus the speech probability the VAD would report for it.
struct Frame {
    samples: Vec<f32>,
    probability: f32,
}

/// Mirror of the worker loop. `max_samples` is the engine's fixed-input cap
/// applied to the *whole* ASR buffer, pre-roll included.
///
/// `blocks` groups frames the way the resampler delivers them: the ring is fed
/// whole blocks, the VAD consumes fixed frames. That difference is exactly where
/// an off-by-a-frame boundary bug lives, so the harness reproduces it rather
/// than feeding the ring frame-by-frame.
fn run(frames: &[Frame], pre_roll_ms: u64, max_samples: Option<usize>) -> Session {
    run_with_cancel(frames, pre_roll_ms, max_samples, None)
}

/// As [`run`], but cancels after `cancel_after` frames (the user pressed Esc).
fn run_with_cancel(
    frames: &[Frame],
    pre_roll_ms: u64,
    max_samples: Option<usize>,
    cancel_after: Option<usize>,
) -> Session {
    let cfg = EndpointConfig {
        pre_roll_ms,
        ..EndpointConfig::default()
    };
    let mut endpoint = EndpointStateMachine::new(cfg);
    let mut gate = SpeechGate::default();
    let mut pre_roll = PreRoll::from_ms(pre_roll_ms);
    let mut speech_started = false;
    let mut out = Session::default();

    for (i, frame) in frames.iter().enumerate() {
        if Some(i) == cancel_after {
            // Cancellation discards everything, including transferred pre-roll.
            out.fed.clear();
            pre_roll.reset();
            return out;
        }

        if !speech_started {
            pre_roll.push(&frame.samples);
        }

        let fired = endpoint.feed(gate.update(frame.probability), FRAME_MS);
        let phase = endpoint.phase();

        if !speech_started && matches!(phase, EndpointPhase::PreRoll | EndpointPhase::Speech) {
            speech_started = true;
            // This frame is about to be fed, so it must not also be in the
            // snapshot.
            let retained = pre_roll.take_before(frame.samples.len());
            if !retained.is_empty() {
                out.transfers += 1;
                out.fed.extend_from_slice(&retained);
            }
        }

        if speech_started {
            if let Some(limit) = max_samples {
                if out.fed.len() >= limit {
                    out.capped = true;
                    out.endpointed = true;
                    return out;
                }
            }
            out.fed.extend_from_slice(&frame.samples);
        }

        if fired {
            out.endpointed = true;
            return out;
        }
    }
    out
}

/// Ramp frame: sample values equal their absolute index.
fn frame_at(start: usize, probability: f32) -> Frame {
    Frame {
        samples: (start..start + FRAME_SAMPLES).map(|i| i as f32).collect(),
        probability,
    }
}

/// The scripted scenario from the spec:
///   idle    samples 0..3999
///   trigger samples 4000..4511
/// then sustained speech, then trailing silence to force the endpoint.
///
/// **Note on the spec's indices.** 4000 is not a multiple of 512, so with
/// continuous 32 ms framing a VAD frame can never *begin* at sample 4000 — the
/// spec's "utterance starts at sample 800" (4000 − 3200) is unreachable by
/// arithmetic, not by implementation choice. Framing here is continuous from
/// stream start, as in the worker, so the frame that crosses sample 4000 begins
/// at 3584 (frame 7) and a full 3,200-sample pre-roll therefore spans
/// 384..3583. The invariants the spec cares about — exactly `pre_roll_ms` of
/// audio, contiguous with the trigger frame, transferred once, no leak between
/// utterances — are asserted against those real indices below.
fn scripted() -> Vec<Frame> {
    let mut frames = Vec::new();
    let mut cursor = 0usize;
    // Idle audio up to the trigger point, in whole frames.
    while cursor + FRAME_SAMPLES <= 4_000 {
        frames.push(frame_at(cursor, 0.0));
        cursor += FRAME_SAMPLES;
    }
    // The frame that contains sample 4000 is the trigger.
    frames.push(frame_at(cursor, 0.99));
    cursor += FRAME_SAMPLES;
    // Sustained speech well past min_speech_ms.
    for _ in 0..30 {
        frames.push(frame_at(cursor, 0.98));
        cursor += FRAME_SAMPLES;
    }
    // Trailing silence to fire the endpoint.
    for _ in 0..40 {
        frames.push(frame_at(cursor, 0.01));
        cursor += FRAME_SAMPLES;
    }
    frames
}

/// First sample of the frame that crosses the spec's sample 4000.
const TRIGGER_FRAME_START: usize = 3_584;
/// 3,200 samples of pre-roll ending immediately before the trigger frame.
const EXPECTED_UTTERANCE_START: usize = TRIGGER_FRAME_START - 3_200;

#[test]
fn utterance_starts_3200_samples_before_the_trigger_frame() {
    let s = run(&scripted(), 200, None);
    assert_eq!(PreRoll::from_ms(200).capacity(), 3_200);
    assert_eq!(EXPECTED_UTTERANCE_START, 384);

    assert_eq!(
        s.fed.first().copied(),
        Some(EXPECTED_UTTERANCE_START as f32),
        "utterance must start exactly 3,200 samples before the trigger frame"
    );
    assert_eq!(s.transfers, 1, "pre-roll must transfer exactly once");
    assert!(s.endpointed);
}

#[test]
fn exactly_pre_roll_ms_of_audio_precedes_the_trigger_frame() {
    let s = run(&scripted(), 200, None);
    let at = s
        .fed
        .iter()
        .position(|v| *v == TRIGGER_FRAME_START as f32)
        .expect("trigger frame must be present");
    assert_eq!(at, 3_200, "expected 3,200 pre-roll samples, got {at}");
}

#[test]
fn the_triggering_frame_follows_pre_roll_exactly_once() {
    let s = run(&scripted(), 200, None);
    let positions: Vec<usize> = s
        .fed
        .iter()
        .enumerate()
        .filter(|(_, v)| **v == TRIGGER_FRAME_START as f32)
        .map(|(i, _)| i)
        .collect();
    assert_eq!(
        positions.len(),
        1,
        "trigger frame start appears {} times, expected once",
        positions.len()
    );
    let at = positions[0];
    for k in 0..FRAME_SAMPLES {
        assert_eq!(
            s.fed[at + k],
            (TRIGGER_FRAME_START + k) as f32,
            "trigger frame sample {k} out of order"
        );
    }
    assert_eq!(
        s.fed[at - 1],
        (TRIGGER_FRAME_START - 1) as f32,
        "pre-roll must end immediately before the trigger frame"
    );
}

#[test]
fn no_sample_is_duplicated_and_the_buffer_is_monotonic() {
    let s = run(&scripted(), 200, None);
    let mut seen = std::collections::BTreeSet::new();
    for v in &s.fed {
        assert!(seen.insert(v.to_bits()), "sample {v} was fed twice");
    }
    // Contiguous and strictly increasing: no gap, no reordering.
    for w in s.fed.windows(2) {
        assert_eq!(w[1], w[0] + 1.0, "gap or reorder at {} -> {}", w[0], w[1]);
    }
}

#[test]
fn a_second_utterance_inherits_nothing_from_the_first() {
    let first = run(&scripted(), 200, None);
    let first_max = first.fed.iter().cloned().fold(f32::MIN, f32::max);

    // Second recording starts at a disjoint sample range.
    let offset = 1_000_000usize;
    let mut frames = Vec::new();
    let mut cursor = offset;
    for _ in 0..8 {
        frames.push(frame_at(cursor, 0.0));
        cursor += FRAME_SAMPLES;
    }
    for _ in 0..30 {
        frames.push(frame_at(cursor, 0.98));
        cursor += FRAME_SAMPLES;
    }
    for _ in 0..40 {
        frames.push(frame_at(cursor, 0.01));
        cursor += FRAME_SAMPLES;
    }
    let second = run(&frames, 200, None);

    assert!(
        second.fed.iter().all(|v| *v >= offset as f32),
        "sample from the previous utterance leaked into the next"
    );
    assert!(
        first_max < offset as f32,
        "test setup: ranges must be disjoint"
    );
    assert_eq!(second.transfers, 1);
}

#[test]
fn pre_roll_longer_than_available_history_uses_only_what_exists() {
    // 2,000 ms of pre-roll (32,000 samples) but only ~2 frames of idle audio.
    let mut frames = vec![frame_at(0, 0.0), frame_at(FRAME_SAMPLES, 0.0)];
    let mut cursor = 2 * FRAME_SAMPLES;
    for _ in 0..30 {
        frames.push(frame_at(cursor, 0.98));
        cursor += FRAME_SAMPLES;
    }
    for _ in 0..40 {
        frames.push(frame_at(cursor, 0.01));
        cursor += FRAME_SAMPLES;
    }
    let s = run(&frames, 2_000, None);
    assert_eq!(
        s.fed.first().copied(),
        Some(0.0),
        "must start at the oldest sample that actually exists"
    );
    assert_eq!(s.transfers, 1);
    // Only the 1,024 idle samples were available as pre-roll.
    let speech_start = s.fed.iter().position(|v| *v == (2 * FRAME_SAMPLES) as f32);
    assert_eq!(speech_start, Some(1_024));
}

#[test]
fn pre_roll_ms_zero_preserves_the_previous_behaviour() {
    let s = run(&scripted(), 0, None);
    assert_eq!(s.transfers, 0, "nothing to transfer when disabled");
    assert_eq!(
        s.fed.first().copied(),
        Some(TRIGGER_FRAME_START as f32),
        "without pre-roll the utterance starts at the trigger frame"
    );
    // And the pre-roll it would otherwise have prepended is genuinely absent.
    let with_pre_roll = run(&scripted(), 200, None);
    assert_eq!(
        with_pre_roll.fed.len() - s.fed.len(),
        3_200,
        "enabling pre-roll must add exactly 3,200 samples"
    );
}

#[test]
fn sounds_shorter_than_min_speech_never_reach_asr() {
    let cfg = EndpointConfig::default();
    assert!(cfg.min_speech_ms >= 250, "assumption for this test");
    // One loud frame (32 ms) then silence: far below min_speech_ms.
    let mut frames = Vec::new();
    let mut cursor = 0usize;
    for _ in 0..8 {
        frames.push(frame_at(cursor, 0.0));
        cursor += FRAME_SAMPLES;
    }
    frames.push(frame_at(cursor, 0.99)); // the blip
    cursor += FRAME_SAMPLES;
    for _ in 0..20 {
        frames.push(frame_at(cursor, 0.01));
        cursor += FRAME_SAMPLES;
    }

    let mut endpoint = EndpointStateMachine::new(EndpointConfig::default());
    let mut gate = SpeechGate::default();
    for f in &frames {
        endpoint.feed(gate.update(f.probability), FRAME_MS);
    }
    assert_eq!(
        endpoint.phase(),
        EndpointPhase::Silence,
        "a 32 ms blip must be rejected, not accepted as speech"
    );
    // The endpoint never fires, so nothing is committed to ASR.
    let s = run(&frames, 200, None);
    assert!(!s.endpointed, "a rejected blip must not endpoint");
}

#[test]
fn cancellation_discards_transferred_pre_roll() {
    let frames = scripted();
    // Cancel a few frames after speech starts, once pre-roll has been handed over.
    let s = run_with_cancel(&frames, 200, None, Some(12));
    assert!(s.fed.is_empty(), "cancel must discard the whole ASR buffer");
    assert!(!s.endpointed);
}

/// The engine's fixed-input cap applies to pre-roll + speech, not speech alone.
#[test]
fn the_utterance_cap_counts_pre_roll() {
    // Cap of 5,000 samples with 3,200 of pre-roll leaves room for 3 full frames.
    let s = run(&scripted(), 200, Some(5_000));
    assert!(s.capped, "cap must trigger");
    assert!(
        s.fed.len() <= 5_000 + FRAME_SAMPLES,
        "fed {} samples for a 5,000-sample cap",
        s.fed.len()
    );
    // With pre-roll disabled the same cap admits strictly more speech.
    let without = run(&scripted(), 0, Some(5_000));
    let speech_with = s.fed.iter().filter(|v| **v >= 4_000.0).count();
    let speech_without = without.fed.iter().filter(|v| **v >= 4_000.0).count();
    assert!(
        speech_without > speech_with,
        "pre-roll must consume part of the cap ({speech_without} vs {speech_with})"
    );
}

#[test]
fn retained_duration_matches_the_configured_pre_roll() {
    let mut pre = PreRoll::from_ms(200);
    let mut cursor = 0usize;
    for _ in 0..20 {
        let f: Vec<f32> = (cursor..cursor + FRAME_SAMPLES).map(|i| i as f32).collect();
        pre.push(&f);
        cursor += FRAME_SAMPLES;
    }
    // `retained_ms` reports the deliverable pre-roll, not the internal headroom.
    assert_eq!(pre.retained_ms(), 200);
    assert_eq!(pre.capacity(), 3_200);
    // One frame of headroom is retained so the unframed-tail trim still yields a
    // full 3,200 samples.
    assert_eq!(pre.len(), 3_200 + FRAME_SAMPLES);
    assert_eq!(pre.take_before(FRAME_SAMPLES).len(), 3_200);
}
