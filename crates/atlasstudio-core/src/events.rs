//! Typed Rust-to-frontend event payloads (F-IPC-027).
//!
//! Each struct maps 1:1 to the payload the frontend `events.ts` casts onto
//! the matching event name — field names are camelCase to match the TS
//! contract exactly. No untyped `serde_json::Value` crosses the IPC boundary.

use serde::{Deserialize, Serialize};

/// Lifecycle state of the dictation engine, reflected 1:1 to the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DictationState {
    #[default]
    Idle,
    Listening,
    Processing,
    Committing,
}

/// How dictation is triggered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DictationMode {
    /// Hold the shortcut down to talk, release to commit (F-DESKTOP-033).
    #[default]
    Hold,
    /// Press once to start, press again to stop (F-DESKTOP-034).
    Toggle,
}

/// Event name -> payload mapping. Event names match `EVENT_NAMES` in the
/// frontend `src/lib/events.ts`.
pub const EVENT_STATE_CHANGED: &str = "dictation-state-changed";
pub const EVENT_PARTIAL: &str = "partial-transcript";
pub const EVENT_FINAL: &str = "final-transcript";
pub const EVENT_ERROR: &str = "error";
pub const EVENT_HISTORY_CHANGED: &str = "history-changed";
pub const EVENT_DEVICE_LEVEL: &str = "device-level";

/// `dictation-state-changed` payload.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StateChangedPayload {
    pub state: DictationState,
    pub mode: DictationMode,
    pub engine_name: String,
}

/// `partial-transcript` payload.
#[derive(Debug, Clone, Serialize)]
pub struct PartialPayload {
    pub text: String,
}

/// `final-transcript` payload.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FinalPayload {
    pub raw_text: String,
    pub normalized_text: String,
    pub inserted: bool,
    pub timestamp: u64,
    /// Stable online diarization label for long-session utterances.
    pub speaker: Option<String>,
}

/// `error` payload.
#[derive(Debug, Clone, Serialize)]
pub struct ErrorPayload {
    pub code: String,
    pub message: String,
}

/// `history-changed` payload.
#[derive(Debug, Clone, Serialize)]
pub struct HistoryChangedPayload {
    pub count: usize,
}

/// `device-level` payload (throttled while listening).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceLevelPayload {
    pub rms: f32,
    /// `None` when the active workflow deliberately does not use VAD.
    pub vad_prob: Option<f32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_changed_payload_is_camel_case() {
        let p = StateChangedPayload {
            state: DictationState::Listening,
            mode: DictationMode::Hold,
            engine_name: "shenava".into(),
        };
        let json = serde_json::to_string(&p).unwrap();
        assert!(json.contains("\"engineName\":\"shenava\""));
        assert!(json.contains("\"state\":\"listening\""));
    }

    #[test]
    fn final_payload_is_camel_case() {
        let p = FinalPayload {
            raw_text: "اوم سلام".into(),
            normalized_text: "سلام.".into(),
            inserted: true,
            timestamp: 1_700_000_000,
            speaker: None,
        };
        let json = serde_json::to_string(&p).unwrap();
        assert!(json.contains("\"rawText\""));
        assert!(json.contains("\"normalizedText\""));
        assert!(json.contains("\"inserted\":true"));
    }

    #[test]
    fn device_level_payload_is_camel_case() {
        let p = DeviceLevelPayload {
            rms: 0.25,
            vad_prob: Some(0.8),
        };
        let json = serde_json::to_string(&p).unwrap();
        assert!(json.contains("\"vadProb\":0.8"));
    }
}
