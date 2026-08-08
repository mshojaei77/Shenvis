//! Filler-word removal (F-NLP-143) and repeated-word cleanup (TODO 144).
//! Bilingual: Persian fillers first, then common English fillers.

/// Filler tokens removed when they appear as standalone words.
const FILLERS: &[&str] = &[
    // Persian
    "اوم", "امم", "همم", "اِم", "آهم", "هوم", "مثلا", "خب", "بله", // English
    "um", "uh", "hmm", "erm", "er", "ah", "like",
];

/// Remove standalone filler words (F-NLP-143).
pub fn remove_fillers(input: &str, enabled: bool) -> String {
    if !enabled {
        return input.to_string();
    }
    input
        .split_whitespace()
        .filter(|w| !FILLERS.contains(w))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Collapse adjacent repeated words, e.g. "the the cat" -> "the cat",
/// "من من رفتم" -> "من رفتم" (TODO 144).
pub fn remove_repeated_words(input: &str, enabled: bool) -> String {
    if !enabled {
        return input.to_string();
    }
    let words: Vec<&str> = input.split_whitespace().collect();
    let mut out: Vec<&str> = Vec::with_capacity(words.len());
    for w in words {
        if out.last().copied() != Some(w) {
            out.push(w);
        }
    }
    out.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persian_fillers_removed() {
        assert_eq!(remove_fillers("اوم من رفتم خب", true), "من رفتم");
        assert_eq!(remove_fillers("من همم رفتم", true), "من رفتم");
    }

    #[test]
    fn english_fillers_removed() {
        assert_eq!(remove_fillers("um I think uh yes", true), "I think yes");
    }

    #[test]
    fn disabled_keeps_fillers() {
        assert_eq!(remove_fillers("اوم من رفتم", false), "اوم من رفتم");
    }

    #[test]
    fn repeated_words_collapse() {
        assert_eq!(remove_repeated_words("the the cat", true), "the cat");
        assert_eq!(remove_repeated_words("من من رفتم", true), "من رفتم");
    }

    #[test]
    fn non_adjacent_repeats_kept() {
        assert_eq!(remove_repeated_words("the cat the", true), "the cat the");
    }
}
