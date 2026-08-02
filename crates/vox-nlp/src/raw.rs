//! Immutable raw transcript stage (TODO 126).
//!
//! Once created, the raw text must never change — later stages operate on
//! derived layers. The type only exposes `&str` getters.

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct RawTranscript {
    pub id: u64,
    text: String,
    pub created_at: u64,
}

impl RawTranscript {
    pub fn new(id: u64, text: impl Into<String>, created_at: u64) -> Self {
        Self {
            id,
            text: text.into(),
            created_at,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_text_is_immutable_by_api() {
        let raw = RawTranscript::new(1, "سلام دنیا", 1_700_000_000);
        assert_eq!(raw.text(), "سلام دنیا");
        // No &mut accessor exists; the only way to mutate would be interior
        // mutability, which this type deliberately does not provide.
    }
}
