//! Persian evaluation corpus: raw ASR output -> expected user-facing text.
//!
//! Each case pins the **contract**, not a convenience:
//!
//! ```text
//! raw ASR output   -> immutable, stored verbatim in history
//! NLP-cleaned text -> what the user sees and what gets pasted
//! ```
//!
//! Cases sourced from real Shenava output are marked as such. Never "fix" a raw
//! string here to make a test pass — the raw layer is evidence, and if the
//! cleaned output is wrong, the pipeline is what changes.

use atlasstudio_core::settings::AppSettings;
use atlasstudio_nlp::pipeline::TextPipeline;
use atlasstudio_nlp::raw::RawTranscript;

fn clean(raw_text: &str) -> (String, String) {
    let pipeline = TextPipeline::from_settings(&AppSettings::default());
    let raw = RawTranscript::new(0, raw_text, 0);
    let processed = pipeline.process(&raw);
    (processed.raw_text, processed.normalized_text)
}

/// Real Shenava Rizeh v1.0 output for `tests/golden/wav/test2_16k.wav`
/// (see `atlasstudio-asr/tests/golden/transcripts.json`). The model genuinely
/// repeats `ساعت`; the raw transcript keeps it and the NLP layer removes it.
const GOLDEN_DILARA_RAW: &str =
    "قیمت این کتاب چهل و پنج هزار تومان است و فردا ساعت ساعت نه صبح قرار داریم.";

/// Real Shenava Rizeh v1.0 output for `tests/golden/wav/test_farid_16k.wav`.
const GOLDEN_FARID_RAW: &str = "سلام اسم من رضاست و امروز هوا آفتابی است.";

#[test]
fn golden_repetition_is_cleaned_for_the_user() {
    let (raw, cleaned) = clean(GOLDEN_DILARA_RAW);

    // The raw layer is immutable: the repetition survives verbatim.
    assert_eq!(raw, GOLDEN_DILARA_RAW);
    assert!(
        raw.contains("ساعت ساعت"),
        "raw transcript must preserve the model's repetition as evidence"
    );

    // The user-facing layer has it collapsed.
    assert_eq!(
        cleaned,
        "قیمت این کتاب چهل و پنج هزار تومان است و فردا ساعت نه صبح قرار داریم."
    );
    assert!(!cleaned.contains("ساعت ساعت"), "cleaned: {cleaned}");
    assert!(cleaned.contains("فردا ساعت نه صبح"), "cleaned: {cleaned}");
}

#[test]
fn golden_clean_transcript_is_left_alone() {
    // A transcript with nothing to fix must pass through unchanged, so the
    // cleanup cannot be "helping" by mangling good output.
    let (raw, cleaned) = clean(GOLDEN_FARID_RAW);
    assert_eq!(raw, GOLDEN_FARID_RAW);
    assert_eq!(cleaned, GOLDEN_FARID_RAW);
}

#[test]
fn spoken_form_numbers_are_preserved() {
    // Shenava emits numbers in spoken form (۴۵ -> چهل و پنج). ITN is a separate
    // display concern (TODOs 132-138); the pipeline must not mangle the words.
    let (_, cleaned) = clean(GOLDEN_DILARA_RAW);
    assert!(
        cleaned.contains("چهل و پنج هزار تومان"),
        "cleaned: {cleaned}"
    );
}

#[test]
fn repetition_of_a_meaningful_word_pair_is_not_over_collapsed() {
    // Persian legitimately repeats some words across a boundary; only
    // *adjacent identical* tokens collapse, so non-adjacent repeats stay.
    // (Auto-punctuation appends the terminal period.)
    let (_, cleaned) = clean("من رفتم و او هم رفتم");
    assert_eq!(cleaned, "من رفتم و او هم رفتم.");
}

#[test]
fn raw_text_is_never_mutated_by_processing() {
    for raw_text in [GOLDEN_DILARA_RAW, GOLDEN_FARID_RAW, "سلام سلام سلام"] {
        let (raw, _) = clean(raw_text);
        assert_eq!(raw, raw_text, "pipeline mutated the raw layer");
    }
}
