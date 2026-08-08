/**
 * AtlasStudio shared types — mirror the Rust backend IPC payloads exactly.
 * Do not add fields the backend does not guarantee.
 */

export type DictationState = "idle" | "listening" | "processing" | "committing";

export type DictationMode = "hold" | "toggle";

export type Theme = "dark" | "light";

export type Language = "fa" | "en";

export type ZwnjPolicy = "keep" | "remove";

export interface AppStatus {
  version: string;
  platform: string;
  engineState: DictationState;
  engineName: string;
  privacyMode: string;
  networkLocked: boolean;
  mode: DictationMode;
}

export interface TranscriptRecord {
  id: number;
  rawText: string;
  normalizedText: string;
  inserted: boolean;
  createdAt: string;
}

export interface ModelInfo {
  id: string;
  name: string;
  license: string;
  commercialUse: boolean;
  sizeMb: number | null;
  status: "installed" | "not-installed";
  sourceUrl: string;
  isDefault: boolean;
}

export interface DeviceInfo {
  name: string;
  isDefault: boolean;
  channels: number;
  sampleRate: number;
}

export interface AppSettings {
  theme: Theme;
  language: Language;
  zwnjPolicy: ZwnjPolicy;
  fillerRemoval: boolean;
  repeatedWordCleanup: boolean;
  autoPunctuation: boolean;
  snippets: Record<string, string>;
  pushToTalkHotkey: string;
  toggleHotkey: string;
  /** Preferred input device name; null means the system default. */
  inputDevice: string | null;
  /** Input gain policy (serde-tagged from Rust). */
  gain: GainSetting;
  /** Endpointing preset IDs (TODO #79). */
  detectionPreset: DetectionPreset;
  pausePreset: PausePreset;
  /** Whether Dictation uses speech detection to segment speech. */
  dictationVadEnabled: boolean;
  /** Preferred ASR engine. */
  preferredEngine: EnginePreference;
  /** Loopback endpoint for the optional transformer sidecar. */
  sidecarEndpoint: string | null;
}

export type EnginePreference = "auto" | "shenava" | "vosk" | "whisper" | "sidecar";

/** Mirrors `atlasstudio_core::settings::GainSetting`. */
export type GainSetting =
  | { mode: "neutral" }
  | { mode: "quiet" }
  | { mode: "manual"; value: number };

/** Mirrors `atlasstudio_core::settings::DetectionPreset`. */
export type DetectionPreset = "conservative" | "balanced" | "sensitive";

/** Mirrors `atlasstudio_core::settings::PausePreset`. */
export type PausePreset = "fast" | "balanced" | "patient";

/** Resolved endpointing presets (TODO #79), from `get_endpoint_diagnostics`. */
export interface EndpointDiagnostics {
  detectionPreset: DetectionPreset;
  pausePreset: PausePreset;
  minSpeechMs: number;
  minSilenceMs: number;
  maxUtteranceMs: number;
  preRollMs: number;
}

/** Mirrors `atlasstudio_desktop::model_manager::ModelCard`. */
export interface ModelCard {
  id: string;
  name: string;
  license: string;
  commercialUse: boolean;
  sizeLabel: string;
  totalBytes: number;
  /** not-installed | downloading | incomplete | installed | corrupted | incompatible */
  status: string;
  path: string;
  repoId: string;
  revision: string;
  isDefault: boolean;
  isActive: boolean;
}

/** Terminal state of an install, carried on the final `model-progress` event. */
export type ModelOutcome =
  | { kind: "installed"; detail: { path: string } }
  | { kind: "cancelled" }
  | { kind: "failed"; detail: { message: string } };

/** Payload of the `model-progress` event. */
export interface ModelProgress {
  id: string;
  file: string;
  receivedBytes: number;
  totalBytes: number;
  percent: number;
  /** null while the download is in flight. */
  done: ModelOutcome | null;
}

/** Payload of `mic-test-countdown` (TODO 66). */
export interface MicTestCountdown {
  /** Seconds remaining; 0 means recording started. */
  remaining: number;
}

/** Payload of `mic-test-level` (~20 Hz while recording). */
export interface MicTestLevel {
  peak: number;
  peakDbfs: number | null;
  /** 0.0–1.0 through the five seconds. */
  progress: number;
}

/** Mirrors `atlasstudio_audio::record::RecordingSummary`. */
export interface RecordingSummary {
  path: string | null;
  sampleRate: number;
  channels: number;
  samplesWritten: number;
  durationSecs: number;
  peak: number;
  peakDbfs: number | null;
  clippedSamples: number;
}

/** Payload of `mic-test-finished`. */
export interface MicTestFinished {
  path: string | null;
  summary: RecordingSummary | null;
  device: string | null;
  /** True when the saved device was unavailable and the default was used. */
  fellBack: boolean;
  errorCode: string | null;
  error: string | null;
}

/* ---------- Event payloads ---------- */

export interface DictationStateChangedPayload {
  state: DictationState;
  mode: DictationMode;
  engineName: string;
}

export interface PartialTranscriptPayload {
  text: string;
}

export interface FinalTranscriptPayload {
  rawText: string;
  normalizedText: string;
  inserted: boolean;
  timestamp: number;
  speaker?: string | null;
}

export interface AtlasStudioErrorPayload {
  code: string;
  message: string;
}

export interface HistoryChangedPayload {
  count: number;
}

export interface DeviceLevelPayload {
  rms: number;
  vadProb?: number | null;
}

/** Why the energy VAD is active instead of Silero (serde-tagged from Rust). */
export type VadFallbackReason =
  | "notCompiled"
  | { modelMissing: { path: string } }
  | { modelInvalid: { path: string; error: string } };

/**
 * Diagnostics for the active VAD backend. Mirrors
 * `atlasstudio_desktop::vad_backend::VadDiagnostics`.
 *
 * Latency percentiles are `null` until frames have actually been processed —
 * absence means "not measured yet", not zero.
 */
export interface VadDiagnostics {
  backend: string;
  modelRevision: string | null;
  modelSha256: string | null;
  modelPath: string | null;
  frameSamples: number;
  frameMs: number;
  threshold: number;
  negativeThreshold: number;
  preRollMs: number;
  inferenceP50Us: number | null;
  inferenceP95Us: number | null;
  framesProcessed: number;
  fallbackReason: VadFallbackReason | null;
  warning: string | null;
}
