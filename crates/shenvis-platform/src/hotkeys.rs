//! Hotkey intent mapping (F-DESKTOP-031–36): platform shortcut events -> core
//! intents. The desktop crate registers concrete hotkeys and translates them
//! into these intents; the CLI can dispatch them too.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyIntent {
    /// Push-to-talk key went down (F-DESKTOP-033).
    PushToTalkDown,
    /// Push-to-talk key came up (F-DESKTOP-033).
    PushToTalkUp,
    /// Toggle dictation on/off (F-DESKTOP-034).
    ToggleDictation,
    /// Cancel the current dictation (TODO 35).
    Cancel,
    /// Undo the last inserted dictation (F-DESKTOP-036).
    UndoLast,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intents_are_distinct() {
        assert_ne!(HotkeyIntent::PushToTalkDown, HotkeyIntent::PushToTalkUp);
        assert_ne!(HotkeyIntent::ToggleDictation, HotkeyIntent::Cancel);
    }
}
