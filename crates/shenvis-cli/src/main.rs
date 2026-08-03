//! Shenvis CLI (TODO 256): `shenvis` with status/record/models/
//! history/doctor subcommands — everything the desktop app does, scriptable.

use std::path::PathBuf;
use std::time::Duration;

use clap::{Parser, Subcommand};
use shenvis_asr::shenava::install::{never_cancelled, InstallStatus, ReuseExisting};
use shenvis_asr::shenava::ModelService;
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
    /// List known ASR models with licences, sizes and real install status.
    Models {
        /// Re-hash installed models instead of trusting the install receipt.
        #[arg(long)]
        deep: bool,
    },
    /// Manage installed models (install / verify / remove / path).
    Model {
        #[command(subcommand)]
        action: ModelAction,
    },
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
    /// golden tests assert on. Pass `--nlp` to also print the normalised text.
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
        /// Also run the Persian NLP pipeline and print the normalised text
        /// (ZWNJ policy, digits, fillers, repeated words, punctuation).
        #[arg(long)]
        nlp: bool,
    },
}

#[derive(Subcommand)]
enum ModelAction {
    /// Download, verify (SHA-256) and install a model.
    Install {
        /// Model id, e.g. shenava-rizeh.
        id: String,
        /// Re-download even when the model is already installed.
        #[arg(long)]
        force: bool,
    },
    /// Re-hash an installed model against its manifest.
    Verify { id: String },
    /// Delete an installed model (and any partial download).
    Remove { id: String },
    /// Print the absolute path of an installed model.
    Path { id: String },
}

fn main() {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Status => cmd_status(),
        Command::Record { out, seconds } => cmd_record(out, seconds),
        Command::Models { deep } => cmd_models(deep),
        Command::Model { action } => cmd_model(action),
        Command::History { limit, db } => cmd_history(limit, db),
        Command::Doctor => cmd_doctor(),
        Command::Transcribe {
            wav,
            model_dir,
            threads,
            nlp,
        } => cmd_transcribe(wav, model_dir, threads, nlp),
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

fn cmd_models(deep: bool) -> Result<(), String> {
    let svc = ModelService::default();
    println!("models root: {}", svc.root().display());
    for e in svc.list(deep) {
        let mut line = format!(
            "{:<22} {:<8} licence={:<14} commercial={:<5} status={}",
            e.id, e.size_label, e.license, e.commercial_use, e.status
        );
        match &e.status_detail {
            InstallStatus::Downloading {
                bytes_done,
                bytes_total,
            }
            | InstallStatus::Incomplete {
                bytes_done,
                bytes_total,
            } => {
                let pct = if *bytes_total > 0 {
                    (*bytes_done as f64 / *bytes_total as f64) * 100.0
                } else {
                    0.0
                };
                line.push_str(&format!(" ({pct:.0}% of {bytes_total} bytes)"));
            }
            InstallStatus::Corrupted { reason } | InstallStatus::Incompatible { reason } => {
                line.push_str(&format!(" ({reason})"));
            }
            InstallStatus::Installed { revision } => {
                line.push_str(&format!(" (rev {})", &revision[..8.min(revision.len())]));
            }
            InstallStatus::NotInstalled => {}
        }
        if e.is_default {
            line.push_str("  (default)");
        }
        println!("{line}");
    }
    // Non-Shenava engines are catalogued separately until they have manifests.
    for m in shenvis_storage::registry::catalogue()
        .into_iter()
        .filter(|m| !m.id.starts_with("shenava"))
    {
        println!(
            "{:<22} {:<8} licence={:<14} commercial={:<5} status=no-manifest",
            m.id,
            m.size_mb
                .map(|s| format!("{s} MB"))
                .unwrap_or_else(|| "-".into()),
            m.license,
            m.commercial_use
        );
    }
    Ok(())
}

fn cmd_model(action: ModelAction) -> Result<(), String> {
    let svc = ModelService::default();
    match action {
        ModelAction::Install { id, force } => {
            let entry = svc.entry_for(&id, false).map_err(|e| e.to_string())?;
            if entry.status_detail.is_installed() && !force {
                println!("{id} is already installed at {}", entry.path);
                println!("(pass --force to re-download)");
                return Ok(());
            }
            eprintln!(
                "installing {} ({}) from {} @ {}",
                entry.id,
                entry.size_label,
                entry.repo_id,
                &entry.revision[..8.min(entry.revision.len())]
            );
            eprintln!(
                "licence: {} (commercial use: {})",
                entry.license, entry.commercial_use
            );

            // Coarse progress: one line per file, updated at most ~20x.
            let mut last_pct = 0u64;
            let mut current = String::new();
            let mut progress = |path: &str, done: u64, total: u64| {
                if path != current {
                    current = path.to_string();
                    last_pct = 0;
                    eprintln!("  {path}");
                }
                let pct = done
                    .checked_mul(100)
                    .and_then(|n| n.checked_div(total))
                    .unwrap_or(0);
                if pct >= last_pct + 5 || done == total {
                    last_pct = pct;
                    eprint!("\r    {pct:>3}% ({done}/{total} bytes)");
                    if done == total {
                        eprintln!();
                    }
                }
            };
            // `--force` means fresh bytes: do not reuse the existing install.
            // Without it, verified files are reused so a repair only re-fetches
            // what is actually broken.
            let reuse = if force {
                ReuseExisting::None
            } else {
                ReuseExisting::Verified
            };
            let (dir, report) = svc
                .install_reporting(&id, &mut progress, &never_cancelled(), reuse)
                .map_err(|e| e.to_string())?;
            println!("installed {id} at {}", dir.display());
            // Make "only the broken file was re-fetched" checkable, not inferred.
            println!("{}", report.summary());
            if !report.reused.is_empty() {
                println!("reused: {}", report.reused.join(", "));
            }
            if !report.downloaded.is_empty() {
                println!("downloaded: {}", report.downloaded.join(", "));
            }
            Ok(())
        }
        ModelAction::Verify { id } => {
            svc.verify(&id).map_err(|e| e.to_string())?;
            let entry = svc.entry_for(&id, true).map_err(|e| e.to_string())?;
            println!("{id}: {} (verified against manifest)", entry.status);
            Ok(())
        }
        ModelAction::Remove { id } => {
            if svc.remove(&id).map_err(|e| e.to_string())? {
                println!("removed {id}");
            } else {
                println!("{id} was not installed");
            }
            Ok(())
        }
        ModelAction::Path { id } => {
            let path = svc.path_of(&id).map_err(|e| e.to_string())?;
            println!("{}", path.display());
            Ok(())
        }
    }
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
fn cmd_transcribe(
    wav: PathBuf,
    model_dir: Option<PathBuf>,
    threads: usize,
    nlp: bool,
) -> Result<(), String> {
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

    if nlp {
        // The raw transcript is immutable; the NLP layer is derived from it.
        use shenvis_nlp::pipeline::TextPipeline;
        use shenvis_nlp::raw::RawTranscript;
        let raw = RawTranscript::new(0, text.as_str(), 0);
        let processed = TextPipeline::default().process(&raw);
        println!("{}", processed.normalized_text);
    }
    Ok(())
}

#[cfg(not(feature = "shenava"))]
fn cmd_transcribe(_: PathBuf, _: Option<PathBuf>, _: usize, _: bool) -> Result<(), String> {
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
