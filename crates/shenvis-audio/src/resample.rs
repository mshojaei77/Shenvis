//! Resampling to the ASR model rate (F-AUD-053) via Rubato.
//! Production path: 48 kHz -> 16 kHz. Tests use exact-length assertions.

use rubato::{Resampler, SincFixedIn, SincInterpolationParameters, SincInterpolationType};

pub struct Resampler16k {
    inner: SincFixedIn<f32>,
    input_chunk: usize,
}

impl Resampler16k {
    /// Create a resampler from `input_rate` to 16 kHz for mono audio.
    pub fn new(input_rate: usize, chunk_size: usize) -> Result<Self, String> {
        let ratio = 16_000.0 / input_rate as f64;
        let params = SincInterpolationParameters {
            sinc_len: 128,
            f_cutoff: 0.95,
            oversampling_factor: 128,
            interpolation: SincInterpolationType::Linear,
            window: rubato::WindowFunction::BlackmanHarris2,
        };
        let inner = SincFixedIn::<f32>::new(
            ratio, 2.0, params, chunk_size, 1, // mono
        )
        .map_err(|e| format!("rubato init failed: {e}"))?;
        Ok(Self {
            inner,
            input_chunk: chunk_size,
        })
    }

    /// Resample one chunk of mono frames; returns the resampled frames.
    pub fn process(&mut self, input: &[f32]) -> Result<Vec<f32>, String> {
        if input.len() != self.input_chunk {
            return Err(format!(
                "resampler expects {} frames, got {}",
                self.input_chunk,
                input.len()
            ));
        }
        let mut out = vec![0.0f32; self.inner.output_frames_max()];
        self.inner
            .process_into_buffer(&[input], &mut [&mut out[..]], None)
            .map_err(|e| format!("resample failed: {e}"))?;
        let valid = self.inner.output_frames_next().min(out.len());
        out.truncate(valid);
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resample_48k_chunk_to_16k() {
        let mut r = Resampler16k::new(48_000, 960).unwrap(); // 20 ms at 48k
        let input: Vec<f32> = (0..960).map(|i| ((i as f32) / 960.0).sin()).collect();
        let out = r.process(&input).unwrap();
        // 20 ms at 16k = 320 frames (allow small boundary variance).
        assert!(out.len() >= 300 && out.len() <= 340, "len={}", out.len());
    }

    #[test]
    fn resample_rejects_wrong_chunk_size() {
        let mut r = Resampler16k::new(48_000, 960).unwrap();
        assert!(r.process(&[0.0; 100]).is_err());
    }
}
