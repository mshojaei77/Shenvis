import { useCallback, useEffect, useState } from "react";
import { getAppStatus, getDevices, getVadDiagnostics } from "../../lib/ipc";
import { appendLogEntry, useShenvisEvents } from "../../lib/events";
import type { ShenvisLogEntry } from "../../lib/events";
import type { AppStatus, DeviceInfo, VadDiagnostics } from "../../lib/types";
import type { ShenvisStrings } from "../../i18n/strings";
import EventLog from "../../components/EventLog";
import StatusPill from "../../components/StatusPill";

interface DiagnosticsScreenProps {
  strings: ShenvisStrings;
}

export default function DiagnosticsScreen({ strings: t }: DiagnosticsScreenProps) {
  const [status, setStatus] = useState<AppStatus | null>(null);
  const [devices, setDevices] = useState<DeviceInfo[]>([]);
  const [vad, setVad] = useState<VadDiagnostics | null>(null);
  const [log, setLog] = useState<ShenvisLogEntry[]>([]);

  useEffect(() => {
    void getAppStatus().then(setStatus);
    void getDevices().then(setDevices);
    // The worker publishes VAD diagnostics while listening, so poll rather than
    // reading once: latency percentiles only exist after frames have run.
    void getVadDiagnostics().then(setVad);
    const timer = window.setInterval(() => {
      void getVadDiagnostics().then(setVad);
    }, 1000);
    return () => window.clearInterval(timer);
  }, []);

  useShenvisEvents(
    useCallback((event) => {
      switch (event.type) {
        case "state":
          setLog((prev) =>
            appendLogEntry(prev, "state", `${event.payload.state} · ${event.payload.mode} · ${event.payload.engineName}`),
          );
          break;
        case "partial":
          setLog((prev) => appendLogEntry(prev, "partial", event.payload.text));
          break;
        case "final":
          setLog((prev) => appendLogEntry(prev, "final", event.payload.normalizedText));
          break;
        case "error":
          setLog((prev) => appendLogEntry(prev, "error", `${event.payload.code}: ${event.payload.message}`));
          break;
        case "history":
        case "device":
          break;
      }
    }, []),
  );

  return (
    <div className="diagnostics-screen">
      <h1 className="screen-title">{t.diagnosticsTitle}</h1>

      <div className="card settings-card">
        <h2 className="card-title">{t.engineState}</h2>
        {status === null ? (
          <p className="empty-note">…</p>
        ) : (
          <div className="diag-grid">
            <div className="setting-row">
              <span className="setting-label">{t.tabDictation}</span>
              <StatusPill state={status.engineState} strings={t} />
            </div>
            <div className="setting-row">
              <span className="setting-label">{t.version}</span>
              <code className="hotkey-chip" dir="ltr">
                {status.version}
              </code>
            </div>
            <div className="setting-row">
              <span className="setting-label">{t.platform}</span>
              <code className="hotkey-chip" dir="ltr">
                {status.platform}
              </code>
            </div>
            <div className="setting-row">
              <span className="setting-label">{t.privacyMode}</span>
              <span className="setting-value">{status.privacyMode}</span>
            </div>
            <div className="setting-row">
              <span className="setting-label">{t.networkLocked}</span>
              <span className={`badge ${status.networkLocked ? "badge-ok" : "badge-dim"}`}>
                {status.networkLocked ? t.yes : t.no}
              </span>
            </div>
          </div>
        )}
      </div>

      <div className="card settings-card">
        <h2 className="card-title">{t.devices}</h2>
        {devices.length === 0 ? (
          <p className="empty-note">{t.noDevices}</p>
        ) : (
          <div className="device-list">
            {devices.map((device) => (
              <div className="device-row" key={device.name}>
                <span className="device-name" dir="auto">
                  {device.name}
                </span>
                {device.isDefault && <span className="badge badge-ok">{t.defaultDevice}</span>}
                <span className="setting-value" dir="ltr">
                  {device.channels} {t.channels} · {device.sampleRate} Hz
                </span>
              </div>
            ))}
          </div>
        )}
      </div>

      <div className="card settings-card">
        <h2 className="card-title">{t.vadBackend}</h2>
        {vad === null ? (
          <p className="empty-note">{t.vadNotMeasured}</p>
        ) : (
          <div className="diag-grid">
            {vad.warning !== null && (
              <div className="error-card" role="alert" dir="auto">
                {vad.warning}
              </div>
            )}
            <div className="setting-row">
              <span className="setting-label">{t.vadBackendLabel}</span>
              <span className={`badge ${vad.backend === "silero" ? "badge-ok" : "badge-dim"}`}>
                {vad.backend}
              </span>
            </div>
            {vad.modelRevision !== null && (
              <div className="setting-row">
                <span className="setting-label">{t.vadModelRevision}</span>
                <code className="hotkey-chip" dir="ltr">
                  {vad.modelRevision}
                </code>
              </div>
            )}
            <div className="setting-row">
              <span className="setting-label">{t.vadFrameSamples}</span>
              <code className="hotkey-chip" dir="ltr">
                {vad.frameSamples} ({vad.frameMs} ms)
              </code>
            </div>
            <div className="setting-row">
              <span className="setting-label">{t.vadThreshold}</span>
              <code className="hotkey-chip" dir="ltr">
                {vad.threshold.toFixed(2)} / {vad.negativeThreshold.toFixed(2)}
              </code>
            </div>
            <div className="setting-row">
              <span className="setting-label">{t.vadPreRoll}</span>
              <code className="hotkey-chip" dir="ltr">
                {vad.preRollMs} ms
              </code>
            </div>
            <div className="setting-row">
              <span className="setting-label">{t.vadInferenceLatency}</span>
              <code className="hotkey-chip" dir="ltr">
                {vad.inferenceP50Us === null || vad.inferenceP95Us === null
                  ? t.vadNotMeasured
                  : `p50 ${vad.inferenceP50Us} µs · p95 ${vad.inferenceP95Us} µs`}
              </code>
            </div>
            <div className="setting-row">
              <span className="setting-label">{t.vadFramesProcessed}</span>
              <code className="hotkey-chip" dir="ltr">
                {vad.framesProcessed}
              </code>
            </div>
          </div>
        )}
      </div>

      <div className="card settings-card">
        <div className="screen-header">
          <h2 className="card-title">{t.eventLog}</h2>
        </div>
        <EventLog entries={log} strings={t} />
      </div>
    </div>
  );
}
