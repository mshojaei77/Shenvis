import { useEffect, useRef, useState } from "react";
import type { AppSettings } from "../../lib/types";
import { setSettings } from "../../lib/ipc";
import type { ShenvisStrings } from "../../i18n/strings";

interface SettingsScreenProps {
  settings: AppSettings;
  onSaved: (settings: AppSettings) => void;
  strings: ShenvisStrings;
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

export default function SettingsScreen({ settings, onSaved, strings: t }: SettingsScreenProps) {
  const [draft, setDraft] = useState<AppSettings>(settings);
  const [snippetRows, setSnippetRows] = useState<SnippetRow[]>(() => snippetRowsFrom(settings.snippets));
  const [savedNotice, setSavedNotice] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);
  const noticeTimerRef = useRef<number | null>(null);

  useEffect(() => {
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

  return (
    <div className="settings-screen">
      <h1 className="screen-title">{t.settingsTitle}</h1>

      <div className="card settings-card">
        <div className="setting-row">
          <label className="setting-label" htmlFor="setting-theme">
            {t.theme}
          </label>
          <div className="segment" role="group" aria-label={t.theme}>
            <button
              type="button"
              className={`segment-btn${draft.theme === "dark" ? " segment-btn-active" : ""}`}
              onClick={() => patch({ theme: "dark" })}
            >
              {t.themeDark}
            </button>
            <button
              type="button"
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
            className="switch"
            checked={draft.autoPunctuation}
            onChange={(event) => patch({ autoPunctuation: event.currentTarget.checked })}
          />
        </div>
      </div>

      <div className="card settings-card">
        <h2 className="card-title">{t.hotkeys}</h2>
        <div className="setting-row">
          <span className="setting-label">{t.pushToTalkHotkey}</span>
          <code className="hotkey-chip" dir="ltr">
            {draft.pushToTalkHotkey === "" ? "—" : draft.pushToTalkHotkey}
          </code>
        </div>
        <div className="setting-row">
          <span className="setting-label">{t.toggleHotkey}</span>
          <code className="hotkey-chip" dir="ltr">
            {draft.toggleHotkey === "" ? "—" : draft.toggleHotkey}
          </code>
        </div>
      </div>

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

      <div className="action-row">
        <button type="button" className="btn btn-primary" onClick={handleSave}>
          {t.saveSettings}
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
    </div>
  );
}
