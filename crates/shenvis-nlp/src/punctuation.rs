//! Punctuation: spoken punctuation commands (F-NLP-140), smart question mark
//! (TODO 141), and auto terminal punctuation (F-NLP-139).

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
///
/// Matched as **whole words** (see `contains_word`). Persian is agglutinative,
/// so common inflected/colloquial forms are listed explicitly rather than
/// matched by prefix: a prefix rule that accepts `چطورید` (stem `چطور`) would
/// also accept `چهل` ("forty", stem `چه`) and misclassify price statements as
/// questions. Explicit forms keep the behaviour reviewable.
const QUESTION_CUES: &[&str] = &[
    "آیا",
    "چرا",
    "کجا",
    "کجاست",
    "کجایی",
    "کجایید",
    "چه",
    "چی",
    "چیه",
    "چیست",
    "کی",
    "کیه",
    "کیست",
    "چگونه",
    "چند",
    "چندم",
    "کدام",
    "کدوم",
    "چطور",
    "چطوری",
    "چطورید",
    "چطوره",
    "مگه",
    "مگر",
];

/// Expand spoken punctuation commands into their symbols (F-NLP-140).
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
    if !has_question_cue(trimmed) {
        return input.to_string();
    }
    // Replace the final period with a Persian question mark.
    let mut out = trimmed.to_string();
    out.pop();
    out.push('؟');
    out
}

/// True when a question cue appears as a **whole word**.
///
/// Substring matching is wrong here and produced a real misclassification:
/// the cue `چه` occurs inside `چهل` ("forty"), so the statement
/// "…چهل و پنج هزار تومان است…" was being turned into a question. Cues must be
/// delimited by non-alphanumeric characters (or string edges) on both sides.
fn has_question_cue(text: &str) -> bool {
    QUESTION_CUES.iter().any(|cue| contains_word(text, cue))
}

/// Whole-word containment check (Unicode-aware via `char::is_alphanumeric`).
fn contains_word(text: &str, word: &str) -> bool {
    let mut from = 0usize;
    while let Some(rel) = text[from..].find(word) {
        let start = from + rel;
        let end = start + word.len();
        let before_ok = text[..start]
            .chars()
            .next_back()
            .map(|c| !c.is_alphanumeric())
            .unwrap_or(true);
        let after_ok = text[end..]
            .chars()
            .next()
            .map(|c| !c.is_alphanumeric())
            .unwrap_or(true);
        if before_ok && after_ok {
            return true;
        }
        // Advance past this occurrence's first char to keep scanning.
        from = start
            + text[start..]
                .chars()
                .next()
                .map(char::len_utf8)
                .unwrap_or(1);
    }
    false
}

/// Ensure the text ends with terminal punctuation (F-NLP-139).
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
    fn question_cue_must_be_a_whole_word() {
        // Regression: the cue `چه` is a substring of `چهل` ("forty"), which
        // turned a price statement into a question. Real Shenava output.
        assert_eq!(
            smart_question_mark("قیمت این کتاب چهل و پنج هزار تومان است."),
            "قیمت این کتاب چهل و پنج هزار تومان است."
        );
        // `کی` inside `کیف` must not trigger either.
        assert_eq!(smart_question_mark("کیف من گم شد."), "کیف من گم شد.");
        // A genuine cue at the start still works.
        assert_eq!(smart_question_mark("چه خبر."), "چه خبر؟");
    }

    #[test]
    fn terminal_punctuation_added_only_when_missing() {
        assert_eq!(ensure_terminal_punctuation("سلام", true), "سلام.");
        assert_eq!(ensure_terminal_punctuation("سلام.", true), "سلام.");
        assert_eq!(ensure_terminal_punctuation("چطور؟", true), "چطور؟");
        assert_eq!(ensure_terminal_punctuation("سلام", false), "سلام");
    }
}
