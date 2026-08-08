//! whisper.cpp adapter (feature `whisper`).
//!
//! Drives a **prebuilt `whisper-cli` binary** (from the official whisper.cpp
//! releases) as a subprocess over GGML model files. This is deliberately a
//! shipped-binary integration, not a C++ build: the app itself stays a pure
//! Rust build with no CMake/libclang/vendor-tree requirements, and the model
//! files are the same MIT GGML `.bin`s from `ggerganov/whisper.cpp` that every
//! other whisper.cpp consumer uses.
//!
//! Audio contract (F-ASR-CORE): the desktop worker already resamples every
//! capture frame to **16 kHz mono f32** (`atlasstudio-audio`); this adapter
//! freezes its utterance buffer to a 16 kHz mono PCM WAV and hands it to
//! whisper-cli. No other sample rate or channel count is accepted.
//!
//! The engine is **batch**, not streaming frame-by-frame: whisper.cpp needs a
//! complete window to decode. `partial_result` stays `None` until the current
//! utterance is finalised. That is the honest capability model — the Vosk and
//! Shenava adapters provide live partials; whisper trades them for accuracy on
//! English (and 50+ other languages) at file or utterance granularity.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::engine::{AsrEngine, AsrError, CapabilityFlags};

/// Env var pointing at a prebuilt whisper-cli executable. When unset, the
/// adapter looks for `whisper-cli` (or `whisper-cli.exe`) next to the model
/// and on `PATH` — the same discovery order the model installer uses.
pub const ENV_WHISPER_CLI: &str = "ATLASSTUDIO_WHISPER_CLI";

/// A GGML whisper.cpp model plus the binary that runs it.
pub struct WhisperAdapter {
    model_path: PathBuf,
    /// Resolved whisper-cli executable.
    cli_path: Option<PathBuf>,
    /// Optional forced language code, e.g. `en`. `None` = auto-detect (the
    /// whisper.cpp default; slightly slower but language-agnostic).
    language: Option<String>,
    /// Inference threads; `None` lets whisper-cli pick its own default.
    threads: Option<usize>,
    /// Bytes of the current utterance, 16 kHz mono f32.
    utterance: Vec<f32>,
    started: bool,
}

impl WhisperAdapter {
    /// `cli_path` may be `None`: resolution happens lazily at `start()`, so a
    /// binary installed while the app runs is still found.
    pub fn new(model_path: impl Into<PathBuf>, cli_path: Option<PathBuf>) -> Self {
        Self {
            model_path: model_path.into(),
            cli_path,
            language: Some("en".into()),
            threads: None,
            utterance: Vec::new(),
            started: false,
        }
    }

    /// Pin the model language. `None` enables whisper.cpp auto-detect.
    pub fn with_language(mut self, lang: Option<String>) -> Self {
        self.language = lang;
        self
    }

    pub fn with_threads(mut self, threads: usize) -> Self {
        self.threads = Some(threads);
        self
    }

    /// Locate the whisper-cli binary: explicit path > next to the model >
    /// `ATLASSTUDIO_WHISPER_CLI` > `PATH`.
    fn resolve_cli(&self) -> Option<PathBuf> {
        if let Some(p) = &self.cli_path {
            if p.is_file() {
                return Some(p.clone());
            }
        }
        // A sibling `whisper-cli(.exe)` in the model directory.
        for candidate in ["whisper-cli.exe", "whisper-cli"] {
            let sibling = self.model_path.parent().map(|d| d.join(candidate));
            if let Some(p) = sibling {
                if p.is_file() {
                    return Some(p);
                }
            }
        }
        if let Ok(env_path) = std::env::var(WHISPER_CLI) {
            let p = PathBuf::from(env_path);
            if p.is_file() {
                return Some(p);
            }
        }
        which("whisper-cli")
    }

    /// Push one frame bucket into the utterance buffer.
    fn push_utterance(&mut self, frames: &[f32]) {
        self.utterance.extend_from_slice(frames);
    }

    /// Run whisper-cli once over the accumulated utterance, returning the
    /// recognised text (or an empty string for a silence-only buffer).
    fn run_whisper(&mut self) -> Result<String, AsrError> {
        if self.utterance.is_empty() {
            return Ok(String::new());
        }
        let cli = self.resolve_cli().ok_or_else(|| {
            AsrError::Engine(
                "whisper-cli not found (set ATLASSTUDIO_WHISPER_CLI or drop it next to the model)"
                    .into(),
            )
        })?;

        // Freeze the utterance into a 16 kHz mono WAV the subprocess eats.
        let wav_path = temp_path_wav();
        write_wav_16k_mono(&wav_path, &self.utterance)
            .map_err(|e| AsrError::Engine(format!("failed to stage 16 kHz mono WAV: {e}")))?;

        let mut cmd = Command::new(&cli);
        cmd.arg("-m")
            .arg(&self.model_path)
            .arg("-f")
            .arg(&wav_path)
            .arg("-nt") // no timestamps (plain text only)
            .arg("-np"); // suppress progress; transcript remains on stdout
        if let Some(lang) = &self.language {
            cmd.arg("-l").arg(lang);
        }
        if let Some(t) = self.threads {
            cmd.arg("-t").arg(t.to_string());
        }

        let output = cmd
            .output()
            .map_err(|e| AsrError::Engine(format!("failed to run {}: {e}", cli.display())))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(AsrError::Engine(format!(
                "whisper-cli exited {}: {stderr}",
                output.status
            )));
        }

        let _ = std::fs::remove_file(&wav_path);
        let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if text.is_empty() {
            return Err(AsrError::Engine(
                "whisper-cli returned an empty transcript".into(),
            ));
        }
        Ok(text)
    }
}

impl AsrEngine for WhisperAdapter {
    fn id(&self) -> &str {
        "whisper"
    }

    fn name(&self) -> &str {
        "whisper.cpp (English + multilingual, MIT)"
    }

    fn capabilities(&self) -> CapabilityFlags {
        CapabilityFlags {
            streaming: false, // batch utterance windows, no frame-level partials
            persian: false,   // model-dependent; no default Persian in this build
            english: true,
            gpu: false,
            quantized: true, // GGML is quantisable; we run whatever .bin is given
            wake_word: false,
        }
    }

    /// whisper.cpp accepts arbitrarily long windows (memory-bound), so no cap.
    fn max_utterance_ms(&self) -> Option<u64> {
        None
    }

    fn start(&mut self) -> Result<(), AsrError> {
        if !self.model_path.is_file() {
            return Err(AsrError::Model(format!(
                "{}: not a whisper GGML model file",
                self.model_path.display()
            )));
        }
        // Fail fast when the binary is unusable, so a mis-set ATLASSTUDIO_WHISPER_CLI
        // is reported once at session start, not on the first utterance.
        let cli = self.resolve_cli().ok_or_else(|| {
            AsrError::Engine(
                "whisper-cli not found (set ATLASSTUDIO_WHISPER_CLI or drop it next to the model)"
                    .into(),
            )
        })?;
        let probe = Command::new(&cli).arg("--help").output();
        match probe {
            Ok(p) if p.status.success() => {}
            Ok(_) => {
                return Err(AsrError::Engine(format!(
                    "whisper-cli at {} does not run",
                    cli.display()
                )));
            }
            Err(e) => {
                return Err(AsrError::Engine(format!(
                    "whisper-cli at {} failed to launch: {e}",
                    cli.display()
                )));
            }
        }
        self.utterance.clear();
        self.started = true;
        Ok(())
    }

    fn push_audio(&mut self, frames: &[f32]) -> Result<(), AsrError> {
        if !self.started {
            return Err(AsrError::NotStarted);
        }
        self.push_utterance(frames);
        Ok(())
    }

    /// Batch windows have no live partial; the utterance text appears when
    /// `final_result` is asked. `None` here means "nothing to show yet",
    /// matching Vosk's idle contract.
    fn partial_result(&self) -> Option<String> {
        None
    }

    fn final_result(&mut self) -> Result<String, AsrError> {
        let text = self.run_whisper()?;
        self.utterance.clear();
        Ok(text)
    }

    fn stop(&mut self) {
        self.utterance.clear();
        self.started = false;
    }
}

/// Write a 16 kHz mono f32 buffer as a `pcm_s16le` WAV (the canonical ASR
/// input format everywhere in AtlasStudio).
fn write_wav_16k_mono(path: &Path, samples: &[f32]) -> Result<(), String> {
    use hound::{WavSpec, WavWriter};
    let spec = WavSpec {
        channels: 1,
        sample_rate: 16_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer =
        WavWriter::create(path, spec).map_err(|e| format!("create {}: {e}", path.display()))?;
    for &s in samples {
        let v = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
        writer
            .write_sample(v)
            .map_err(|e| format!("write {}: {e}", path.display()))?;
    }
    writer
        .finalize()
        .map_err(|e| format!("finalize {}: {e}", path.display()))
}

fn temp_path_wav() -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!("atlasstudio-whisper-{}.wav", std::process::id()));
    p
}

/// Minimal PATH lookup (no external dep, no `which`).
fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
        #[cfg(windows)]
        {
            let exe = dir.join(format!("{name}.exe"));
            if exe.is_file() {
                return Some(exe);
            }
        }
    }
    None
}

const WHISPER_CLI: &str = "ATLASSTUDIO_WHISPER_CLI";

#[cfg(test)]
mod tests {
    use super::*;

    fn adapter() -> WhisperAdapter {
        WhisperAdapter::new(
            "/nonexistent/model.bin",
            Some(PathBuf::from("/nonexistent/whisper-cli")),
        )
    }

    #[test]
    fn identity_and_capabilities() {
        let w = adapter();
        assert_eq!(w.id(), "whisper");
        assert!(w.capabilities().english);
        assert!(!w.capabilities().streaming);
    }

    #[test]
    fn push_before_start_is_not_started() {
        let mut w = adapter();
        assert!(matches!(
            w.push_audio(&[0.0; 16]),
            Err(AsrError::NotStarted)
        ));
    }

    #[test]
    fn partial_is_none_until_finalised() {
        let mut w = adapter();
        w.started = true;
        assert!(w.partial_result().is_none());
    }

    #[test]
    fn missing_model_reports_at_start() {
        let mut w = adapter();
        assert!(matches!(w.start(), Err(AsrError::Model(_))));
    }

    #[test]
    fn stop_is_idempotent() {
        let mut w = adapter();
        w.stop();
        w.stop();
        assert!(!w.started);
        assert!(w.utterance.is_empty());
    }
}
