//! Sidecar ASR adapter (feature `sidecar`).
//!
//! Talks over HTTP to an **out-of-process ASR service** bound to loopback
//! (127.0.0.1 / ::1). This is the seam for transformer-family models that
//! cannot run inside the Rust process — Qwen3-ASR-0.6B/1.7B, Nemotron 3.5
//! streaming, Voxtral Realtime etc. — which need a Python/transformers/vLLM
//! runtime. The service is launched and owned by the user (or the desktop
//! shell) and stays on this machine: the settings layer refuses any
//! non-loopback endpoint, so audio never leaves the box.
//!
//! ## Wire protocol (v1)
//!
//! * `GET /health` → `200` with a small JSON body when the service is ready.
//! * `POST /transcribe` with a **16 kHz mono WAV** (`pcm_s16le`) as the raw
//!   request body → `200` JSON `{"text": "..."}`.
//!
//! Both directions use the canonical 16 kHz mono format the rest of the
//! pipeline already produces (`atlasstudio-audio` resamples every capture frame to
//! 16 kHz mono f32).
//!
//! The service script lives at `scripts/asr_sidecar.py` and is pip/uv
//! installable (`uv run scripts/asr_sidecar.py --model Qwen/Qwen3-ASR-0.6B`).

use super::engine::{AsrEngine, AsrError, CapabilityFlags};

/// Default service endpoint. The settings layer also validates that any user
/// override stays on loopback.
pub const DEFAULT_ENDPOINT: &str = "http://127.0.0.1:8765";

/// Per-request timeout; a transformer model on CPU can take a while.
const TIMEOUT_MS: u64 = 120_000;

/// Buffer an utterance and send it to the sidecar for decoding.
pub struct SidecarAdapter {
    endpoint: String,
    utterance: Vec<f32>,
    started: bool,
    agent: ureq::Agent,
}

impl SidecarAdapter {
    /// `endpoint` must already be loopback (settings validation enforces it);
    /// defaulting to [`DEFAULT_ENDPOINT`] when empty.
    pub fn new(endpoint: impl Into<String>) -> Self {
        let endpoint = endpoint.into();
        let endpoint = if endpoint.trim().is_empty() {
            DEFAULT_ENDPOINT.to_string()
        } else {
            endpoint
        };
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(std::time::Duration::from_millis(TIMEOUT_MS)))
            .build()
            .new_agent();
        Self {
            endpoint,
            utterance: Vec::new(),
            started: false,
            agent,
        }
    }

    fn health_url(&self) -> String {
        format!("{}/health", self.endpoint.trim_end_matches('/'))
    }

    fn transcribe_url(&self) -> String {
        format!("{}/transcribe", self.endpoint.trim_end_matches('/'))
    }

    /// Probe the service; returns a human-readable reason when unreachable.
    fn check_health(&self) -> Result<(), String> {
        let resp = self.agent.get(&self.health_url()).call();
        match resp {
            Ok(r) if r.status().as_u16() == 200 => Ok(()),
            Ok(r) => Err(format!(
                "sidecar at {} returned {}",
                self.endpoint,
                r.status()
            )),
            Err(e) => Err(format!("sidecar at {} unreachable: {e}", self.endpoint)),
        }
    }

    /// Send the frozen utterance as a 16 kHz mono WAV and read `{"text"}`.
    fn transcribe(&mut self) -> Result<String, AsrError> {
        if self.utterance.is_empty() {
            return Ok(String::new());
        }
        let wav = encode_wav_16k_mono(&self.utterance)
            .map_err(|e| AsrError::Engine(format!("encode 16 kHz mono WAV: {e}")))?;
        let resp = self
            .agent
            .post(&self.transcribe_url())
            .header("Content-Type", "audio/wav")
            .send(wav);
        match resp {
            Ok(r) if r.status().as_u16() == 200 => {
                let body = r
                    .into_body()
                    .read_to_string()
                    .map_err(|e| AsrError::Engine(format!("sidecar response read: {e}")))?;
                parse_text(&body).ok_or_else(|| {
                    AsrError::Engine(format!("sidecar returned unrecognised JSON: {body}"))
                })
            }
            Ok(r) => Err(AsrError::Engine(format!("sidecar returned {}", r.status()))),
            Err(e) => Err(AsrError::Engine(format!("sidecar request failed: {e}"))),
        }
    }
}

/// Pull `text` out of `{"text": "..."}` tolerantly (serde_json strictness is
/// overkill for a one-field contract).
fn parse_text(body: &str) -> Option<String> {
    serde_json::from_str::<serde_json::Value>(body)
        .ok()?
        .get("text")?
        .as_str()
        .map(|s| s.trim().to_string())
}

/// Freeze f32 samples into the canonical 16 kHz mono `pcm_s16le` WAV.
fn encode_wav_16k_mono(samples: &[f32]) -> Result<Vec<u8>, String> {
    use hound::{WavSpec, WavWriter};
    let spec = WavSpec {
        channels: 1,
        sample_rate: 16_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut buf = std::io::Cursor::new(Vec::with_capacity(samples.len() * 2 + 44));
    {
        let mut writer =
            WavWriter::new(&mut buf, spec).map_err(|e| format!("create writer: {e}"))?;
        for &s in samples {
            writer
                .write_sample((s.clamp(-1.0, 1.0) * 32767.0) as i16)
                .map_err(|e| format!("write sample: {e}"))?;
        }
        writer
            .finalize()
            .map_err(|e| format!("finalize wav: {e}"))?;
    }
    Ok(buf.into_inner())
}

impl AsrEngine for SidecarAdapter {
    fn id(&self) -> &str {
        "sidecar"
    }

    fn name(&self) -> &str {
        "Sidecar ASR (Qwen3-ASR / Nemotron / Voxtral over localhost)"
    }

    fn capabilities(&self) -> CapabilityFlags {
        CapabilityFlags {
            streaming: false, // utterance-batched over HTTP
            persian: true,    // Qwen3-ASR covers Persian
            english: true,
            gpu: false, // service-side choice, opaque to the client
            quantized: false,
            wake_word: false,
        }
    }

    fn max_utterance_ms(&self) -> Option<u64> {
        None
    }

    fn start(&mut self) -> Result<(), AsrError> {
        self.check_health().map_err(AsrError::Engine)?;
        self.utterance.clear();
        self.started = true;
        Ok(())
    }

    fn push_audio(&mut self, frames: &[f32]) -> Result<(), AsrError> {
        if !self.started {
            return Err(AsrError::NotStarted);
        }
        self.utterance.extend_from_slice(frames);
        Ok(())
    }

    fn partial_result(&self) -> Option<String> {
        None
    }

    fn final_result(&mut self) -> Result<String, AsrError> {
        let text = self.transcribe()?;
        self.utterance.clear();
        Ok(text)
    }

    fn stop(&mut self) {
        self.utterance.clear();
        self.started = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_and_capabilities() {
        let s = SidecarAdapter::new("");
        assert_eq!(s.id(), "sidecar");
        assert!(s.capabilities().english);
        assert!(s.capabilities().persian);
        assert_eq!(s.endpoint, DEFAULT_ENDPOINT);
    }

    #[test]
    fn empty_endpoint_falls_back_to_default() {
        assert_eq!(SidecarAdapter::new("   ").endpoint, DEFAULT_ENDPOINT);
    }

    #[test]
    fn push_before_start_is_not_started() {
        let mut s = SidecarAdapter::new(DEFAULT_ENDPOINT);
        assert!(matches!(
            s.push_audio(&[0.0; 16]),
            Err(AsrError::NotStarted)
        ));
    }

    #[test]
    fn partial_is_none() {
        let s = SidecarAdapter::new(DEFAULT_ENDPOINT);
        assert!(s.partial_result().is_none());
    }

    #[test]
    fn stop_is_idempotent() {
        let mut s = SidecarAdapter::new(DEFAULT_ENDPOINT);
        s.stop();
        s.stop();
        assert!(s.utterance.is_empty());
    }

    #[test]
    fn parses_the_text_field() {
        assert_eq!(
            parse_text(r#"{"text":"hello world"}"#).as_deref(),
            Some("hello world")
        );
        assert_eq!(
            parse_text(r#"{"text":"  padded  "}"#).as_deref(),
            Some("padded")
        );
        assert_eq!(parse_text("not json"), None);
        assert_eq!(parse_text(r#"{"other":1}"#), None);
    }

    #[test]
    fn wav_encoding_is_16k_mono_pcm() {
        let bytes = encode_wav_16k_mono(&[0.0, 0.5, -0.5]).unwrap();
        // RIFF header + 3 samples * 2 bytes.
        assert_eq!(bytes.len(), 44 + 6);
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        // fmt chunk: PCM = 1, mono = 1, 16000 Hz, 16-bit.
        assert_eq!(bytes[20], 1); // audio format PCM
        assert_eq!(bytes[22], 1); // channels
        assert_eq!(bytes[24], 0x80); // sample rate 16000, little-endian low byte
        assert_eq!(bytes[25], 0x3E); // 0x3E80 = 16000
    }
}
