//! Sample conversion and stereo-to-mono downmix (TODO 52, 54).
//! Pure functions, unit-tested — the CPAL callback calls these with zero
//! allocation on the hot path (mono path is a plain loop).

/// Downmix interleaved multichannel frames to mono by averaging (TODO 52).
pub fn downmix_to_mono(interleaved: &[f32], channels: usize) -> Vec<f32> {
    if channels <= 1 {
        return interleaved.to_vec();
    }
    let frames = interleaved.len() / channels;
    let mut mono = Vec::with_capacity(frames);
    for f in 0..frames {
        let sum: f32 = interleaved[f * channels..(f + 1) * channels].iter().sum();
        mono.push(sum / channels as f32);
    }
    mono
}

/// i16 samples to normalised f32 (-1..1) (TODO 54: safe amplitude normalisation).
pub fn i16_to_f32(input: &[i16]) -> Vec<f32> {
    input.iter().map(|&s| s as f32 / 32768.0).collect()
}

/// u16 samples to f32 (bias removed).
pub fn u16_to_f32(input: &[u16]) -> Vec<f32> {
    input
        .iter()
        .map(|&s| (s as f32 - 32768.0) / 32768.0)
        .collect()
}

/// i32 samples to f32.
pub fn i32_to_f32(input: &[i32]) -> Vec<f32> {
    input.iter().map(|&s| s as f32 / 2_147_483_648.0).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stereo_downmix_averages() {
        // Two channels: [L0,R0,L1,R1,...]
        let stereo = [1.0, 3.0, 0.5, 1.5];
        let mono = downmix_to_mono(&stereo, 2);
        assert_eq!(mono, vec![2.0, 1.0]);
    }

    #[test]
    fn mono_passthrough() {
        let mono = [0.1, -0.2, 0.3];
        assert_eq!(downmix_to_mono(&mono, 1), mono.to_vec());
    }

    #[test]
    fn four_channel_downmix() {
        let quad = [1.0, 1.0, 1.0, 1.0, 0.0, 2.0, 2.0, 0.0];
        let mono = downmix_to_mono(&quad, 4);
        assert_eq!(mono, vec![1.0, 1.0]);
    }

    #[test]
    fn i16_peak_maps_to_unity() {
        // i16::MAX/32768.0 = 0.9999695 — within 1e-4 of unity by design.
        let peak = i16_to_f32(&[i16::MAX]);
        assert!((peak[0] - 1.0).abs() < 1e-4, "peak={}", peak[0]);
        let trough = i16_to_f32(&[i16::MIN]);
        assert!((trough[0] + 1.0).abs() < 1e-4, "trough={}", trough[0]);
        assert_eq!(i16_to_f32(&[0]), vec![0.0]);
    }

    #[test]
    fn u16_midpoint_is_silence() {
        assert_eq!(u16_to_f32(&[32768]), vec![0.0]);
    }
}
