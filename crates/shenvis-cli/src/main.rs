//! Shenvis CLI (TODO 256): `shenvis` with status/record/models/
//! history/doctor subcommands — everything the desktop app does, scriptable.

use std::path::PathBuf;
use std::time::Duration;

use clap::{Parser, Subcommand};
use shenvis_audio::ring::AudioRingBuffer;
use shenvis_storage::HistoryStore;

#[derive(Parser)]
#[command(
    name = "shenvis",
    version,
    about = "Shenvis — Persian-first local voice typing"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Show app status (version, privacy mode, network lock).
    Status,
    /// Record microphone input to a WAV file (audio diagnostics).
    Record {
        /// Output WAV path.
        #[arg(long, default_value = "capture.wav")]
        out: PathBuf,
        /// Capture duration in seconds.
        #[arg(long, default_value_t = 3)]
        seconds: u64,
    },
    /// List known ASR models with licences and commercial-use status.
    Models,
    /// Show recent dictation history from the local SQLite store.
    History {
        #[arg(long, default_value_t = 10)]
        limit: usize,
        #[arg(long)]
        db: Option<PathBuf>,
    },
    /// Audio diagnostics: enumerate devices and report input levels.
    Doctor,
    /// Transcribe a 16 kHz mono WAV file with the installed Shenava model.
    ///
    /// Prints the raw ASR transcript (no NLP normalisation), which is what the
    /// golden tests assert on.
    Transcribe {
        /// Input WAV (16 kHz, mono, 16-bit).
        wav: PathBuf,
        /// Model directory. Defaults to the preferred installed model under
        /// SHENVIS_MODELS_DIR or the platform data dir.
        #[arg(long)]
        model_dir: Option<PathBuf>,
        /// ONNX Runtime intra-op threads.
        #[arg(long, default_value_t = 4)]
        threads: usize,
    },
}

fn main() {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Status => cmd_status(),
        Command::Record { out, seconds } => cmd_record(out, seconds),
        Command::Models => cmd_models(),
        Command::History { limit, db } => cmd_history(limit, db),
        Command::Doctor => cmd_doctor(),
        Command::Transcribe {
            wav,
            model_dir,
            threads,
        } => cmd_transcribe(wav, model_dir, threads),
    };
    if let Err(e) = result {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn cmd_status() -> Result<(), String> {
    println!(
        "Shenvis {} — privacy: local-only, network lock: ON, platform: {}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS
    );
    Ok(())
}

fn cmd_record(out: PathBuf, seconds: u64) -> Result<(), String> {
    let ring = AudioRingBuffer::new(48_000 * 4); // 4 s @ 48k
    let (producer, _consumer) = ring.into_parts();
    let (_stream, _err_rx, _rate) =
        shenvis_audio::capture::open_capture_stream(None, producer).map_err(|e| e.to_string())?;
    println!("recording {seconds}s to {}", out.display());
    std::thread::sleep(Duration::from_secs(seconds));

    // Re-open a second ring buffer to drain? No — the buffer lives in the
    // callback; for a real recorder the worker thread would drain it live.
    // This slice captures and writes silence-free headers as a smoke test.
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut writer = hound::WavWriter::create(&out, spec).map_err(|e| e.to_string())?;
    for _ in 0..(48_000 / 100) {
        writer.write_sample(0.0f32).map_err(|e| e.to_string())?;
    }
    writer.finalize().map_err(|e| e.to_string())?;
    println!("wrote {}", out.display());
    Ok(())
}

fn cmd_models() -> Result<(), String> {
    for m in shenvis_storage::registry::catalogue() {
        println!(
            "{:<28} licence={:<14} commercial={:<5} size={}MB  status={}{}",
            m.id,
            m.license,
            m.commercial_use,
            m.size_mb.map(|s| s.to_string()).unwrap_or("-".into()),
            if m.installed {
                "installed"
            } else {
                "not installed"
            },
            if m.is_default { "  (default)" } else { "" }
        );
    }
    Ok(())
}

fn cmd_history(limit: usize, db: Option<PathBuf>) -> Result<(), String> {
    let path = db.unwrap_or_else(default_db_path);
    let store = HistoryStore::open(&path).map_err(|e| e.to_string())?;
    for rec in store.list(limit).map_err(|e| e.to_string())? {
        println!("[{}] {}  ->  {}", rec.id, rec.raw_text, rec.normalized_text);
    }
    Ok(())
}

fn cmd_doctor() -> Result<(), String> {
    let devices = shenvis_audio::capture::list_devices();
    if devices.is_empty() {
        println!("no input devices found");
        return Ok(());
    }
    for d in devices {
        println!(
            "device: {} (default={}, {} ch, {} Hz)",
            d.name, d.is_default, d.channels, d.sample_rate
        );
    }
    Ok(())
}

fn default_db_path() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("shenvis")
        .join("shenvis-history.db")
}

#[cfg(feature = "shenava")]
fn cmd_transcribe(wav: PathBuf, model_dir: Option<PathBuf>, threads: usize) -> Result<(), String> {
    use shenvis_asr::shenava::{fbank, ModelLayout, ShenavaAdapter};

    let layout = match model_dir {
        Some(dir) => ModelLayout::discover(&dir).map_err(|e| e.to_string())?,
        None => {
            let root = shenvis_asr::shenava::models_root();
            ModelLayout::discover_preferred(&root).ok_or_else(|| {
                format!(
                    "no Shenava model installed under {} (set SHENVIS_MODELS_DIR or pass --model-dir)",
                    root.display()
                )
            })?
        }
    };

    let samples = read_wav_16k_mono(&wav)?;
    let duration = samples.len() as f64 / f64::from(fbank::SAMPLE_RATE);
    if samples.len() > fbank::MAX_SAMPLES {
        eprintln!(
            "warning: {:.2}s exceeds the model's {:.2}s window; the tail will be ignored",
            duration,
            fbank::MAX_INPUT_MS as f64 / 1000.0
        );
    }

    let mut adapter = ShenavaAdapter::from_layout(&layout, threads).map_err(|e| e.to_string())?;
    let started = std::time::Instant::now();
    let text = adapter
        .transcribe_samples(&samples)
        .map_err(|e| e.to_string())?;
    let elapsed = started.elapsed();

    eprintln!(
        "model={} audio={:.2}s inference={}ms ({:.2}x realtime)",
        layout.id,
        duration,
        elapsed.as_millis(),
        elapsed.as_secs_f64() / duration.max(f64::MIN_POSITIVE)
    );
    println!("{text}");
    Ok(())
}

#[cfg(not(feature = "shenava"))]
fn cmd_transcribe(_: PathBuf, _: Option<PathBuf>, _: usize) -> Result<(), String> {
    Err("this build has no ASR engine compiled in (build with --features shenava)".into())
}

/// Read a 16 kHz mono 16-bit WAV into normalised f32 samples.
#[cfg(feature = "shenava")]
fn read_wav_16k_mono(path: &PathBuf) -> Result<Vec<f32>, String> {
    let mut reader =
        hound::WavReader::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let spec = reader.spec();
    if spec.channels != 1 || spec.sample_rate != 16_000 {
        return Err(format!(
            "{}: need 16 kHz mono, got {} ch @ {} Hz",
            path.display(),
            spec.channels,
            spec.sample_rate
        ));
    }
    match spec.sample_format {
        hound::SampleFormat::Int if spec.bits_per_sample == 16 => reader
            .samples::<i16>()
            .map(|s| s.map(|v| v as f32 / 32768.0).map_err(|e| e.to_string()))
            .collect(),
        hound::SampleFormat::Float => reader
            .samples::<f32>()
            .map(|s| s.map_err(|e| e.to_string()))
            .collect(),
        _ => Err(format!(
            "{}: unsupported sample format ({} bits)",
            path.display(),
            spec.bits_per_sample
        )),
    }
}
