//! NLP layer over the **real** raw ASR output (TODOs 126, 143–145).
//!
//! The Shenava golden transcripts are the actual bytes the model produces, and
//! one of them contains a genuine ASR artifact: `ساعت ساعت` (a duplicated word).
//! The raw layer must preserve it verbatim — `raw_text` is immutable — while the
//! normalised layer must clean it up.
//!
//! These strings are copied from
//! `crates/atlasstudio-asr/tests/golden/transcripts.json`, which the model-gated
//! `shenava_golden` test asserts the engine still produces. Keeping the
//! assertion here rather than in the ASR crate preserves the split the ASR
//! goldens rely on: ASR tests assert raw text, NLP tests assert derived text.

use atlasstudio_nlp::pipeline::TextPipeline;
use atlasstudio_nlp::raw::RawTranscript;

/// Raw ASR output for `test2_16k.wav` (golden id `dilara`).
const RAW_DILARA: &str =
    "قیمت این کتاب چهل و پنج هزار تومان است و فردا ساعت ساعت نه صبح قرار داریم.";

/// Raw ASR output for `test_farid_16k.wav` (golden id `farid`).
const RAW_FARID: &str = "سلام اسم من رضاست و امروز هوا آفتابی است.";

#[test]
fn duplicated_word_from_the_asr_is_collapsed_in_the_normalised_layer() {
    let raw = RawTranscript::new(1, RAW_DILARA, 0);
    let out = TextPipeline::default().process(&raw);

    // The model really does emit ساعت twice.
    assert_eq!(
        out.raw_text.matches("ساعت").count(),
        2,
        "raw layer must preserve the ASR artifact verbatim"
    );
    // The normalised layer keeps exactly one.
    assert_eq!(
        out.normalized_text.matches("ساعت").count(),
        1,
        "repeated-word cleanup should leave a single ساعت, got {:?}",
        out.normalized_text
    );
    assert_eq!(
        out.normalized_text,
        "قیمت این کتاب چهل و پنج هزار تومان است و فردا ساعت نه صبح قرار داریم."
    );
}

#[test]
fn raw_text_is_never_mutated_by_the_pipeline() {
    for text in [RAW_DILARA, RAW_FARID] {
        let raw = RawTranscript::new(2, text, 0);
        let out = TextPipeline::default().process(&raw);
        assert_eq!(out.raw_text, text, "raw_text must be byte-identical");
    }
}

#[test]
fn clean_asr_output_survives_normalisation_unchanged() {
    // farid has no artifacts and already ends in a period: the pipeline must not
    // invent changes.
    let raw = RawTranscript::new(3, RAW_FARID, 0);
    let out = TextPipeline::default().process(&raw);
    assert_eq!(out.normalized_text, RAW_FARID);
}

#[test]
fn cleanup_is_opt_out_not_forced() {
    // With repeated-word cleanup disabled the duplicate is preserved, so the
    // behaviour is a user setting rather than an unconditional rewrite.
    let pipeline = TextPipeline {
        repeated_word_cleanup: false,
        ..TextPipeline::default()
    };
    let raw = RawTranscript::new(4, RAW_DILARA, 0);
    let out = pipeline.process(&raw);
    assert_eq!(out.normalized_text.matches("ساعت").count(), 2);
}
