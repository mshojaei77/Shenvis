//! Vosk adapter (TODO 97) — feature-gated behind `vosk` because it links
//! libvosk (the Vosk API C library). Vosk is ASR-only (ADR-0006); TTS is a
//! separate engine.
//!
//! Build with: `cargo build --features atlasstudio-asr/vosk`
//! Runtime: the Vosk model directory is passed to [`VoskAdapter::new`].
//!
//! ## API notes
//!
//! `vosk` 0.1 does not use `Result`: `Model::new` and `Recognizer::new` return
//! `Option`, `accept_waveform` returns a `DecodingState`, and the result types
//! are borrowed structs (`PartialResult { partial: &str }`,
//! `CompleteResult::Single(CompleteResultSingle { text: &str })`) rather than
//! anything with a `Display` impl. Both result accessors take `&mut self`, while
//! [`AsrEngine::partial_result`] takes `&self` — hence the [`RefCell`].

use std::cell::RefCell;

use super::engine::{AsrEngine, AsrError, CapabilityFlags};

pub struct VoskAdapter {
    model_path: String,
    language: &'static str,
    /// `RefCell` because `Recognizer::partial_result` needs `&mut` but the trait
    /// exposes `&self`. Single-threaded per engine instance; `AsrEngine: Send`
    /// still holds because `RefCell<T>: Send where T: Send`.
    recognizer: RefCell<Option<vosk::Recognizer>>,
}

impl VoskAdapter {
    pub fn new(model_path: impl Into<String>) -> Self {
        Self {
            model_path: model_path.into(),
            language: "fa",
            recognizer: RefCell::new(None),
        }
    }

    pub fn with_language(mut self, language: &'static str) -> Self {
        self.language = language;
        self
    }
}

impl AsrEngine for VoskAdapter {
    fn id(&self) -> &str {
        "vosk"
    }

    fn name(&self) -> &str {
        if self.language == "en" {
            "Vosk (offline English ASR)"
        } else {
            "Vosk (offline Persian ASR)"
        }
    }

    fn capabilities(&self) -> CapabilityFlags {
        CapabilityFlags {
            streaming: true,
            persian: self.language == "fa",
            english: self.language == "en",
            gpu: false,
            quantized: false,
            wake_word: false,
        }
    }

    fn start(&mut self) -> Result<(), AsrError> {
        // `Option`, not `Result`: no error detail is available from libvosk here,
        // so the message has to carry the path itself to stay actionable.
        let model = vosk::Model::new(&self.model_path).ok_or_else(|| {
            AsrError::Model(format!(
                "{}: not a Vosk model directory (or libvosk failed to load it)",
                self.model_path
            ))
        })?;
        let recognizer = vosk::Recognizer::new(&model, 16_000.0)
            .ok_or_else(|| AsrError::Engine("recognizer init failed at 16 kHz".into()))?;
        *self.recognizer.borrow_mut() = Some(recognizer);
        Ok(())
    }

    fn push_audio(&mut self, frames: &[f32]) -> Result<(), AsrError> {
        let mut guard = self.recognizer.borrow_mut();
        let rec = guard.as_mut().ok_or(AsrError::NotStarted)?;
        // Vosk consumes i16 PCM; convert f32 [-1,1] -> i16.
        let pcm: Vec<i16> = frames
            .iter()
            .map(|f| (f.clamp(-1.0, 1.0) * 32767.0) as i16)
            .collect();
        // `accept_waveform` reports decoder progress, not failure. `Failed` is
        // the only state worth surfacing; `Running`/`Finalized` are both normal.
        match rec.accept_waveform(&pcm) {
            vosk::DecodingState::Failed => Err(AsrError::Engine("accept_waveform failed".into())),
            _ => Ok(()),
        }
    }

    fn partial_result(&self) -> Option<String> {
        let mut guard = self.recognizer.borrow_mut();
        let rec = guard.as_mut()?;
        let partial = rec.partial_result().partial;
        (!partial.is_empty()).then(|| partial.to_string())
    }

    fn final_result(&mut self) -> Result<String, AsrError> {
        let mut guard = self.recognizer.borrow_mut();
        let rec = guard.as_mut().ok_or(AsrError::NotStarted)?;
        // `Single` is the default shape; `Multiple` only appears after
        // `set_max_alternatives`, which this adapter never calls.
        rec.final_result()
            .single()
            .map(|r| r.text.to_string())
            .ok_or_else(|| AsrError::Engine("expected a single-alternative result".into()))
    }

    fn stop(&mut self) {
        *self.recognizer.borrow_mut() = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vosk_engine_identity() {
        let v = VoskAdapter::new("/nonexistent");
        assert_eq!(v.id(), "vosk");
        assert!(v.capabilities().persian);
        assert!(!v.capabilities().gpu);
    }

    #[test]
    fn methods_before_start_report_not_started() {
        let mut v = VoskAdapter::new("/nonexistent");
        assert!(v.partial_result().is_none());
        assert!(matches!(
            v.push_audio(&[0.0; 16]),
            Err(AsrError::NotStarted)
        ));
        assert!(matches!(v.final_result(), Err(AsrError::NotStarted)));
    }

    #[test]
    fn stop_is_idempotent() {
        let mut v = VoskAdapter::new("/nonexistent");
        v.stop();
        v.stop();
        assert!(v.partial_result().is_none());
    }
}
