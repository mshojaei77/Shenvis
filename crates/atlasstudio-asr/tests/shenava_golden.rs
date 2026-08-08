//! Model-gated golden transcription tests — the Step 1 acceptance test (TODO 95).
//!
//! Requires the `shenava` feature (links ONNX Runtime) **and** an installed
//! model. Point `ATLASSTUDIO_MODELS_DIR` at a models root containing the model the
//! goldens were generated with; without it the tests skip **loudly** rather than
//! silently passing.
//!
//! ```text
//! ATLASSTUDIO_MODELS_DIR=/path/to/models \
//!   cargo test -p atlasstudio-asr --features shenava shenava_golden
//! ```
//!
//! Assertions are on the **raw ASR transcript**. Normalisation and punctuation
//! belong to the `atlasstudio-nlp` tests.

#![cfg(feature = "shenava")]

mod common;

use std::path::PathBuf;

use atlasstudio_asr::engine::AsrEngine;
use atlasstudio_asr::shenava::fbank;
use atlasstudio_asr::shenava::{ModelLayout, ShenavaAdapter};
use common::{load_wav16k, read_golden};
use serde::Deserialize;

#[derive(Deserialize)]
struct Transcripts {
    model_dir: String,
    onnxruntime: String,
    items: std::collections::BTreeMap<String, Item>,
}

#[derive(Deserialize)]
struct Item {
    source_wav: String,
    usable_frames: usize,
    encoded_lengths: usize,
    raw_transcript: String,
}

fn transcripts() -> Transcripts {
    serde_json::from_str(&read_golden("transcripts.json")).expect("parse transcripts.json")
}

/// Resolve the *same* model the goldens were generated with, or `None` to skip.
///
/// Requiring the exact model id means a transcript mismatch can never be
/// explained away as "a different checkpoint".
fn layout_for(model_dir: &str) -> Option<ModelLayout> {
    let root = match std::env::var("ATLASSTUDIO_MODELS_DIR") {
        Ok(v) if !v.trim().is_empty() => PathBuf::from(v),
        _ => {
            eprintln!(
                "SKIP: set ATLASSTUDIO_MODELS_DIR to a models root containing shenava-{model_dir}/"
            );
            return None;
        }
    };
    let id = format!("shenava-{model_dir}");
    match ModelLayout::discover(root.join(&id)) {
        Ok(l) => Some(l),
        Err(e) => {
            eprintln!("SKIP: {id} not installed under ATLASSTUDIO_MODELS_DIR: {e}");
            None
        }
    }
}

/// The acceptance test: both golden Persian WAVs must transcribe to the exact
/// raw text the validated Python pipeline produced.
#[test]
fn shenava_golden_transcripts_match_exactly() {
    let golden = transcripts();
    let Some(layout) = layout_for(&golden.model_dir) else {
        return;
    };
    eprintln!(
        "model={} (goldens from onnxruntime {}, ort rc.10 wraps ORT 1.22)",
        layout.id, golden.onnxruntime
    );
    let mut adapter = ShenavaAdapter::from_layout(&layout, 4).expect("load Shenava adapter");

    for (name, item) in &golden.items {
        let samples = load_wav16k(&item.source_wav);
        let got = adapter
            .transcribe_samples(&samples)
            .unwrap_or_else(|e| panic!("{name}: inference failed: {e}"));
        assert_eq!(
            got, item.raw_transcript,
            "\n{name} raw transcript mismatch\n  rust  : {got}\n  python: {}\n",
            item.raw_transcript
        );
        eprintln!(
            "[{name}] OK ({} frames -> {} steps): {got}",
            item.usable_frames, item.encoded_lengths
        );
    }
}

/// Same transcripts through the streaming `AsrEngine` lifecycle
/// (start → push_audio in 20 ms blocks → final_result), proving the buffering
/// path agrees with the direct path.
///
/// Uses the final-only adapter so a concurrent partial decode cannot influence
/// the timing of this assertion; partials get their own test below.
#[test]
fn shenava_golden_transcripts_match_through_the_engine_trait() {
    let golden = transcripts();
    let Some(layout) = layout_for(&golden.model_dir) else {
        return;
    };
    let mut adapter =
        ShenavaAdapter::from_layout_final_only(&layout, 4).expect("load Shenava adapter");
    assert!(!adapter.capabilities().streaming, "graph is full-utterance");
    assert!(adapter.capabilities().persian);
    assert_eq!(adapter.max_utterance_ms(), Some(fbank::MAX_INPUT_MS));

    for (name, item) in &golden.items {
        let samples = load_wav16k(&item.source_wav);
        adapter.start().expect("start");
        assert!(
            adapter.partial_result().is_none(),
            "final-only adapter must never publish partials"
        );
        for block in samples.chunks(320) {
            adapter.push_audio(block).expect("push_audio");
        }
        assert_eq!(adapter.dropped_samples(), 0, "{name}: audio was dropped");
        let got = adapter.final_result().expect("final_result");
        adapter.stop();
        assert_eq!(got, item.raw_transcript, "{name} via engine trait");
    }
}

/// Partial inference must be throttled, single-flight, and must not corrupt the
/// final result. Also checks that a partial does not leak across utterances.
#[test]
fn partials_are_throttled_and_do_not_disturb_the_final_result() {
    use std::time::{Duration, Instant};

    let golden = transcripts();
    let Some(layout) = layout_for(&golden.model_dir) else {
        return;
    };
    let (name, item) = golden
        .items
        .iter()
        .next()
        .expect("at least one golden item");

    let mut adapter = ShenavaAdapter::from_layout(&layout, 4).expect("load Shenava adapter");
    let samples = load_wav16k(&item.source_wav);

    adapter.start().expect("start");
    assert!(
        adapter.partial_result().is_none(),
        "no partial before any audio"
    );
    // Feed in realtime-ish 20 ms blocks so the throttle has wall time to act.
    for block in samples.chunks(320) {
        adapter.push_audio(block).expect("push_audio");
    }
    // Give the worker a bounded window to publish at least one partial.
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut partial = None;
    while Instant::now() < deadline {
        if let Some(text) = adapter.partial_result() {
            partial = Some(text);
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let partial = partial.expect("expected at least one partial hypothesis");
    assert!(
        !partial.is_empty(),
        "partial must not be empty when present"
    );
    assert!(
        partial
            .chars()
            .any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)),
        "partial should be Persian text, got {partial:?}"
    );

    // The final result must still be exact, regardless of partial activity.
    let got = adapter.final_result().expect("final_result");
    assert_eq!(got, item.raw_transcript, "{name} final after partials");

    // A new utterance must not inherit the previous partial.
    adapter.start().expect("restart");
    assert!(
        adapter.partial_result().is_none(),
        "partial leaked across utterances"
    );
    adapter.stop();
}

/// `stop()` must terminate a running decode rather than block until it
/// finishes; the adapter must stay usable afterwards.
#[test]
fn stop_cancels_a_running_partial_promptly() {
    use std::time::{Duration, Instant};

    let golden = transcripts();
    let Some(layout) = layout_for(&golden.model_dir) else {
        return;
    };
    let item = golden.items.values().next().expect("a golden item");
    let mut adapter = ShenavaAdapter::from_layout(&layout, 4).expect("load Shenava adapter");
    let samples = load_wav16k(&item.source_wav);

    adapter.start().expect("start");
    for block in samples.chunks(320) {
        adapter.push_audio(block).expect("push_audio");
    }
    let started = Instant::now();
    adapter.stop();
    let elapsed = started.elapsed();
    // Terminating must not wait out a full ~600 ms decode plus queue.
    assert!(
        elapsed < Duration::from_secs(3),
        "stop() took {elapsed:?}; cancellation is not working"
    );

    // Still usable: a fresh utterance produces the exact transcript.
    adapter.start().expect("restart");
    for block in samples.chunks(320) {
        adapter.push_audio(block).expect("push_audio");
    }
    let got = adapter.final_result().expect("final_result after cancel");
    adapter.stop();
    assert_eq!(got, item.raw_transcript, "final result after cancellation");
}

#[test]
fn lifecycle_violations_are_rejected() {
    let golden = transcripts();
    let Some(layout) = layout_for(&golden.model_dir) else {
        return;
    };
    let mut adapter = ShenavaAdapter::from_layout(&layout, 2).expect("load Shenava adapter");
    assert!(
        adapter.push_audio(&[0.0; 320]).is_err(),
        "push before start"
    );
    assert!(adapter.final_result().is_err(), "final before start");
    adapter.start().expect("start");
    adapter.stop();
    assert!(adapter.push_audio(&[0.0; 320]).is_err(), "push after stop");
}

/// Audio beyond the model's 2005-frame window must be dropped **and counted**,
/// never silently truncated.
#[test]
fn overlong_audio_is_capped_and_counted() {
    let golden = transcripts();
    let Some(layout) = layout_for(&golden.model_dir) else {
        return;
    };
    let mut adapter = ShenavaAdapter::from_layout(&layout, 2).expect("load Shenava adapter");
    adapter.start().expect("start");
    let overshoot = 8_000; // 0.5 s past the cap
    let blob = vec![0.0f32; fbank::MAX_SAMPLES + overshoot];
    for block in blob.chunks(320) {
        adapter.push_audio(block).expect("push_audio");
    }
    assert_eq!(adapter.dropped_samples(), overshoot);
    assert!(adapter.buffered_ms() <= fbank::MAX_INPUT_MS);
    adapter.stop();
}
