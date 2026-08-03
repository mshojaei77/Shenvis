//! Shenvis desktop app: Tauri 2 shell wiring.
//!
//! Owns the app lifecycle: managed state (Arc-shared), typed IPC commands,
//! typed events, tray icon + keep-alive, global shortcuts (push-to-talk /
//! toggle / cancel / undo), and the dictation worker loop (capture -> ring ->
//! resample -> VAD -> endpoint -> ASR -> NLP -> clipboard-first insert ->
//! SQLite history).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub mod engine_discovery;
pub mod model_manager;
pub mod vad_backend;

use engine_discovery::discover_engine;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use ringbuf::traits::Consumer;
use shenvis_asr::engine::AsrEngine;
use shenvis_asr::shenava::ModelService;
use shenvis_audio::capture::{list_devices, DeviceInfo};
use shenvis_audio::endpoint::{EndpointConfig, EndpointPhase, EndpointStateMachine};
use shenvis_audio::preroll::PreRoll;
use shenvis_audio::resample::Resampler16k;
use shenvis_audio::ring::AudioRingBuffer;
use std::str::FromStr;
// `Vad` methods are reached through `Box<dyn Vad>`, so the trait itself does not
// need to be in scope here; `vad_backend` owns backend selection.
use shenvis_audio::vad::{SpeechGate, FRAME_MS, FRAME_SAMPLES};
use shenvis_core::events::{
    DeviceLevelPayload, DictationMode, DictationState, ErrorPayload, FinalPayload,
    HistoryChangedPayload, PartialPayload, StateChangedPayload, EVENT_DEVICE_LEVEL, EVENT_ERROR,
    EVENT_FINAL, EVENT_HISTORY_CHANGED, EVENT_PARTIAL, EVENT_STATE_CHANGED,
};
use shenvis_core::session::DictationSession;
use shenvis_core::settings::{AppSettings, GainSetting};
use shenvis_core::status::AppStatus;
use shenvis_nlp::pipeline::TextPipeline;
use shenvis_nlp::raw::RawTranscript;
use shenvis_platform::insert::ClipboardFirstInserter;
use shenvis_storage::history::{HistoryStore, TranscriptRecord};
use shenvis_storage::registry::{catalogue, RegistryModel};
use shenvis_storage::{LoadedSettings, SettingsStore};

/// Managed application state. Shared with worker threads via `Arc`.
pub struct AppState {
    pub session: Mutex<Option<DictationSession>>,
    pub settings: RwLock<AppSettings>,
    pub history: Mutex<HistoryStore>,
    /// Active ASR engine (None until a model adapter is wired in).
    pub engine: Mutex<Option<Box<dyn AsrEngine>>>,
    pub last_inserted: Mutex<Option<String>>,
    /// True while a dictation worker is running.
    pub running: AtomicBool,
    /// Ask the worker to stop and commit what it has.
    pub stop_requested: AtomicBool,
    /// Ask the worker to discard the current utterance.
    pub cancel_requested: AtomicBool,
    /// Throttle device-level events to ~10 Hz.
    last_level_emit: Mutex<Instant>,
    /// Latest VAD diagnostics, published by the dictation worker (TODO 71).
    pub vad_diagnostics: vad_backend::VadDiagnosticsCell,
    /// Guards the single in-flight model download (TODO 67).
    pub install_guard: model_manager::InstallGuard,
    /// Id of the model the active engine was built from, for the Models screen.
    pub active_model: Mutex<Option<String>>,
    /// Persisted settings store — the same SQLite file the CLI uses.
    pub settings_store: Mutex<SettingsStore>,
    /// Warning from the startup load (corrupt document, migration, bad field),
    /// surfaced to the UI. `None` when the load was clean.
    pub settings_warning: Mutex<Option<String>>,
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

impl AppState {
    /// Build state from an already-loaded settings document.
    ///
    /// Settings are loaded by the caller *before* this runs, so every runtime
    /// service constructed afterwards sees the user's real configuration rather
    /// than defaults it has to be told about later.
    fn new(history: HistoryStore, settings_store: SettingsStore, loaded: LoadedSettings) -> Self {
        // Compute the warning before moving the settings out of `loaded`.
        let warning = loaded.warning();
        Self {
            session: Mutex::new(None),
            settings: RwLock::new(loaded.settings),
            history: Mutex::new(history),
            engine: Mutex::new(None),
            last_inserted: Mutex::new(None),
            running: AtomicBool::new(false),
            stop_requested: AtomicBool::new(false),
            cancel_requested: AtomicBool::new(false),
            last_level_emit: Mutex::new(Instant::now() - Duration::from_secs(1)),
            vad_diagnostics: vad_backend::VadDiagnosticsCell::default(),
            install_guard: model_manager::InstallGuard::default(),
            active_model: Mutex::new(None),
            settings_store: Mutex::new(settings_store),
            settings_warning: Mutex::new(warning),
        }
    }
}

fn emit_state_changed(
    app: &AppHandle,
    state: DictationState,
    mode: DictationMode,
    engine_name: &str,
) {
    let _ = app.emit(
        EVENT_STATE_CHANGED,
        StateChangedPayload {
            state,
            mode,
            engine_name: engine_name.to_string(),
        },
    );
}

fn next_session_id() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn rms_of(frames: &[f32]) -> f32 {
    if frames.is_empty() {
        return 0.0;
    }
    (frames.iter().map(|f| f * f).sum::<f32>() / frames.len() as f32).sqrt()
}

// ---------------------------------------------------------------------------
// Dictation worker (real audio path: CPAL -> ring -> resample -> VAD ->
// endpoint -> ASR engine -> NLP -> clipboard-first insert -> history)
// ---------------------------------------------------------------------------

fn run_dictation_worker(app: AppHandle, state: Arc<AppState>, mode: DictationMode) {
    // Take the engine out of managed state (it is returned before we exit).
    // If the slot is empty, try discovery once so a model installed while the
    // app was running is picked up without a restart.
    let engine = {
        let mut guard = state.engine.lock().unwrap();
        match guard.take() {
            Some(engine) => Ok(engine),
            None => discover_engine(),
        }
    };
    let mut engine = match engine {
        Ok(engine) => engine,
        Err(unavailable) => {
            let _ = app.emit(
                EVENT_ERROR,
                ErrorPayload {
                    code: unavailable.code().into(),
                    message: unavailable.message(),
                },
            );
            emit_state_changed(&app, DictationState::Idle, mode, "none");
            finish_session(&state, &app);
            return;
        }
    };
    let engine_name = engine.name().to_string();

    let session = DictationSession::start(next_session_id(), mode, &engine_name);
    {
        let mut guard = state.session.lock().unwrap();
        *guard = Some(session.clone());
    }
    emit_state_changed(&app, DictationState::Listening, mode, &session.engine_name);

    // Real capture path: CPAL callback pushes into the bounded ring; the
    // worker pops, resamples to 16 kHz, runs VAD + endpoint, feeds the ASR.
    let ring = AudioRingBuffer::new(48_000 * 4); // 4 s @ 48k
    let (producer, mut consumer) = ring.into_parts();

    // Use the *persisted* device and gain, so a restart keeps dictating through
    // the microphone the user chose. An absent saved device degrades to the
    // default rather than blocking dictation, and the preference is left intact
    // so it is honoured again when the device returns.
    let (device_pref, gain_pref) = {
        let s = state.settings.read().unwrap();
        (s.input_device.clone(), s.gain)
    };
    let input_gain = shenvis_audio::InputGain::new(match gain_pref {
        GainSetting::Neutral => shenvis_audio::GainMode::Neutral,
        GainSetting::Quiet => shenvis_audio::GainMode::Quiet,
        GainSetting::Manual(f) => shenvis_audio::GainMode::Manual(f),
    });

    let capture =
        shenvis_audio::capture::open_capture_stream_with_fallback(device_pref.as_deref(), producer);
    let (stream, err_rx, sample_rate, opened) = match capture {
        Ok(v) => v,
        Err(e) => {
            let _ = app.emit(
                EVENT_ERROR,
                ErrorPayload {
                    code: "capture.open".into(),
                    message: e.to_string(),
                },
            );
            finish_session(&state, &app);
            return;
        }
    };
    if opened.fell_back {
        // Report the substitution without touching the stored preference.
        let _ = app.emit(
            EVENT_ERROR,
            ErrorPayload {
                code: "capture.deviceFallback".into(),
                message: format!(
                    "saved microphone {:?} is unavailable; using {:?} for now (your preference is unchanged)",
                    opened.requested.as_deref().unwrap_or("(default)"),
                    opened.name
                ),
            },
        );
    }

    let chunk_size = (sample_rate as usize) / 50; // 20 ms per block
    let mut resampler = match Resampler16k::new(sample_rate as usize, chunk_size) {
        Ok(r) => r,
        Err(e) => {
            let _ = app.emit(
                EVENT_ERROR,
                ErrorPayload {
                    code: "resample.init".into(),
                    message: e,
                },
            );
            finish_session(&state, &app);
            return;
        }
    };
    let selected_vad = vad_backend::select_vad(&shenvis_asr::shenava::models_root());
    if let Some(reason) = selected_vad.fallback_reason.as_ref() {
        // Visible, not silent: the user is told endpoint quality is degraded.
        let _ = app.emit(
            EVENT_ERROR,
            ErrorPayload {
                code: "vad.fallback".into(),
                message: reason.warning(),
            },
        );
    }
    let mut vad = selected_vad.vad;
    let vad_identity = vad_backend::VadIdentity {
        backend: vad.backend(),
        model_path: selected_vad.model_path.clone(),
        fallback_reason: selected_vad.fallback_reason.clone(),
    };
    let mut vad_latency = vad_backend::LatencyStats::default();
    // Respect the engine's fixed-input limit (Shenava: 2005 mel frames ~= 20 s)
    // so a long utterance is endpointed instead of silently truncated.
    let mut endpoint_config = EndpointConfig::default();
    endpoint_config.max_utterance_ms = engine_discovery::cap_utterance_ms(
        endpoint_config.max_utterance_ms,
        engine.max_utterance_ms(),
    );
    let mut endpoint = EndpointStateMachine::new(endpoint_config);

    if let Err(e) = engine.start() {
        let _ = app.emit(
            EVENT_ERROR,
            ErrorPayload {
                code: "engine.start".into(),
                message: e.to_string(),
            },
        );
        {
            let mut guard = state.engine.lock().unwrap();
            *guard = Some(engine);
        }
        finish_session(&state, &app);
        return;
    }

    let mut pending: Vec<f32> = Vec::with_capacity(chunk_size * 2);
    let mut buf = vec![0.0f32; 4096];
    let mut last_partial: Option<String> = None;
    // The VAD consumes fixed 512-sample (32 ms) frames at 16 kHz, so resampled
    // audio is accumulated here rather than fed in resampler-sized blocks.
    let mut vad_pending: Vec<f32> = Vec::with_capacity(FRAME_SAMPLES * 2);
    let mut gate = SpeechGate::default();
    let mut last_vad_prob = 0.0f32;
    // Pre-roll sits after resampling and before the VAD/endpoint decision, so
    // the audio that precedes detected onset can be prepended once speech is
    // accepted (TODO 57). Without it the first phoneme is clipped.
    let mut pre_roll = PreRoll::from_ms(endpoint_config.pre_roll_ms);
    let mut speech_started = false;
    // Everything handed to the engine, counted so the engine's fixed-input cap
    // applies to pre-roll + speech, not to speech alone.
    let mut fed_samples: usize = 0;
    let max_fed_samples = engine
        .max_utterance_ms()
        .map(|ms| (ms as usize) * 16_000 / 1000);

    // Consume from the ring; resample; VAD; endpoint; feed engine.
    'listen: loop {
        if state.cancel_requested.load(Ordering::SeqCst)
            || state.stop_requested.load(Ordering::SeqCst)
        {
            break 'listen;
        }
        if let Ok(err) = err_rx.try_recv() {
            let _ = app.emit(
                EVENT_ERROR,
                ErrorPayload {
                    code: "capture.stream".into(),
                    message: err.to_string(),
                },
            );
            break 'listen;
        }
        let n = consumer.pop_slice(&mut buf);
        if n > 0 {
            pending.extend_from_slice(&buf[..n]);
        }
        while pending.len() >= chunk_size {
            let block: Vec<f32> = pending.drain(..chunk_size).collect();
            let mut resampled = match resampler.process(&block) {
                Ok(r) => r,
                Err(e) => {
                    let _ = app.emit(
                        EVENT_ERROR,
                        ErrorPayload {
                            code: "resample.process".into(),
                            message: e,
                        },
                    );
                    break 'listen;
                }
            };
            // Gain is applied on this worker thread, after resampling and before
            // the VAD sees the samples — never in the CPAL callback (ADR-0002).
            let _gain_report = input_gain.apply(&mut resampled);
            let resampled = resampled;
            // VAD runs on fixed 512-sample frames; the endpoint advances by one
            // frame duration (32 ms) per frame, never by the resampler's block
            // size. Feeding the wrong block_ms silently mistunes every
            // endpoint threshold.
            //
            // Audio reaches the engine per VAD frame, not per resampler block,
            // so the pre-roll snapshot can be prepended immediately before the
            // frame that triggered speech — with no gap and no duplication.
            // Pre-roll is fed the *whole* resampled block, while the VAD is
            // consumed in fixed frames. At onset the newest retained samples
            // have not been framed yet and will arrive through the frame path,
            // so `take_before` trims exactly those — the boundary is
            // sample-exact with no gap and no duplication.
            if !speech_started {
                pre_roll.push(&resampled);
            }
            vad_pending.extend_from_slice(&resampled);
            let mut endpointed = false;
            while vad_pending.len() >= FRAME_SAMPLES {
                let frame: Vec<f32> = vad_pending.drain(..FRAME_SAMPLES).collect();
                let t0 = Instant::now();
                let probability = vad.speech_probability(&frame);
                vad_latency.record(t0.elapsed());
                match probability {
                    Ok(p) => last_vad_prob = p,
                    Err(e) => {
                        // Do not silently swap backends mid-utterance: report and
                        // stop, so the user sees why dictation ended.
                        let _ = app.emit(
                            EVENT_ERROR,
                            ErrorPayload {
                                code: "vad.inference".into(),
                                message: e.to_string(),
                            },
                        );
                        state.cancel_requested.store(true, Ordering::SeqCst);
                        break 'listen;
                    }
                }

                let fired = endpoint.feed(gate.update(last_vad_prob), FRAME_MS);
                let phase = endpoint.phase();

                if !speech_started
                    && matches!(phase, EndpointPhase::PreRoll | EndpointPhase::Speech)
                {
                    // The endpoint accepted onset. A sub-min-speech blip returns
                    // to `Silence` and never reaches here, so rejected sounds
                    // trigger neither ASR nor a pre-roll transfer.
                    speech_started = true;
                    let unframed = frame.len() + vad_pending.len();
                    let retained = pre_roll.take_before(unframed);
                    if !retained.is_empty() {
                        fed_samples += retained.len();
                        let _ = engine.push_audio(&retained);
                    }
                }

                if speech_started {
                    // The cap covers pre-roll + speech, so a full pre-roll
                    // cannot push the utterance past the engine's fixed input.
                    if let Some(limit) = max_fed_samples {
                        if fed_samples >= limit {
                            endpointed = true;
                            break;
                        }
                    }
                    fed_samples += frame.len();
                    let _ = engine.push_audio(&frame);
                }

                if fired {
                    endpointed = true;
                    break;
                }
            }
            let vad_prob = last_vad_prob;

            // Publish VAD diagnostics alongside the level meter (~10 Hz).
            {
                let mut last = state.last_level_emit.lock().unwrap();
                if last.elapsed() >= Duration::from_millis(100) {
                    *last = Instant::now();
                    let rms = rms_of(&resampled);
                    let _ = app.emit(EVENT_DEVICE_LEVEL, DeviceLevelPayload { rms, vad_prob });
                    state.vad_diagnostics.publish(vad_backend::diagnostics(
                        &vad_identity,
                        &gate,
                        endpoint_config.pre_roll_ms,
                        &vad_latency,
                    ));
                }
            }

            if let Some(partial) = engine.partial_result() {
                if last_partial.as_deref() != Some(partial.as_str()) {
                    last_partial = Some(partial.clone());
                    let _ = app.emit(EVENT_PARTIAL, PartialPayload { text: partial });
                }
            }

            if endpointed {
                break 'listen;
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }

    // Finalise: commit unless cancelled.
    let should_commit = !state.cancel_requested.load(Ordering::SeqCst);
    let final_text = if should_commit {
        engine.final_result().ok()
    } else {
        None
    };
    engine.stop();
    // Return the engine to managed state so the next dictation can reuse it.
    {
        let mut guard = state.engine.lock().unwrap();
        *guard = Some(engine);
    }

    if let Some(raw_text) = final_text {
        let _ = app.emit(
            EVENT_STATE_CHANGED,
            StateChangedPayload {
                state: DictationState::Processing,
                mode,
                engine_name: engine_name.clone(),
            },
        );

        let settings = state.settings.read().unwrap().clone();
        let pipeline = TextPipeline::from_settings(&settings);
        let raw = RawTranscript::new(0, raw_text.as_str(), unix_now());
        let processed = pipeline.process(&raw);

        // Clipboard-first insert into the focused app.
        let inserted = match ClipboardFirstInserter::new() {
            Ok(mut inserter) => inserter.insert_text(&processed.normalized_text).is_ok(),
            Err(_) => false,
        };
        if inserted {
            *state.last_inserted.lock().unwrap() = Some(processed.normalized_text.clone());
        }

        // Persist to history (raw_text is immutable in the store).
        let mut history = state.history.lock().unwrap();
        let _ = history.insert(&processed.raw_text, &processed.normalized_text, inserted);
        let count = history.count().unwrap_or(0);
        drop(history);

        let _ = app.emit(
            EVENT_FINAL,
            FinalPayload {
                raw_text: processed.raw_text,
                normalized_text: processed.normalized_text,
                inserted,
                timestamp: unix_now(),
            },
        );
        let _ = app.emit(EVENT_HISTORY_CHANGED, HistoryChangedPayload { count });
    }

    drop(stream);
    finish_session(&state, &app);
}

fn finish_session(state: &Arc<AppState>, app: &AppHandle) {
    {
        let mut guard = state.session.lock().unwrap();
        if let Some(s) = guard.as_mut() {
            if s.finish().is_err() {
                let _ = s.cancel(); // abort path: discard, go idle
            }
            emit_state_changed(app, s.state(), s.mode, &s.engine_name);
        }
        *guard = None;
    }
    state.running.store(false, Ordering::SeqCst);
    state.stop_requested.store(false, Ordering::SeqCst);
    state.cancel_requested.store(false, Ordering::SeqCst);
}

// ---------------------------------------------------------------------------
// Tauri commands
// ---------------------------------------------------------------------------

#[tauri::command]
fn start_dictation(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    mode: DictationMode,
) -> Result<(), String> {
    if state.running.swap(true, Ordering::SeqCst) {
        return Err("dictation already running".into());
    }
    state.stop_requested.store(false, Ordering::SeqCst);
    state.cancel_requested.store(false, Ordering::SeqCst);
    let state = state.inner().clone();
    std::thread::spawn(move || run_dictation_worker(app, state, mode));
    Ok(())
}

#[tauri::command]
fn stop_dictation(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    if !state.running.load(Ordering::SeqCst) {
        return Err("no dictation running".into());
    }
    state.stop_requested.store(true, Ordering::SeqCst);
    Ok(())
}

#[tauri::command]
fn cancel_dictation(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    if !state.running.load(Ordering::SeqCst) {
        return Err("no dictation running".into());
    }
    state.cancel_requested.store(true, Ordering::SeqCst);
    Ok(())
}

#[tauri::command]
fn undo_last_dictation(state: State<'_, Arc<AppState>>) -> Result<Option<String>, String> {
    let last = state.last_inserted.lock().unwrap().clone();
    match ClipboardFirstInserter::new() {
        Ok(inserter) => {
            inserter.undo_last();
            Ok(last)
        }
        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
fn get_app_status(state: State<'_, Arc<AppState>>) -> AppStatus {
    let mut status = AppStatus::default_status();
    let session = state.session.lock().unwrap();
    if let Some(s) = session.as_ref() {
        status.engine_state = s.state();
        status.engine_name = s.engine_name.clone();
        status.mode = s.mode;
    }
    status
}

#[tauri::command]
fn get_history(
    state: State<'_, Arc<AppState>>,
    limit: Option<usize>,
) -> Result<Vec<TranscriptRecord>, String> {
    let limit = limit.unwrap_or(50).min(500);
    let history = state.history.lock().unwrap();
    history.list(limit).map_err(|e| e.to_string())
}

#[tauri::command]
fn clear_history(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    let mut history = state.history.lock().unwrap();
    history.clear().map_err(|e| e.to_string())
}

#[tauri::command]
fn get_models() -> Vec<RegistryModel> {
    catalogue()
}

// ---------------------------------------------------------------------------
// Model management (TODO 67): list with real status, install with progress,
// cancel, remove, verify, activate.
// ---------------------------------------------------------------------------

/// Catalogue with real on-disk status, for the Models screen.
///
/// `deep` re-hashes every file; the screen passes `false` on open (instant) and
/// `true` behind the Verify button.
#[tauri::command]
fn list_models(
    state: State<'_, Arc<AppState>>,
    deep: Option<bool>,
) -> Vec<model_manager::ModelCard> {
    let active = state.active_model.lock().unwrap().clone();
    model_manager::catalogue(active.as_deref(), deep.unwrap_or(false))
}

/// Which model download is in flight, if any.
#[tauri::command]
fn active_install(state: State<'_, Arc<AppState>>) -> Option<String> {
    state.install_guard.active()
}

/// Start downloading `id`, reporting progress as `model-progress` events.
///
/// Returns immediately: the download runs on a worker thread so the UI stays
/// responsive through a 59 MB fetch. Refuses a second concurrent install, since
/// two would race on the same staging directory.
#[cfg(feature = "download")]
#[tauri::command]
fn install_model(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    id: String,
) -> Result<(), String> {
    use shenvis_asr::shenava::install::ReuseExisting;

    let cancel = state.install_guard.claim(&id)?;
    let state = Arc::clone(&state);
    let app_for_thread = app.clone();

    std::thread::spawn(move || {
        let service = ModelService::new(model_manager::root());
        // Total bytes for the whole model, so progress is model-wide rather than
        // per-file (a five-file model would otherwise reset the bar five times).
        let total = service
            .list(false)
            .into_iter()
            .find(|e| e.id == id)
            .map(|e| e.total_bytes)
            .unwrap_or(0);

        // Bytes completed in *previous* files, so the current file's offset adds
        // to it rather than replacing it.
        let mut completed: u64 = 0;
        let mut current_file = String::new();
        let mut last_emit = Instant::now() - Duration::from_millis(200);

        let outcome = {
            let mut progress = |file: &str, received: u64, file_total: u64| {
                if file != current_file {
                    if !current_file.is_empty() {
                        completed = completed.saturating_add(file_total.min(received));
                    }
                    current_file = file.to_string();
                }
                let overall = completed.saturating_add(received);
                // Throttle to ~10 Hz: an unthrottled callback floods the webview
                // and is what makes progress bars stutter.
                if last_emit.elapsed() < Duration::from_millis(100) && received < file_total {
                    return;
                }
                last_emit = Instant::now();
                let _ = app_for_thread.emit(
                    model_manager::EVENT_MODEL_PROGRESS,
                    model_manager::ModelProgress {
                        id: id.clone(),
                        file: file.to_string(),
                        received_bytes: overall,
                        total_bytes: total,
                        percent: model_manager::overall_percent(overall, total),
                        done: None,
                    },
                );
            };
            let cancelled = {
                let cancel = Arc::clone(&cancel);
                move || cancel.load(Ordering::SeqCst)
            };
            service.install_with(&id, &mut progress, &cancelled, ReuseExisting::Verified)
        };

        state.install_guard.release();

        let done = match outcome {
            Ok(path) => {
                // Activate immediately: an installed model the app refuses to use
                // until restart is a bug from the user's point of view.
                match discover_engine() {
                    Ok(engine) => {
                        *state.engine.lock().unwrap() = Some(engine);
                        *state.active_model.lock().unwrap() = Some(id.clone());
                    }
                    Err(e) => {
                        let _ = app_for_thread.emit(
                            EVENT_ERROR,
                            ErrorPayload {
                                code: e.code().to_string(),
                                message: e.message(),
                            },
                        );
                    }
                }
                model_manager::ModelOutcome::Installed {
                    path: path.display().to_string(),
                }
            }
            Err(e) if cancel.load(Ordering::SeqCst) => {
                // Distinguish "the user stopped it" from a real failure: the
                // installer reports both as an error.
                let _ = e;
                model_manager::ModelOutcome::Cancelled
            }
            Err(e) => model_manager::ModelOutcome::Failed {
                message: e.to_string(),
            },
        };

        let _ = app_for_thread.emit(
            model_manager::EVENT_MODEL_PROGRESS,
            model_manager::ModelProgress {
                id: id.clone(),
                file: String::new(),
                received_bytes: total,
                total_bytes: total,
                percent: if matches!(done, model_manager::ModelOutcome::Installed { .. }) {
                    100
                } else {
                    0
                },
                done: Some(done),
            },
        );
        let _ = app_for_thread.emit(model_manager::EVENT_MODELS_CHANGED, ());
    });

    Ok(())
}

#[cfg(not(feature = "download"))]
#[tauri::command]
fn install_model(
    _app: AppHandle,
    _state: State<'_, Arc<AppState>>,
    _id: String,
) -> Result<(), String> {
    Err("this build cannot download models (rebuild with --features download)".into())
}

/// Ask the in-flight download to stop. Partial files are left for resume.
#[tauri::command]
fn cancel_install(state: State<'_, Arc<AppState>>, id: Option<String>) -> bool {
    state.install_guard.cancel(id.as_deref())
}

/// Delete an installed model.
///
/// Drops the engine first when the model being removed is the active one —
/// otherwise the adapter keeps a handle on files that are about to disappear.
#[tauri::command]
fn remove_model(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    id: String,
) -> Result<bool, String> {
    if state.running.load(Ordering::SeqCst) {
        return Err("stop dictation before removing a model".into());
    }
    let is_active = state.active_model.lock().unwrap().as_deref() == Some(id.as_str());
    if is_active {
        *state.engine.lock().unwrap() = None;
        *state.active_model.lock().unwrap() = None;
    }
    let service = ModelService::new(model_manager::root());
    let removed = service.remove(&id).map_err(|e| e.to_string())?;
    let _ = app.emit(model_manager::EVENT_MODELS_CHANGED, ());
    Ok(removed)
}

/// Re-hash an installed model against its manifest.
#[tauri::command]
fn verify_model(id: String) -> Result<(), String> {
    let service = ModelService::new(model_manager::root());
    service.verify(&id).map_err(|e| e.to_string())
}

/// Load an installed model into the engine slot without restarting the app.
#[tauri::command]
fn activate_model(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    id: String,
) -> Result<(), String> {
    if state.running.load(Ordering::SeqCst) {
        return Err("stop dictation before switching models".into());
    }
    let service = ModelService::new(model_manager::root());
    // Fail before touching the engine slot if the model is not usable.
    service.path_of(&id).map_err(|e| e.to_string())?;
    match discover_engine() {
        Ok(engine) => {
            *state.engine.lock().unwrap() = Some(engine);
            *state.active_model.lock().unwrap() = Some(id);
            let _ = app.emit(model_manager::EVENT_MODELS_CHANGED, ());
            Ok(())
        }
        Err(e) => Err(e.message()),
    }
}

#[tauri::command]
fn get_vad_diagnostics(state: State<'_, Arc<AppState>>) -> Option<vad_backend::VadDiagnostics> {
    state.vad_diagnostics.get()
}

#[tauri::command]
fn get_devices() -> Vec<DeviceInfo> {
    list_devices()
}

#[tauri::command]
fn get_settings(state: State<'_, Arc<AppState>>) -> AppSettings {
    state.settings.read().unwrap().clone()
}

/// Warning raised while loading settings at startup, if any.
///
/// Exposed as a command rather than only an event so the UI can show it even if
/// it mounts after startup emitted.
#[tauri::command]
fn get_settings_warning(state: State<'_, Arc<AppState>>) -> Option<String> {
    state.settings_warning.lock().unwrap().clone()
}

/// Which action a global accelerator drives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HotkeyRole {
    PushToTalk,
    Toggle,
}

/// Register one accelerator for `role`.
fn register_one(app: &AppHandle, shortcut: Shortcut, role: HotkeyRole) -> Result<(), String> {
    let manager = app.global_shortcut();
    match role {
        HotkeyRole::PushToTalk => manager
            .on_shortcut(shortcut, |app, _shortcut, event| {
                if event.state() == ShortcutState::Pressed {
                    let _ = start_dictation(app.clone(), app.state(), DictationMode::Hold);
                } else {
                    let _ = stop_dictation(app.state());
                }
            })
            .map_err(|e| format!("{shortcut:?}: {e}")),
        HotkeyRole::Toggle => manager
            .on_shortcut(shortcut, |app, _shortcut, event| {
                if event.state() != ShortcutState::Pressed {
                    return;
                }
                let running = app.state::<Arc<AppState>>().running.load(Ordering::SeqCst);
                if running {
                    let _ = stop_dictation(app.state());
                } else {
                    let _ = start_dictation(app.clone(), app.state(), DictationMode::Toggle);
                }
            })
            .map_err(|e| format!("{shortcut:?}: {e}")),
    }
}

/// Apply a hotkey change with **register-before-persist** ordering.
///
/// ```text
/// parse + validate → tentatively register new → persist → unregister old
/// ```
///
/// Rationale: persisting first can store an accelerator the OS refuses, so the
/// next launch silently has no working hotkey. Registering first means a refusal
/// is detected while the old shortcut is still live and the stored document is
/// still the old one.
///
/// * registration failure → old shortcut stays registered, nothing is stored;
/// * persistence failure → the tentative registration is undone and the old
///   accelerators are re-registered, so behaviour matches what is on disk.
///
/// Only accelerators that actually *change* are touched. Re-registering an
/// unchanged accelerator would either fail as already-claimed or, worse, be
/// removed by the subsequent unregister of the old pair.
fn apply_hotkey_change(
    app: &AppHandle,
    previous: &AppSettings,
    next: &AppSettings,
    persist: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    let old_pairs = [
        (
            previous.push_to_talk_hotkey.as_str(),
            HotkeyRole::PushToTalk,
        ),
        (previous.toggle_hotkey.as_str(), HotkeyRole::Toggle),
    ];
    let new_pairs = [
        (next.push_to_talk_hotkey.as_str(), HotkeyRole::PushToTalk),
        (next.toggle_hotkey.as_str(), HotkeyRole::Toggle),
    ];

    // Parse everything up front: a malformed accelerator must not leave the
    // registration half-applied.
    let mut to_register: Vec<(Shortcut, HotkeyRole)> = Vec::new();
    for (spec, role) in new_pairs {
        let parsed = parse_shortcut(spec)?;
        let unchanged = old_pairs.iter().any(|(old, r)| {
            *r == role && parse_shortcut(old).map(|s| s == parsed).unwrap_or(false)
        });
        if !unchanged {
            to_register.push((parsed, role));
        }
    }

    // Tentatively register the new accelerators.
    let mut registered: Vec<Shortcut> = Vec::new();
    for (shortcut, role) in &to_register {
        if let Err(e) = register_one(app, *shortcut, *role) {
            // Undo the partial registration; the old shortcuts were never touched.
            for done in &registered {
                let _ = app.global_shortcut().unregister(*done);
            }
            return Err(format!("shortcut rejected by the system: {e}"));
        }
        registered.push(*shortcut);
    }

    // Persist only after the OS has accepted the new accelerators.
    if let Err(e) = persist() {
        for done in &registered {
            let _ = app.global_shortcut().unregister(*done);
        }
        // Restore whatever the old pair was, so behaviour matches disk again.
        for (spec, role) in old_pairs {
            if let Ok(parsed) = parse_shortcut(spec) {
                let _ = register_one(app, parsed, role);
            }
        }
        return Err(e);
    }

    // The write succeeded: release the accelerators that are no longer used.
    for (spec, role) in old_pairs {
        let Ok(parsed) = parse_shortcut(spec) else {
            continue;
        };
        let still_used = to_register.iter().any(|(s, _)| *s == parsed)
            || new_pairs.iter().any(|(spec_new, r)| {
                *r == role
                    && parse_shortcut(spec_new)
                        .map(|s| s == parsed)
                        .unwrap_or(false)
            });
        if !still_used {
            let _ = app.global_shortcut().unregister(parsed);
        }
    }
    Ok(())
}

/// Validate, register, persist, adopt — in that order.
///
/// A rejected document, a refused accelerator, or a failed write all leave both
/// the database and `AppState` untouched.
#[tauri::command]
fn set_settings(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    settings: AppSettings,
) -> Result<(), String> {
    // 1. Reject before touching anything. `save` validates too; doing it here
    //    keeps the error message identical whether or not a store is present.
    if let Err(issues) = settings.validate() {
        return Err(issues
            .iter()
            .map(|i| format!("{}: {}", i.field, i.message))
            .collect::<Vec<_>>()
            .join("; "));
    }

    let previous = state.settings.read().unwrap().clone();

    // 2 + 3. Register the new accelerators, then persist — see
    //         `apply_hotkey_change` for why that order.
    let persist = || -> Result<(), String> {
        let mut store = state.settings_store.lock().unwrap();
        store.save(&settings).map_err(|e| e.to_string())
    };
    apply_hotkey_change(&app, &previous, &settings, persist)?;

    // 4. Adopt only once both the OS and the database have accepted it.
    *state.settings.write().unwrap() = settings;
    Ok(())
}

// ---------------------------------------------------------------------------
// Tauri entrypoint
// ---------------------------------------------------------------------------

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Settings load FIRST, before any runtime service exists. The microphone,
    // VAD, language/RTL direction, hotkeys, theme and NLP policies all derive
    // from this document, so loading it after constructing services would mean
    // starting on defaults and reconfiguring — visibly, on every launch.
    let db = database_path();
    let settings_store = SettingsStore::open(&db).expect("open settings db");
    let loaded = settings_store.load().unwrap_or_else(|e| {
        // A store that cannot even be read must not stop the app from starting.
        eprintln!("[shenvis] settings unreadable ({e}); starting with defaults");
        LoadedSettings {
            settings: AppSettings::default(),
            origin: shenvis_storage::SettingsOrigin::RecoveredToDefaults,
            issues: Vec::new(),
        }
    });
    if let Some(warning) = loaded.warning() {
        eprintln!("[shenvis] {warning}");
    }
    eprintln!(
        "[shenvis] settings: origin={:?} language={:?} ({}) device={:?}",
        loaded.origin,
        loaded.settings.language,
        loaded.settings.language.direction(),
        loaded.settings.input_device
    );

    let history = HistoryStore::open(&db).expect("open history db");
    let startup_settings = loaded.settings.clone();
    let state = Arc::new(AppState::new(history, settings_store, loaded));

    // Discover an installed ASR model at startup so the first dictation does not
    // pay the model-load cost. A missing model is not fatal: dictation reports
    // an actionable error and discovery is retried on the next attempt.
    match discover_engine() {
        Ok(engine) => {
            eprintln!("[shenvis] ASR engine ready: {}", engine.name());
            *state.engine.lock().unwrap() = Some(engine);
        }
        Err(unavailable) => {
            eprintln!("[shenvis] no ASR engine: {}", unavailable.message());
        }
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            start_dictation,
            stop_dictation,
            cancel_dictation,
            undo_last_dictation,
            get_app_status,
            get_history,
            clear_history,
            get_models,
            list_models,
            install_model,
            cancel_install,
            active_install,
            remove_model,
            verify_model,
            activate_model,
            get_devices,
            get_vad_diagnostics,
            get_settings,
            get_settings_warning,
            set_settings,
        ])
        .setup(move |app| {
            // Register the *persisted* accelerators, not hard-coded ones.
            register_shortcuts(app, &startup_settings);
            build_tray(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                // TODO 29 keep-alive: hide instead of exiting.
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building Shenvis")
        .run(|_app_handle, event| {
            // Keep running with the window hidden; the tray Quit item exits.
            if let tauri::RunEvent::ExitRequested { api, .. } = event {
                api.prevent_exit();
            }
        });
}

/// One SQLite file for history *and* settings, shared with the CLI.
///
/// Kept at the historical filename so an existing install keeps its transcripts;
/// the settings tables are additive.
fn database_path() -> std::path::PathBuf {
    let dir = dirs::data_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
    dir.join("shenvis").join("shenvis-history.db")
}

/// Parse a persisted accelerator into a plugin `Shortcut`.
///
/// `Shortcut: FromStr` is the authority on what the OS will accept;
/// [`shenvis_core::settings::validate_shortcut`] only rejects obvious nonsense
/// early so a bad value never reaches the database.
fn parse_shortcut(spec: &str) -> Result<Shortcut, String> {
    Shortcut::from_str(spec).map_err(|e| format!("{spec:?}: {e}"))
}

/// Fixed accelerators for cancel and undo.
///
/// Not user-configurable yet, so they stay literal rather than pretending to be
/// settings-driven.
fn fixed_shortcuts() -> (Shortcut, Shortcut) {
    (
        Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::Backspace),
        Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyZ),
    )
}

/// Startup registration: the persisted pair plus the fixed cancel/undo keys.
///
/// A shortcut the OS refuses is reported and skipped — the app still starts,
/// because losing a hotkey is not a reason to fail to launch.
fn register_shortcuts(app: &tauri::App, settings: &AppSettings) {
    for (spec, role) in [
        (&settings.push_to_talk_hotkey, HotkeyRole::PushToTalk),
        (&settings.toggle_hotkey, HotkeyRole::Toggle),
    ] {
        match parse_shortcut(spec) {
            Ok(parsed) => {
                if let Err(e) = register_one(app.handle(), parsed, role) {
                    eprintln!("[shenvis] shortcut unavailable (already in use?): {e}");
                } else {
                    eprintln!("[shenvis] registered {role:?} = {spec}");
                }
            }
            Err(e) => eprintln!("[shenvis] stored shortcut is unusable: {e}"),
        }
    }

    let (cancel, undo) = fixed_shortcuts();

    // Cancel current dictation (TODO 35).
    let result = app
        .global_shortcut()
        .on_shortcut(cancel, |app, _shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                let _ = cancel_dictation(app.state());
            }
        });
    if let Err(e) = result {
        eprintln!("[shenvis] Cancel shortcut Ctrl+Shift+Backspace unavailable: {e}");
    }

    // Undo last dictation (TODO 36).
    let result = app
        .global_shortcut()
        .on_shortcut(undo, |app, _shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                let _ = undo_last_dictation(app.state());
            }
        });
    if let Err(e) = result {
        eprintln!("[shenvis] Undo shortcut Ctrl+Shift+Z unavailable: {e}");
    }
}

fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Show Shenvis", true, None::<&str>)?;
    let toggle = MenuItem::with_id(app, "toggle", "Start / stop dictation", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Shenvis", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &toggle, &quit])?;

    let icon = app
        .default_window_icon()
        .cloned()
        .ok_or_else(|| tauri::Error::AssetNotFound("default window icon".into()))?;

    TrayIconBuilder::with_id("shenvis-tray")
        .icon(icon)
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            "toggle" => {
                let running = app.state::<Arc<AppState>>().running.load(Ordering::SeqCst);
                if running {
                    let _ = stop_dictation(app.state());
                } else {
                    let _ = start_dictation(app.clone(), app.state(), DictationMode::Toggle);
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}
