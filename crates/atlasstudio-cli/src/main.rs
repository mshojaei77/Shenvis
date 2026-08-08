//! AtlasStudio CLI (F-CLI-256): `atlasstudio` with status/record/models/
//! history/doctor subcommands — everything the desktop app does, scriptable.

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use atlasstudio_asr::shenava::install::{never_cancelled, InstallStatus, ReuseExisting};
use atlasstudio_asr::shenava::ModelService;
use atlasstudio_audio::ring::AudioRingBuffer;
use atlasstudio_audio::{GainMode, RecordingOptions, WavRecordingSink};
use atlasstudio_storage::{HistoryStore, SettingsStore};
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "atlasstudio",
    version,
    about = "AtlasStudio — local multilingual voice typing and model tools"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Show app status (version, privacy mode, network lock).
    Status,
    /// Record live microphone input to a WAV file.
    ///
    /// Writes 16-bit PCM at the device's native rate, then reports peak in dBFS
    /// and the clipped-sample count. Fails with an actionable error if the
    /// device delivers no audio, rather than writing a silent file.
    Record {
        /// Output WAV path.
        #[arg(long, short, default_value = "capture.wav")]
        output: PathBuf,
        /// Duration, e.g. `5s`, `500ms`, `20m`, or a bare number of seconds.
        #[arg(long, short, default_value = "3s")]
        duration: String,
        /// Input device name. Defaults to the system default input.
        #[arg(long)]
        device: Option<String>,
        /// Input gain: `neutral` (default), `quiet` (bounded boost), or a factor
        /// between 0.25 and 4.0.
        #[arg(long, default_value = "neutral")]
        gain: String,
        /// Generate a test tone instead of opening the microphone. Used for the
        /// automated soak run so it does not occupy the real device.
        #[arg(long)]
        synthetic: bool,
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
    /// Read or change persisted settings — the same document the desktop uses.
    ///
    /// Both read the one SQLite database, so this is how you verify persistence
    /// without a GUI, and how a headless machine configures AtlasStudio.
    Settings {
        #[command(subcommand)]
        action: SettingsAction,
    },
    /// Transcribe a 16 kHz mono WAV file with the installed Shenava model.
    ///
    /// Prints the raw ASR transcript (no NLP normalisation), which is what the
    /// golden tests assert on. Pass `--nlp` to also print the normalised text.
    Transcribe {
        /// Input WAV (16 kHz, mono, 16-bit).
        wav: PathBuf,
        /// Model directory. Defaults to the preferred installed model under
        /// ATLASSTUDIO_MODELS_DIR or the platform data dir.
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

#[derive(Subcommand)]
enum SettingsAction {
    /// Print the persisted settings as JSON, with the load provenance.
    Show {
        #[arg(long)]
        db: Option<PathBuf>,
    },
    /// Set one field. Validated before the write; nothing changes on rejection.
    Set {
        /// Field: `device`, `gain`, `ptt`, `toggle`, `language`, `theme`.
        field: String,
        /// New value. For `device`, `-` or `default` clears the preference.
        value: String,
        #[arg(long)]
        db: Option<PathBuf>,
    },
}

fn main() {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Status => cmd_status(),
        Command::Record {
            output,
            duration,
            device,
            gain,
            synthetic,
        } => cmd_record(output, &duration, device, &gain, synthetic),
        Command::Models { deep } => cmd_models(deep),
        Command::Model { action } => cmd_model(action),
        Command::History { limit, db } => cmd_history(limit, db),
        Command::Doctor => cmd_doctor(),
        Command::Settings { action } => cmd_settings(action),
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
        "AtlasStudio {} — privacy: local-only, network lock: ON, platform: {}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS
    );
    Ok(())
}

/// Parse `5s`, `500ms`, `20m`, `1h`, or a bare number of seconds.
fn parse_duration(spec: &str) -> Result<Duration, String> {
    let s = spec.trim().to_ascii_lowercase();
    if s.is_empty() {
        return Err("duration is empty".into());
    }
    let (value, unit_ms): (&str, f64) = if let Some(v) = s.strip_suffix("ms") {
        (v, 1.0)
    } else if let Some(v) = s.strip_suffix('s') {
        (v, 1_000.0)
    } else if let Some(v) = s.strip_suffix('m') {
        (v, 60_000.0)
    } else if let Some(v) = s.strip_suffix('h') {
        (v, 3_600_000.0)
    } else {
        (s.as_str(), 1_000.0)
    };
    let n: f64 = value
        .trim()
        .parse()
        .map_err(|_| format!("cannot parse duration {spec:?} (try 5s, 500ms, 20m)"))?;
    if !n.is_finite() || n <= 0.0 {
        return Err(format!("duration must be positive, got {spec:?}"));
    }
    Ok(Duration::from_secs_f64(n * unit_ms / 1_000.0))
}

/// Parse `neutral`, `quiet`, or a numeric factor.
fn parse_gain(spec: &str) -> Result<GainMode, String> {
    match spec.trim().to_ascii_lowercase().as_str() {
        "neutral" | "none" | "1" | "1.0" => Ok(GainMode::Neutral),
        "quiet" | "auto" => Ok(GainMode::Quiet),
        other => other
            .parse::<f32>()
            .map(GainMode::Manual)
            .map_err(|_| format!("cannot parse gain {spec:?} (try neutral, quiet, or 0.25-4.0)")),
    }
}

fn cmd_record(
    output: PathBuf,
    duration_spec: &str,
    device: Option<String>,
    gain_spec: &str,
    synthetic: bool,
) -> Result<(), String> {
    let duration = parse_duration(duration_spec)?;
    let gain = parse_gain(gain_spec)?;

    let mut options = RecordingOptions::for_duration(duration);
    options.gain = gain;

    let device_label = match device.as_deref() {
        Some(name) => name.to_string(),
        None => atlasstudio_audio::capture::list_devices()
            .into_iter()
            .find(|d| d.is_default)
            .map(|d| d.name)
            .unwrap_or_else(|| "default".into()),
    };

    let summary = if synthetic {
        // Soak/CI path: a generated tone through the same sink and drain loop,
        // so the recorder is exercised without occupying the real microphone.
        println!("device=synthetic (generated tone)");
        record_synthetic(&output, duration, &options)?
    } else {
        println!("device={device_label}");
        let out_for_sink = output.clone();
        let (summary, _rate, opened) = atlasstudio_audio::recorder::record_from_device(
            device.as_deref(),
            move |sample_rate| {
                Ok(Box::new(WavRecordingSink::create(
                    &out_for_sink,
                    sample_rate,
                    1,
                )?))
            },
            &options,
            &AtomicBool::new(false),
            &mut |_written, _peak| {},
        )
        .map_err(|e| e.to_string())?;
        if opened.fell_back {
            println!(
                "warning: {:?} unavailable, recorded with {:?} instead",
                opened.requested.as_deref().unwrap_or("(default)"),
                opened.name
            );
        }
        summary
    };

    println!("duration={:.2}s", summary.duration_secs);
    println!("sample_rate={}", summary.sample_rate);
    println!("peak={}", summary.peak_label());
    println!("clipped={}", summary.clipped_samples);
    println!("saved={}", output.display());
    Ok(())
}

/// Push a whole block into the ring, waiting when it is full.
///
/// `atlasstudio-cli` does not depend on `ringbuf` directly, so the producer half is
/// driven through the small helper the audio crate exposes for exactly this.
fn feed_ring(producer: &mut atlasstudio_audio::ring::RingProducer, samples: &[f32]) {
    let mut pushed = 0usize;
    while pushed < samples.len() {
        let n = producer.push(&samples[pushed..]);
        if n == 0 {
            std::thread::sleep(Duration::from_millis(2));
            continue;
        }
        pushed += n;
    }
}

/// Drive the real sink and drain loop from generated audio.
///
/// Streams the tone through a ring buffer in real time rather than writing it
/// directly, so a soak run exercises the same bounded-memory drain path as a
/// live recording.
fn record_synthetic(
    output: &PathBuf,
    duration: Duration,
    options: &RecordingOptions,
) -> Result<atlasstudio_audio::RecordingSummary, String> {
    const RATE: u32 = 16_000;
    let total = (duration.as_secs_f64() * RATE as f64).round() as usize;
    let ring = AudioRingBuffer::new(RATE as usize); // 1 s of headroom
    let (producer, mut consumer) = ring.into_parts();
    let mut producer = atlasstudio_audio::ring::RingProducer::new(producer);

    let feeder = std::thread::spawn(move || {
        let block = RATE as usize / 50; // 20 ms
        let mut written = 0usize;
        while written < total {
            let take = block.min(total - written);
            let samples: Vec<f32> = (0..take)
                .map(|i| {
                    let t = (written + i) as f32 / RATE as f32;
                    // 440 Hz, amplitude modulated so the peak is not constant.
                    (t * 440.0 * std::f32::consts::TAU).sin() * 0.25 * (1.0 + (t * 0.5).sin()) * 0.5
                })
                .collect();
            feed_ring(&mut producer, &samples);
            written += take;
        }
    });

    let sink = Box::new(WavRecordingSink::create(output, RATE, 1).map_err(|e| e.to_string())?);
    let summary = atlasstudio_audio::recorder::drain_quiet(
        &mut consumer,
        None,
        sink,
        RATE,
        options,
        &AtomicBool::new(false),
    )
    .map_err(|e| e.to_string())?;
    let _ = feeder.join();
    Ok(summary)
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
    for m in atlasstudio_storage::registry::catalogue()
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
            #[cfg(feature = "download")]
            {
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
            }
            #[cfg(not(feature = "download"))]
            {
                let dir = svc
                    .install_with(&id, &mut progress, &never_cancelled(), reuse)
                    .map_err(|e| e.to_string())?;
                println!("installed {id} at {}", dir.display());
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

/// Read or change the persisted settings document.
///
/// Reads and writes the *same* SQLite database the desktop uses, which is what
/// makes "CLI and desktop read identical settings" checkable by hand.
fn cmd_settings(action: SettingsAction) -> Result<(), String> {
    match action {
        SettingsAction::Show { db } => {
            let path = db.unwrap_or_else(default_db_path);
            let store = SettingsStore::open(&path).map_err(|e| e.to_string())?;
            let loaded = store.load().map_err(|e| e.to_string())?;
            println!("db={}", path.display());
            println!("origin={:?}", loaded.origin);
            if let Some(w) = loaded.warning() {
                println!("warning={w}");
            }
            println!(
                "{}",
                serde_json::to_string_pretty(&loaded.settings).map_err(|e| e.to_string())?
            );
            Ok(())
        }
        SettingsAction::Set { field, value, db } => {
            let path = db.unwrap_or_else(default_db_path);
            let mut store = SettingsStore::open(&path).map_err(|e| e.to_string())?;
            let mut settings = store.load().map_err(|e| e.to_string())?.settings;

            match field.as_str() {
                "device" => {
                    settings.input_device = match value.as_str() {
                        "-" | "default" | "" => None,
                        name => Some(name.to_string()),
                    }
                }
                "gain" => settings.gain = parse_gain_setting(&value)?,
                "ptt" => settings.push_to_talk_hotkey = value.clone(),
                "toggle" => settings.toggle_hotkey = value.clone(),
                "language" => {
                    settings.language = match value.as_str() {
                        "fa" => atlasstudio_core::settings::Language::Fa,
                        "en" => atlasstudio_core::settings::Language::En,
                        other => return Err(format!("unknown language {other:?} (fa|en)")),
                    }
                }
                "theme" => {
                    settings.theme = match value.as_str() {
                        "dark" => atlasstudio_core::settings::Theme::Dark,
                        "light" => atlasstudio_core::settings::Theme::Light,
                        other => return Err(format!("unknown theme {other:?} (dark|light)")),
                    }
                }
                other => {
                    return Err(format!(
                        "unknown field {other:?} (device|gain|ptt|toggle|language|theme)"
                    ))
                }
            }

            // `save` validates first; a rejected document leaves the database and
            // the previous values untouched.
            store.save(&settings).map_err(|e| e.to_string())?;
            println!("{field}={value}");
            println!("saved to {}", path.display());
            Ok(())
        }
    }
}

/// Parse a gain spec into the persisted representation.
fn parse_gain_setting(spec: &str) -> Result<atlasstudio_core::settings::GainSetting, String> {
    use atlasstudio_core::settings::GainSetting;
    match spec.trim().to_ascii_lowercase().as_str() {
        "neutral" | "none" => Ok(GainSetting::Neutral),
        "quiet" | "auto" => Ok(GainSetting::Quiet),
        other => other
            .parse::<f32>()
            .map(GainSetting::Manual)
            .map_err(|_| format!("cannot parse gain {spec:?} (neutral|quiet|0.25-4.0)")),
    }
}

fn cmd_doctor() -> Result<(), String> {
    let devices = atlasstudio_audio::capture::list_devices();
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
        .join("atlasstudio")
        .join("atlasstudio-history.db")
}

#[cfg(feature = "shenava")]
fn cmd_transcribe(
    wav: PathBuf,
    model_dir: Option<PathBuf>,
    threads: usize,
    nlp: bool,
) -> Result<(), String> {
    use atlasstudio_asr::shenava::{fbank, ModelLayout, ShenavaAdapter};

    let layout = match model_dir {
        Some(dir) => ModelLayout::discover(&dir).map_err(|e| e.to_string())?,
        None => {
            let root = atlasstudio_asr::shenava::models_root();
            ModelLayout::discover_preferred(&root).ok_or_else(|| {
                format!(
                    "no Shenava model installed under {} (set ATLASSTUDIO_MODELS_DIR or pass --model-dir)",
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
        use atlasstudio_nlp::pipeline::TextPipeline;
        use atlasstudio_nlp::raw::RawTranscript;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duration_specs_parse() {
        assert_eq!(parse_duration("5s").unwrap(), Duration::from_secs(5));
        assert_eq!(parse_duration("500ms").unwrap(), Duration::from_millis(500));
        assert_eq!(parse_duration("20m").unwrap(), Duration::from_secs(1_200));
        assert_eq!(parse_duration("1h").unwrap(), Duration::from_secs(3_600));
        // A bare number means seconds, matching the old `--seconds` behaviour.
        assert_eq!(parse_duration("3").unwrap(), Duration::from_secs(3));
        assert_eq!(
            parse_duration(" 2.5s ").unwrap(),
            Duration::from_millis(2_500)
        );
    }

    #[test]
    fn bad_durations_are_rejected_with_a_hint() {
        for bad in ["", "abc", "-5s", "0", "0s", "5x"] {
            let err = parse_duration(bad).unwrap_err();
            assert!(!err.is_empty(), "{bad}");
        }
        assert!(parse_duration("5x").unwrap_err().contains("cannot parse"));
        assert!(parse_duration("-1s").unwrap_err().contains("positive"));
    }

    #[test]
    fn gain_specs_parse() {
        assert_eq!(parse_gain("neutral").unwrap(), GainMode::Neutral);
        assert_eq!(parse_gain("NEUTRAL").unwrap(), GainMode::Neutral);
        assert_eq!(parse_gain("quiet").unwrap(), GainMode::Quiet);
        assert_eq!(parse_gain("2.0").unwrap(), GainMode::Manual(2.0));
        assert!(parse_gain("loud").unwrap_err().contains("cannot parse"));
    }
}
