//! Clipboard-first text insertion (ADR-0005, F-INS-172).
//!
//! Sequence: snapshot clipboard -> set our text -> send paste -> restore the
//! snapshot. The paste keystroke is synthesized with `enigo` (Ctrl+V on
//! Windows/Linux, Cmd+V on macOS).

use std::time::Duration;

#[derive(Debug, thiserror::Error)]
pub enum InsertionError {
    #[error("clipboard error: {0}")]
    Clipboard(String),
    #[error("could not synthesize paste keystroke: {0}")]
    Keystroke(String),
    #[error("text is empty")]
    EmptyText,
}

pub struct ClipboardFirstInserter {
    clipboard: arboard::Clipboard,
    restore_delay: Duration,
}

impl ClipboardFirstInserter {
    pub fn new() -> Result<Self, InsertionError> {
        let clipboard =
            arboard::Clipboard::new().map_err(|e| InsertionError::Clipboard(e.to_string()))?;
        Ok(Self {
            clipboard,
            restore_delay: Duration::from_millis(300),
        })
    }

    /// Insert `text` into the focused application.
    pub fn insert_text(&mut self, text: &str) -> Result<(), InsertionError> {
        if text.is_empty() {
            return Err(InsertionError::EmptyText);
        }
        // 1. Snapshot the current clipboard.
        let snapshot = self.clipboard.get_text().ok();

        // 2. Write our text.
        self.clipboard
            .set_text(text.to_string())
            .map_err(|e| InsertionError::Clipboard(e.to_string()))?;

        // 3. Paste into the focused app.
        self.paste();

        // 4. Restore the previous clipboard after the paste lands.
        if let Some(prev) = snapshot {
            std::thread::sleep(self.restore_delay);
            let _ = self.clipboard.set_text(prev);
        }
        Ok(())
    }

    /// Send Ctrl+Z (Cmd+Z on macOS) to the focused app to undo the last
    /// inserted dictation (F-DESKTOP-036).
    pub fn undo_last(&self) {
        use enigo::{Direction, Enigo, Key, Keyboard, Settings};
        let Ok(mut enigo) = Enigo::new(&Settings::default()) else {
            return;
        };
        #[cfg(target_os = "macos")]
        let mod_key = Key::Meta;
        #[cfg(not(target_os = "macos"))]
        let mod_key = Key::Control;
        let _ = enigo.key(mod_key, Direction::Press);
        let _ = enigo.key(Key::Unicode('z'), Direction::Click);
        let _ = enigo.key(mod_key, Direction::Release);
    }

    fn paste(&self) {
        use enigo::{Direction, Enigo, Key, Keyboard, Settings};
        let Ok(mut enigo) = Enigo::new(&Settings::default()) else {
            return;
        };
        #[cfg(target_os = "macos")]
        let mod_key = Key::Meta;
        #[cfg(not(target_os = "macos"))]
        let mod_key = Key::Control;
        let _ = enigo.key(mod_key, Direction::Press);
        let _ = enigo.key(Key::Unicode('v'), Direction::Click);
        let _ = enigo.key(mod_key, Direction::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_text_rejected() {
        let mut inserter = ClipboardFirstInserter::new().unwrap();
        assert!(matches!(
            inserter.insert_text(""),
            Err(InsertionError::EmptyText)
        ));
    }
}
