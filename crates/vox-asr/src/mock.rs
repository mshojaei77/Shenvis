//! Deterministic scripted engine for tests, UI dev, and the demo dictation
//! (TODO 27 acceptance: "start the mock engine and see events in the UI log").

use super::engine::{AsrEngine, AsrError, CapabilityFlags};

/// A scripted mock: emits partials from a queue and a final text on stop.
pub struct MockAsr {
    partials: Vec<String>,
    final_text: String,
    frames_pushed: usize,
    started: bool,
}

impl MockAsr {
    pub fn new(partials: Vec<String>, final_text: impl Into<String>) -> Self {
        Self {
            partials,
            final_text: final_text.into(),
            frames_pushed: 0,
            started: false,
        }
    }

    /// Persian demo: partials grow toward the final sentence (TODO 27).
    pub fn persian_demo() -> Self {
        Self::new(
            vec![
                "سلام".into(),
                "سلام دنیا".into(),
                "سلام دنیا نقطه".into(),
                "سلام دنیا. من وکس هستم".into(),
            ],
            "سلام دنیا. من وکس هستم و دیکته می‌کنم.",
        )
    }

    pub fn frames_pushed(&self) -> usize {
        self.frames_pushed
    }
}

impl Default for MockAsr {
    fn default() -> Self {
        Self::persian_demo()
    }
}

impl AsrEngine for MockAsr {
    fn id(&self) -> &str {
        "mock"
    }

    fn name(&self) -> &str {
        "Mock engine (demo)"
    }

    fn capabilities(&self) -> CapabilityFlags {
        CapabilityFlags {
            streaming: true,
            persian: true,
            english: true,
            gpu: false,
            quantized: false,
            wake_word: false,
        }
    }

    fn start(&mut self) -> Result<(), AsrError> {
        self.started = true;
        self.frames_pushed = 0;
        Ok(())
    }

    fn push_audio(&mut self, frames: &[f32]) -> Result<(), AsrError> {
        if !self.started {
            return Err(AsrError::NotStarted);
        }
        self.frames_pushed += frames.len();
        Ok(())
    }

    fn partial_result(&self) -> Option<String> {
        if !self.started || self.frames_pushed == 0 {
            return None;
        }
        // Advance through partials as audio accumulates.
        let idx = (self.frames_pushed / 8000).min(self.partials.len());
        self.partials.get(idx).cloned()
    }

    fn final_result(&mut self) -> Result<String, AsrError> {
        if !self.started {
            return Err(AsrError::NotStarted);
        }
        Ok(self.final_text.clone())
    }

    fn stop(&mut self) {
        self.started = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mock_emits_partials_then_final() {
        let mut m = MockAsr::persian_demo();
        m.start().unwrap();
        assert_eq!(m.partial_result(), None);
        m.push_audio(&[0.0; 8000]).unwrap();
        let p1 = m.partial_result().unwrap();
        assert!(!p1.is_empty());
        m.push_audio(&[0.0; 8000]).unwrap();
        let p2 = m.partial_result().unwrap();
        assert!(p2.len() >= p1.len());
        let final_text = m.final_result().unwrap();
        assert!(final_text.contains("وکس"));
    }

    #[test]
    fn mock_requires_start() {
        let mut m = MockAsr::default();
        assert!(m.push_audio(&[0.0; 10]).is_err());
    }
}
