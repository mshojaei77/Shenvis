//! Dictation session state machine (TODO 26/27 backbone).
//!
//! Legal transitions:
//!   Idle -> Listening (start)
//!   Listening -> Processing (endpoint reached, finalising)
//!   Processing -> Committing (insert into target app)
//!   Committing -> Idle (done)
//!   Listening | Processing -> Idle (cancel)
//! Any state -> Idle (panic/reset shortcut, TODO 195)

use crate::events::{DictationMode, DictationState};
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct DictationSession {
    pub id: u64,
    state: DictationState,
    pub mode: DictationMode,
    pub engine_name: String,
    started_at: Instant,
}

#[derive(Debug, thiserror::Error)]
#[error("invalid dictation transition: {from:?} -> {to:?}")]
pub struct InvalidTransition {
    pub from: DictationState,
    pub to: DictationState,
}

impl DictationSession {
    pub fn start(id: u64, mode: DictationMode, engine_name: impl Into<String>) -> Self {
        Self {
            id,
            state: DictationState::Listening,
            mode,
            engine_name: engine_name.into(),
            started_at: Instant::now(),
        }
    }

    pub fn state(&self) -> DictationState {
        self.state
    }

    pub fn elapsed(&self) -> std::time::Duration {
        self.started_at.elapsed()
    }

    fn transition(&mut self, to: DictationState) -> Result<(), InvalidTransition> {
        let from = self.state;
        let legal = matches!(
            (from, to),
            (DictationState::Listening, DictationState::Processing)
                | (DictationState::Processing, DictationState::Committing)
                | (DictationState::Committing, DictationState::Idle)
                | (DictationState::Listening, DictationState::Idle)
                | (DictationState::Processing, DictationState::Idle)
        );
        if !legal {
            return Err(InvalidTransition { from, to });
        }
        self.state = to;
        Ok(())
    }

    pub fn finalise(&mut self) -> Result<(), InvalidTransition> {
        self.transition(DictationState::Processing)
    }

    pub fn commit(&mut self) -> Result<(), InvalidTransition> {
        self.transition(DictationState::Committing)
    }

    pub fn finish(&mut self) -> Result<(), InvalidTransition> {
        // Normal completion only from Committing; aborting from
        // Listening/Processing uses `cancel()`.
        if self.state == DictationState::Committing {
            self.state = DictationState::Idle;
            Ok(())
        } else {
            Err(InvalidTransition {
                from: self.state,
                to: DictationState::Idle,
            })
        }
    }

    /// Abort from Listening or Processing (discard, no insert).
    pub fn cancel(&mut self) -> Result<(), InvalidTransition> {
        self.transition(DictationState::Idle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn happy_path_idle_to_committing_to_idle() {
        let mut s = DictationSession::start(1, DictationMode::Toggle, "shenava");
        assert_eq!(s.state(), DictationState::Listening);
        s.finalise().unwrap();
        assert_eq!(s.state(), DictationState::Processing);
        s.commit().unwrap();
        assert_eq!(s.state(), DictationState::Committing);
        s.finish().unwrap();
        assert_eq!(s.state(), DictationState::Idle);
    }

    #[test]
    fn cancel_from_listening_or_processing_is_legal() {
        let mut s = DictationSession::start(2, DictationMode::Hold, "shenava");
        s.cancel().unwrap();
        assert_eq!(s.state(), DictationState::Idle);

        let mut s = DictationSession::start(3, DictationMode::Hold, "shenava");
        s.finalise().unwrap();
        s.cancel().unwrap();
        assert_eq!(s.state(), DictationState::Idle);
    }

    #[test]
    fn illegal_transitions_are_rejected() {
        let mut s = DictationSession::start(4, DictationMode::Toggle, "shenava");
        assert!(s.finish().is_err()); // Idle requires Listening/Processing/Committing
        let mut s = DictationSession::start(5, DictationMode::Toggle, "shenava");
        s.finalise().unwrap();
        assert!(s.finalise().is_err()); // Processing -> Processing
        assert!(s.finish().is_err()); // Processing -> Idle without commit is legal in cancel, but finish is not
    }

    #[test]
    fn elapsed_monotonic() {
        let s = DictationSession::start(6, DictationMode::Toggle, "shenava");
        std::thread::sleep(std::time::Duration::from_millis(10));
        assert!(s.elapsed() >= std::time::Duration::from_millis(10));
    }
}
