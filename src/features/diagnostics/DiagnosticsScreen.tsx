import { useCallback, useEffect, useState } from "react";
import { getAppStatus, getDevices, startMockDictation } from "../../lib/ipc";
import { appendLogEntry, useVoxEvents } from "../../lib/events";
import type { VoxLogEntry } from "../../lib/events";
import type { AppStatus, DeviceInfo } from "../../lib/types";
import type { VoxStrings } from "../../i18n/strings";
import EventLog from "../../components/EventLog";
import StatusPill from "../../components/StatusPill";

interface DiagnosticsScreenProps {
  strings: VoxStrings;
}

export default function DiagnosticsScreen({ strings: t }: DiagnosticsScreenProps) {
  const [status, setStatus] = useState<AppStatus | null>(null);
  const [devices, setDevices] = useState<DeviceInfo[]>([]);
  const [log, setLog] = useState<VoxLogEntry[]>([]);

  useEffect(() => {
    void getAppStatus().then(setStatus);
    void getDevices().then(setDevices);
  }, []);

  useVoxEvents(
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

  async function handleDemo() {
    setLog((prev) => appendLogEntry(prev, "demo", t.demoDictation));
    await startMockDictation();
  }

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
        <div className="screen-header">
          <h2 className="card-title">{t.eventLog}</h2>
          <button type="button" className="btn btn-primary" onClick={handleDemo}>
            {t.runDemo}
          </button>
        </div>
        <p className="edit-hint">{t.mockDemoNote}</p>
        <EventLog entries={log} strings={t} />
      </div>
    </div>
  );
}
