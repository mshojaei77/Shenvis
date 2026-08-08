//! Pre-roll retention (TODO 57).
//!
//! Speech onset is detected *after* it has begun: the VAD needs a 32 ms frame,
//! and the endpoint needs `min_speech_ms` of it before accepting an utterance.
//! Everything before that point is normally thrown away, which clips the first
//! phoneme — exactly the sharp plosive at the start of `قیمت`.
//!
//! [`PreRoll`] is a rolling buffer that sits **after resampling to 16 kHz and
//! before the VAD/endpoint decision**, so it holds model-rate audio ready to
//! prepend the moment the endpoint enters speech.
//!
//! Ownership is explicit and single-use: [`PreRoll::take`] hands the snapshot
//! over exactly once and clears it, so the same audio can never be prepended
//! twice.

/// Model sample rate; pre-roll is always stored post-resample.
pub const SAMPLE_RATE: u32 = 16_000;

/// A fixed-capacity rolling buffer of the most recent 16 kHz samples.
#[derive(Debug)]
pub struct PreRoll {
    /// Samples to hand over (0 disables pre-roll entirely).
    capacity: usize,
    /// Extra samples retained beyond `capacity`.
    ///
    /// The ring is fed whole resampled blocks but the VAD consumes fixed frames,
    /// so at onset the newest retained samples are not yet framed and must be
    /// trimmed (see [`PreRoll::take_before`]). Without headroom that trim would
    /// hand over *less* than the configured pre-roll, because the window has
    /// already slid past the oldest samples. Headroom of one frame keeps a full
    /// `capacity` available after trimming.
    headroom: usize,
    /// Newest-last samples, at most `capacity + headroom` of them.
    buffer: Vec<f32>,
    /// True once the snapshot has been handed to the ASR buffer.
    taken: bool,
}

impl PreRoll {
    /// Build from a duration in milliseconds at 16 kHz.
    ///
    /// `pre_roll_ms = 200` gives 200 × 16 = 3,200 samples, plus one frame of
    /// headroom so a full 3,200 survives the unframed-tail trim.
    pub fn from_ms(pre_roll_ms: u64) -> Self {
        let capacity = (pre_roll_ms as usize) * (SAMPLE_RATE as usize) / 1000;
        Self::with_capacity(capacity)
    }

    pub fn with_capacity(capacity: usize) -> Self {
        Self::with_headroom(capacity, crate::vad::FRAME_SAMPLES)
    }

    pub fn with_headroom(capacity: usize, headroom: usize) -> Self {
        let headroom = if capacity == 0 { 0 } else { headroom };
        Self {
            capacity,
            headroom,
            buffer: Vec::with_capacity(capacity + headroom),
            taken: false,
        }
    }

    /// Samples handed over by [`PreRoll::take`] once the window is full.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Total retained window, including the unframed-tail headroom.
    pub fn retention_capacity(&self) -> usize {
        self.capacity + self.headroom
    }

    /// Samples currently retained (never more than [`PreRoll::retention_capacity`]).
    pub fn len(&self) -> usize {
        self.buffer.len()
    }

    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }

    /// True once the snapshot has been transferred and not yet reset.
    pub fn is_taken(&self) -> bool {
        self.taken
    }

    /// Retained duration in milliseconds, capped at the configured pre-roll.
    pub fn retained_ms(&self) -> u64 {
        (self.buffer.len().min(self.capacity) as u64) * 1000 / u64::from(SAMPLE_RATE)
    }

    /// Feed audio while idle, keeping only the newest retained window.
    ///
    /// After the snapshot has been taken this is a no-op: the utterance owns its
    /// audio, and continuing to accumulate here would risk prepending twice.
    /// A fresh rolling buffer starts again after [`PreRoll::reset`].
    pub fn push(&mut self, samples: &[f32]) {
        if self.capacity == 0 || self.taken {
            return;
        }
        let window = self.retention_capacity();
        if samples.len() >= window {
            // The new block alone fills the window: keep only its tail.
            self.buffer.clear();
            self.buffer
                .extend_from_slice(&samples[samples.len() - window..]);
            return;
        }
        let overflow = (self.buffer.len() + samples.len()).saturating_sub(window);
        if overflow > 0 {
            self.buffer.drain(..overflow);
        }
        self.buffer.extend_from_slice(samples);
    }

    /// Hand the retained audio to the caller **exactly once**.
    ///
    /// Returns an empty slice when pre-roll is disabled, already taken, or no
    /// history has accumulated yet (a session that starts mid-speech uses only
    /// what is actually available).
    pub fn take(&mut self) -> Vec<f32> {
        self.take_before(0)
    }

    /// Hand over the retained audio minus its newest `pending` samples.
    ///
    /// The caller feeds this ring the full resampled stream but consumes the VAD
    /// in fixed frames, so at onset some of the newest retained samples have not
    /// been framed yet and *will* arrive through the frame path. Trimming them
    /// here is what makes the boundary sample-exact with no duplication: the
    /// snapshot ends exactly where the triggering frame begins.
    ///
    /// Feeding the ring frame-by-frame instead would silently discard the
    /// sub-frame remainder (up to 511 samples ≈ 32 ms) at the very point the
    /// pre-roll exists to preserve.
    pub fn take_before(&mut self, pending: usize) -> Vec<f32> {
        if self.taken {
            return Vec::new();
        }
        self.taken = true;
        let mut buffer = std::mem::take(&mut self.buffer);
        // Drop the not-yet-framed tail, then cap at the configured pre-roll so
        // the headroom is never handed over as extra audio.
        let keep = buffer.len().saturating_sub(pending).min(self.capacity);
        let drop_front = buffer.len().saturating_sub(pending).saturating_sub(keep);
        buffer.truncate(buffer.len().saturating_sub(pending));
        if drop_front > 0 {
            buffer.drain(..drop_front);
        }
        buffer
    }

    /// Drop all state and resume rolling: cancel, device switch, session end,
    /// and after each finalisation.
    pub fn reset(&mut self) {
        self.buffer.clear();
        self.taken = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ramp of distinct values so every sample is identifiable by index.
    fn ramp(start: usize, len: usize) -> Vec<f32> {
        (start..start + len).map(|i| i as f32).collect()
    }

    #[test]
    fn two_hundred_ms_is_3200_samples() {
        assert_eq!(PreRoll::from_ms(200).capacity(), 3_200);
        assert_eq!(PreRoll::from_ms(0).capacity(), 0);
        assert_eq!(PreRoll::from_ms(1_000).capacity(), 16_000);
    }

    #[test]
    fn retains_only_the_newest_capacity_samples() {
        let mut pre = PreRoll::from_ms(200);
        // Feed 4,000 samples (indices 0..3999) in 512-sample frames.
        for chunk in ramp(0, 4_000).chunks(512) {
            pre.push(chunk);
        }
        // The window holds capacity + one frame of headroom.
        assert_eq!(pre.len(), 3_200 + crate::vad::FRAME_SAMPLES);
        let taken = pre.take();
        // `take` delivers exactly the configured pre-roll: the newest 3,200.
        assert_eq!(taken.len(), 3_200);
        assert_eq!(taken.first().copied(), Some(800.0));
        assert_eq!(taken.last().copied(), Some(3_999.0));
    }

    #[test]
    fn a_single_oversized_block_keeps_only_its_tail() {
        let mut pre = PreRoll::from_ms(200);
        pre.push(&ramp(0, 10_000));
        assert_eq!(pre.len(), 3_200 + crate::vad::FRAME_SAMPLES);
        let taken = pre.take();
        assert_eq!(taken.len(), 3_200);
        assert_eq!(taken.first().copied(), Some(6_800.0));
        assert_eq!(taken.last().copied(), Some(9_999.0));
    }

    #[test]
    fn take_transfers_ownership_exactly_once() {
        let mut pre = PreRoll::from_ms(200);
        pre.push(&ramp(0, 4_000));
        let first = pre.take();
        assert_eq!(first.len(), 3_200);
        assert!(pre.is_taken());
        // A second take yields nothing: no double-prepend.
        assert!(pre.take().is_empty());
        // And further audio is not accumulated while taken.
        pre.push(&ramp(9_000, 1_000));
        assert!(pre.is_empty());
        assert!(pre.take().is_empty());
    }

    #[test]
    fn reset_restarts_rolling_after_finalisation() {
        let mut pre = PreRoll::from_ms(200);
        pre.push(&ramp(0, 4_000));
        let _ = pre.take();
        pre.reset();
        assert!(!pre.is_taken());
        assert!(pre.is_empty());
        // A fresh window accumulates from the new audio only.
        pre.push(&ramp(100_000, 1_024));
        assert_eq!(pre.len(), 1_024);
        let taken = pre.take();
        assert_eq!(taken.first().copied(), Some(100_000.0));
        assert!(
            !taken.iter().any(|v| *v < 100_000.0),
            "audio from the previous utterance leaked into the next"
        );
    }

    #[test]
    fn less_history_than_capacity_uses_only_what_exists() {
        let mut pre = PreRoll::from_ms(200);
        pre.push(&ramp(0, 1_000)); // only 62 ms available
        let taken = pre.take();
        assert_eq!(taken.len(), 1_000);
        assert_eq!(taken.first().copied(), Some(0.0));
    }

    #[test]
    fn zero_capacity_preserves_the_old_behaviour() {
        let mut pre = PreRoll::from_ms(0);
        pre.push(&ramp(0, 4_000));
        assert!(pre.is_empty());
        assert!(pre.take().is_empty());
        assert_eq!(pre.retained_ms(), 0);
    }

    #[test]
    fn retained_ms_tracks_the_buffer() {
        let mut pre = PreRoll::from_ms(200);
        assert_eq!(pre.retained_ms(), 0);
        pre.push(&ramp(0, 1_600)); // 100 ms
        assert_eq!(pre.retained_ms(), 100);
        pre.push(&ramp(1_600, 3_200)); // saturates at 200 ms
        assert_eq!(pre.retained_ms(), 200);
    }

    #[test]
    fn reset_discards_untaken_audio_on_cancel() {
        let mut pre = PreRoll::from_ms(200);
        pre.push(&ramp(0, 4_000));
        assert!(!pre.is_empty());
        pre.reset(); // cancel / device switch
        assert!(pre.is_empty());
        assert!(pre.take().is_empty());
    }
}
