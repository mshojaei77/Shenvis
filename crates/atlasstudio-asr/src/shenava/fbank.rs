//! Shenava log-mel filterbank frontend (TODO 95).
//!
//! Faithful Rust port of the validated Python reference
//! (`scripts/gen_shenava_goldens.py`, schema
//! `visualears-preprocessor-v2-nemo-fbank`). The Shenava ONNX exports are
//! `full_io`: they consume `processed_signal [1, 80, 2005]` fp16 mel features,
//! **not** raw audio, so this frontend is mandatory.
//!
//! Pipeline (from `preprocessor.json`):
//! `16 kHz mono f32` → preemphasis 0.97 → reflect-pad 256 each side →
//! frames win=400 hop=160 → symmetric hann(400) applied **before** the
//! zero-pad to n_fft=512 → `|rfft|²` (no normalisation) → 80×257 Slaney mel →
//! `ln(x + 5.96e-8)` → fixed 2005 frames (zero-padded tail).
//!
//! Parity with the Python reference is enforced by `tests/shenava_fbank.rs`
//! against goldens in `tests/golden/`.

use std::sync::Arc;

use realfft::{RealFftPlanner, RealToComplex};

/// Model sample rate.
pub const SAMPLE_RATE: u32 = 16_000;
/// FFT size (frames are zero-padded to this length).
pub const N_FFT: usize = 512;
/// Analysis window length in samples.
pub const WIN_LENGTH: usize = 400;
/// Frame hop in samples (10 ms at 16 kHz).
pub const HOP_LENGTH: usize = 160;
/// Mel channels.
pub const N_MELS: usize = 80;
/// Linear frequency bins produced by `rfft(512)`.
pub const N_BINS: usize = N_FFT / 2 + 1;
/// Preemphasis coefficient.
pub const PREEMPHASIS: f32 = 0.97;
/// `center=True` reflect padding applied to each side.
pub const CENTER_PAD: usize = N_FFT / 2;
/// The exports have a **fixed** time dimension; longer audio must be chunked.
pub const FIXED_FRAMES: usize = 2005;
/// `log_zero_guard_value` from `preprocessor.json` (5.960464477539063e-08).
///
/// That decimal is exactly `2^-24` (f32 machine epsilon), so it is written as a
/// power of two — the literal round-trips to the same bits without tripping
/// clippy's `excessive_precision`.
pub const LOG_ZERO_GUARD: f32 = 1.0 / 16_777_216.0;

/// Largest sample count that still fits inside [`FIXED_FRAMES`].
///
/// `frames = 1 + (n + 2*CENTER_PAD - WIN_LENGTH) / HOP_LENGTH`, so the last
/// sample count whose frame count is `<= FIXED_FRAMES` is
/// `(FIXED_FRAMES - 1) * HOP + WIN_LENGTH - 2 * CENTER_PAD + (HOP - 1)`.
/// We drop the `HOP - 1` slack and keep the exact boundary.
pub const MAX_SAMPLES: usize = (FIXED_FRAMES - 1) * HOP_LENGTH + WIN_LENGTH - 2 * CENTER_PAD;

/// Usable model input duration in milliseconds (~20.0 s).
pub const MAX_INPUT_MS: u64 = (MAX_SAMPLES as u64) * 1000 / (SAMPLE_RATE as u64);

#[derive(Debug, thiserror::Error)]
pub enum FbankError {
    #[error("audio too short: {0} samples, need more than {1}")]
    TooShort(usize, usize),
    #[error("mel filter bank must be {N_MELS}x{N_BINS}, got {0}x{1}")]
    MelShape(usize, usize),
    #[error("mel filter bank json is invalid: {0}")]
    MelJson(String),
}

/// A row of the 80×257 Slaney mel matrix, trimmed to its non-zero span.
///
/// Trimming is exact: the discarded coefficients are literally `0.0`, so the
/// dot product is unchanged (only zero addends are skipped).
#[derive(Debug, Clone)]
struct MelRow {
    start_bin: usize,
    weights: Vec<f32>,
}

/// The 80×257 Slaney/librosa mel filter bank shipped with each model
/// (`mel_filters_slaney_80x257.json`).
#[derive(Debug, Clone)]
pub struct MelFilters {
    rows: Vec<MelRow>,
}

impl MelFilters {
    /// Build from a dense `[80][257]` matrix.
    pub fn from_dense(dense: &[Vec<f32>]) -> Result<Self, FbankError> {
        if dense.len() != N_MELS {
            return Err(FbankError::MelShape(dense.len(), 0));
        }
        let mut rows = Vec::with_capacity(N_MELS);
        for row in dense {
            if row.len() != N_BINS {
                return Err(FbankError::MelShape(dense.len(), row.len()));
            }
            let start_bin = row.iter().position(|v| *v != 0.0).unwrap_or(0);
            let end_bin = row
                .iter()
                .rposition(|v| *v != 0.0)
                .map(|i| i + 1)
                .unwrap_or(start_bin);
            rows.push(MelRow {
                start_bin,
                weights: row[start_bin..end_bin].to_vec(),
            });
        }
        Ok(Self { rows })
    }

    /// Parse the model's `mel_filters_slaney_80x257.json` (dense nested array).
    pub fn from_json_str(text: &str) -> Result<Self, FbankError> {
        let dense: Vec<Vec<f32>> =
            serde_json::from_str(text).map_err(|e| FbankError::MelJson(e.to_string()))?;
        Self::from_dense(&dense)
    }

    /// Build from sparse `[mel, bin, weight]` triples (test fixture form).
    pub fn from_sparse(
        shape: (usize, usize),
        entries: &[(usize, usize, f32)],
    ) -> Result<Self, FbankError> {
        if shape != (N_MELS, N_BINS) {
            return Err(FbankError::MelShape(shape.0, shape.1));
        }
        let mut dense = vec![vec![0.0f32; N_BINS]; N_MELS];
        for &(m, k, v) in entries {
            if m >= N_MELS || k >= N_BINS {
                return Err(FbankError::MelShape(m, k));
            }
            dense[m][k] = v;
        }
        Self::from_dense(&dense)
    }
}

/// Feature block handed to the model: `[FIXED_FRAMES][N_MELS]` row-major, with
/// `usable_frames` real frames followed by zero padding.
#[derive(Debug, Clone)]
pub struct Features {
    /// `FIXED_FRAMES * N_MELS` values, frame-major.
    pub frames: Vec<f32>,
    /// Real (non-padding) frame count == `processed_signal_length`.
    pub usable_frames: usize,
}

impl Features {
    /// One frame's 80 mel values.
    pub fn frame(&self, index: usize) -> &[f32] {
        &self.frames[index * N_MELS..(index + 1) * N_MELS]
    }

    /// Transpose into the model's `[1, 80, 2005]` mel-major layout.
    pub fn to_channel_major(&self) -> Vec<f32> {
        let mut out = vec![0.0f32; N_MELS * FIXED_FRAMES];
        for t in 0..FIXED_FRAMES {
            let src = &self.frames[t * N_MELS..(t + 1) * N_MELS];
            for (m, v) in src.iter().enumerate() {
                out[m * FIXED_FRAMES + t] = *v;
            }
        }
        out
    }
}

/// Reusable fbank extractor (owns the FFT plan and mel bank).
pub struct Fbank {
    mel: MelFilters,
    window: Vec<f32>,
    fft: Arc<dyn RealToComplex<f64>>,
}

impl Fbank {
    pub fn new(mel: MelFilters) -> Self {
        let mut planner = RealFftPlanner::<f64>::new();
        let fft = planner.plan_fft_forward(N_FFT);
        Self {
            mel,
            window: symmetric_hann(WIN_LENGTH),
            fft,
        }
    }

    /// Frame count this frontend would produce for `n` samples, before the
    /// [`FIXED_FRAMES`] cap.
    pub fn frame_count(n_samples: usize) -> usize {
        let padded = n_samples + 2 * CENTER_PAD;
        if padded < WIN_LENGTH {
            return 0;
        }
        1 + (padded - WIN_LENGTH) / HOP_LENGTH
    }

    /// Compute log-mel features for one utterance.
    ///
    /// Audio longer than [`MAX_SAMPLES`] is **truncated**, mirroring the
    /// reference implementation's `min(fixed_frames, n_frames)`; callers must
    /// cap utterance length (see [`MAX_INPUT_MS`]).
    pub fn compute(&self, samples: &[f32]) -> Result<Features, FbankError> {
        if samples.len() <= CENTER_PAD {
            return Err(FbankError::TooShort(samples.len(), CENTER_PAD));
        }

        // --- preemphasis: y[0] = x[0]; y[n] = x[n] - a * x[n-1] -------------
        let mut pre = vec![0.0f32; samples.len()];
        pre[0] = samples[0];
        for n in 1..samples.len() {
            pre[n] = samples[n] - PREEMPHASIS * samples[n - 1];
        }

        // --- centre reflect padding (numpy `pad(mode="reflect")`) ----------
        let padded = reflect_pad(&pre, CENTER_PAD);
        let n_frames = Fbank::frame_count(samples.len());
        debug_assert_eq!(n_frames, 1 + (padded.len() - WIN_LENGTH) / HOP_LENGTH);

        let usable = n_frames.min(FIXED_FRAMES);
        let mut out = vec![0.0f32; FIXED_FRAMES * N_MELS];

        let mut scratch = vec![0.0f64; N_FFT];
        let mut spectrum = self.fft.make_output_vec();
        let mut power = vec![0.0f32; N_BINS];

        for t in 0..usable {
            let start = t * HOP_LENGTH;
            let frame = &padded[start..start + WIN_LENGTH];

            // Window the 400 real samples, then zero-pad to 512 for the FFT.
            for (i, slot) in scratch.iter_mut().enumerate() {
                *slot = if i < WIN_LENGTH {
                    (frame[i] * self.window[i]) as f64
                } else {
                    0.0
                };
            }
            self.fft
                .process(&mut scratch, &mut spectrum)
                .expect("fft buffer sizes are fixed");

            // Power spectrum, no FFT normalisation.
            for (bin, c) in spectrum.iter().enumerate() {
                power[bin] = (c.re * c.re + c.im * c.im) as f32;
            }

            let dst = &mut out[t * N_MELS..(t + 1) * N_MELS];
            for (m, row) in self.mel.rows.iter().enumerate() {
                let mut acc = 0.0f32;
                for (i, w) in row.weights.iter().enumerate() {
                    acc += power[row.start_bin + i] * w;
                }
                dst[m] = (acc + LOG_ZERO_GUARD).ln();
            }
        }

        Ok(Features {
            frames: out,
            usable_frames: usable,
        })
    }
}

/// `np.hanning(len + 1)[:-1]` — a symmetric Hann window of length `len + 1`
/// truncated to `len` samples (`window: "hann_periodic_false"`).
fn symmetric_hann(len: usize) -> Vec<f32> {
    let denom = len as f64; // (len + 1) - 1
    (0..len)
        .map(|n| (0.5 - 0.5 * (2.0 * std::f64::consts::PI * n as f64 / denom).cos()) as f32)
        .collect()
}

/// numpy `np.pad(x, (pad, pad), mode="reflect")`: mirror without repeating the
/// edge sample. Requires `x.len() > pad`.
fn reflect_pad(x: &[f32], pad: usize) -> Vec<f32> {
    let n = x.len();
    let mut out = vec![0.0f32; n + 2 * pad];
    for j in 0..pad {
        out[j] = x[pad - j];
    }
    out[pad..pad + n].copy_from_slice(x);
    for k in 0..pad {
        out[pad + n + k] = x[n - 2 - k];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn max_samples_is_just_under_the_fixed_frame_cap() {
        assert_eq!(Fbank::frame_count(MAX_SAMPLES), FIXED_FRAMES);
        assert!(Fbank::frame_count(MAX_SAMPLES + HOP_LENGTH) > FIXED_FRAMES);
        // ~20.0 s of usable model input.
        assert_eq!(MAX_INPUT_MS, 20_033);
    }

    #[test]
    fn frame_count_matches_reference_examples() {
        // Measured with the Python reference on the two golden WAVs.
        assert_eq!(Fbank::frame_count(66_816), 419);
        assert_eq!(Fbank::frame_count(98_688), 618);
    }

    #[test]
    fn reflect_pad_mirrors_without_repeating_the_edge() {
        let x = [1.0f32, 2.0, 3.0, 4.0, 5.0];
        assert_eq!(
            reflect_pad(&x, 2),
            vec![3.0, 2.0, 1.0, 2.0, 3.0, 4.0, 5.0, 4.0, 3.0]
        );
    }

    #[test]
    fn symmetric_hann_matches_numpy_hanning_401_truncated() {
        let w = symmetric_hann(WIN_LENGTH);
        assert_eq!(w.len(), WIN_LENGTH);
        assert!(w[0].abs() < 1e-7, "w[0] = {}", w[0]);
        // np.hanning(401)[:-1]: the tail is the second-to-last sample of a
        // 401-point symmetric window, i.e. tiny but non-zero (~6.2e-5), not the
        // exact 0.0 a periodic window would give.
        let tail = w[WIN_LENGTH - 1];
        assert!(
            (tail - 6.1685e-5).abs() < 1e-8,
            "tail = {tail} (expected numpy's 6.1685e-5)"
        );
        // Peak sits at the centre of the full 401-sample window.
        let peak = w.iter().cloned().fold(f32::MIN, f32::max);
        assert!((peak - 1.0).abs() < 1e-6);
        assert!((w[WIN_LENGTH / 2] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn log_zero_guard_matches_the_preprocessor_value_bit_for_bit() {
        // preprocessor.json says 5.960464477539063e-08, i.e. exactly 2^-24.
        assert_eq!(LOG_ZERO_GUARD.to_bits(), 5.960_464_5e-8f32.to_bits());
        assert_eq!(LOG_ZERO_GUARD, f32::EPSILON / 2.0);
    }

    #[test]
    fn mel_shape_is_validated() {
        let bad = vec![vec![0.0f32; 10]; N_MELS];
        assert!(matches!(
            MelFilters::from_dense(&bad),
            Err(FbankError::MelShape(_, _))
        ));
    }

    #[test]
    fn too_short_audio_is_rejected() {
        let mel = MelFilters::from_dense(&vec![vec![0.0f32; N_BINS]; N_MELS]).unwrap();
        let fb = Fbank::new(mel);
        assert!(matches!(
            fb.compute(&[0.0; 100]),
            Err(FbankError::TooShort(100, _))
        ));
    }
}
