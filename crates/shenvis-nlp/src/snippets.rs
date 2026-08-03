//! Voice snippet/expansion table (TODO 162, F-NLP-162: "say email -> full address").

use std::collections::HashMap;

/// Expand snippet words to their replacements when they appear as whole words.
pub fn expand_snippets(input: &str, snippets: &HashMap<String, String>) -> String {
    if snippets.is_empty() {
        return input.to_string();
    }
    let mut result = input.to_string();
    for (word, replacement) in snippets {
        result = replace_word_boundary(&result, word, replacement);
    }
    result
}

/// Replace `word` with `replacement` only at whole-word boundaries
/// (case-insensitive for ASCII).
fn replace_word_boundary(text: &str, word: &str, replacement: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(lower_pos) = rest.to_lowercase().find(&word.to_lowercase()) {
        let (before, tail) = rest.split_at(lower_pos);
        let (match_slice, after) = tail.split_at(word.len());
        let starts_ok = before
            .chars()
            .next_back()
            .map(|c| !c.is_alphanumeric())
            .unwrap_or(true);
        let ends_ok = after
            .chars()
            .next()
            .map(|c| !c.is_alphanumeric())
            .unwrap_or(true);
        if starts_ok && ends_ok {
            out.push_str(before);
            out.push_str(replacement);
            rest = after;
        } else {
            out.push_str(before);
            out.push_str(match_slice);
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_at_word_boundary() {
        let mut s = HashMap::new();
        s.insert("email".to_string(), "sara@example.com".to_string());
        assert_eq!(
            expand_snippets("send to email now", &s),
            "send to sara@example.com now"
        );
    }

    #[test]
    fn case_insensitive_ascii() {
        let mut s = HashMap::new();
        s.insert("email".to_string(), "x@y.com".to_string());
        assert_eq!(expand_snippets("Email me", &s), "x@y.com me");
    }

    #[test]
    fn does_not_expand_inside_words() {
        let mut s = HashMap::new();
        s.insert("email".to_string(), "x@y.com".to_string());
        assert_eq!(expand_snippets("emailing now", &s), "emailing now");
    }

    #[test]
    fn persian_snippets() {
        let mut s = HashMap::new();
        s.insert("نشانی".to_string(), "تهران، خیابان ولیعصر".to_string());
        assert_eq!(
            expand_snippets("بفرست به نشانی", &s),
            "بفرست به تهران، خیابان ولیعصر"
        );
    }
}
