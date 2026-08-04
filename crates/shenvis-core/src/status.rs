//! App status snapshot returned by `get_app_status` (TODO 26).

use crate::events::{DictationMode, DictationState};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStatus {
    pub version: String,
    pub platform: String,
    pub engine_state: DictationState,
    pub engine_name: String,
    pub privacy_mode: String,
    pub network_locked: bool,
    pub mode: DictationMode,
}

impl AppStatus {
    pub fn default_status() -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION").to_string(),
            platform: std::env::consts::OS.to_string(),
            engine_state: DictationState::Idle,
            engine_name: "none".to_string(),
            privacy_mode: "local-only".to_string(),
            network_locked: true,
            mode: DictationMode::Toggle,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_status_uses_toggle_dictation() {
        assert_eq!(AppStatus::default_status().mode, DictationMode::Toggle);
    }
}
