//! User settings (F-UI-045 searchable settings, TODO 44 Persian-first locale,
//! TODO 131 ZWNJ policy, F-NLP-143 filler removal, TODO 59 themes).
//!
//! This is the **persisted** document. Nothing transient belongs here: no
//! `Listening` flag, no current RMS, no partial text, no active session id, no
//! temporary microphone-test path. `settings_keys_contain_no_transient_state`
//! enforces that against the serialised form.
//!
//! Persistence lives in `atlasstudio-storage` (one SQLite database shared with the
//! CLI). This module owns the *shape*, the defaults, validation, and recovery
//! from invalid values — so a corrupt document degrades to a usable app with a
//! warning instead of failing to start.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// Schema version of the settings document.
///
/// Bump when a field is added, removed, or changes meaning, and extend
/// `atlasstudio_storage::settings::migrate`.
pub const SETTINGS_VERSION: u32 = 3;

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

impl Language {
    /// Text direction for the first render. Persian must be RTL before any
    /// layout happens, which is why settings load ahead of the UI.
    pub fn is_rtl(&self) -> bool {
        matches!(self, Language::Fa)
    }

    pub fn direction(&self) -> &'static str {
        if self.is_rtl() {
            "rtl"
        } else {
            "ltr"
        }
    }
}

/// How quickly the VAD accepts speech onset. These IDs are persisted so the
/// user-facing preset remains stable even when the resolved timings evolve.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DetectionPreset {
    Conservative,
    #[default]
    Balanced,
    Sensitive,
}

/// How trailing silence is treated before an utterance is committed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PausePreset {
    Fast,
    #[default]
    Balanced,
    Patient,
}

/// Which ASR engine family to use (TODO 92, F-ASR-92).
///
/// `engine` (the *running* engine) is runtime state and must never be
/// persisted — this is the user's *preference*, hence the `preferred` prefix.
/// `Auto` picks the first available engine in this order: Shenava (Persian
/// ONNX), Vosk, whisper.cpp, sidecar (Qwen3-ASR etc. over localhost).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum EnginePreference {
    /// First engine that has a usable model installed.
    #[default]
    Auto,
    /// Shenava ONNX (Persian, CC-BY-NC-4.0 models).
    Shenava,
    /// Vosk (Apache-2.0; Persian + English small models).
    Vosk,
    /// whisper.cpp (MIT GGML models; English-first).
    Whisper,
    /// Out-of-process ASR service on localhost (Qwen3-ASR etc.).
    Sidecar,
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

/// Input gain policy (TODO 55).
///
/// Mirrors `atlasstudio_audio::GainMode`; the conversion lives in `atlasstudio-audio`
/// (which depends on this crate) so the settings document does not drag the
/// audio stack into every consumer.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", tag = "mode", content = "value")]
pub enum GainSetting {
    /// Bit-identical passthrough.
    #[default]
    Neutral,
    /// Bounded automatic boost for quiet microphones.
    Quiet,
    /// Explicit factor, clamped to 0.25–4.0 on validation.
    Manual(f32),
}

pub const MIN_MANUAL_GAIN: f32 = 0.25;
pub const MAX_MANUAL_GAIN: f32 = 4.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub theme: Theme,
    pub language: Language,
    pub zwnj_policy: ZwnjPolicy,
    pub filler_removal: bool,
    pub repeated_word_cleanup: bool,
    pub auto_punctuation: bool,
    /// Voice snippet expansions: "email" -> "name@example.com" (F-NLP-162).
    pub snippets: HashMap<String, String>,
    pub push_to_talk_hotkey: String,
    pub toggle_hotkey: String,
    /// Preferred input device name. `None` means the system default.
    #[serde(default)]
    pub input_device: Option<String>,
    /// Input gain policy applied to recording and dictation.
    #[serde(default)]
    pub gain: GainSetting,
    /// Persisted endpointing preset IDs (TODO 79).
    #[serde(default)]
    pub detection_preset: DetectionPreset,
    #[serde(default)]
    pub pause_preset: PausePreset,
    /// Whether regular Dictation uses speech detection to segment speech.
    /// Defaults to false so user-controlled dictation remains continuous.
    #[serde(default)]
    pub dictation_vad_enabled: bool,
    /// User's ASR engine choice. Runtime engine state lives separately and is
    /// never persisted (see `settings_keys_contain_no_transient_state`).
    #[serde(default)]
    pub preferred_engine: EnginePreference,
    /// Endpoint of the sidecar ASR service, when `preferred_engine` is
    /// `Sidecar`. Host must be loopback; port defaults to 8765.
    #[serde(default)]
    pub sidecar_endpoint: Option<String>,
    /// Fields written by a newer build.
    ///
    /// Kept verbatim so a downgrade does not silently delete a newer version's
    /// configuration; the newer build sees its own keys again on upgrade.
    #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
    pub unknown: BTreeMap<String, serde_json::Value>,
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
            input_device: None,
            gain: GainSetting::Neutral,
            detection_preset: DetectionPreset::Balanced,
            pause_preset: PausePreset::Balanced,
            dictation_vad_enabled: false,
            preferred_engine: EnginePreference::Auto,
            sidecar_endpoint: None,
            unknown: BTreeMap::new(),
        }
    }
}

/// A single rejected or repaired value, phrased for a user-visible warning.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsIssue {
    /// camelCase field name as stored.
    pub field: String,
    pub message: String,
}

impl SettingsIssue {
    pub fn new(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            message: message.into(),
        }
    }
}

impl AppSettings {
    /// Reject a settings document that must not be committed.
    ///
    /// Called **before** any write, so a partially valid update never reaches
    /// the database and never replaces the in-memory settings.
    pub fn validate(&self) -> Result<(), Vec<SettingsIssue>> {
        let mut issues = Vec::new();

        for (field, value) in [
            ("pushToTalkHotkey", &self.push_to_talk_hotkey),
            ("toggleHotkey", &self.toggle_hotkey),
        ] {
            if let Err(msg) = validate_shortcut(value) {
                issues.push(SettingsIssue::new(field, msg));
            }
        }

        if self
            .push_to_talk_hotkey
            .eq_ignore_ascii_case(&self.toggle_hotkey)
        {
            issues.push(SettingsIssue::new(
                "toggleHotkey",
                "push-to-talk and toggle cannot use the same shortcut",
            ));
        }

        if let GainSetting::Manual(f) = self.gain {
            if !f.is_finite() || !(MIN_MANUAL_GAIN..=MAX_MANUAL_GAIN).contains(&f) {
                issues.push(SettingsIssue::new(
                    "gain",
                    format!("manual gain {f} is outside {MIN_MANUAL_GAIN}–{MAX_MANUAL_GAIN}"),
                ));
            }
        }

        if let Some(name) = &self.input_device {
            if name.trim().is_empty() {
                issues.push(SettingsIssue::new(
                    "inputDevice",
                    "device name is empty; use null for the system default",
                ));
            }
        }

        for key in self.snippets.keys() {
            if key.trim().is_empty() {
                issues.push(SettingsIssue::new(
                    "snippets",
                    "snippet trigger cannot be empty",
                ));
                break;
            }
        }

        // The sidecar endpoint must stay on this machine: a non-loopback host
        // would send audio off-box, violating the offline/privacy gate.
        if let Some(endpoint) = &self.sidecar_endpoint {
            if endpoint.trim().is_empty() {
                issues.push(SettingsIssue::new(
                    "sidecarEndpoint",
                    "sidecar endpoint is empty; use null for the default",
                ));
            } else if !endpoint_is_loopback(endpoint) {
                issues.push(SettingsIssue::new(
                    "sidecarEndpoint",
                    "sidecar endpoint must be a loopback address (127.0.0.0/8, ::1) — no remote ASR",
                ));
            }
        }

        if issues.is_empty() {
            Ok(())
        } else {
            Err(issues)
        }
    }
}

/// True when `endpoint` is a `scheme://host[:port]` whose host resolves to a
/// loopback address. Parsed conservatively: anything unparseable is rejected.
pub fn endpoint_is_loopback(endpoint: &str) -> bool {
    let rest = endpoint
        .strip_prefix("http://")
        .or_else(|| endpoint.strip_prefix("https://"));
    let Some(rest) = rest else {
        return false;
    };
    let host = rest.split('/').next().unwrap_or("");
    // Bracket form `[::1]:8766` -> `::1`; bare `127.0.0.1:8765` -> port split
    // on `:` is safe because an IPv4/IPv6 host has no `:` left after brackets.
    let host = if let Some(stripped) = host.strip_prefix('[') {
        stripped.split(']').next().unwrap_or("")
    } else {
        host.split(':').next().unwrap_or("")
    };
    if host.is_empty() {
        return false;
    }
    host == "localhost" || host == "127.0.0.1" || host == "::1" || host.starts_with("127.")
}

/// Shape check for an accelerator string such as `Ctrl+Shift+Space`.
/// Deliberately conservative and backend-agnostic: it rejects what is obviously
/// unusable so an invalid value cannot overwrite a working one. The desktop
/// additionally parses through the global-shortcut plugin, which is the
/// authority on what the OS will actually accept.
pub fn validate_shortcut(spec: &str) -> Result<(), String> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return Err("shortcut is empty".into());
    }
    if trimmed.ends_with('+') || trimmed.starts_with('+') || trimmed.contains("++") {
        return Err(format!("malformed shortcut {spec:?}"));
    }

    let parts: Vec<&str> = trimmed.split('+').map(str::trim).collect();
    if parts.iter().any(|p| p.is_empty()) {
        return Err(format!("malformed shortcut {spec:?}"));
    }

    const MODIFIERS: [&str; 8] = [
        "ctrl", "control", "shift", "alt", "option", "super", "cmd", "meta",
    ];
    let (mods, key) = parts.split_at(parts.len() - 1);
    let key = key[0];

    if mods.is_empty() {
        return Err(format!(
            "{spec:?} has no modifier; a bare key would capture all typing"
        ));
    }
    for m in mods {
        if !MODIFIERS.contains(&m.to_ascii_lowercase().as_str()) {
            return Err(format!("{m:?} is not a modifier"));
        }
    }
    if MODIFIERS.contains(&key.to_ascii_lowercase().as_str()) {
        return Err(format!("{spec:?} ends with a modifier, not a key"));
    }
    Ok(())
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

    #[test]
    fn endpoint_preset_ids_are_persisted_with_balanced_defaults() {
        let value = serde_json::to_value(AppSettings::default()).unwrap();
        assert_eq!(value["detectionPreset"], "balanced");
        assert_eq!(value["pausePreset"], "balanced");
        assert_eq!(value["dictationVadEnabled"], false);
    }

    #[test]
    fn defaults_are_valid() {
        AppSettings::default()
            .validate()
            .expect("defaults must pass");
    }

    #[test]
    fn dictation_vad_is_opt_in_by_default() {
        assert!(!AppSettings::default().dictation_vad_enabled);
    }

    #[test]
    fn persian_is_rtl_and_english_is_not() {
        assert!(Language::Fa.is_rtl());
        assert_eq!(Language::Fa.direction(), "rtl");
        assert!(!Language::En.is_rtl());
        assert_eq!(Language::En.direction(), "ltr");
    }

    #[test]
    fn valid_shortcuts_are_accepted() {
        for good in [
            "Ctrl+Shift+Space",
            "Ctrl+Shift+Alt+Space",
            "Alt+F4",
            "Super+D",
            "cmd+shift+k",
        ] {
            validate_shortcut(good).unwrap_or_else(|e| panic!("{good} rejected: {e}"));
        }
    }

    #[test]
    fn invalid_shortcuts_are_rejected() {
        for bad in [
            "",
            "   ",
            "Space",           // no modifier: would swallow the space bar
            "Ctrl+",           // trailing plus
            "+Space",          // leading plus
            "Ctrl++Space",     // empty component
            "Ctrl+Shift",      // ends with a modifier
            "Ctrl+Shft+Space", // typo in a modifier
        ] {
            assert!(
                validate_shortcut(bad).is_err(),
                "{bad:?} should have been rejected"
            );
        }
    }

    #[test]
    fn duplicate_hotkeys_are_rejected() {
        let mut s = AppSettings::default();
        s.toggle_hotkey = s.push_to_talk_hotkey.clone();
        let issues = s.validate().unwrap_err();
        assert!(
            issues.iter().any(|i| i.field == "toggleHotkey"),
            "{issues:?}"
        );
    }

    #[test]
    fn out_of_range_manual_gain_is_rejected() {
        for bad in [0.0, 0.1, 10.0, f32::NAN, f32::INFINITY] {
            let s = AppSettings {
                gain: GainSetting::Manual(bad),
                ..Default::default()
            };
            let issues = s.validate().unwrap_err();
            assert!(issues.iter().any(|i| i.field == "gain"), "{bad} accepted");
        }
        // In-range values pass.
        for good in [0.25, 1.0, 4.0] {
            AppSettings {
                gain: GainSetting::Manual(good),
                ..Default::default()
            }
            .validate()
            .unwrap_or_else(|e| panic!("{good} rejected: {e:?}"));
        }
    }

    #[test]
    fn empty_device_name_is_rejected_but_none_is_fine() {
        let s = AppSettings {
            input_device: Some("  ".into()),
            ..Default::default()
        };
        assert!(s.validate().is_err());

        let s = AppSettings {
            input_device: None,
            ..Default::default()
        };
        s.validate().unwrap();
    }

    #[test]
    fn unknown_fields_survive_a_round_trip() {
        // A document written by a newer build.
        let json = r#"{
            "theme":"light","language":"en","zwnjPolicy":"keep",
            "fillerRemoval":true,"repeatedWordCleanup":true,"autoPunctuation":true,
            "snippets":{},"pushToTalkHotkey":"Ctrl+Shift+Space",
            "toggleHotkey":"Ctrl+Shift+Alt+Space",
            "futureFeature":{"enabled":true},"anotherNewKnob":42
        }"#;
        let s: AppSettings = serde_json::from_str(json).unwrap();
        assert_eq!(s.theme, Theme::Light);
        assert_eq!(s.unknown.len(), 2, "{:?}", s.unknown);

        let back = serde_json::to_value(&s).unwrap();
        assert_eq!(back["futureFeature"]["enabled"], serde_json::json!(true));
        assert_eq!(back["anotherNewKnob"], serde_json::json!(42));
    }

    #[test]
    fn settings_keys_contain_no_transient_state() {
        // Guards the "do not persist runtime state" rule against future edits.
        let value = serde_json::to_value(AppSettings::default()).unwrap();
        let keys: Vec<String> = value.as_object().unwrap().keys().cloned().collect();
        for forbidden in [
            "listening",
            "state",
            "rms",
            "partial",
            "partialText",
            "session",
            "sessionId",
            "activeSession",
            "micTestPath",
            "recordingPath",
            "engine",
        ] {
            assert!(
                !keys.iter().any(|k| k == forbidden),
                "transient key {forbidden:?} must not be persisted; keys={keys:?}"
            );
        }
    }

    #[test]
    fn engine_preference_survives_a_round_trip() {
        // The *preference* is persistent; the *running engine* is not. The key
        // must be `preferredEngine` (camelCase), never `engine`.
        let s = AppSettings {
            preferred_engine: EnginePreference::Whisper,
            sidecar_endpoint: Some("http://127.0.0.1:8765".into()),
            ..Default::default()
        };
        assert!(s.validate().is_ok());

        let json = serde_json::to_value(&s).unwrap();
        let keys: Vec<String> = json.as_object().unwrap().keys().cloned().collect();
        assert!(keys.contains(&"preferredEngine".to_string()));
        assert!(!keys.contains(&"engine".to_string()));
        assert_eq!(json["preferredEngine"], "whisper");

        let back: AppSettings = serde_json::from_value(json).unwrap();
        assert_eq!(back.preferred_engine, EnginePreference::Whisper);
        assert_eq!(
            back.sidecar_endpoint.as_deref(),
            Some("http://127.0.0.1:8765")
        );
    }

    #[test]
    fn sidecar_endpoint_must_be_loopback() {
        let mut s = AppSettings {
            preferred_engine: EnginePreference::Sidecar,
            ..Default::default()
        };

        // Loopback families are accepted.
        for ok in [
            "http://127.0.0.1:8765",
            "http://localhost:8765",
            "http://127.0.0.1",
            "https://[::1]:8766",
        ] {
            s.sidecar_endpoint = Some(ok.to_string());
            assert!(s.validate().is_ok(), "{ok} must be accepted");
        }

        // Anything that would send audio off-box is rejected.
        for bad in [
            "http://10.0.0.5:8765",
            "http://192.168.1.10:8765",
            "https://asr.example.com",
            "ftp://127.0.0.1", // wrong scheme
            "not a url",
            "",
        ] {
            s.sidecar_endpoint = Some(bad.to_string());
            assert!(s.validate().is_err(), "{bad:?} must be rejected");
        }
    }
}
