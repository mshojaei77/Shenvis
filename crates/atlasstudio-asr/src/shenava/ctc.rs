//! Greedy CTC decoding for the Shenava SentencePiece vocabulary (TODO 95).
//!
//! Contract from `preprocessor.json` / `tokens.json`:
//! `greedy argmax; drop blank, repeats, SentencePiece specials; join;
//! '▁' -> space`. Blank is id 1024; specials `<unk>`/`<spk0..3>` are ids 0–4
//! (`pad_id == unk_id == 0`).
//!
//! Repeat collapsing follows CTC semantics: a token is dropped when it equals
//! the *previous raw id*, so a blank between two identical tokens preserves
//! both. Skipped ids still advance `prev`, exactly as in the Python reference.

use serde::Deserialize;

/// SentencePiece word-boundary marker (U+2581).
pub const WORD_BOUNDARY: char = '\u{2581}';

/// Non-emitting ids: `<unk>`, `<spk0>`..`<spk3>`.
pub const SPECIAL_IDS: [u32; 5] = [0, 1, 2, 3, 4];

/// Parsed `tokens.json`.
#[derive(Debug, Clone, Deserialize)]
pub struct Vocabulary {
    pub blank_id: u32,
    pub unk_id: u32,
    pub pad_id: u32,
    pub language_id: u32,
    pub tokens: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum VocabError {
    #[error("tokens.json is invalid: {0}")]
    Json(String),
    #[error("blank_id {0} is outside the {1}-token vocabulary")]
    BlankOutOfRange(u32, usize),
}

impl Vocabulary {
    pub fn from_json_str(text: &str) -> Result<Self, VocabError> {
        let vocab: Vocabulary =
            serde_json::from_str(text).map_err(|e| VocabError::Json(e.to_string()))?;
        if vocab.blank_id as usize >= vocab.tokens.len() {
            return Err(VocabError::BlankOutOfRange(
                vocab.blank_id,
                vocab.tokens.len(),
            ));
        }
        Ok(vocab)
    }

    pub fn len(&self) -> usize {
        self.tokens.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tokens.is_empty()
    }

    /// Decode a greedy id sequence to raw ASR text.
    pub fn decode_ids(&self, ids: &[u32]) -> String {
        let mut out = String::new();
        let mut prev: i64 = -1;
        for &id in ids {
            let cur = id as i64;
            let skip = id == self.blank_id || cur == prev || SPECIAL_IDS.contains(&id);
            prev = cur;
            if skip {
                continue;
            }
            if let Some(tok) = self.tokens.get(id as usize) {
                out.push_str(tok);
            }
        }
        out.replace(WORD_BOUNDARY, " ").trim().to_string()
    }
}

/// Row-wise argmax over `[steps][classes]` logits stored row-major.
///
/// `steps` is the number of *usable* steps (`encoded_lengths`), which may be
/// smaller than the logits' padded time dimension.
pub fn greedy_argmax(logits: &[f32], steps: usize, classes: usize) -> Vec<u32> {
    let mut ids = Vec::with_capacity(steps);
    for t in 0..steps {
        let row = &logits[t * classes..(t + 1) * classes];
        let mut best = 0usize;
        let mut best_v = f32::NEG_INFINITY;
        for (i, v) in row.iter().enumerate() {
            if *v > best_v {
                best_v = *v;
                best = i;
            }
        }
        ids.push(best as u32);
    }
    ids
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vocab() -> Vocabulary {
        // ids: 0..4 specials, 5 "▁a", 6 "b", 7 "▁c", 8 blank
        Vocabulary {
            blank_id: 8,
            unk_id: 0,
            pad_id: 0,
            language_id: 2,
            tokens: vec![
                "<unk>".into(),
                "<spk0>".into(),
                "<spk1>".into(),
                "<spk2>".into(),
                "<spk3>".into(),
                "\u{2581}a".into(),
                "b".into(),
                "\u{2581}c".into(),
                "<blank>".into(),
            ],
        }
    }

    #[test]
    fn blanks_specials_and_repeats_are_dropped() {
        let v = vocab();
        assert_eq!(v.decode_ids(&[8, 5, 5, 8, 6, 1, 7, 7]), "ab c");
    }

    #[test]
    fn blank_between_repeats_preserves_both_emissions() {
        // CTC semantics: `prev` tracks the previous *raw* id, so a blank
        // between two identical tokens breaks the repeat and both are emitted.
        // This matches the Python reference exactly; the goldens depend on it.
        let v = vocab();
        assert_eq!(v.decode_ids(&[6, 8, 6]), "bb");
        // Without the intervening blank the repeat collapses.
        assert_eq!(v.decode_ids(&[6, 6]), "b");
    }

    #[test]
    fn word_boundary_becomes_space_and_edges_are_trimmed() {
        let v = vocab();
        assert_eq!(v.decode_ids(&[5, 7]), "a c");
    }

    #[test]
    fn empty_input_decodes_to_empty_string() {
        assert_eq!(vocab().decode_ids(&[]), "");
    }

    #[test]
    fn argmax_picks_the_first_maximum_per_row() {
        let logits = vec![
            0.1, 0.9, 0.2, // -> 1
            0.5, 0.5, 0.1, // ties -> first
            -3.0, -2.0, -1.0, // -> 2
        ];
        assert_eq!(greedy_argmax(&logits, 3, 3), vec![1, 0, 2]);
    }

    #[test]
    fn argmax_honours_the_usable_step_count() {
        let logits = vec![0.0, 1.0, 1.0, 0.0];
        assert_eq!(greedy_argmax(&logits, 1, 2), vec![1]);
    }

    #[test]
    fn blank_out_of_range_is_rejected() {
        let json = r#"{"blank_id":99,"unk_id":0,"pad_id":0,"language_id":2,"tokens":["a"]}"#;
        assert!(matches!(
            Vocabulary::from_json_str(json),
            Err(VocabError::BlankOutOfRange(99, 1))
        ));
    }
}
