//! Persian/Latin script normalisation (TODOs 127–132).

use atlasstudio_core::settings::ZwnjPolicy;

/// Normalise Arabic Yeh (ي U+064A) and final Yeh (ى U+0649) to Persian Yeh (ی U+06CC),
/// and Arabic Kaf (ك U+0643) to Persian Kaf (ک U+06A9). TODO 127/128.
pub fn normalise_yeh_kaf(input: &str) -> String {
    input
        .chars()
        .map(|c| match c {
            '\u{064A}' | '\u{0649}' => '\u{06CC}', // Arabic yeh / alef maksura -> Persian yeh
            '\u{0643}' => '\u{06A9}',              // Arabic kaf -> Persian kaf
            _ => c,
        })
        .collect()
}

/// Collapse runs of whitespace to a single space and trim (TODO 129).
pub fn normalise_whitespace(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Apply the ZWNJ policy (TODO 130/131).
pub fn apply_zwnj_policy(input: &str, policy: ZwnjPolicy) -> String {
    match policy {
        ZwnjPolicy::Keep => input.to_string(),
        ZwnjPolicy::Remove => input.replace('\u{200C}', ""),
    }
}

/// Normalise Arabic-Indic digits (٠١٢٣٤٥٦٧٨٩) to Persian digits (۰۱۲۳۴۵۶۷۸۹).
/// Latin digits are preserved (mixed code switching, TODO 132).
pub fn normalise_digits(input: &str) -> String {
    let arabic = "٠١٢٣٤٥٦٧٨٩";
    let persian = "۰۱۲۳۴۵۶۷۸۹";
    let map: Vec<(char, char)> = arabic.chars().zip(persian.chars()).collect();
    input
        .chars()
        .map(|c| {
            map.iter()
                .find(|(a, _)| *a == c)
                .map(|(_, p)| *p)
                .unwrap_or(c)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yeh_forms_normalise_to_persian_yeh() {
        assert_eq!(normalise_yeh_kaf("مي"), "می");
        assert_eq!(normalise_yeh_kaf("این ى آن"), "این ی آن");
    }

    #[test]
    fn kaf_normalises_to_persian_kaf() {
        assert_eq!(normalise_yeh_kaf("كتاب"), "کتاب");
    }

    #[test]
    fn mixed_arabic_persian_text() {
        assert_eq!(normalise_yeh_kaf("ميكروفون ی ى"), "میکروفون ی ی");
    }

    #[test]
    fn whitespace_collapses_and_trims() {
        assert_eq!(normalise_whitespace("  سلام   دنیا \n\t"), "سلام دنیا");
    }

    #[test]
    fn zwnj_keep_vs_remove() {
        let text = "می‌روم"; // می + ZWNJ + روم
        assert_eq!(apply_zwnj_policy(text, ZwnjPolicy::Keep), "می‌روم");
        assert_eq!(apply_zwnj_policy(text, ZwnjPolicy::Remove), "میروم");
    }

    #[test]
    fn arabic_indic_digits_become_persian() {
        assert_eq!(normalise_digits("سال ٢٠٢٦"), "سال ۲۰۲۶");
        assert_eq!(normalise_digits("123 ۴۵۶"), "123 ۴۵۶"); // Latin preserved
    }
}
