//! Voice activity detection (TODOs 71–72).
//!
//! [`Vad`] is the seam: [`EnergyVad`] (pure Rust, deterministic) and the
//! feature-gated Silero backend (`crate::silero`) implement it. `EnergyVad` is
//! deliberately kept — it is the offline fallback and the A/B baseline for
//! endpoint tuning, not dead code.
//!
//! **The VAD only produces a speech probability.** Minimum speech, trailing
//! silence, maximum utterance, cancellation and finalisation all stay in
//! [`crate::endpoint`]; there is exactly one endpoint algorithm in the app.
//!
//! All backends consume a **fixed frame size** so probabilities are comparable
//! and so a recurrent model's state advances at a known rate. At 16 kHz that is
//! 512 samples (32 ms), matching Silero's official wrapper.

/// Frame size every VAD backend consumes at 16 kHz: 512 samples = 32 ms.
pub const FRAME_SAMPLES: usize = 512;

/// Frame duration in milliseconds at 16 kHz.
pub const FRAME_MS: u64 = 32;

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum VadError {
    #[error("frame must be {expected} samples, got {actual}")]
    FrameSize { expected: usize, actual: usize },
    #[error("frame contains non-finite samples (NaN or infinity)")]
    NonFinite,
    #[error("vad model error: {0}")]
    Model(String),
    #[error("vad inference failed: {0}")]
    Inference(String),
}

/// A speech-probability provider.
pub trait Vad: Send {
    /// Drop all recurrent/smoothing state. Must be called between independent
    /// recordings so one utterance cannot bias the next.
    fn reset(&mut self);

    /// Speech probability in `[0, 1]` for exactly [`Vad::required_frame_samples`]
    /// samples of 16 kHz mono audio.
    fn speech_probability(&mut self, frame: &[f32]) -> Result<f32, VadError>;

    /// Exact frame length this backend accepts.
    fn required_frame_samples(&self) -> usize;

    /// Short identifier for diagnostics (`energy`, `silero`).
    fn backend(&self) -> &'static str;
}

/// Validate a frame before any backend touches it.
///
/// NaN checking is not paranoia: a NaN reaching a recurrent model poisons its
/// state for the rest of the session, so it must be rejected at the boundary.
pub fn validate_frame(frame: &[f32], expected: usize) -> Result<(), VadError> {
    if frame.len() != expected {
        return Err(VadError::FrameSize {
            expected,
            actual: frame.len(),
        });
    }
    if frame.iter().any(|s| !s.is_finite()) {
        return Err(VadError::NonFinite);
    }
    Ok(())
}

/// RMS-energy VAD with hangover smoothing.
///
/// Deterministic, dependency-free, and always available: the fallback when no
/// Silero model is installed, and the baseline for endpoint A/B tests.
pub struct EnergyVad {
    threshold: f32,
    smoothing: f32,
    smoothed: f32,
}

impl EnergyVad {
    pub fn new(threshold: f32, smoothing: f32) -> Self {
        Self {
            threshold,
            smoothing,
            smoothed: 0.0,
        }
    }
}

impl Default for EnergyVad {
    fn default() -> Self {
        Self::new(0.01, 0.6)
    }
}

impl Vad for EnergyVad {
    fn reset(&mut self) {
        self.smoothed = 0.0;
    }

    fn speech_probability(&mut self, frame: &[f32]) -> Result<f32, VadError> {
        validate_frame(frame, FRAME_SAMPLES)?;
        let rms = (frame.iter().map(|f| f * f).sum::<f32>() / frame.len() as f32).sqrt();
        let speech = if rms > self.threshold { 1.0 } else { 0.0 };
        self.smoothed = self.smoothing * self.smoothed + (1.0 - self.smoothing) * speech;
        Ok(self.smoothed)
    }

    fn required_frame_samples(&self) -> usize {
        FRAME_SAMPLES
    }

    fn backend(&self) -> &'static str {
        "energy"
    }
}

/// Speech/non-speech decision with hysteresis.
///
/// Silero's utilities use a positive threshold of 0.5 and a negative (exit)
/// threshold of `threshold - 0.15`; asymmetric thresholds stop a probability
/// hovering near the boundary from chattering. These are starting defaults to
/// tune on Persian fixtures, not universal optima.
#[derive(Debug, Clone, Copy)]
pub struct SpeechGate {
    pub threshold: f32,
    pub negative_threshold: f32,
    speaking: bool,
}

impl Default for SpeechGate {
    fn default() -> Self {
        Self::new(0.5, 0.35)
    }
}

impl SpeechGate {
    pub fn new(threshold: f32, negative_threshold: f32) -> Self {
        Self {
            threshold,
            negative_threshold: negative_threshold.min(threshold),
            speaking: false,
        }
    }

    /// Map a probability to a speech decision, applying hysteresis.
    pub fn update(&mut self, probability: f32) -> bool {
        if self.speaking {
            if probability < self.negative_threshold {
                self.speaking = false;
            }
        } else if probability >= self.threshold {
            self.speaking = true;
        }
        self.speaking
    }

    pub fn is_speaking(&self) -> bool {
        self.speaking
    }

    pub fn reset(&mut self) {
        self.speaking = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn silence() -> Vec<f32> {
        vec![0.0; FRAME_SAMPLES]
    }

    fn tone() -> Vec<f32> {
        (0..FRAME_SAMPLES)
            .map(|i| ((i as f32) * 0.5).sin() * 0.5)
            .collect()
    }

    #[test]
    fn silence_is_zero() {
        let mut vad = EnergyVad::default();
        assert_eq!(vad.speech_probability(&silence()).unwrap(), 0.0);
    }

    #[test]
    fn loud_tone_is_speech() {
        let mut vad = EnergyVad::default();
        vad.speech_probability(&tone()).unwrap(); // warm the smoothing filter
        assert!(vad.speech_probability(&tone()).unwrap() > 0.5);
    }

    #[test]
    fn hangover_smooths_jitter() {
        let mut vad = EnergyVad::new(0.01, 0.9);
        vad.speech_probability(&tone()).unwrap();
        vad.speech_probability(&silence()).unwrap();
        assert!(vad.speech_probability(&silence()).unwrap() < 0.5);
    }

    #[test]
    fn reset_clears_smoothing_state() {
        let mut vad = EnergyVad::default();
        for _ in 0..5 {
            vad.speech_probability(&tone()).unwrap();
        }
        assert!(vad.speech_probability(&tone()).unwrap() > 0.5);
        vad.reset();
        // After reset the filter starts cold again, so one silent frame is 0.
        assert_eq!(vad.speech_probability(&silence()).unwrap(), 0.0);
    }

    #[test]
    fn wrong_frame_length_is_rejected() {
        let mut vad = EnergyVad::default();
        let err = vad.speech_probability(&[0.0; 160]).unwrap_err();
        assert_eq!(
            err,
            VadError::FrameSize {
                expected: FRAME_SAMPLES,
                actual: 160
            }
        );
        assert!(vad.speech_probability(&[]).is_err());
    }

    #[test]
    fn non_finite_samples_are_rejected() {
        let mut vad = EnergyVad::default();
        let mut frame = tone();
        frame[10] = f32::NAN;
        assert_eq!(
            vad.speech_probability(&frame).unwrap_err(),
            VadError::NonFinite
        );
        let mut frame = tone();
        frame[20] = f32::INFINITY;
        assert_eq!(
            vad.speech_probability(&frame).unwrap_err(),
            VadError::NonFinite
        );
    }

    #[test]
    fn frame_constants_are_consistent() {
        assert_eq!(FRAME_SAMPLES, 512);
        // 512 samples at 16 kHz is exactly 32 ms.
        assert_eq!(FRAME_MS, (FRAME_SAMPLES as u64) * 1000 / 16_000);
    }

    #[test]
    fn gate_uses_hysteresis_not_a_single_threshold() {
        let mut gate = SpeechGate::default();
        assert!(!gate.update(0.49), "below the positive threshold");
        assert!(gate.update(0.50), "at the positive threshold");
        // Between the two thresholds the decision holds instead of chattering.
        assert!(gate.update(0.40));
        assert!(gate.update(0.36));
        assert!(!gate.update(0.34), "below the negative threshold");
        assert!(
            !gate.update(0.49),
            "needs the positive threshold to re-enter"
        );
    }

    #[test]
    fn gate_reset_returns_to_silence() {
        let mut gate = SpeechGate::default();
        gate.update(0.9);
        assert!(gate.is_speaking());
        gate.reset();
        assert!(!gate.is_speaking());
    }

    #[test]
    fn negative_threshold_cannot_exceed_the_positive_one() {
        let gate = SpeechGate::new(0.5, 0.9);
        assert!(gate.negative_threshold <= gate.threshold);
    }
}
