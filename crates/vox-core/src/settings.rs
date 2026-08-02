//! User settings (TODO 45 searchable settings, TODO 44 Persian-first locale,
//! TODO 131 ZWNJ policy, TODO 143 filler removal, TODO 59 themes).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    Fa,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ZwnjPolicy {
    /// Keep ZWNJ as recognised by the ASR engine (default, TODO 130).
    #[default]
    Keep,
    /// Remove ZWNJ (joins ‌می‌روم into می‌روم without the half-space).
    Remove,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub theme: Theme,
    pub language: Language,
    pub zwnj_policy: ZwnjPolicy,
    pub filler_removal: bool,
    pub repeated_word_cleanup: bool,
    pub auto_punctuation: bool,
    /// Voice snippet expansions: "email" -> "name@example.com" (TODO 21).
    pub snippets: HashMap<String, String>,
    pub push_to_talk_hotkey: String,
    pub toggle_hotkey: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: Theme::Dark,
            language: Language::Fa,
            zwnj_policy: ZwnjPolicy::Keep,
            filler_removal: true,
            repeated_word_cleanup: true,
            auto_punctuation: true,
            snippets: HashMap::from([
                ("email".to_string(), "example@example.com".to_string()),
                ("phone".to_string(), "+98 912 000 0000".to_string()),
            ]),
            push_to_talk_hotkey: "Ctrl+Shift+Space".to_string(),
            toggle_hotkey: "Ctrl+Shift+Alt+Space".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_roundtrip_json() {
        let s = AppSettings::default();
        let json = serde_json::to_string(&s).unwrap();
        let back: AppSettings = serde_json::from_str(&json).unwrap();
        assert_eq!(s, back);
    }
}
