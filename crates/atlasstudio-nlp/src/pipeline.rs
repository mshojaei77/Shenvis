//! The full text pipeline: immutable raw -> normalise -> snippets -> fillers
//! -> punctuation (architecture line: raw -> normalise -> punctuation, with
//! snippets and fillers inserted between, TODOs 126–145).

use std::collections::HashMap;

use atlasstudio_core::settings::{AppSettings, ZwnjPolicy};

use crate::fillers::{remove_fillers, remove_repeated_words};
use crate::normalise::{
    apply_zwnj_policy, normalise_digits, normalise_whitespace, normalise_yeh_kaf,
};
use crate::punctuation::{
    ensure_terminal_punctuation, expand_punctuation_commands, smart_question_mark,
};
use crate::raw::RawTranscript;
use crate::snippets::expand_snippets;

/// Result of running the pipeline over one raw transcript.
#[derive(Debug, Clone, PartialEq)]
pub struct ProcessedTranscript {
    pub raw_text: String,
    pub normalized_text: String,
}

pub struct TextPipeline {
    pub zwnj_policy: ZwnjPolicy,
    pub filler_removal: bool,
    pub repeated_word_cleanup: bool,
    pub auto_punctuation: bool,
    pub snippets: HashMap<String, String>,
}

impl TextPipeline {
    pub fn from_settings(s: &AppSettings) -> Self {
        Self {
            zwnj_policy: s.zwnj_policy,
            filler_removal: s.filler_removal,
            repeated_word_cleanup: s.repeated_word_cleanup,
            auto_punctuation: s.auto_punctuation,
            snippets: s.snippets.clone(),
        }
    }

    /// Process an immutable raw transcript into its derived layers.
    /// `raw` is never mutated; only read.
    pub fn process(&self, raw: &RawTranscript) -> ProcessedTranscript {
        let raw_text = raw.text().to_string();

        let mut t = normalise_yeh_kaf(&raw_text);
        t = normalise_digits(&t);
        t = normalise_whitespace(&t);
        t = apply_zwnj_policy(&t, self.zwnj_policy);
        t = expand_snippets(&t, &self.snippets);
        t = remove_fillers(&t, self.filler_removal);
        t = remove_repeated_words(&t, self.repeated_word_cleanup);
        t = expand_punctuation_commands(&t);
        t = ensure_terminal_punctuation(&t, self.auto_punctuation);
        t = smart_question_mark(&t);

        ProcessedTranscript {
            raw_text,
            normalized_text: t,
        }
    }
}

impl Default for TextPipeline {
    fn default() -> Self {
        Self::from_settings(&AppSettings::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pipe() -> TextPipeline {
        TextPipeline::default()
    }

    #[test]
    fn full_persian_sentence_pipeline() {
        let raw = RawTranscript::new(1, "اوم سلام دنیا نقطه چطورید", 1_700_000_000);
        let out = pipe().process(&raw);
        assert_eq!(out.raw_text, "اوم سلام دنیا نقطه چطورید");
        // Filler "اوم" removed; "نقطه" -> "."; terminal punctuation added, then
        // the "چطور" cue turns the final period into a Persian question mark.
        assert_eq!(out.normalized_text, "سلام دنیا. چطورید؟");
    }

    #[test]
    fn arabic_script_and_digits_normalised() {
        let raw = RawTranscript::new(2, "كتاب سال ٢٠٢٦", 1_700_000_000);
        let out = pipe().process(&raw);
        assert_eq!(out.normalized_text, "کتاب سال ۲۰۲۶.");
    }

    #[test]
    fn question_detected() {
        let raw = RawTranscript::new(3, "آیا تو می‌آیی", 1_700_000_000);
        let out = pipe().process(&raw);
        assert_eq!(out.normalized_text, "آیا تو می‌آیی؟");
    }

    #[test]
    fn snippets_expanded() {
        let mut s = AppSettings::default();
        s.snippets.insert("email".into(), "sara@x.com".into());
        let p = TextPipeline::from_settings(&s);
        let raw = RawTranscript::new(4, "send to email", 1_700_000_000);
        let out = p.process(&raw);
        assert_eq!(out.normalized_text, "send to sara@x.com.");
    }

    #[test]
    fn zwnj_policy_remove() {
        let p = TextPipeline {
            zwnj_policy: ZwnjPolicy::Remove,
            ..TextPipeline::default()
        };
        let raw = RawTranscript::new(5, "می‌روم", 1_700_000_000);
        let out = p.process(&raw);
        assert_eq!(out.normalized_text, "میروم.");
    }
}
