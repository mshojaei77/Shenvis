//! Golden parity test for the Shenava greedy CTC decoder (TODO 95).
//!
//! Runs in **normal CI**: the fixtures carry the argmax id sequence the model
//! produced, so decoding is verified without ONNX Runtime or a model download.

mod common;

use atlasstudio_asr::shenava::Vocabulary;
use common::read_golden;
use serde::Deserialize;

#[derive(Deserialize)]
struct CtcGolden {
    blank_id: u32,
    special_ids: Vec<u32>,
    argmax_ids: Vec<u32>,
    expected_text: String,
}

fn golden(name: &str) -> CtcGolden {
    serde_json::from_str(&read_golden(&format!("ctc_{name}.json"))).expect("parse ctc golden")
}

fn vocabulary() -> Vocabulary {
    Vocabulary::from_json_str(&read_golden("tokens.json")).expect("parse tokens.json")
}

fn check_ctc(name: &str) {
    let g = golden(name);
    let vocab = vocabulary();
    assert_eq!(vocab.blank_id, g.blank_id, "blank id drifted");
    assert_eq!(
        g.special_ids,
        atlasstudio_asr::shenava::ctc::SPECIAL_IDS.to_vec(),
        "special-id set drifted from the reference"
    );
    assert_eq!(
        vocab.decode_ids(&g.argmax_ids),
        g.expected_text,
        "CTC decode drifted from the Python reference for {name}"
    );
}

#[test]
fn ctc_decode_matches_python_reference_farid() {
    check_ctc("farid");
}

#[test]
fn ctc_decode_matches_python_reference_dilara() {
    check_ctc("dilara");
}

#[test]
fn vocabulary_matches_the_shipped_model_metadata() {
    let vocab = vocabulary();
    assert_eq!(vocab.len(), 1025, "vocabulary size");
    assert_eq!(vocab.blank_id, 1024);
    assert_eq!(vocab.unk_id, 0);
    assert_eq!(vocab.pad_id, 0, "pad_id == unk_id in the Shenava exports");
    assert_eq!(vocab.tokens[1024], "<blank>");
}

#[test]
fn decoded_goldens_are_persian_and_non_empty() {
    for name in ["farid", "dilara"] {
        let text = golden(name).expected_text;
        assert!(!text.is_empty(), "{name}: empty transcript");
        assert!(
            text.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)),
            "{name}: expected Persian characters"
        );
        // The raw ASR layer must not contain SentencePiece markers.
        assert!(!text.contains('\u{2581}'), "{name}: leaked ▁ marker");
        assert!(!text.contains('<'), "{name}: leaked special token");
    }
}
