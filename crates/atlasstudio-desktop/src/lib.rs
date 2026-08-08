//! AtlasStudio desktop app: Tauri 2 shell wiring.
//!
//! Owns the app lifecycle: managed state (Arc-shared), typed IPC commands,
//! typed events, tray icon + keep-alive, global shortcuts (push-to-talk /
//! toggle / cancel / undo), and the dictation worker loop (capture -> ring ->
//! resample -> ASR (continuous Dictation or VAD-bounded long session) ->
//! NLP -> clipboard-first insert ->
//! SQLite history).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub mod engine_discovery;
pub mod mic_test;
pub mod model_manager;
pub mod speaker_diarization;
pub mod vad_backend;
#[cfg(windows)]
mod windows_ctrl_hold;

use engine_discovery::discover_engine_for_endpoint;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use atlasstudio_asr::engine::AsrEngine;
use atlasstudio_asr::shenava::ModelService;
use atlasstudio_audio::capture::{list_devices, DeviceInfo};
use atlasstudio_audio::endpoint::{EndpointConfig, EndpointPhase, EndpointStateMachine};
use atlasstudio_audio::preroll::PreRoll;
use atlasstudio_audio::resample::Resampler16k;
use atlasstudio_audio::ring::AudioRingBuffer;
use ringbuf::traits::Consumer;
use serde::Serialize;
use std::str::FromStr;
// `Vad` methods are reached through `Box<dyn Vad>`, so the trait itself does not
// need to be in scope here; `vad_backend` owns backend selection.
use atlasstudio_audio::vad::{SpeechGate, FRAME_MS, FRAME_SAMPLES};
use atlasstudio_core::events::{
    DeviceLevelPayload, DictationMode, DictationState, ErrorPayload, FinalPayload,
    HistoryChangedPayload, PartialPayload, StateChangedPayload, EVENT_DEVICE_LEVEL, EVENT_ERROR,
    EVENT_FINAL, EVENT_HISTORY_CHANGED, EVENT_PARTIAL, EVENT_STATE_CHANGED,
};
use atlasstudio_core::session::DictationSession;
use atlasstudio_core::settings::{AppSettings, EnginePreference, GainSetting};
use atlasstudio_core::status::AppStatus;
use atlasstudio_nlp::pipeline::TextPipeline;
use atlasstudio_nlp::raw::RawTranscript;
use atlasstudio_platform::insert::{ClipboardFirstInserter, LiveTextInserter};
use atlasstudio_storage::history::{HistoryStore, TranscriptRecord};
use atlasstudio_storage::registry::{catalogue, RegistryModel};
use atlasstudio_storage::{LoadedSettings, SettingsOrigin, SettingsStore};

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
    /// Latest VAD diagnostics, published by the dictation worker (F-VAD-071).
    pub vad_diagnostics: vad_backend::VadDiagnosticsCell,
    /// Guards the single in-flight model download (TODO 239).
    pub install_guard: model_manager::InstallGuard,
    /// Owns the current five-second microphone-test recording (TODO 66).
    pub mic_test: mic_test::MicTestState,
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
            mic_test: mic_test::MicTestState::default(),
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

fn should_stop_dictation_worker(
    segment_complete: bool,
    stop_requested: bool,
    cancel_requested: bool,
) -> bool {
    !segment_complete || stop_requested || cancel_requested
}

fn uses_vad_for_dictation(long_session: bool, dictation_vad_enabled: bool) -> bool {
    long_session || dictation_vad_enabled
}

fn regular_window_samples(max_utterance_ms: Option<u64>) -> Option<usize> {
    max_utterance_ms.map(|ms| {
        let usable_ms = ms.saturating_sub(1_000);
        (usable_ms as usize) * 16_000 / 1_000
    })
}

#[cfg(test)]
mod dictation_worker_tests {
    use super::{regular_window_samples, should_stop_dictation_worker, uses_vad_for_dictation};

    #[test]
    fn completed_segment_does_not_stop_user_session() {
        assert!(!should_stop_dictation_worker(true, false, false));
    }

    #[test]
    fn only_user_stop_or_failed_segment_ends_worker() {
        assert!(should_stop_dictation_worker(false, false, false));
        assert!(should_stop_dictation_worker(true, true, false));
        assert!(should_stop_dictation_worker(true, false, true));
    }

    #[test]
    fn regular_dictation_does_not_enable_vad() {
        assert!(!uses_vad_for_dictation(false, false));
        assert!(uses_vad_for_dictation(false, true));
        assert!(uses_vad_for_dictation(true, false));
    }

    #[test]
    fn regular_stream_rolls_before_fixed_model_limit() {
        assert_eq!(regular_window_samples(Some(20_033)), Some(304_528));
        assert_eq!(regular_window_samples(None), None);
    }
}

// ---------------------------------------------------------------------------
// Dictation worker (real audio path: CPAL -> ring -> resample -> optional VAD
// endpoint -> ASR engine -> NLP -> clipboard-first insert -> history)
// ---------------------------------------------------------------------------

fn run_dictation_worker(
    app: AppHandle,
    state: Arc<AppState>,
    mode: DictationMode,
    long_session: bool,
) {
    // Take the engine out of managed state (it is returned before we exit).
    // If the slot is empty, try discovery once so a model installed while the
    // app was running is picked up without a restart.
    let (preferred_engine, sidecar_endpoint) = state
        .settings
        .read()
        .map(|settings| (settings.preferred_engine, settings.sidecar_endpoint.clone()))
        .unwrap_or((EnginePreference::Auto, None));
    let engine = {
        let mut guard = state.engine.lock().unwrap();
        match guard.take() {
            Some(engine) => Ok(engine),
            None => discover_engine_for_endpoint(preferred_engine, sidecar_endpoint.as_deref()),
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

    let mut speaker_diarizer = if long_session {
        let path =
            speaker_diarization::speaker_model_path(&atlasstudio_asr::shenava::models_root());
        match speaker_diarization::SpeakerDiarizer::load(
            &path,
            std::thread::available_parallelism()
                .map(|n| n.get().saturating_sub(2).clamp(1, 2))
                .unwrap_or(1),
        ) {
            Ok(diarizer) => Some(diarizer),
            Err(error) => {
                let _ = app.emit(
                    EVENT_ERROR,
                    ErrorPayload {
                        code: "speaker.fallback".into(),
                        message: format!(
                            "speaker labels are unavailable: {error}. Install the local speaker embedding model to enable dialog labels."
                        ),
                    },
                );
                None
            }
        }
    } else {
        None
    };

    let session = DictationSession::start(next_session_id(), mode, &engine_name);
    {
        let mut guard = state.session.lock().unwrap();
        *guard = Some(session.clone());
    }
    emit_state_changed(&app, DictationState::Listening, mode, &session.engine_name);

    // Real capture path: CPAL callback pushes into the bounded ring; the
    // The worker pops and resamples to 16 kHz. Regular Dictation is continuous
    // by default; optional VAD and long transcription add endpointing around
    // that path.
    let ring = AudioRingBuffer::new(48_000 * 4); // 4 s @ 48k
    let (producer, mut consumer) = ring.into_parts();
    // Track the device name we're currently using so hot-plug recovery can
    // report what changed without re-reading settings (which may have been
    // updated while dictation was running).
    let (device_pref, gain_pref, detection_preset, pause_preset, dictation_vad_enabled) = {
        let s = state.settings.read().unwrap();
        (
            s.input_device.clone(),
            s.gain,
            s.detection_preset,
            s.pause_preset,
            s.dictation_vad_enabled,
        )
    };
    let input_gain = atlasstudio_audio::InputGain::new(match gain_pref {
        GainSetting::Neutral => atlasstudio_audio::GainMode::Neutral,
        GainSetting::Quiet => atlasstudio_audio::GainMode::Quiet,
        GainSetting::Manual(f) => atlasstudio_audio::GainMode::Manual(f),
    });

    // Open the initial capture stream. On hot-plug recovery (TODO 63), this
    // same pattern is repeated inline in the error handler below.
    let capture_result = atlasstudio_audio::capture::open_capture_stream_with_fallback(
        device_pref.as_deref(),
        producer,
    );
    let (mut stream, mut err_rx, sample_rate, opened) = match capture_result {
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
    let mut chunk_size = (sample_rate as usize) / 50;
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
    let mut active_device_name = Some(opened.name.clone());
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

    let use_vad = uses_vad_for_dictation(long_session, dictation_vad_enabled);
    let (mut vad, vad_identity, mut vad_latency, endpoint_config, mut endpoint) = if use_vad {
        let selected_vad = vad_backend::select_vad(&atlasstudio_asr::shenava::models_root());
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
        let identity = selected_vad.identity();
        let latency = vad_backend::LatencyStats::default();
        // Long-session endpointing still respects the engine's fixed-input
        // limit (Shenava: 2005 mel frames ~= 20 s).
        let mut config = EndpointConfig::from_presets(detection_preset, pause_preset);
        config.max_utterance_ms =
            engine_discovery::cap_utterance_ms(config.max_utterance_ms, engine.max_utterance_ms());
        let state_machine = EndpointStateMachine::new(config);
        (
            Some(selected_vad.vad),
            Some(identity),
            Some(latency),
            Some(config),
            Some(state_machine),
        )
    } else {
        // With VAD disabled, regular Dictation has no VAD, gate, endpoint state,
        // or VAD model inference. It feeds the engine continuously and rotates
        // only at the fixed model window or on an explicit user action.
        (None, None, None, None, None)
    };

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

    // Regular dictation is also mirrored into the focused app while the
    // recognizer is running. Long transcription remains UI/history-only.
    let mut live_inserter = if !long_session {
        match LiveTextInserter::new() {
            Ok(inserter) => Some(inserter),
            Err(error) => {
                let _ = app.emit(
                    EVENT_ERROR,
                    ErrorPayload {
                        code: "insert.liveInit".into(),
                        message: error.to_string(),
                    },
                );
                None
            }
        }
    } else {
        None
    };
    let mut live_insertion_error_reported = false;

    let mut pending: Vec<f32> = Vec::with_capacity(chunk_size * 2);
    let mut buf = vec![0.0f32; 4096];
    // Stabilise partial hypotheses so only the uncertain suffix changes
    // (TODO 110): the confirmed prefix is never rewritten once shown.
    // Long-session VAD consumes fixed 512-sample (32 ms) frames at 16 kHz.
    let mut vad_pending: Vec<f32> = Vec::with_capacity(FRAME_SAMPLES * 2);
    let mut gate = use_vad.then(SpeechGate::default);
    // Regular Dictation leaves one second of headroom before the fixed model
    // window so a resampler block cannot be silently dropped at rollover.
    let max_fed_samples = if use_vad {
        engine
            .max_utterance_ms()
            .map(|ms| (ms as usize) * 16_000 / 1_000)
    } else {
        regular_window_samples(engine.max_utterance_ms())
    };

    // Consume from the ring and resample. Regular Dictation stays continuous
    // and rotates only at the model window; long sessions rotate at VAD
    // endpoints while keeping the capture stream alive.
    'session: loop {
        if use_vad {
            vad.as_mut().expect("VAD enabled").reset();
            gate.as_mut().expect("VAD gate enabled").reset();
            endpoint.as_mut().expect("endpoint enabled").reset();
        }
        let mut last_vad_prob = 0.0f32;
        let mut pre_roll = PreRoll::from_ms(
            endpoint_config
                .as_ref()
                .map(|config| config.pre_roll_ms)
                .unwrap_or(0),
        );
        let mut speech_started = false;
        let mut fed_samples: usize = 0;
        let mut segment_audio: Vec<f32> =
            Vec::with_capacity(max_fed_samples.unwrap_or(16_000 * 20));
        let mut partial_stabilizer = atlasstudio_asr::partial_stabilize::PartialStabilizer::new();
        let mut endpointed = false;

        'listen: loop {
            if state.cancel_requested.load(Ordering::SeqCst)
                || state.stop_requested.load(Ordering::SeqCst)
            {
                break 'listen;
            }
            if let Ok(err) = err_rx.try_recv() {
                match err {
                    atlasstudio_audio::capture::CaptureError::DeviceDisconnected => {
                        // Hot-plug recovery (TODO 63): the microphone was unplugged or
                        // became unavailable. Drop the dead stream, reopen on the
                        // system default, and continue dictation. The saved preference
                        // is NOT overwritten — when the device comes back, it will be
                        // selected again on the next dictation session.
                        let lost_device = active_device_name
                            .as_deref()
                            .unwrap_or("unknown")
                            .to_string();

                        // Create a fresh ring buffer — the old producer was moved into
                        // the dead stream and cannot be reused.
                        let new_ring = AudioRingBuffer::new(48_000 * 4);
                        let (new_producer, new_consumer) = new_ring.into_parts();

                        // Reopen on the system default (no preference) so we always
                        // get a working device. The saved pref stays untouched.
                        let reopen = atlasstudio_audio::capture::open_capture_stream_with_fallback(
                            None,
                            new_producer,
                        );
                        match reopen {
                            Ok((new_stream, new_err_rx, new_rate, new_opened)) => {
                                let new_chunk = (new_rate as usize) / 50;
                                match Resampler16k::new(new_rate as usize, new_chunk) {
                                    Ok(new_resampler) => {
                                        let new_device = new_opened.name.clone();
                                        active_device_name = Some(new_device.clone());
                                        stream = new_stream;
                                        err_rx = new_err_rx;
                                        resampler = new_resampler;
                                        chunk_size = new_chunk;
                                        consumer = new_consumer;
                                        // Drain stale samples from the old ring —
                                        // they belong to the dead device.
                                        pending.clear();
                                        vad_pending.clear();

                                        let _ = app.emit(
                                        EVENT_ERROR,
                                        ErrorPayload {
                                            code: "capture.hotplugRecovery".into(),
                                            message: format!(
                                                "microphone {:?} disconnected; switched to {:?}. Your saved preference is unchanged.",
                                                lost_device, new_device
                                            ),
                                        },
                                    );
                                        continue 'listen;
                                    }
                                    Err(resample_err) => {
                                        let _ = app.emit(
                                        EVENT_ERROR,
                                        ErrorPayload {
                                            code: "capture.hotplugFailed".into(),
                                            message: format!(
                                                "microphone {:?} disconnected but resampler init failed: {}",
                                                lost_device, resample_err
                                            ),
                                        },
                                    );
                                        break 'listen;
                                    }
                                }
                            }
                            Err(reopen_err) => {
                                let _ = app.emit(
                                    EVENT_ERROR,
                                    ErrorPayload {
                                        code: "capture.hotplugFailed".into(),
                                        message: format!(
                                        "microphone {:?} disconnected and no replacement found: {}",
                                        lost_device, reopen_err
                                    ),
                                    },
                                );
                                break 'listen;
                            }
                        }
                    }
                    other => {
                        // Non-disconnect errors (backend glitch, buffer overflow, etc.)
                        // stop dictation as before.
                        let _ = app.emit(
                            EVENT_ERROR,
                            ErrorPayload {
                                code: "capture.stream".into(),
                                message: other.to_string(),
                            },
                        );
                        break 'listen;
                    }
                }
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
                // the ASR engine sees the samples — never in the CPAL callback
                // (ADR-0002).
                let _gain_report = input_gain.apply(&mut resampled);
                let resampled = resampled;
                if !use_vad {
                    // Regular Dictation feeds every resampled block directly to
                    // ASR, including silence. Only the fixed model window can
                    // rotate this stream; VAD is not involved.
                    fed_samples += resampled.len();
                    let _ = engine.push_audio(&resampled);
                    if max_fed_samples.is_some_and(|limit| fed_samples >= limit) {
                        endpointed = true;
                    }
                } else {
                    let vad = vad.as_mut().expect("VAD enabled");
                    let gate = gate.as_mut().expect("VAD gate enabled");
                    let endpoint = endpoint.as_mut().expect("endpoint enabled");
                    let vad_latency = vad_latency.as_mut().expect("VAD latency enabled");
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
                                segment_audio.extend_from_slice(&retained);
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
                            segment_audio.extend_from_slice(&frame);
                            let _ = engine.push_audio(&frame);
                        }

                        if fired {
                            endpointed = true;
                            break;
                        }
                    }
                }
                let vad_prob = use_vad.then_some(last_vad_prob);

                // Publish VAD diagnostics alongside the level meter (~10 Hz).
                {
                    let mut last = state.last_level_emit.lock().unwrap();
                    if last.elapsed() >= Duration::from_millis(100) {
                        *last = Instant::now();
                        let rms = rms_of(&resampled);
                        let _ = app.emit(EVENT_DEVICE_LEVEL, DeviceLevelPayload { rms, vad_prob });
                        if use_vad {
                            state.vad_diagnostics.publish(vad_backend::diagnostics(
                                vad_identity.as_ref().expect("VAD identity enabled"),
                                gate.as_ref().expect("VAD gate enabled"),
                                endpoint_config
                                    .as_ref()
                                    .expect("endpoint config enabled")
                                    .pre_roll_ms,
                                vad_latency.as_ref().expect("VAD latency enabled"),
                            ));
                        }
                    }
                }

                if let Some(partial) = engine.partial_result() {
                    // Only emit when the visible text actually changed; the
                    // stabiliser suppresses no-ops and holds revisions of the
                    // confirmed prefix so the transcript does not flicker.
                    if let Some(stabilized) = partial_stabilizer.stabilize(&partial) {
                        if let Some(inserter) = live_inserter.as_mut() {
                            if let Err(error) = inserter.update_text(&stabilized) {
                                if !live_insertion_error_reported {
                                    let _ = app.emit(
                                        EVENT_ERROR,
                                        ErrorPayload {
                                            code: "insert.liveUpdate".into(),
                                            message: error.to_string(),
                                        },
                                    );
                                    live_insertion_error_reported = true;
                                }
                            }
                        }
                        let _ = app.emit(EVENT_PARTIAL, PartialPayload { text: stabilized });
                    }
                }

                if endpointed {
                    break 'listen;
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }

        // Finalise one completed utterance. In long-session mode this is a
        // segment and the capture stream remains open for the next one.
        let should_commit = !state.cancel_requested.load(Ordering::SeqCst);
        let final_text = if should_commit {
            engine.final_result().ok()
        } else {
            None
        };

        if let Some(raw_text) = final_text {
            let speaker = if long_session {
                speaker_diarizer.as_mut().and_then(|diarizer| {
                    match diarizer.assign(&segment_audio) {
                        Ok(label) => label,
                        Err(error) => {
                            let _ = app.emit(
                                EVENT_ERROR,
                                ErrorPayload {
                                    code: "speaker.inference".into(),
                                    message: error.to_string(),
                                },
                            );
                            None
                        }
                    }
                })
            } else {
                None
            };
            emit_transcript(
                TranscriptSink {
                    app: &app,
                    state: &state,
                    mode,
                    engine_name: &engine_name,
                    insert_into_target: !long_session,
                    live_inserter: live_inserter.as_mut(),
                },
                raw_text,
                speaker,
            );
        }

        // A fixed-window boundary rotates regular Dictation; a clean VAD
        // endpoint rotates long transcription. Neither boundary ends the
        // worker: the user action owns the session lifecycle.
        if should_stop_dictation_worker(
            endpointed,
            state.stop_requested.load(Ordering::SeqCst),
            state.cancel_requested.load(Ordering::SeqCst),
        ) {
            break 'session;
        }

        if let Err(e) = engine.start() {
            let _ = app.emit(
                EVENT_ERROR,
                ErrorPayload {
                    code: "engine.restart".into(),
                    message: e.to_string(),
                },
            );
            break 'session;
        }
        if !long_session {
            emit_state_changed(&app, DictationState::Listening, mode, &engine_name);
        }
        if let Some(inserter) = live_inserter.as_mut() {
            inserter.reset();
        }
        live_insertion_error_reported = false;
        let _ = app.emit(
            EVENT_PARTIAL,
            PartialPayload {
                text: String::new(),
            },
        );
    }
    engine.stop();
    // Return the engine to managed state so the next dictation can reuse it.
    {
        let mut guard = state.engine.lock().unwrap();
        *guard = Some(engine);
    }

    drop(stream);
    finish_session(&state, &app);
}

/// Session-scoped context for publishing one completed ASR segment.
///
/// Groups everything `emit_transcript` needs that does not change between
/// segments of the same dictation session, keeping the per-segment call
/// signature small (raw text + optional speaker label).
struct TranscriptSink<'a> {
    app: &'a AppHandle,
    state: &'a Arc<AppState>,
    mode: DictationMode,
    engine_name: &'a str,
    insert_into_target: bool,
    live_inserter: Option<&'a mut LiveTextInserter>,
}

/// Process one completed ASR segment and publish it to the UI/history.
///
/// Long sessions deliberately skip clipboard insertion: the transcript is an
/// artifact the user reviews and exports, not text that should appear in the
/// currently focused application after every pause.
fn emit_transcript(sink: TranscriptSink<'_>, raw_text: String, speaker: Option<String>) {
    let TranscriptSink {
        app,
        state,
        mode,
        engine_name,
        insert_into_target,
        mut live_inserter,
    } = sink;
    if raw_text.trim().is_empty() {
        return;
    }

    if insert_into_target {
        let _ = app.emit(
            EVENT_STATE_CHANGED,
            StateChangedPayload {
                state: DictationState::Processing,
                mode,
                engine_name: engine_name.to_string(),
            },
        );
    }

    let settings = state.settings.read().unwrap().clone();
    let pipeline = TextPipeline::from_settings(&settings);
    let raw = RawTranscript::new(0, raw_text.as_str(), unix_now());
    let processed = pipeline.process(&raw);

    let inserted = if insert_into_target {
        if let Some(inserter) = live_inserter.as_mut() {
            inserter.update_text(&processed.normalized_text).is_ok()
        } else {
            match ClipboardFirstInserter::new() {
                Ok(mut inserter) => inserter.insert_text(&processed.normalized_text).is_ok(),
                Err(_) => false,
            }
        }
    } else {
        false
    };
    if inserted {
        *state.last_inserted.lock().unwrap() = Some(processed.normalized_text.clone());
    }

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
            speaker,
        },
    );
    let _ = app.emit(EVENT_HISTORY_CHANGED, HistoryChangedPayload { count });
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
    std::thread::spawn(move || run_dictation_worker(app, state, mode, false));
    Ok(())
}

/// Start a continuous transcription session. Capture stays open across VAD
/// segments and completed segments are emitted without clipboard insertion.
#[tauri::command]
fn start_long_transcription(app: AppHandle, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    if state.running.swap(true, Ordering::SeqCst) {
        return Err("dictation already running".into());
    }
    state.stop_requested.store(false, Ordering::SeqCst);
    state.cancel_requested.store(false, Ordering::SeqCst);
    let state = state.inner().clone();
    std::thread::spawn(move || run_dictation_worker(app, state, DictationMode::Toggle, true));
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
// Model management (TODO 239, F-MODEL-239): list with real status, install with progress,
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
/// responsive through a model fetch. Refuses a second concurrent install, since
/// two would race on the same staging directory.
#[cfg(feature = "download")]
#[tauri::command]
fn install_model(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    id: String,
) -> Result<(), String> {
    use atlasstudio_asr::shenava::install::ReuseExisting;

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
                match discover_engine_for_endpoint(
                    state
                        .settings
                        .read()
                        .map(|settings| settings.preferred_engine)
                        .unwrap_or(EnginePreference::Auto),
                    state
                        .settings
                        .read()
                        .ok()
                        .and_then(|settings| settings.sidecar_endpoint.clone())
                        .as_deref(),
                ) {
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
    match discover_engine_for_endpoint(
        state
            .settings
            .read()
            .map(|settings| settings.preferred_engine)
            .unwrap_or(EnginePreference::Auto),
        state
            .settings
            .read()
            .ok()
            .and_then(|settings| settings.sidecar_endpoint.clone())
            .as_deref(),
    ) {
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

/// Resolved endpointing presets (TODO 79) for the Diagnostics screen.
///
/// The persisted settings carry only the preset IDs; this resolves them to the
/// concrete timings the dictation worker uses, so the UI can show exactly what
/// will be applied. `max_utterance_ms` reflects the engine cap as well.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EndpointDiagnostics {
    /// Stored preset ID: `conservative` | `balanced` | `sensitive`.
    pub detection_preset: String,
    /// Stored preset ID: `fast` | `balanced` | `patient`.
    pub pause_preset: String,
    pub min_speech_ms: u64,
    pub min_silence_ms: u64,
    pub max_utterance_ms: u64,
    pub pre_roll_ms: u64,
}

#[tauri::command]
fn get_endpoint_diagnostics(state: State<'_, Arc<AppState>>) -> EndpointDiagnostics {
    let settings = state.settings.read().unwrap().clone();
    let mut config = EndpointConfig::from_presets(settings.detection_preset, settings.pause_preset);
    // Same cap the worker applies: a preset must not exceed the engine window.
    let engine_limit = state
        .engine
        .lock()
        .unwrap()
        .as_ref()
        .and_then(|e| e.max_utterance_ms());
    config.max_utterance_ms =
        engine_discovery::cap_utterance_ms(config.max_utterance_ms, engine_limit);
    EndpointDiagnostics {
        detection_preset: format!("{:?}", settings.detection_preset).to_lowercase(),
        pause_preset: format!("{:?}", settings.pause_preset).to_lowercase(),
        min_speech_ms: config.min_speech_ms,
        min_silence_ms: config.min_silence_ms,
        max_utterance_ms: config.max_utterance_ms,
        pre_roll_ms: config.pre_roll_ms,
    }
}

#[tauri::command]
fn get_devices() -> Vec<DeviceInfo> {
    list_devices()
}

// ---------------------------------------------------------------------------
// Five-second microphone test (TODO 66, F-AUD-066).
//
// Deliberately outside the dictation path: no engine, no NLP, no clipboard, no
// history. The recording lives in a temp file owned by `MicTestState`, so it is
// deleted when the dialog closes unless the user explicitly saved a copy.
// ---------------------------------------------------------------------------

/// Start the countdown-then-record sequence. Returns immediately; the run
/// reports through `mic-test-countdown`, `mic-test-level` and
/// `mic-test-finished`.
#[tauri::command]
fn start_mic_test(app: AppHandle, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    if state.running.load(Ordering::SeqCst) {
        return Err("stop dictation before running the microphone test".into());
    }
    let cancel = state.mic_test.begin()?;
    let state = Arc::clone(&state);

    std::thread::spawn(move || {
        // Read the *persisted* preferences: the whole point of the test is to
        // exercise what dictation will actually use.
        let (device_pref, gain_pref) = {
            let s = state.settings.read().unwrap();
            (s.input_device.clone(), s.gain)
        };
        let gain = match gain_pref {
            GainSetting::Neutral => atlasstudio_audio::GainMode::Neutral,
            GainSetting::Quiet => atlasstudio_audio::GainMode::Quiet,
            GainSetting::Manual(f) => atlasstudio_audio::GainMode::Manual(f),
        };

        // Countdown. Cancelling during it must not open the device at all.
        for remaining in (1..=mic_test::COUNTDOWN_SECS).rev() {
            if cancel.load(Ordering::SeqCst) {
                state.mic_test.finish();
                emit_mic_test_error(&app, mic_test::MicTestError::Cancelled);
                return;
            }
            let _ = app.emit(
                mic_test::EVENT_COUNTDOWN,
                mic_test::CountdownPayload { remaining },
            );
            std::thread::sleep(Duration::from_secs(1));
        }
        let _ = app.emit(
            mic_test::EVENT_COUNTDOWN,
            mic_test::CountdownPayload { remaining: 0 },
        );

        // Temp file under the OS temp dir, adopted by MicTestState on success so
        // its Drop owns cleanup.
        let temp_dir = std::env::temp_dir();
        let path =
            atlasstudio_audio::TempRecording::scratch_path(&temp_dir, "atlasstudio-mic-test");
        let recording = atlasstudio_audio::TempRecording::new(&path);

        let options = atlasstudio_audio::RecordingOptions {
            duration: Some(mic_test::TEST_DURATION),
            gain,
            // A device that opens but delivers nothing must fail fast with a
            // readable message rather than hang for the full five seconds.
            silence_timeout: Some(Duration::from_secs(2)),
            ..Default::default()
        };

        let total_samples = (mic_test::TEST_DURATION.as_secs_f32()
            * atlasstudio_audio::recorder::TARGET_RATE as f32)
            .max(1.0);
        let mut last_emit = Instant::now() - Duration::from_millis(100);
        let mut progress = |written: u64, peak: f32| {
            // ~20 Hz: enough for a smooth meter, not enough to flood the webview.
            if last_emit.elapsed() < Duration::from_millis(50) {
                return;
            }
            last_emit = Instant::now();
            let _ = app.emit(
                mic_test::EVENT_LEVEL,
                mic_test::LevelPayload {
                    peak,
                    peak_dbfs: atlasstudio_audio::record::peak_dbfs(peak),
                    progress: (written as f32 / total_samples).min(1.0),
                },
            );
        };

        let path_for_sink = path.clone();
        let outcome = atlasstudio_audio::record_from_device(
            device_pref.as_deref(),
            move |rate| {
                atlasstudio_audio::WavRecordingSink::create(&path_for_sink, rate, 1)
                    .map(|s| Box::new(s) as Box<dyn atlasstudio_audio::RecordingSink>)
            },
            &options,
            &cancel,
            &mut progress,
        );

        state.mic_test.finish();

        match outcome {
            Ok((summary, _rate, opened)) => {
                // A valid WAV full of zeros is a failed test, not a passed one.
                // The device delivered frames, so the recorder's own NoAudio guard
                // (which triggers on `written == 0`) cannot see this; only the
                // peak can. Reported as an error with the file deleted, because
                // offering Play on silence wastes the user's time.
                if summary.is_effectively_silent() {
                    let err = mic_test::MicTestError::SilentAudio {
                        device: opened.name.clone(),
                        peak: summary.peak_label(),
                    };
                    // `recording` drops at the end of this scope, deleting the file.
                    let _ = app.emit(
                        mic_test::EVENT_FINISHED,
                        mic_test::FinishedPayload {
                            path: None,
                            summary: Some(summary),
                            device: Some(opened.name.clone()),
                            fell_back: opened.fell_back,
                            error_code: Some(err.code().to_string()),
                            error: Some(err.message()),
                        },
                    );
                    return;
                }
                // Keep the file alive under MicTestState; Save/Delete/close act
                // on it from here on.
                state.mic_test.adopt(recording);
                let _ = app.emit(
                    mic_test::EVENT_FINISHED,
                    mic_test::FinishedPayload {
                        path: Some(path.display().to_string()),
                        summary: Some(summary),
                        device: Some(opened.name.clone()),
                        fell_back: opened.fell_back,
                        error_code: None,
                        error: None,
                    },
                );
            }
            Err(e) => {
                // `recording` drops here, deleting the partial file: a failed
                // test must not leave a stub WAV behind.
                let mapped = match &e {
                    atlasstudio_audio::RecordingError::Cancelled => {
                        mic_test::MicTestError::Cancelled
                    }
                    atlasstudio_audio::RecordingError::NoAudio => mic_test::MicTestError::NoAudio {
                        device: device_pref
                            .clone()
                            .unwrap_or_else(|| "The microphone".into()),
                    },
                    atlasstudio_audio::RecordingError::Capture(raw) => {
                        mic_test::classify_capture_error(raw)
                    }
                    other => mic_test::MicTestError::WriteFailed {
                        detail: other.to_string(),
                    },
                };
                emit_mic_test_error(&app, mapped);
            }
        }
    });

    Ok(())
}

fn emit_mic_test_error(app: &AppHandle, error: mic_test::MicTestError) {
    let _ = app.emit(
        mic_test::EVENT_FINISHED,
        mic_test::FinishedPayload {
            path: None,
            summary: None,
            device: None,
            fell_back: false,
            error_code: Some(error.code().to_string()),
            error: Some(error.message()),
        },
    );
}

/// Stop an in-flight test. The partial recording is discarded.
#[tauri::command]
fn cancel_mic_test(state: State<'_, Arc<AppState>>) -> bool {
    state.mic_test.request_cancel()
}

/// Play the current test recording, blocking on a worker thread.
///
/// `async` so Tauri runs it off the main thread: `play_file` blocks for the length
/// of the clip, and the failure must reach the user rather than only the log.
#[tauri::command(async)]
fn play_mic_test(state: State<'_, Arc<AppState>>) -> Result<f64, String> {
    let path = state
        .mic_test
        .path()
        .ok_or_else(|| "there is no recording to play".to_string())?;
    atlasstudio_audio::play_file(&path)
        .map(|d| d.as_secs_f64())
        .map_err(|e| e.to_string())
}

/// Copy the recording to a user-chosen path, or to a sensible default.
///
/// `target = None` resolves the destination **in Rust**: the earlier version let
/// the frontend join `homeDir()` with "Music" itself, which produced
/// `C:\Users\<user>Music` when `homeDir()` came back without a trailing
/// separator — and creating that lands directly under `C:\Users`, which Windows
/// refuses with "Access is denied. (os error 5)". Resolving here removes the
/// whole class of bug.
#[tauri::command]
fn save_mic_test(
    state: State<'_, Arc<AppState>>,
    target: Option<String>,
) -> Result<String, String> {
    let path = match target {
        Some(t) if !t.trim().is_empty() => PathBuf::from(t),
        _ => default_mic_test_save_path(),
    };
    state.mic_test.save_to(&path)?;
    Ok(path.display().to_string())
}

/// Where a saved test recording goes: the user's Music folder, falling back to
/// the home directory, then the temp directory. Never a path that has to be
/// created under a protected root.
fn default_mic_test_save_path() -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let dir = dirs::audio_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(std::env::temp_dir);
    dir.join(format!("atlasstudio-mic-test-{stamp}.wav"))
}

/// Delete the recording now. Returns false when there was nothing to delete.
#[tauri::command]
fn delete_mic_test(state: State<'_, Arc<AppState>>) -> Result<bool, String> {
    state.mic_test.delete()
}

/// Dialog closed: cancel any run and delete the unsaved temp file.
#[tauri::command]
fn close_mic_test(state: State<'_, Arc<AppState>>) {
    state.mic_test.close();
}

/// Path of the current recording, for the UI to show and to re-check after a
/// delete.
#[tauri::command]
fn mic_test_path(state: State<'_, Arc<AppState>>) -> Option<String> {
    state.mic_test.path().map(|p| p.display().to_string())
}

#[tauri::command]
fn get_settings(state: State<'_, Arc<AppState>>) -> AppSettings {
    state.settings.read().unwrap().clone()
}

/// The built-in defaults, so "Reset to defaults" cannot drift from Rust.
///
/// The frontend previously carried its own copy of the default document; two
/// copies of the same constant is a bug waiting to happen the next time a field
/// is added.
#[tauri::command]
fn get_default_settings() -> AppSettings {
    AppSettings::default()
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
    let mut settings_store = SettingsStore::open(&db).expect("open settings db");
    let loaded = settings_store.load().unwrap_or_else(|e| {
        // A store that cannot even be read must not stop the app from starting.
        eprintln!("[atlasstudio] settings unreadable ({e}); starting with defaults");
        LoadedSettings {
            settings: AppSettings::default(),
            origin: atlasstudio_storage::SettingsOrigin::RecoveredToDefaults,
            issues: Vec::new(),
        }
    });
    if matches!(loaded.origin, SettingsOrigin::Migrated { .. }) {
        if let Err(e) = settings_store.persist_migration(&loaded) {
            eprintln!("[atlasstudio] could not persist migrated settings: {e}");
        }
    }
    if let Some(warning) = loaded.warning() {
        eprintln!("[atlasstudio] {warning}");
    }
    eprintln!(
        "[atlasstudio] settings: origin={:?} language={:?} ({}) device={:?}",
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
    match discover_engine_for_endpoint(
        startup_settings.preferred_engine,
        startup_settings.sidecar_endpoint.as_deref(),
    ) {
        Ok(engine) => {
            eprintln!("[atlasstudio] ASR engine ready: {}", engine.name());
            *state.engine.lock().unwrap() = Some(engine);
        }
        Err(unavailable) => {
            eprintln!("[atlasstudio] no ASR engine: {}", unavailable.message());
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
            start_long_transcription,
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
            start_mic_test,
            cancel_mic_test,
            play_mic_test,
            save_mic_test,
            delete_mic_test,
            close_mic_test,
            mic_test_path,
            get_vad_diagnostics,
            get_endpoint_diagnostics,
            get_settings,
            get_settings_warning,
            get_default_settings,
            set_settings,
        ])
        .setup(move |app| {
            // Register the *persisted* accelerators, not hard-coded ones.
            register_shortcuts(app, &startup_settings);
            #[cfg(windows)]
            if let Err(error) = windows_ctrl_hold::install(app.handle().clone()) {
                eprintln!("[atlasstudio] Ctrl hold activation unavailable: {error}");
            }
            build_tray(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                // F-DESKTOP-029 keep-alive: hide instead of exiting.
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building AtlasStudio")
        .run(|_app_handle, event| {
            // Keep running with the window hidden; the tray Quit item exits.
            // Tauri uses `code: None` for user-initiated exit requests and
            // `Some(code)` for AppHandle::exit(), including the tray Quit item.
            if let tauri::RunEvent::ExitRequested { api, code, .. } = event {
                if code.is_some() {
                    return;
                }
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
    dir.join("atlasstudio").join("atlasstudio-history.db")
}

/// Parse a persisted accelerator into a plugin `Shortcut`.
///
/// `Shortcut: FromStr` is the authority on what the OS will accept;
/// [`atlasstudio_core::settings::validate_shortcut`] only rejects obvious nonsense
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
                    eprintln!("[atlasstudio] shortcut unavailable (already in use?): {e}");
                } else {
                    eprintln!("[atlasstudio] registered {role:?} = {spec}");
                }
            }
            Err(e) => eprintln!("[atlasstudio] stored shortcut is unusable: {e}"),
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
        eprintln!("[atlasstudio] Cancel shortcut Ctrl+Shift+Backspace unavailable: {e}");
    }

    // Undo last dictation (F-DESKTOP-036).
    let result = app
        .global_shortcut()
        .on_shortcut(undo, |app, _shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                let _ = undo_last_dictation(app.state());
            }
        });
    if let Err(e) = result {
        eprintln!("[atlasstudio] Undo shortcut Ctrl+Shift+Z unavailable: {e}");
    }
}

fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    let start = MenuItem::with_id(app, "start", "Start dictation", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "pause", "Pause", true, None::<&str>)?;
    let open = MenuItem::with_id(app, "open", "Open AtlasStudio", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit AtlasStudio", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&start, &pause, &open, &settings, &quit])?;

    let icon = app
        .default_window_icon()
        .cloned()
        .ok_or_else(|| tauri::Error::AssetNotFound("default window icon".into()))?;

    TrayIconBuilder::with_id("atlasstudio-tray")
        .icon(icon)
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "start" => {
                let state = app.state::<Arc<AppState>>();
                if !state.running.load(Ordering::SeqCst) {
                    let _ = start_dictation(app.clone(), state, DictationMode::Toggle);
                }
            }
            "pause" => {
                let state = app.state::<Arc<AppState>>();
                if state.running.load(Ordering::SeqCst) {
                    let _ = stop_dictation(state);
                }
            }
            "open" => {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            "settings" => {
                // Emit an event so the frontend navigates to the Settings screen.
                let _ = app.emit("tray://settings", ());
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}
