/**
 * Typed wrappers over the exact Tauri IPC commands the Rust backend guarantees.
 * Outside a Tauri runtime (e.g. plain `vite dev` in a browser) calls resolve to
 * safe fallbacks instead of throwing, so the UI can be previewed.
 */
import { invoke, isTauri } from "@tauri-apps/api/core";
import type {
  AppSettings,
  AppStatus,
  DeviceInfo,
  DictationMode,
  EndpointDiagnostics,
  ModelCard,
  ModelInfo,
  TranscriptRecord,
  VadDiagnostics,
} from "./types";

function guarded<T>(run: () => Promise<T>, fallback: T): Promise<T> {
  return isTauri() ? run() : Promise.resolve(fallback);
}

export function getAppStatus(): Promise<AppStatus> {
  return guarded<AppStatus>(() => invoke<AppStatus>("get_app_status"), {
    version: "0.0.0",
    platform: "unknown",
    engineState: "idle",
    engineName: "",
    privacyMode: "local",
    networkLocked: true,
    mode: "toggle",
  });
}

export function startDictation(mode: DictationMode): Promise<void> {
  return guarded<void>(() => invoke<void>("start_dictation", { mode }), undefined);
}

export function startLongTranscription(): Promise<void> {
  return guarded<void>(() => invoke<void>("start_long_transcription"), undefined);
}

export function stopDictation(): Promise<void> {
  return guarded<void>(() => invoke<void>("stop_dictation"), undefined);
}

export function cancelDictation(): Promise<void> {
  return guarded<void>(() => invoke<void>("cancel_dictation"), undefined);
}

export function undoLastDictation(): Promise<string | null> {
  return guarded<string | null>(() => invoke<string | null>("undo_last_dictation"), null);
}

export function getHistory(limit: number): Promise<TranscriptRecord[]> {
  return guarded<TranscriptRecord[]>(() => invoke<TranscriptRecord[]>("get_history", { limit }), []);
}

export function clearHistory(): Promise<void> {
  return guarded<void>(() => invoke<void>("clear_history"), undefined);
}

export function getModels(): Promise<ModelInfo[]> {
  return guarded<ModelInfo[]>(() => invoke<ModelInfo[]>("get_models"), []);
}

/* ---------- Model management (TODO 239) ---------- */

/**
 * Catalogue with real on-disk status. `deep` re-hashes every file, so the screen
 * passes false on open and true behind the Verify button.
 */
export function listModels(deep = false): Promise<ModelCard[]> {
  return guarded<ModelCard[]>(() => invoke<ModelCard[]>("list_models", { deep }), []);
}

/**
 * Start a download. Resolves as soon as the worker thread is spawned — progress
 * arrives as `model-progress` events, and rejection means the install never
 * started (e.g. another one is already running).
 */
export function installModel(id: string): Promise<void> {
  return guarded<void>(() => invoke<void>("install_model", { id }), undefined);
}

export function cancelInstall(id?: string): Promise<boolean> {
  return guarded<boolean>(() => invoke<boolean>("cancel_install", { id: id ?? null }), false);
}

export function activeInstall(): Promise<string | null> {
  return guarded<string | null>(() => invoke<string | null>("active_install"), null);
}

export function removeModel(id: string): Promise<boolean> {
  return guarded<boolean>(() => invoke<boolean>("remove_model", { id }), false);
}

/** Rejects with the mismatching file when the model is corrupt. */
export function verifyModel(id: string): Promise<void> {
  return guarded<void>(() => invoke<void>("verify_model", { id }), undefined);
}

/** Load an installed model into the engine without restarting the app. */
export function activateModel(id: string): Promise<void> {
  return guarded<void>(() => invoke<void>("activate_model", { id }), undefined);
}

/* ---------- Microphone test (TODO 66) ---------- */

/**
 * Start the countdown-then-record sequence. Resolves once the worker thread is
 * running; progress arrives as `mic-test-countdown` / `mic-test-level` and the
 * outcome as `mic-test-finished`.
 */
export function startMicTest(): Promise<void> {
  return invoke<void>("start_mic_test");
}

export function cancelMicTest(): Promise<boolean> {
  return guarded<boolean>(() => invoke<boolean>("cancel_mic_test"), false);
}

/** Play and wait, so a playback failure can be shown to the user. */
export function playMicTest(): Promise<number> {
  return invoke<number>("play_mic_test");
}

/**
 * Copy the recording to a permanent location.
 *
 * `target` is optional: omitting it lets Rust resolve the Music folder, which is
 * the safe path (frontend path joining produced `C:\Users\<user>Music` and an
 * access-denied failure). Resolves with the absolute path written.
 */
export function saveMicTest(target?: string): Promise<string> {
  return invoke<string>("save_mic_test", { target: target ?? null });
}

export function deleteMicTest(): Promise<boolean> {
  return invoke<boolean>("delete_mic_test");
}

/** Dialog closed: cancel any run and delete the unsaved temp WAV. */
export function closeMicTest(): Promise<void> {
  return guarded<void>(() => invoke<void>("close_mic_test"), undefined);
}

/** Path of the current temp recording, or null when there is none. */
export function micTestPath(): Promise<string | null> {
  return guarded<string | null>(() => invoke<string | null>("mic_test_path"), null);
}

export function getDevices(): Promise<DeviceInfo[]> {
  return guarded<DeviceInfo[]>(() => invoke<DeviceInfo[]>("get_devices"), []);
}

/**
 * VAD diagnostics for the active session. `null` until the dictation worker has
 * published a snapshot (it does so at ~10 Hz while listening), so the panel must
 * treat absence as "not measured yet" rather than as an error.
 */
export function getVadDiagnostics(): Promise<VadDiagnostics | null> {
  return guarded<VadDiagnostics | null>(
    () => invoke<VadDiagnostics | null>("get_vad_diagnostics"),
    null,
  );
}

/** Resolved endpointing presets (TODO #79). */
export function getEndpointDiagnostics(): Promise<EndpointDiagnostics> {
  return guarded<EndpointDiagnostics>(
    () => invoke<EndpointDiagnostics>("get_endpoint_diagnostics"),
    {
      detectionPreset: "balanced",
      pausePreset: "balanced",
      minSpeechMs: 250,
      minSilenceMs: 600,
      maxUtteranceMs: 30000,
      preRollMs: 200,
    },
  );
}

export function getSettings(): Promise<AppSettings> {
  return guarded<AppSettings>(() => invoke<AppSettings>("get_settings"), {
    theme: "dark",
    language: "fa",
    zwnjPolicy: "keep",
    fillerRemoval: true,
    repeatedWordCleanup: true,
    autoPunctuation: true,
    snippets: {},
    pushToTalkHotkey: "",
    toggleHotkey: "",
    inputDevice: null,
    gain: { mode: "neutral" },
    detectionPreset: "balanced",
    pausePreset: "balanced",
    dictationVadEnabled: false,
    preferredEngine: "auto",
    sidecarEndpoint: "http://127.0.0.1:8765",
  });
}

/**
 * Warning raised while loading settings at startup — corrupt document, migration,
 * or a field that fell back to its default. `null` when the load was clean.
 */
export function getSettingsWarning(): Promise<string | null> {
  return guarded<string | null>(
    () => invoke<string | null>("get_settings_warning"),
    null,
  );
}

/**
 * The built-in defaults, fetched from Rust rather than duplicated here.
 *
 * Keeping a second copy in TypeScript means the two drift apart the next time a
 * field is added; the fallback below is only for the browser preview, where no
 * backend exists at all.
 */
export function getDefaultSettings(): Promise<AppSettings> {
  return guarded<AppSettings>(() => invoke<AppSettings>("get_default_settings"), {
    theme: "dark",
    language: "fa",
    zwnjPolicy: "keep",
    fillerRemoval: true,
    repeatedWordCleanup: true,
    autoPunctuation: true,
    snippets: {},
    pushToTalkHotkey: "Ctrl+Shift+Space",
    toggleHotkey: "Ctrl+Shift+Alt+Space",
    inputDevice: null,
    gain: { mode: "neutral" },
    detectionPreset: "balanced",
    pausePreset: "balanced",
    dictationVadEnabled: false,
    preferredEngine: "auto",
    sidecarEndpoint: "http://127.0.0.1:8765",
  });
}

/**
 * Persist settings. Rejects with the backend's validation message when the
 * document is invalid or the write fails — in which case nothing changed, so the
 * caller must not treat its local copy as saved.
 */
export function setSettings(settings: AppSettings): Promise<void> {
  return guarded<void>(() => invoke<void>("set_settings", { settings }), undefined);
}
