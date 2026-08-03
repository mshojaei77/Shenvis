//! Input gain and clipping diagnostics (TODO 55).
//!
//! Deliberately **not** AGC. Three modes only, so real microphone-level data can
//! be collected before adding any adaptive loop:
//!
//! | mode      | factor                        |
//! |-----------|-------------------------------|
//! | `Neutral` | exactly 1.0 (bit-identical)   |
//! | `Quiet`   | bounded automatic boost       |
//! | `Manual`  | 0.25x – 4.0x                  |
//!
//! Rules this module enforces:
//!
//! * peak is measured **before and after** gain, so the diagnostics can show
//!   what the gain did rather than only the outcome;
//! * no clamping here — the signal is bounded exactly once, at the i16
//!   conversion boundary in [`crate::record::WavRecordingSink`];
//! * the default path is bit-identical to no processing at all;
//! * per-block work is one pass over samples already in cache. Nothing here is
//!   safe to call from the CPAL callback except the peak scan, and the pipeline
//!   applies gain on the consumer thread anyway.

use serde::{Deserialize, Serialize};

/// Manual gain bounds, inclusive.
pub const MIN_MANUAL_GAIN: f32 = 0.25;
pub const MAX_MANUAL_GAIN: f32 = 4.0;

/// Ceiling for the quiet-boost mode.
///
/// Bounded because an unbounded "make it louder" on a near-silent input amplifies
/// noise floor and room tone into what looks like speech to an energy VAD.
pub const MAX_QUIET_BOOST: f32 = 4.0;

/// Target peak for quiet boost: about -6 dBFS, leaving headroom for louder
/// syllables later in the same utterance.
pub const QUIET_TARGET_PEAK: f32 = 0.5;

/// Inputs peaking above this are already loud enough; quiet boost leaves them be.
pub const QUIET_ENGAGE_BELOW: f32 = 0.2;

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "mode", content = "value")]
pub enum GainMode {
    /// No change whatsoever. The default: gathering real microphone-level data
    /// comes before any automatic adjustment.
    #[default]
    Neutral,
    /// Bounded boost for quiet microphones, derived from the observed peak.
    Quiet,
    /// Explicit factor, clamped to [`MIN_MANUAL_GAIN`]..=[`MAX_MANUAL_GAIN`].
    Manual(f32),
}

/// What gain did to one block.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GainReport {
    /// Peak magnitude before gain.
    pub input_peak: f32,
    /// Peak magnitude after gain (unclamped: may exceed 1.0).
    pub output_peak: f32,
    /// Factor actually applied.
    pub applied: f32,
    /// Samples that would clip at the conversion boundary.
    pub would_clip: u64,
}

/// Stateless gain stage.
#[derive(Debug, Clone, Copy, Default)]
pub struct InputGain {
    mode: GainMode,
}

impl InputGain {
    pub fn new(mode: GainMode) -> Self {
        Self { mode }
    }

    pub fn mode(&self) -> GainMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: GainMode) {
        self.mode = mode;
    }

    /// The factor this mode would apply to a block whose peak is `input_peak`.
    pub fn factor_for(&self, input_peak: f32) -> f32 {
        match self.mode {
            GainMode::Neutral => 1.0,
            GainMode::Manual(f) => f.clamp(MIN_MANUAL_GAIN, MAX_MANUAL_GAIN),
            GainMode::Quiet => {
                if input_peak <= 0.0 || input_peak >= QUIET_ENGAGE_BELOW {
                    // Silence gains nothing (amplifying zero is still zero, and
                    // amplifying only noise is worse than useless); already-loud
                    // input is left alone.
                    1.0
                } else {
                    (QUIET_TARGET_PEAK / input_peak).min(MAX_QUIET_BOOST)
                }
            }
        }
    }

    /// Apply gain in place and report what happened.
    ///
    /// `Neutral` returns without touching the buffer, so the default signal path
    /// is provably unmodified rather than multiplied by 1.0.
    pub fn apply(&self, samples: &mut [f32]) -> GainReport {
        let input_peak = peak_of(samples);
        let applied = self.factor_for(input_peak);

        if applied == 1.0 {
            return GainReport {
                input_peak,
                output_peak: input_peak,
                applied: 1.0,
                would_clip: count_clipping(samples),
            };
        }

        let mut output_peak = 0.0f32;
        let mut would_clip = 0u64;
        for s in samples.iter_mut() {
            *s *= applied;
            let m = s.abs();
            if m > output_peak {
                output_peak = m;
            }
            if m >= crate::record::CLIP_THRESHOLD {
                would_clip += 1;
            }
        }
        GainReport {
            input_peak,
            output_peak,
            applied,
            would_clip,
        }
    }
}

/// Peak magnitude of a block. Single pass, no allocation.
pub fn peak_of(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0f32, |acc, s| acc.max(s.abs()))
}

/// Samples at or beyond the clip threshold.
pub fn count_clipping(samples: &[f32]) -> u64 {
    samples
        .iter()
        .filter(|s| s.abs() >= crate::record::CLIP_THRESHOLD)
        .count() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block() -> Vec<f32> {
        vec![0.0, 0.1, -0.2, 0.05]
    }

    #[test]
    fn neutral_leaves_the_signal_bit_identical() {
        let mut samples = block();
        let before = samples.clone();
        let report = InputGain::new(GainMode::Neutral).apply(&mut samples);
        assert_eq!(samples, before, "default path must not modify the signal");
        assert_eq!(report.applied, 1.0);
        assert_eq!(report.input_peak, 0.2);
        assert_eq!(report.output_peak, 0.2);
        // Bit-level equality, not approximate.
        for (a, b) in samples.iter().zip(&before) {
            assert_eq!(a.to_bits(), b.to_bits());
        }
    }

    #[test]
    fn default_mode_is_neutral() {
        assert_eq!(GainMode::default(), GainMode::Neutral);
        assert_eq!(InputGain::default().mode(), GainMode::Neutral);
    }

    #[test]
    fn manual_gain_is_clamped_to_the_documented_range() {
        let g = InputGain::new(GainMode::Manual(100.0));
        assert_eq!(g.factor_for(0.1), MAX_MANUAL_GAIN);
        let g = InputGain::new(GainMode::Manual(0.0));
        assert_eq!(g.factor_for(0.1), MIN_MANUAL_GAIN);
        let g = InputGain::new(GainMode::Manual(2.0));
        assert_eq!(g.factor_for(0.1), 2.0);
    }

    #[test]
    fn manual_gain_scales_and_reports_both_peaks() {
        let mut samples = block();
        let report = InputGain::new(GainMode::Manual(2.0)).apply(&mut samples);
        assert_eq!(report.input_peak, 0.2);
        assert!((report.output_peak - 0.4).abs() < 1e-6);
        assert_eq!(report.applied, 2.0);
        assert_eq!(report.would_clip, 0);
    }

    #[test]
    fn quiet_boost_targets_minus_six_dbfs_and_is_bounded() {
        let g = InputGain::new(GainMode::Quiet);
        // Peak 0.1 -> factor 5 would be needed, but the ceiling is 4.
        assert_eq!(g.factor_for(0.1), MAX_QUIET_BOOST);
        // Peak 0.125 -> exactly 4.
        assert!((g.factor_for(0.125) - 4.0).abs() < 1e-6);
        // Peak 0.05 -> would be 10x; still capped.
        assert_eq!(g.factor_for(0.05), MAX_QUIET_BOOST);
    }

    #[test]
    fn quiet_boost_leaves_silence_and_loud_input_alone() {
        let g = InputGain::new(GainMode::Quiet);
        assert_eq!(g.factor_for(0.0), 1.0, "amplifying silence amplifies noise");
        assert_eq!(g.factor_for(0.5), 1.0, "already loud enough");
        assert_eq!(
            g.factor_for(QUIET_ENGAGE_BELOW),
            1.0,
            "boundary is exclusive"
        );
    }

    #[test]
    fn gain_does_not_clamp_only_the_conversion_boundary_does() {
        let mut samples = vec![0.4, -0.4];
        let report = InputGain::new(GainMode::Manual(4.0)).apply(&mut samples);
        // 1.6 is out of range and is left that way here.
        assert!((samples[0] - 1.6).abs() < 1e-6, "{:?}", samples);
        assert!((report.output_peak - 1.6).abs() < 1e-6);
        assert_eq!(report.would_clip, 2, "clipping is reported before clamping");
    }

    #[test]
    fn clipping_is_counted_at_full_scale_i16_not_only_at_one() {
        assert_eq!(count_clipping(&[32767.0 / 32768.0]), 1);
        assert_eq!(count_clipping(&[0.998]), 0);
        assert_eq!(count_clipping(&[1.0, -1.0, 0.5]), 2);
    }

    #[test]
    fn peak_of_handles_empty_and_negative() {
        assert_eq!(peak_of(&[]), 0.0);
        assert_eq!(peak_of(&[-0.7, 0.3]), 0.7);
    }

    #[test]
    fn neutral_still_reports_clipping_in_the_input() {
        // A recording that arrives already clipped must be visible even when the
        // gain stage does nothing.
        let mut samples = vec![1.0, -1.0, 0.1];
        let report = InputGain::new(GainMode::Neutral).apply(&mut samples);
        assert_eq!(report.applied, 1.0);
        assert_eq!(report.would_clip, 2);
    }

    #[test]
    fn gain_modes_round_trip_through_serde() {
        for mode in [GainMode::Neutral, GainMode::Quiet, GainMode::Manual(1.5)] {
            let json = serde_json::to_string(&mode).unwrap();
            let back: GainMode = serde_json::from_str(&json).unwrap();
            assert_eq!(mode, back, "{json}");
        }
    }
}
