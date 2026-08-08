//! Partial-inference admission policy (TODO 110).
//!
//! The Shenava graph is **fixed-size**: it always consumes 2005 mel frames, so
//! one inference costs roughly the same whether the buffer holds 1 s or 19 s of
//! audio (measured: Rizeh ~600 ms, Koochik ~900 ms on this CPU). Unrestricted
//! per-second partials would therefore peg a core and starve the final result.
//!
//! This module is the *policy* only — pure, feature-free, and unit-tested in
//! normal CI. The ONNX execution it gates lives in `shenava::worker`.

use std::time::{Duration, Instant};

/// Why a partial was or was not submitted. Carrying the reason keeps the
/// throttle observable instead of silently dropping work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartialDecision {
    /// Submit a partial inference now.
    Submit,
    /// An inference is already running; never queue a second one.
    InFlight,
    /// Too soon since the last submission.
    Throttled,
    /// Not enough audio buffered yet to be worth transcribing.
    TooLittleAudio,
    /// Audio has not grown enough since the last partial to change the result.
    TooLittleNew,
}

impl PartialDecision {
    pub fn is_submit(self) -> bool {
        matches!(self, PartialDecision::Submit)
    }
}

/// Admission rules for partial inference.
#[derive(Debug, Clone, Copy)]
pub struct PartialPolicy {
    /// Minimum wall time between two partial submissions.
    pub min_interval: Duration,
    /// Minimum buffered audio before the first partial.
    pub min_total_samples: usize,
    /// Minimum new audio since the last partial.
    pub min_new_samples: usize,
}

impl Default for PartialPolicy {
    fn default() -> Self {
        Self {
            // ~2x the measured Rizeh inference cost, so a partial never
            // occupies more than about half of the inference thread.
            min_interval: Duration::from_millis(1_200),
            // 0.5 s at 16 kHz: below this the hypothesis is noise.
            min_total_samples: 8_000,
            // 0.4 s of new audio: fewer than this rarely changes the text.
            min_new_samples: 6_400,
        }
    }
}

/// Live counters the policy reads. Kept separate from the policy so the rules
/// stay immutable and the state stays cheap to update.
#[derive(Debug, Clone, Copy, Default)]
pub struct PartialState {
    /// When the last partial was submitted (`None` before the first).
    pub last_submit: Option<Instant>,
    /// Buffered sample count at the last submission.
    pub last_total_samples: usize,
    /// True while an inference is running.
    pub in_flight: bool,
}

impl PartialPolicy {
    /// Decide whether to submit a partial for a buffer of `total_samples`.
    ///
    /// Checks are ordered cheapest-and-most-decisive first: an inference in
    /// flight short-circuits everything, because "one inference in flight" is a
    /// hard invariant rather than a preference.
    pub fn decide(
        &self,
        state: &PartialState,
        total_samples: usize,
        now: Instant,
    ) -> PartialDecision {
        if state.in_flight {
            return PartialDecision::InFlight;
        }
        if total_samples < self.min_total_samples {
            return PartialDecision::TooLittleAudio;
        }
        if let Some(last) = state.last_submit {
            if now.saturating_duration_since(last) < self.min_interval {
                return PartialDecision::Throttled;
            }
        }
        if total_samples.saturating_sub(state.last_total_samples) < self.min_new_samples {
            return PartialDecision::TooLittleNew;
        }
        PartialDecision::Submit
    }

    /// Record an accepted submission.
    pub fn on_submitted(&self, state: &mut PartialState, total_samples: usize, now: Instant) {
        state.last_submit = Some(now);
        state.last_total_samples = total_samples;
        state.in_flight = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t0() -> Instant {
        Instant::now()
    }

    #[test]
    fn first_partial_needs_enough_audio() {
        let policy = PartialPolicy::default();
        let state = PartialState::default();
        let now = t0();
        assert_eq!(
            policy.decide(&state, 4_000, now),
            PartialDecision::TooLittleAudio
        );
        assert_eq!(policy.decide(&state, 8_000, now), PartialDecision::Submit);
    }

    #[test]
    fn an_inflight_inference_blocks_every_other_check() {
        let policy = PartialPolicy::default();
        let state = PartialState {
            in_flight: true,
            ..Default::default()
        };
        // Plenty of audio, no recent submission — still refused.
        assert_eq!(
            policy.decide(&state, 320_000, t0()),
            PartialDecision::InFlight
        );
    }

    #[test]
    fn submissions_are_throttled_by_wall_time() {
        let policy = PartialPolicy::default();
        let now = t0();
        let state = PartialState {
            last_submit: Some(now),
            last_total_samples: 8_000,
            in_flight: false,
        };
        // 500 ms later, with lots of new audio: still throttled.
        let soon = now + Duration::from_millis(500);
        assert_eq!(
            policy.decide(&state, 64_000, soon),
            PartialDecision::Throttled
        );
        // Past the interval: allowed.
        let later = now + Duration::from_millis(1_300);
        assert_eq!(
            policy.decide(&state, 64_000, later),
            PartialDecision::Submit
        );
    }

    #[test]
    fn stalled_audio_does_not_trigger_repeat_inference() {
        let policy = PartialPolicy::default();
        let now = t0();
        let state = PartialState {
            last_submit: Some(now),
            last_total_samples: 32_000,
            in_flight: false,
        };
        let later = now + Duration::from_secs(5);
        // Only 1 000 new samples: re-running the same audio wastes a core.
        assert_eq!(
            policy.decide(&state, 33_000, later),
            PartialDecision::TooLittleNew
        );
        assert_eq!(
            policy.decide(&state, 40_000, later),
            PartialDecision::Submit
        );
    }

    #[test]
    fn on_submitted_records_state_and_marks_in_flight() {
        let policy = PartialPolicy::default();
        let mut state = PartialState::default();
        let now = t0();
        assert!(policy.decide(&state, 16_000, now).is_submit());
        policy.on_submitted(&mut state, 16_000, now);
        assert!(state.in_flight);
        assert_eq!(state.last_total_samples, 16_000);
        // Immediately afterwards the same buffer is refused.
        assert_eq!(
            policy.decide(&state, 16_000, now),
            PartialDecision::InFlight
        );
    }

    #[test]
    fn a_full_utterance_yields_a_bounded_number_of_partials() {
        // Simulate 19 s of dictation fed in 20 ms blocks: the throttle must keep
        // submissions near ceil(19 s / 1.2 s), not one per block.
        let policy = PartialPolicy::default();
        let mut state = PartialState::default();
        let start = t0();
        let mut submissions = 0;
        for block in 0..950 {
            // 950 * 20 ms = 19 s
            let now = start + Duration::from_millis(block * 20);
            let total = (block as usize + 1) * 320;
            if policy.decide(&state, total, now).is_submit() {
                policy.on_submitted(&mut state, total, now);
                submissions += 1;
                // Model the inference completing well before the next window.
                state.in_flight = false;
            }
        }
        assert!(
            (13..=17).contains(&submissions),
            "expected ~16 throttled partials over 19 s, got {submissions}"
        );
    }
}
