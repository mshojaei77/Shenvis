//! Shared golden-fixture helpers for the Shenava tests.
//!
//! Kept dependency-free (no `hound` dev-dependency) so the parity tests run in
//! normal CI without pulling extra crates.

#![allow(dead_code)]

use std::path::{Path, PathBuf};

pub fn golden_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden")
}

pub fn read_golden(name: &str) -> String {
    let path = golden_dir().join(name);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("missing golden {}: {e}", path.display()))
}

/// Minimal 16-bit mono 16 kHz WAV reader for the golden fixtures.
pub fn load_wav16k(name: &str) -> Vec<f32> {
    let path = golden_dir().join("wav").join(name);
    let bytes = std::fs::read(&path)
        .unwrap_or_else(|e| panic!("missing golden wav {}: {e}", path.display()));
    let mut pos = 12; // skip "RIFF....WAVE"
    let mut data: Option<&[u8]> = None;
    let mut fmt: Option<(u16, u16, u32)> = None;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().unwrap()) as usize;
        let body = &bytes[pos + 8..(pos + 8 + size).min(bytes.len())];
        match id {
            b"fmt " => {
                fmt = Some((
                    u16::from_le_bytes(body[2..4].try_into().unwrap()),
                    u16::from_le_bytes(body[14..16].try_into().unwrap()),
                    u32::from_le_bytes(body[4..8].try_into().unwrap()),
                ));
            }
            b"data" => data = Some(body),
            _ => {}
        }
        pos += 8 + size + (size & 1);
    }
    assert_eq!(
        fmt.expect("wav fmt chunk"),
        (1, 16, 16_000),
        "{name}: need 16 kHz mono s16"
    );
    data.expect("wav data chunk")
        .chunks_exact(2)
        .map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0)
        .collect()
}
