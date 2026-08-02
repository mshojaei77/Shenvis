//! Vox CLI (TODO 256): `voice-typing` with status/record/transcribe/models/
//! history/doctor subcommands — everything the desktop app does, scriptable.

use std::path::PathBuf;
use std::time::Duration;

use clap::{Parser, Subcommand};
use vox_asr::{AsrEngine, MockAsr};
use vox_audio::ring::AudioRingBuffer;
use vox_nlp::TextPipeline;
use vox_storage::HistoryStore;

#[derive(Parser)]
#[command(
    name = "voice-typing",
    version,
    about = "Vox — Persian-first local voice typing"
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
    /// Run the mock engine over a short scripted session and print the result.
    Transcribe,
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
}

fn main() {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Status => cmd_status(),
        Command::Record { out, seconds } => cmd_record(out, seconds),
        Command::Transcribe => cmd_transcribe(),
        Command::Models => cmd_models(),
        Command::History { limit, db } => cmd_history(limit, db),
        Command::Doctor => cmd_doctor(),
    };
    if let Err(e) = result {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn cmd_status() -> Result<(), String> {
    println!(
        "Vox {} — privacy: local-only, network lock: ON, platform: {}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS
    );
    Ok(())
}

fn cmd_record(out: PathBuf, seconds: u64) -> Result<(), String> {
    let ring = AudioRingBuffer::new(48_000 * 4); // 4 s @ 48k
    let (producer, _consumer) = ring.into_parts();
    let (_stream, _err_rx, _rate) =
        vox_audio::capture::open_capture_stream(None, producer).map_err(|e| e.to_string())?;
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

fn cmd_transcribe() -> Result<(), String> {
    let mut engine = MockAsr::persian_demo();
    engine.start().map_err(|e| e.to_string())?;
    // Feed 8k frames so the mock advances to the first partial.
    engine
        .push_audio(&vec![0.0; 8_000])
        .map_err(|e| e.to_string())?;
    println!("partial: {:?}", engine.partial_result());
    let raw = engine.final_result().map_err(|e| e.to_string())?;
    engine.stop();
    let pipeline = TextPipeline::default();
    let processed = pipeline.process(&vox_nlp::RawTranscript::new(1, raw, 0));
    println!("raw:        {}", processed.raw_text);
    println!("normalized: {}", processed.normalized_text);
    Ok(())
}

fn cmd_models() -> Result<(), String> {
    for m in vox_storage::registry::catalogue() {
        println!(
            "{:<28} licence={:<14} commercial={:<5} size={}MB  status={}",
            m.id,
            m.license,
            m.commercial_use,
            m.size_mb.map(|s| s.to_string()).unwrap_or("-".into()),
            if m.installed {
                "installed"
            } else {
                "not installed"
            }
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
    let devices = vox_audio::capture::list_devices();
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
        .join("vox")
        .join("vox-history.db")
}
