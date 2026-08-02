//! Vox desktop app: Tauri 2 shell wiring.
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

use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use ringbuf::traits::Consumer;
use vox_asr::engine::AsrEngine;
use vox_asr::mock::MockAsr;
use vox_audio::capture::{list_devices, DeviceInfo};
use vox_audio::endpoint::{EndpointConfig, EndpointStateMachine};
use vox_audio::resample::Resampler16k;
use vox_audio::ring::AudioRingBuffer;
use vox_audio::vad::{EnergyVad, Vad};
use vox_core::events::{
    DeviceLevelPayload, DictationMode, DictationState, ErrorPayload, FinalPayload,
    HistoryChangedPayload, PartialPayload, StateChangedPayload, EVENT_DEVICE_LEVEL, EVENT_ERROR,
    EVENT_FINAL, EVENT_HISTORY_CHANGED, EVENT_PARTIAL, EVENT_STATE_CHANGED,
};
use vox_core::session::DictationSession;
use vox_core::settings::AppSettings;
use vox_core::status::AppStatus;
use vox_nlp::pipeline::TextPipeline;
use vox_nlp::raw::RawTranscript;
use vox_platform::insert::ClipboardFirstInserter;
use vox_storage::history::{HistoryStore, TranscriptRecord};
use vox_storage::registry::{catalogue, RegistryModel};

/// Managed application state. Shared with worker threads via `Arc`.
pub struct AppState {
    pub session: Mutex<Option<DictationSession>>,
    pub settings: RwLock<AppSettings>,
    pub history: Mutex<HistoryStore>,
    pub engine: Mutex<Box<dyn AsrEngine>>,
    pub last_inserted: Mutex<Option<String>>,
    /// True while a dictation worker is running.
    pub running: AtomicBool,
    /// Ask the worker to stop and commit what it has.
    pub stop_requested: AtomicBool,
    /// Ask the worker to discard the current utterance.
    pub cancel_requested: AtomicBool,
    /// Throttle device-level events to ~10 Hz.
    last_level_emit: Mutex<Instant>,
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

impl AppState {
    fn new(history: HistoryStore) -> Self {
        Self {
            session: Mutex::new(None),
            settings: RwLock::new(AppSettings::default()),
            history: Mutex::new(history),
            engine: Mutex::new(Box::new(MockAsr::persian_demo())),
            last_inserted: Mutex::new(None),
            running: AtomicBool::new(false),
            stop_requested: AtomicBool::new(false),
            cancel_requested: AtomicBool::new(false),
            last_level_emit: Mutex::new(Instant::now() - Duration::from_secs(1)),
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
    let session = DictationSession::start(next_session_id(), mode, "mock");
    {
        let mut guard = state.session.lock().unwrap();
        *guard = Some(session.clone());
    }
    emit_state_changed(&app, DictationState::Listening, mode, &session.engine_name);

    // Real capture path: CPAL callback pushes into the bounded ring; the
    // worker pops, resamples to 16 kHz, runs VAD + endpoint, feeds the ASR.
    let ring = AudioRingBuffer::new(48_000 * 4); // 4 s @ 48k
    let (producer, mut consumer) = ring.into_parts();

    let capture = vox_audio::capture::open_capture_stream(None, producer);
    let (stream, err_rx, sample_rate) = match capture {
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
    let mut vad = EnergyVad::default();
    let mut endpoint = EndpointStateMachine::new(EndpointConfig::default());

    let mut engine = state.engine.lock().unwrap();
    if let Err(e) = engine.start() {
        let _ = app.emit(
            EVENT_ERROR,
            ErrorPayload {
                code: "engine.start".into(),
                message: e.to_string(),
            },
        );
        finish_session(&state, &app);
        return;
    }

    let mut pending: Vec<f32> = Vec::with_capacity(chunk_size * 2);
    let mut buf = vec![0.0f32; 4096];
    let mut last_partial: Option<String> = None;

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
            let resampled = match resampler.process(&block) {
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
            let vad_prob = vad.process(&resampled);
            let _ = engine.push_audio(&resampled);

            // Throttled level meter (~10 Hz).
            {
                let mut last = state.last_level_emit.lock().unwrap();
                if last.elapsed() >= Duration::from_millis(100) {
                    *last = Instant::now();
                    let rms = rms_of(&resampled);
                    let _ = app.emit(EVENT_DEVICE_LEVEL, DeviceLevelPayload { rms, vad_prob });
                }
            }

            if let Some(partial) = engine.partial_result() {
                if last_partial.as_deref() != Some(partial.as_str()) {
                    last_partial = Some(partial.clone());
                    let _ = app.emit(EVENT_PARTIAL, PartialPayload { text: partial });
                }
            }

            if endpoint.feed(vad_prob > 0.5, 20) {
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
    drop(engine);

    if let Some(raw_text) = final_text {
        let _ = app.emit(
            EVENT_STATE_CHANGED,
            StateChangedPayload {
                state: DictationState::Processing,
                mode,
                engine_name: "mock".into(),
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
// Demo dictation (mock engine, no microphone needed — TODO 27 acceptance:
// "start the mock engine and see events in the UI log")
// ---------------------------------------------------------------------------

fn run_mock_dictation(app: AppHandle, state: Arc<AppState>) {
    let session = DictationSession::start(next_session_id(), DictationMode::Toggle, "mock");
    {
        let mut guard = state.session.lock().unwrap();
        *guard = Some(session.clone());
    }
    emit_state_changed(
        &app,
        DictationState::Listening,
        DictationMode::Toggle,
        "mock",
    );

    let mut engine = MockAsr::persian_demo();
    let _ = engine.start();
    let mut last_partial: Option<String> = None;
    let mut pushed = 0usize;
    // Feed 8k-frame chunks every 400 ms so partials advance like real audio.
    while pushed < 40_000 {
        if state.cancel_requested.load(Ordering::SeqCst) {
            break;
        }
        std::thread::sleep(Duration::from_millis(400));
        let _ = engine.push_audio(&[0.0; 8000]);
        pushed += 8000;
        if let Some(partial) = engine.partial_result() {
            if last_partial.as_deref() != Some(partial.as_str()) {
                last_partial = Some(partial.clone());
                let _ = app.emit(EVENT_PARTIAL, PartialPayload { text: partial });
            }
        }
    }
    let final_text = engine.final_result().ok();
    engine.stop();

    if let Some(raw_text) = final_text {
        let _ = app.emit(
            EVENT_STATE_CHANGED,
            StateChangedPayload {
                state: DictationState::Processing,
                mode: DictationMode::Toggle,
                engine_name: "mock".into(),
            },
        );
        let settings = state.settings.read().unwrap().clone();
        let pipeline = TextPipeline::from_settings(&settings);
        let raw = RawTranscript::new(0, raw_text.as_str(), unix_now());
        let processed = pipeline.process(&raw);

        // Demo mode: do NOT paste into the focused app; history only.
        let mut history = state.history.lock().unwrap();
        let _ = history.insert(&processed.raw_text, &processed.normalized_text, false);
        let count = history.count().unwrap_or(0);
        drop(history);

        let _ = app.emit(
            EVENT_FINAL,
            FinalPayload {
                raw_text: processed.raw_text,
                normalized_text: processed.normalized_text,
                inserted: false,
                timestamp: unix_now(),
            },
        );
        let _ = app.emit(EVENT_HISTORY_CHANGED, HistoryChangedPayload { count });
    }

    finish_session(&state, &app);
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

#[tauri::command]
fn get_devices() -> Vec<DeviceInfo> {
    list_devices()
}

#[tauri::command]
fn get_settings(state: State<'_, Arc<AppState>>) -> AppSettings {
    state.settings.read().unwrap().clone()
}

#[tauri::command]
fn set_settings(state: State<'_, Arc<AppState>>, settings: AppSettings) -> Result<(), String> {
    let mut guard = state.settings.write().unwrap();
    *guard = settings;
    Ok(())
}

#[tauri::command]
fn start_mock_dictation(app: AppHandle, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    if state.running.swap(true, Ordering::SeqCst) {
        return Err("dictation already running".into());
    }
    state.stop_requested.store(false, Ordering::SeqCst);
    state.cancel_requested.store(false, Ordering::SeqCst);
    let state = state.inner().clone();
    std::thread::spawn(move || run_mock_dictation(app, state));
    Ok(())
}

// ---------------------------------------------------------------------------
// Tauri entrypoint
// ---------------------------------------------------------------------------

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let history = HistoryStore::open(&history_path()).expect("open history db");
    let state = Arc::new(AppState::new(history));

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
            get_devices,
            get_settings,
            set_settings,
            start_mock_dictation,
        ])
        .setup(|app| {
            register_shortcuts(app);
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
        .expect("error while building Vox")
        .run(|_app_handle, event| {
            // Keep running with the window hidden; the tray Quit item exits.
            if let tauri::RunEvent::ExitRequested { api, .. } = event {
                api.prevent_exit();
            }
        });
}

fn history_path() -> std::path::PathBuf {
    let dir = dirs::data_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
    dir.join("vox").join("vox-history.db")
}

fn register_shortcuts(app: &tauri::App) {
    let ptt = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::Space);
    let toggle = Shortcut::new(
        Some(Modifiers::CONTROL | Modifiers::SHIFT | Modifiers::ALT),
        Code::Space,
    );
    let cancel = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::Backspace);
    let undo = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyZ);

    // Push-to-talk: hold to talk, release to commit (TODO 33).
    let result = app
        .global_shortcut()
        .on_shortcut(ptt, |app, _shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                let _ = start_dictation(app.clone(), app.state(), DictationMode::Hold);
            } else {
                let _ = stop_dictation(app.state());
            }
        });
    if let Err(e) = result {
        eprintln!("[vox] PTT shortcut Ctrl+Shift+Space unavailable (already in use?): {e}");
    }

    // Toggle mode (TODO 34).
    let result = app
        .global_shortcut()
        .on_shortcut(toggle, |app, _shortcut, event| {
            if event.state() != ShortcutState::Pressed {
                return;
            }
            let running = app.state::<Arc<AppState>>().running.load(Ordering::SeqCst);
            if running {
                let _ = stop_dictation(app.state());
            } else {
                let _ = start_dictation(app.clone(), app.state(), DictationMode::Toggle);
            }
        });
    if let Err(e) = result {
        eprintln!("[vox] Toggle shortcut Ctrl+Shift+Alt+Space unavailable: {e}");
    }

    // Cancel current dictation (TODO 35).
    let result = app
        .global_shortcut()
        .on_shortcut(cancel, |app, _shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                let _ = cancel_dictation(app.state());
            }
        });
    if let Err(e) = result {
        eprintln!("[vox] Cancel shortcut Ctrl+Shift+Backspace unavailable: {e}");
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
        eprintln!("[vox] Undo shortcut Ctrl+Shift+Z unavailable: {e}");
    }
}

fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Show Vox", true, None::<&str>)?;
    let toggle = MenuItem::with_id(app, "toggle", "Start / stop dictation", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Vox", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &toggle, &quit])?;

    let icon = app
        .default_window_icon()
        .cloned()
        .ok_or_else(|| tauri::Error::AssetNotFound("default window icon".into()))?;

    TrayIconBuilder::with_id("vox-tray")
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
