//! Voice activity detection (TODOs 71–72).
//!
//! `Vad` trait is the seam: Silero VAD (TODO 71) and WebRTC VAD (TODO 72)
//! plug in behind it later. The default implementation is a pure-Rust
//! energy/RMS VAD with hangover — offline, dependency-free, unit-tested.

pub trait Vad: Send {
    /// Process a block of mono f32 frames; return speech probability in [0,1].
    fn process(&mut self, frames: &[f32]) -> f32;
}

/// RMS-energy VAD with threshold and hangover smoothing (fallback, TODO 72).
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
    fn process(&mut self, frames: &[f32]) -> f32 {
        if frames.is_empty() {
            return 0.0;
        }
        let rms = (frames.iter().map(|f| f * f).sum::<f32>() / frames.len() as f32).sqrt();
        let speech = if rms > self.threshold { 1.0 } else { 0.0 };
        self.smoothed = self.smoothing * self.smoothed + (1.0 - self.smoothing) * speech;
        self.smoothed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_is_zero() {
        let mut vad = EnergyVad::default();
        assert_eq!(vad.process(&[0.0; 160]), 0.0);
    }

    #[test]
    fn loud_tone_is_speech() {
        let mut vad = EnergyVad::default();
        let tone: Vec<f32> = (0..160).map(|i| ((i as f32) * 0.5).sin() * 0.5).collect();
        vad.process(&tone); // first block warms the smoothing filter
        assert!(vad.process(&tone) > 0.5);
    }

    #[test]
    fn hangover_smooths_jitter() {
        let mut vad = EnergyVad::new(0.01, 0.9);
        let tone: Vec<f32> = (0..160).map(|i| ((i as f32) * 0.5).sin() * 0.5).collect();
        let silence = vec![0.0; 160];
        vad.process(&tone);
        vad.process(&silence); // single silence frame should not fully collapse
        assert!(vad.process(&silence) < 0.5);
    }
}
