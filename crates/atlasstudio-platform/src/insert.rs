//! Clipboard-first text insertion (ADR-0005, F-INS-172).
//!
//! Sequence: snapshot clipboard -> set our text -> send paste -> restore the
//! snapshot. The paste keystroke is synthesized with `enigo` (Ctrl+V on
//! Windows/Linux, Cmd+V on macOS).

use std::time::Duration;

use enigo::{Direction, Enigo, Key, Keyboard, Settings};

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

/// Incremental focused-app insertion for a live dictation stream.
///
/// The current hypothesis is kept in memory. On each update, only the old
/// suffix is erased and the new suffix is typed, so ASR revisions do not
/// duplicate the already visible prefix.
pub struct LiveTextInserter {
    enigo: Enigo,
    current: String,
}

impl LiveTextInserter {
    pub fn new() -> Result<Self, InsertionError> {
        let enigo = Enigo::new(&Settings::default())
            .map_err(|e| InsertionError::Keystroke(e.to_string()))?;
        Ok(Self {
            enigo,
            current: String::new(),
        })
    }

    /// Reconcile the focused input with the latest partial hypothesis.
    pub fn update_text(&mut self, next: &str) -> Result<(), InsertionError> {
        let (delete_count, suffix) = live_update_plan(&self.current, next);
        for _ in 0..delete_count {
            self.enigo
                .key(Key::Backspace, Direction::Click)
                .map_err(|e| InsertionError::Keystroke(e.to_string()))?;
        }
        self.enigo
            .text(&suffix)
            .map_err(|e| InsertionError::Keystroke(e.to_string()))?;
        self.current.clear();
        self.current.push_str(next);
        Ok(())
    }

    /// Start the next fixed-size ASR window at the current caret position.
    pub fn reset(&mut self) {
        self.current.clear();
    }
}

fn live_update_plan(current: &str, next: &str) -> (usize, String) {
    let common = current
        .chars()
        .zip(next.chars())
        .take_while(|(left, right)| left == right)
        .count();
    let delete_count = current.chars().count().saturating_sub(common);
    let suffix = next.chars().skip(common).collect();
    (delete_count, suffix)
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
    fn live_update_replaces_only_the_changed_suffix() {
        assert_eq!(
            live_update_plan("hello wor", "hello world"),
            (0, "ld".into())
        );
        assert_eq!(
            live_update_plan("hello world", "hello word"),
            (2, "d".into())
        );
        assert_eq!(live_update_plan("old", "new text"), (3, "new text".into()));
    }

    #[test]
    fn empty_text_rejected() {
        let mut inserter = ClipboardFirstInserter::new().unwrap();
        assert!(matches!(
            inserter.insert_text(""),
            Err(InsertionError::EmptyText)
        ));
    }
}
