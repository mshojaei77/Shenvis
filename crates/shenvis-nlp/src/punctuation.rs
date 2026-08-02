//! Punctuation: spoken punctuation commands (TODO 140), smart question mark
//! (TODO 141), and auto terminal punctuation (TODO 139).

/// Spoken punctuation commands, bilingual (Persian-first).
const PUNCTUATION_COMMANDS: &[(&str, &str)] = &[
    ("نقطه", "."),
    ("ویرگول", ","),
    ("علامت سوال", "؟"),
    ("علامت تعجب", "!"),
    ("دو نقطه", ":"),
    ("خط جدید", "\n"),
    ("پاراگراف", "\n\n"),
    ("period", "."),
    ("comma", ","),
    ("question mark", "?"),
    ("exclamation mark", "!"),
    ("colon", ":"),
    ("new line", "\n"),
    ("new paragraph", "\n\n"),
];

/// Question cue words that make a Persian sentence interrogative.
const QUESTION_CUES: &[&str] = &[
    "آیا",
    "چرا",
    "کجا",
    "چه",
    "کی",
    "چگونه",
    "چند",
    "کدام",
    "چطور",
    "مگه",
    "مگر",
];

/// Expand spoken punctuation commands into their symbols (TODO 140).
pub fn expand_punctuation_commands(input: &str) -> String {
    let mut out = input.to_string();
    for (word, symbol) in PUNCTUATION_COMMANDS {
        out = replace_word_boundary(&out, word, symbol);
    }
    out
}

/// If the text ends with a period but the sentence is interrogative, use a
/// Persian question mark instead (TODO 141).
pub fn smart_question_mark(input: &str) -> String {
    let trimmed = input.trim_end();
    if !trimmed.ends_with('.') {
        return input.to_string();
    }
    let has_cue = QUESTION_CUES.iter().any(|cue| trimmed.contains(cue));
    if has_cue {
        // Replace the final period with a Persian question mark.
        let mut out = trimmed.to_string();
        out.pop();
        out.push('؟');
        out
    } else {
        input.to_string()
    }
}

/// Ensure the text ends with terminal punctuation (TODO 139).
pub fn ensure_terminal_punctuation(input: &str, enabled: bool) -> String {
    if !enabled {
        return input.to_string();
    }
    let trimmed = input.trim_end();
    if trimmed.is_empty() {
        return input.to_string();
    }
    let last = trimmed.chars().last().unwrap();
    if ".!?؟…".contains(last) {
        input.to_string()
    } else {
        let mut out = trimmed.to_string();
        out.push('.');
        out
    }
}

/// Replace `word` with `replacement` only when it appears as a whole word.
/// Punctuation symbols attach to the previous word (no space before) and are
/// followed by one space; line breaks trim surrounding spaces.
fn replace_word_boundary(text: &str, word: &str, replacement: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(pos) = rest.find(word) {
        let before = &rest[..pos];
        let after = &rest[pos + word.len()..];
        let starts_ok = pos == 0
            || before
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
            result.push_str(before.trim_end());
            result.push_str(replacement);
            let after = after.trim_start();
            if !replacement.contains('\n') {
                result.push(' ');
            }
            rest = after;
        } else {
            result.push_str(&rest[..pos + word.len()]);
            rest = &rest[pos + word.len()..];
        }
    }
    result.push_str(rest);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn punctuation_commands_persian() {
        assert_eq!(
            expand_punctuation_commands("سلام نقطه دنیا ویرگول چطورید"),
            "سلام. دنیا, چطورید"
        );
    }

    #[test]
    fn punctuation_commands_english() {
        assert_eq!(
            expand_punctuation_commands("hello period world"),
            "hello. world"
        );
        assert_eq!(
            expand_punctuation_commands("line one new line line two"),
            "line one\nline two"
        );
    }

    #[test]
    fn word_boundary_not_replaced_inside_word() {
        // "نقطه" must not be replaced inside "نقطهای" or "النقطه"
        assert_eq!(expand_punctuation_commands("نقطهای"), "نقطهای");
    }

    #[test]
    fn smart_question_mark_for_question_cues() {
        assert_eq!(smart_question_mark("آیا تو می‌آیی."), "آیا تو می‌آیی؟");
        assert_eq!(smart_question_mark("کی می‌رسی."), "کی می‌رسی؟");
        assert_eq!(smart_question_mark("من رفتم."), "من رفتم.");
    }

    #[test]
    fn terminal_punctuation_added_only_when_missing() {
        assert_eq!(ensure_terminal_punctuation("سلام", true), "سلام.");
        assert_eq!(ensure_terminal_punctuation("سلام.", true), "سلام.");
        assert_eq!(ensure_terminal_punctuation("چطور؟", true), "چطور؟");
        assert_eq!(ensure_terminal_punctuation("سلام", false), "سلام");
    }
}
