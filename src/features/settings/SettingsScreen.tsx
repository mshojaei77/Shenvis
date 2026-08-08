import { useEffect, useMemo, useRef, useState } from "react";
import type {
  AppSettings,
  DetectionPreset,
  DeviceInfo,
  PausePreset,
} from "../../lib/types";
import { getAppStatus, getDefaultSettings, getDevices, setSettings } from "../../lib/ipc";
import type { AtlasStudioStrings } from "../../i18n/strings";
import MicTestDialog from "./MicTestDialog";

interface SettingsScreenProps {
  settings: AppSettings;
  onSaved: (settings: AppSettings) => void;
  strings: AtlasStudioStrings;
}

interface SnippetRow {
  key: string;
  value: string;
}

function snippetRowsFrom(record: Record<string, string>): SnippetRow[] {
  return Object.entries(record).map(([key, value]) => ({ key, value }));
}

function recordFromRows(rows: readonly SnippetRow[]): Record<string, string> {
  const entries = rows
    .filter((row) => row.key.trim() !== "")
    .map((row) => [row.key.trim(), row.value] as const);
  return Object.fromEntries(entries);
}

const CARDS = ["general", "microphone", "hotkeys", "snippets"] as const;
type CardId = (typeof CARDS)[number];

/** Queries that mean "models", which are a tab of their own, not a settings card. */
const MODEL_TERMS = ["model", "مدل", "موتور", "engine"] as const;

/**
 * Normalise for search: fold Arabic Kaf/Yeh to Persian, strip ZWNJ.
 *
 * A Persian user typing on an Arabic keyboard layout produces ي/ك, which would
 * otherwise fail to match the Persian ی/ک in our own strings. ZWNJ is invisible,
 * so a query can never usefully contain it.
 */
function foldForSearch(s: string): string {
  return s
    .toLowerCase()
    .replace(/\u064a/g, "\u06cc")
    .replace(/\u0643/g, "\u06a9")
    .replace(/\u200c/g, "")
    .trim();
}

export default function SettingsScreen({ settings, onSaved, strings: t }: SettingsScreenProps) {
  const [draft, setDraft] = useState<AppSettings>(settings);
  const [snippetRows, setSnippetRows] = useState<SnippetRow[]>(() => snippetRowsFrom(settings.snippets));
  const [savedNotice, setSavedNotice] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [devices, setDevices] = useState<DeviceInfo[]>([]);
  const [query, setQuery] = useState("");
  const [version, setVersion] = useState<string | null>(null);
  const [micTestOpen, setMicTestOpen] = useState(false);
  const noticeTimerRef = useRef<number | null>(null);

  useEffect(() => {
    void getDevices().then(setDevices);
    void getAppStatus().then((s) => setVersion(s.version));
  }, []);

  /**
   * Which cards survive the search filter.
   *
   * Terms are the *visible* labels plus one hidden alias string per card, so the
   * word the user reaches for finds the card even when we printed a different one
   * (`hotkey` against a card titled «میانبرها»). An empty query shows everything.
   */
  const visible = useMemo(() => {
    const q = foldForSearch(query);
    const terms: Record<CardId, readonly string[]> = {
      general: [
        t.theme,
        t.language,
        t.zwnjPolicy,
        t.fillerRemoval,
        t.repeatedWordCleanup,
        t.autoPunctuation,
        t.searchAliasGeneral,
      ],
      microphone: [
        t.microphone,
        t.inputDevice,
        t.inputGain,
        t.gainFactor,
        t.dictationVadEnabled,
        t.dictationVadHint,
        t.micTestOpen,
        t.searchAliasMicrophone,
      ],
      hotkeys: [t.hotkeys, t.pushToTalkHotkey, t.toggleHotkey, t.searchAliasHotkeys],
      snippets: [t.snippets, t.addSnippet, t.searchAliasSnippets],
    };
    const hit = (ts: readonly string[]) => q === "" || ts.some((s) => foldForSearch(s).includes(q));
    return Object.fromEntries(CARDS.map((c) => [c, hit(terms[c])])) as Record<CardId, boolean>;
  }, [query, t]);

  const nothingMatches = CARDS.every((c) => !visible[c]);

  // `مدل` is a fair settings query, but models live in their own tab: point there
  // rather than leaving the user at a bare "no match".
  const suggestModels =
    nothingMatches && MODEL_TERMS.some((s) => foldForSearch(s).includes(foldForSearch(query)));

  // The local draft is intentionally rehydrated when the parent receives a
  // settings document from another source (startup load or another screen).
  // This is a legitimate prop-to-editor synchronization, not derived render
  // state, so keep it in an effect and document the React lint exception.
  useEffect(() => {
    // eslint-disable-next-line react-hooks/set-state-in-effect
    setDraft(settings);
    setSnippetRows(snippetRowsFrom(settings.snippets));
  }, [settings]);

  useEffect(() => {
    return () => {
      if (noticeTimerRef.current !== null) {
        window.clearTimeout(noticeTimerRef.current);
      }
    };
  }, []);

  function patch(p: Partial<AppSettings>) {
    setDraft((prev) => ({ ...prev, ...p }));
  }

  function updateSnippet(index: number, field: "key" | "value", value: string) {
    setSnippetRows((rows) => rows.map((row, i) => (i === index ? { ...row, [field]: value } : row)));
  }

  async function handleSave() {
    const next: AppSettings = {
      ...draft,
      snippets: recordFromRows(snippetRows),
    };
    // A rejected or unwritable document must not be reported as saved: the
    // backend leaves both the database and its own state unchanged, so claiming
    // success here would show the user a value that vanishes on restart.
    try {
      await setSettings(next);
    } catch (e) {
      setSaveError(e instanceof Error ? e.message : String(e));
      setSavedNotice(false);
      return;
    }
    setSaveError(null);
    onSaved(next);
    setSavedNotice(true);
    if (noticeTimerRef.current !== null) {
      window.clearTimeout(noticeTimerRef.current);
    }
    noticeTimerRef.current = window.setTimeout(() => {
      setSavedNotice(false);
      noticeTimerRef.current = null;
    }, 1600);
  }

  /**
   * Load the defaults into the draft. Nothing is persisted until Save, so this
   * is reversible by navigating away — a destructive one-click wipe of the
   * user's configuration would be worse than an extra click.
   */
  async function handleReset() {
    const defaults = await getDefaultSettings();
    setDraft(defaults);
    setSnippetRows(snippetRowsFrom(defaults.snippets));
    setSaveError(null);
    setSavedNotice(false);
  }

  return (
    <div className="settings-screen">
      <div className="screen-header">
        <h1 className="screen-title">{t.settingsTitle}</h1>
        <input
          className="input settings-search"
          type="search"
          value={query}
          placeholder={t.searchSettings}
          aria-label={t.searchSettings}
          onChange={(event) => setQuery(event.currentTarget.value)}
        />
      </div>

      {suggestModels && <p className="empty-note">{t.searchSeeModels}</p>}
      {nothingMatches && !suggestModels && <p className="empty-note">{t.noSettingsMatch}</p>}

      {visible.general && (
      <div className="card settings-card">
        <div className="setting-row">
          <label className="setting-label" htmlFor="setting-theme">
            {t.theme}
          </label>
          {/* A two-option choice is a radio group, not two buttons: colour alone
              would be the only cue for assistive tech otherwise. */}
          <div className="segment" role="radiogroup" aria-label={t.theme}>
            <button
              type="button"
              role="radio"
              aria-checked={draft.theme === "dark"}
              className={`segment-btn${draft.theme === "dark" ? " segment-btn-active" : ""}`}
              onClick={() => patch({ theme: "dark" })}
            >
              {t.themeDark}
            </button>
            <button
              type="button"
              role="radio"
              aria-checked={draft.theme === "light"}
              className={`segment-btn${draft.theme === "light" ? " segment-btn-active" : ""}`}
              onClick={() => patch({ theme: "light" })}
            >
              {t.themeLight}
            </button>
          </div>
        </div>

        <div className="setting-row">
          <label className="setting-label" htmlFor="setting-language">
            {t.language}
          </label>
          <select
            id="setting-language"
            className="select"
            value={draft.language}
            onChange={(event) => {
              const value = event.currentTarget.value;
              if (value === "fa" || value === "en") {
                patch({ language: value });
              }
            }}
          >
            <option value="fa">{t.languageFa}</option>
            <option value="en">{t.languageEn}</option>
          </select>
        </div>

        <div className="setting-row">
          <label className="setting-label" htmlFor="setting-zwnj">
            {t.zwnjPolicy}
          </label>
          <select
            id="setting-zwnj"
            className="select"
            value={draft.zwnjPolicy}
            onChange={(event) => {
              const value = event.currentTarget.value;
              if (value === "keep" || value === "remove") {
                patch({ zwnjPolicy: value });
              }
            }}
          >
            <option value="keep">{t.zwnjKeep}</option>
            <option value="remove">{t.zwnjRemove}</option>
          </select>
        </div>

        <div className="setting-row">
          <label className="setting-label" htmlFor="setting-filler">
            {t.fillerRemoval}
          </label>
          <input
            id="setting-filler"
            type="checkbox"
            role="switch"
            className="switch"
            checked={draft.fillerRemoval}
            onChange={(event) => patch({ fillerRemoval: event.currentTarget.checked })}
          />
        </div>

        <div className="setting-row">
          <label className="setting-label" htmlFor="setting-repeat">
            {t.repeatedWordCleanup}
          </label>
          <input
            id="setting-repeat"
            type="checkbox"
            role="switch"
            className="switch"
            checked={draft.repeatedWordCleanup}
            onChange={(event) => patch({ repeatedWordCleanup: event.currentTarget.checked })}
          />
        </div>

        <div className="setting-row">
          <label className="setting-label" htmlFor="setting-punct">
            {t.autoPunctuation}
          </label>
          <input
            id="setting-punct"
            type="checkbox"
            role="switch"
            className="switch"
            checked={draft.autoPunctuation}
            onChange={(event) => patch({ autoPunctuation: event.currentTarget.checked })}
          />
        </div>
      </div>
      )}

      {visible.microphone && (
      <div className="card settings-card">
        <h2 className="card-title">{t.microphone}</h2>
        <div className="setting-row">
          <label className="setting-label" htmlFor="setting-device">
            {t.inputDevice}
          </label>
          <select
            id="setting-device"
            className="select"
            value={draft.inputDevice ?? ""}
            onChange={(event) => {
              const value = event.currentTarget.value;
              // "" means "system default", stored as null — an empty string
              // would fail backend validation.
              patch({ inputDevice: value === "" ? null : value });
            }}
          >
            <option value="">{t.systemDefaultDevice}</option>
            {devices.map((device) => (
              <option key={device.name} value={device.name}>
                {device.name}
              </option>
            ))}
            {/* A saved device that is currently unplugged must remain selected
                and visible, otherwise opening Settings would silently reset the
                preference to the default. */}
            {draft.inputDevice !== null &&
              !devices.some((d) => d.name === draft.inputDevice) && (
                <option value={draft.inputDevice}>
                  {draft.inputDevice} ({t.deviceUnavailable})
                </option>
              )}
          </select>
        </div>

        <div className="setting-row">
          <label className="setting-label" htmlFor="setting-gain">
            {t.inputGain}
          </label>
          <select
            id="setting-gain"
            className="select"
            value={draft.gain.mode}
            onChange={(event) => {
              const mode = event.currentTarget.value;
              if (mode === "neutral") patch({ gain: { mode: "neutral" } });
              else if (mode === "quiet") patch({ gain: { mode: "quiet" } });
              else if (mode === "manual") patch({ gain: { mode: "manual", value: 2.0 } });
            }}
          >
            <option value="neutral">{t.gainNeutral}</option>
            <option value="quiet">{t.gainQuiet}</option>
            <option value="manual">{t.gainManual}</option>
          </select>
        </div>

        {draft.gain.mode === "manual" && (
          <div className="setting-row">
            <label className="setting-label" htmlFor="setting-gain-value">
              {t.gainFactor}
            </label>
            <input
              id="setting-gain-value"
              className="input"
              type="number"
              min={0.25}
              max={4}
              step={0.25}
              dir="ltr"
              value={draft.gain.mode === "manual" ? draft.gain.value : 1}
              onChange={(event) =>
                patch({
                  gain: { mode: "manual", value: Number(event.currentTarget.value) },
                })
              }
            />
          </div>
        )}

        <div className="setting-row">
          <label className="setting-label" htmlFor="setting-asr-engine">
            ASR engine
          </label>
          <select
            id="setting-asr-engine"
            className="select"
            value={draft.preferredEngine}
            onChange={(event) =>
              patch({ preferredEngine: event.currentTarget.value as AppSettings["preferredEngine"] })
            }
          >
            <option value="auto">Auto (best available)</option>
            <option value="shenava">Shenava (Persian)</option>
            <option value="vosk">Vosk (streaming)</option>
            <option value="whisper">Whisper.cpp (English)</option>
            <option value="sidecar">Qwen3-ASR sidecar</option>
          </select>
        </div>

        {draft.preferredEngine === "sidecar" && (
          <div className="setting-row">
            <label className="setting-label" htmlFor="setting-sidecar-endpoint">
              Sidecar endpoint (loopback only)
            </label>
            <input
              id="setting-sidecar-endpoint"
              className="text-input"
              value={draft.sidecarEndpoint ?? ""}
              onChange={(event) => patch({ sidecarEndpoint: event.currentTarget.value })}
              placeholder="http://127.0.0.1:8765"
            />
          </div>
        )}

        <div className="setting-row">
          <label className="setting-label" htmlFor="setting-detection-preset">
            {t.detectionPreset}
          </label>
          <select
            id="setting-detection-preset"
            className="select"
            value={draft.detectionPreset}
            onChange={(event) =>
              patch({ detectionPreset: event.currentTarget.value as DetectionPreset })
            }
          >
            <option value="conservative">{t.presetConservative}</option>
            <option value="balanced">{t.presetBalanced}</option>
            <option value="sensitive">{t.presetSensitive}</option>
          </select>
        </div>

        <div className="setting-row">
          <label className="setting-label" htmlFor="setting-pause-preset">
            {t.pausePreset}
          </label>
          <select
            id="setting-pause-preset"
            className="select"
            value={draft.pausePreset}
            onChange={(event) =>
              patch({ pausePreset: event.currentTarget.value as PausePreset })
            }
          >
            <option value="fast">{t.presetFast}</option>
            <option value="balanced">{t.presetBalanced}</option>
            <option value="patient">{t.presetPatient}</option>
          </select>
        </div>

        <div className="setting-row">
          <label className="setting-label" htmlFor="setting-dictation-vad">
            {t.dictationVadEnabled}
          </label>
          <input
            id="setting-dictation-vad"
            type="checkbox"
            role="switch"
            className="switch"
            checked={draft.dictationVadEnabled}
            onChange={(event) => patch({ dictationVadEnabled: event.currentTarget.checked })}
          />
        </div>
        <p className="empty-note settings-help">{t.dictationVadHint}</p>

        {/* The test uses the *saved* device and gain, so it verifies what
            dictation will actually do — not the unsaved draft above. */}
        <div className="setting-row">
          <span className="setting-label">{t.micTestOpen}</span>
          <button type="button" className="btn btn-ghost" onClick={() => setMicTestOpen(true)}>
            {t.micTestOpen}
          </button>
        </div>
      </div>
      )}

      {visible.hotkeys && (
      <div className="card settings-card">
        <h2 className="card-title">{t.hotkeys}</h2>
        <div className="setting-row">
          <label className="setting-label" htmlFor="setting-ptt">
            {t.pushToTalkHotkey}
          </label>
          <input
            id="setting-ptt"
            className="input hotkey-input"
            dir="ltr"
            spellCheck={false}
            placeholder="Ctrl+Shift+Space"
            value={draft.pushToTalkHotkey}
            onChange={(event) => patch({ pushToTalkHotkey: event.currentTarget.value })}
          />
        </div>
        <div className="setting-row">
          <label className="setting-label" htmlFor="setting-toggle">
            {t.toggleHotkey}
          </label>
          <input
            id="setting-toggle"
            className="input hotkey-input"
            dir="ltr"
            spellCheck={false}
            placeholder="Ctrl+Shift+Alt+Space"
            value={draft.toggleHotkey}
            onChange={(event) => patch({ toggleHotkey: event.currentTarget.value })}
          />
        </div>
        <p className="empty-note">{t.hotkeyHint}</p>
      </div>
      )}

      {visible.snippets && (
      <div className="card settings-card">
        <h2 className="card-title">{t.snippets}</h2>
        {snippetRows.length === 0 && <p className="empty-note">{t.snippets}</p>}
        {snippetRows.map((row, index) => (
          <div className="snippet-row" key={index}>
            <input
              className="input snippet-key"
              placeholder={t.snippetKeyPlaceholder}
              value={row.key}
              onChange={(event) => updateSnippet(index, "key", event.currentTarget.value)}
            />
            <input
              className="input snippet-value"
              placeholder={t.snippetValuePlaceholder}
              value={row.value}
              onChange={(event) => updateSnippet(index, "value", event.currentTarget.value)}
            />
            <button
              type="button"
              className="btn btn-ghost btn-small"
              aria-label={t.removeSnippet}
              onClick={() => setSnippetRows((rows) => rows.filter((_, i) => i !== index))}
            >
              ✕
            </button>
          </div>
        ))}
        <button
          type="button"
          className="btn btn-ghost"
          onClick={() => setSnippetRows((rows) => [...rows, { key: "", value: "" }])}
        >
          + {t.addSnippet}
        </button>
      </div>
      )}

      <div className="action-row">
        <button type="button" className="btn btn-primary" onClick={handleSave}>
          {t.saveSettings}
        </button>
        <button type="button" className="btn btn-ghost" onClick={() => void handleReset()}>
          {t.resetDefaults}
        </button>
        {savedNotice && (
          <span className="toast inline-toast" role="status">
            {t.saved}
          </span>
        )}
        {saveError !== null && (
          <span className="toast inline-toast error-toast" role="alert">
            {t.saveFailed}: {saveError}
          </span>
        )}
      </div>

      <p className="settings-footer">
        {t.appName} <span dir="ltr">{version ?? "—"}</span>
      </p>

      {micTestOpen && (
        <MicTestDialog strings={t} onClose={() => setMicTestOpen(false)} />
      )}
    </div>
  );
}
