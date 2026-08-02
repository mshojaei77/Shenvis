//! Vosk adapter (TODO 97) — feature-gated behind `vosk` because it links
//! libvosk (the Vosk API C library). Vosk is ASR-only (ADR-0006); TTS is a
//! separate engine.
//!
//! Build with: `cargo build --features shenvis-asr/vosk`
//! Runtime: the Vosk model directory is passed in `start()`.

use super::engine::{AsrEngine, AsrError, CapabilityFlags};

pub struct VoskAdapter {
    model_path: String,
    recognizer: Option<vosk::Recognizer>,
}

impl VoskAdapter {
    pub fn new(model_path: impl Into<String>) -> Self {
        Self {
            model_path: model_path.into(),
            recognizer: None,
        }
    }
}

impl AsrEngine for VoskAdapter {
    fn id(&self) -> &str {
        "vosk"
    }

    fn name(&self) -> &str {
        "Vosk (offline Persian ASR)"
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
        let model = vosk::Model::new(&self.model_path)
            .map_err(|e| AsrError::Model(format!("{}: {e}", self.model_path)))?;
        let recognizer = vosk::Recognizer::new(&model, 16_000.0)
            .map_err(|e| AsrError::Engine(format!("recognizer init: {e}")))?;
        self.recognizer = Some(recognizer);
        Ok(())
    }

    fn push_audio(&mut self, frames: &[f32]) -> Result<(), AsrError> {
        let rec = self.recognizer.as_mut().ok_or(AsrError::NotStarted)?;
        // Vosk consumes i16 PCM; convert f32 [-1,1] -> i16.
        let mut pcm = Vec::with_capacity(frames.len());
        for f in frames {
            pcm.push((f.clamp(-1.0, 1.0) * 32767.0) as i16);
        }
        rec.accept_waveform(&pcm)
            .map_err(|e| AsrError::Engine(format!("accept_waveform: {e}")))?;
        Ok(())
    }

    fn partial_result(&self) -> Option<String> {
        let rec = self.recognizer.as_ref()?;
        let partial = rec.partial_result().to_string();
        if partial.is_empty() {
            None
        } else {
            Some(partial)
        }
    }

    fn final_result(&mut self) -> Result<String, AsrError> {
        let rec = self.recognizer.as_mut().ok_or(AsrError::NotStarted)?;
        Ok(rec.final_result().to_string())
    }

    fn stop(&mut self) {
        self.recognizer = None;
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
}
