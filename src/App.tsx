import { useEffect, useState } from "react";
import { getSettings, getSettingsWarning } from "./lib/ipc";
import { getStrings } from "./i18n/strings";
import type { AppSettings } from "./lib/types";
import DictationScreen from "./features/dictation/DictationScreen";
import SettingsScreen from "./features/settings/SettingsScreen";
import HistoryScreen from "./features/history/HistoryScreen";
import ModelsScreen from "./features/models/ModelsScreen";
import DiagnosticsScreen from "./features/diagnostics/DiagnosticsScreen";
import LongTranscriptionScreen from "./features/long-transcription/LongTranscriptionScreen";
import Onboarding from "./features/onboarding/Onboarding";
import "./App.css";

const ONBOARDING_KEY = "atlasstudio.onboardingDone";

const DEFAULT_SETTINGS: AppSettings = {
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
};

type TabId = "dictation" | "long-transcription" | "settings" | "history" | "models" | "diagnostics";

function App() {
  const [activeTab, setActiveTab] = useState<TabId>("dictation");
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [settingsWarning, setSettingsWarning] = useState<string | null>(null);
  const [onboardingDone, setOnboardingDone] = useState<boolean>(() => {
    try {
      return localStorage.getItem(ONBOARDING_KEY) === "1";
    } catch {
      return false;
    }
  });

  useEffect(() => {
    void getSettings().then(setSettings);
    // Surface a startup load problem (corrupt document, migration, field
    // fallback) rather than silently running on something the user did not pick.
    void getSettingsWarning().then(setSettingsWarning);
  }, []);

  const resolved: AppSettings = settings ?? DEFAULT_SETTINGS;
  const strings = getStrings(resolved.language);

  useEffect(() => {
    const root = document.documentElement;
    root.lang = resolved.language;
    root.dir = resolved.language === "fa" ? "rtl" : "ltr";
    root.dataset.theme = resolved.theme;
  }, [resolved.language, resolved.theme]);

  function handleSettingsSaved(next: AppSettings) {
    setSettings(next);
  }

  function handleOnboardingDismiss() {
    setOnboardingDone(true);
    try {
      localStorage.setItem(ONBOARDING_KEY, "1");
    } catch {
      // ignore persistence failures
    }
  }

  const tabs: ReadonlyArray<{ id: TabId; label: string }> = [
    { id: "dictation", label: strings.tabDictation },
    { id: "long-transcription", label: strings.tabLongTranscription },
    { id: "settings", label: strings.tabSettings },
    { id: "history", label: strings.tabHistory },
    { id: "models", label: strings.tabModels },
    { id: "diagnostics", label: strings.tabDiagnostics },
  ];

  return (
    <div className="app-shell">
      <header className="topnav">
        <span className="brand">{strings.appName}</span>
        <nav className="tabs" aria-label={strings.appName}>
          {tabs.map((tab) => (
            <button
              type="button"
              key={tab.id}
              className={`tab${activeTab === tab.id ? " tab-active" : ""}`}
              aria-selected={activeTab === tab.id}
              onClick={() => setActiveTab(tab.id)}
            >
              {tab.label}
            </button>
          ))}
        </nav>
      </header>

      <main className="content">
        {settingsWarning !== null && (
          <div className="banner banner-warning" role="alert">
            {strings.settingsWarning}: {settingsWarning}
          </div>
        )}
        <div className={`screen ${activeTab === "dictation" ? "screen-active" : ""}`}>
          <DictationScreen strings={strings} />
        </div>
        <div className={`screen ${activeTab === "long-transcription" ? "screen-active" : ""}`}>
          <LongTranscriptionScreen strings={strings} />
        </div>
        <div className={`screen ${activeTab === "settings" ? "screen-active" : ""}`}>
          <SettingsScreen settings={resolved} onSaved={handleSettingsSaved} strings={strings} />
        </div>
        <div className={`screen ${activeTab === "history" ? "screen-active" : ""}`}>
          <HistoryScreen strings={strings} />
        </div>
        <div className={`screen ${activeTab === "models" ? "screen-active" : ""}`}>
          <ModelsScreen strings={strings} />
        </div>
        <div className={`screen ${activeTab === "diagnostics" ? "screen-active" : ""}`}>
          <DiagnosticsScreen strings={strings} />
        </div>
      </main>

      {!onboardingDone && <Onboarding strings={strings} onDismiss={handleOnboardingDismiss} />}
    </div>
  );
}

export default App;
