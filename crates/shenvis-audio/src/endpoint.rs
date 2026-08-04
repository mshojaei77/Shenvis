//! Endpoint state machine (F-VAD-073): Silence -> PreRoll -> Speech -> PostRoll
//! -> Endpoint, with min-speech, min-silence and max-utterance tuning knobs
//! (TODOs 74–76). Pure state machine, fully unit-tested.

use shenvis_core::settings::{DetectionPreset, PausePreset};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndpointPhase {
    Silence,
    PreRoll,
    Speech,
    PostRoll,
    Endpoint,
}

#[derive(Debug, Clone, Copy)]
pub struct EndpointConfig {
    /// Minimum speech duration before an utterance is accepted (TODO 74).
    pub min_speech_ms: u64,
    /// Silence after speech that triggers the endpoint (TODO 75).
    pub min_silence_ms: u64,
    /// Hard cap on utterance length (TODO 76).
    pub max_utterance_ms: u64,
    /// Frames before speech onset kept for the ASR engine (TODO 57).
    pub pre_roll_ms: u64,
}

impl Default for EndpointConfig {
    fn default() -> Self {
        Self {
            min_speech_ms: 250,
            min_silence_ms: 600,
            max_utterance_ms: 30_000,
            pre_roll_ms: 200,
        }
    }
}

impl EndpointConfig {
    /// Resolve a detection/pause preset pair (TODO 79) into concrete timings.
    ///
    /// Detection presets tune `min_speech_ms`: Conservative wants solid
    /// speech before onset, Sensitive commits quickly on faint speech.
    /// Pause presets tune `min_silence_ms`: Fast commits on short silence,
    /// Patient waits longer. `Balanced`/`Balanced` equals the defaults, so
    /// the two axes compose cleanly and a preset never lowers the hard cap.
    pub fn from_presets(detection: DetectionPreset, pause: PausePreset) -> Self {
        let defaults = Self::default();
        Self {
            min_speech_ms: match detection {
                DetectionPreset::Conservative => 350,
                DetectionPreset::Balanced => defaults.min_speech_ms,
                DetectionPreset::Sensitive => 150,
            },
            min_silence_ms: match pause {
                PausePreset::Fast => 350,
                PausePreset::Balanced => defaults.min_silence_ms,
                PausePreset::Patient => 900,
            },
            ..defaults
        }
    }
}

pub struct EndpointStateMachine {
    config: EndpointConfig,
    phase: EndpointPhase,
    speech_ms: u64,
    silence_ms: u64,
}

impl EndpointStateMachine {
    pub fn new(config: EndpointConfig) -> Self {
        Self {
            config,
            phase: EndpointPhase::Silence,
            speech_ms: 0,
            silence_ms: 0,
        }
    }

    pub fn phase(&self) -> EndpointPhase {
        self.phase
    }

    /// Feed one block: `speech` is a bool from the VAD; `block_ms` is the
    /// block duration. Returns true when the endpoint fired (utterance done).
    pub fn feed(&mut self, speech: bool, block_ms: u64) -> bool {
        if self.phase == EndpointPhase::Endpoint {
            return false; // must reset()
        }
        match self.phase {
            EndpointPhase::Silence => {
                if speech {
                    self.phase = EndpointPhase::PreRoll;
                    self.speech_ms = 0;
                    self.silence_ms = 0;
                }
            }
            EndpointPhase::PreRoll => {
                if speech {
                    self.speech_ms += block_ms;
                    if self.speech_ms >= self.config.min_speech_ms {
                        self.phase = EndpointPhase::Speech;
                    }
                } else {
                    self.phase = EndpointPhase::Silence; // blip, not speech
                }
            }
            EndpointPhase::Speech => {
                if speech {
                    self.speech_ms += block_ms;
                    if self.speech_ms >= self.config.max_utterance_ms {
                        self.phase = EndpointPhase::Endpoint;
                        return true;
                    }
                } else {
                    // Silence after speech: enter post-roll; the next silence
                    // blocks accumulate toward the endpoint (TODO 75).
                    self.phase = EndpointPhase::PostRoll;
                    self.silence_ms = 0;
                }
            }
            EndpointPhase::PostRoll => {
                self.silence_ms += block_ms;
                if self.silence_ms >= self.config.min_silence_ms {
                    self.phase = EndpointPhase::Endpoint;
                    return true;
                }
                if speech {
                    self.phase = EndpointPhase::Speech; // resumed speech
                    self.silence_ms = 0;
                }
            }
            EndpointPhase::Endpoint => {}
        }
        false
    }

    pub fn reset(&mut self) {
        self.phase = EndpointPhase::Silence;
        self.speech_ms = 0;
        self.silence_ms = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shenvis_core::settings::{DetectionPreset, PausePreset};

    const BLOCK: u64 = 100; // 100 ms blocks

    fn config() -> EndpointConfig {
        EndpointConfig {
            min_speech_ms: 300,
            min_silence_ms: 500,
            max_utterance_ms: 2000,
            pre_roll_ms: 200,
        }
    }

    #[test]
    fn endpoint_presets_resolve_to_documented_timings() {
        let sensitive_fast = EndpointConfig::from_presets(
            DetectionPreset::Sensitive,
            PausePreset::Fast,
        );
        assert_eq!(sensitive_fast.min_speech_ms, 150);
        assert_eq!(sensitive_fast.min_silence_ms, 350);

        let conservative_patient = EndpointConfig::from_presets(
            DetectionPreset::Conservative,
            PausePreset::Patient,
        );
        assert_eq!(conservative_patient.min_speech_ms, 350);
        assert_eq!(conservative_patient.min_silence_ms, 900);
    }

    #[test]
    fn short_blip_does_not_trigger_speech() {
        let mut sm = EndpointStateMachine::new(config());
        sm.feed(true, BLOCK); // 100 ms speech, less than min 300
        assert_eq!(sm.phase(), EndpointPhase::PreRoll);
        sm.feed(false, BLOCK); // blip ends
        assert_eq!(sm.phase(), EndpointPhase::Silence);
        assert!(!sm.feed(false, BLOCK));
    }

    #[test]
    fn speech_then_silence_endpoints() {
        let mut sm = EndpointStateMachine::new(config());
        for _ in 0..4 {
            assert!(!sm.feed(true, BLOCK));
        }
        assert_eq!(sm.phase(), EndpointPhase::Speech);
        for _ in 0..5 {
            assert!(!sm.feed(false, BLOCK));
        }
        assert!(sm.feed(false, BLOCK)); // 600 ms silence -> endpoint
        assert_eq!(sm.phase(), EndpointPhase::Endpoint);
    }

    #[test]
    fn max_utterance_forces_endpoint() {
        let mut sm = EndpointStateMachine::new(config());
        for _ in 0..20 {
            assert!(!sm.feed(true, BLOCK), "endpoint fired early");
        }
        // 2000 ms reached; next block fires the hard cap.
        assert!(sm.feed(true, BLOCK));
        assert_eq!(sm.phase(), EndpointPhase::Endpoint);
    }

    #[test]
    fn resumed_speech_after_postroll_continues() {
        let mut sm = EndpointStateMachine::new(config());
        for _ in 0..4 {
            sm.feed(true, BLOCK);
        }
        sm.feed(false, BLOCK); // 100 ms silence (post roll)
        sm.feed(true, BLOCK); // resume
        assert_eq!(sm.phase(), EndpointPhase::Speech);
    }

    #[test]
    fn reset_returns_to_silence() {
        let mut sm = EndpointStateMachine::new(config());
        for _ in 0..4 {
            sm.feed(true, BLOCK);
        }
        sm.reset();
        assert_eq!(sm.phase(), EndpointPhase::Silence);
    }
}
