import { useCallback, useEffect, useMemo, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  activateModel,
  activeInstall,
  cancelInstall,
  installModel,
  listModels,
  removeModel,
  verifyModel,
} from "../../lib/ipc";
import type { ModelCard, ModelProgress } from "../../lib/types";
import type { AtlasStudioStrings } from "../../i18n/strings";

interface ModelsScreenProps {
  strings: AtlasStudioStrings;
}

/** Status values that mean "usable right now". */
const USABLE = new Set(["installed"]);
/** Status values that mean "needs repair, not a fresh download". */
const REPAIRABLE = new Set(["incomplete", "corrupted"]);

export default function ModelsScreen({ strings: t }: ModelsScreenProps) {
  const [models, setModels] = useState<ModelCard[] | null>(null);
  const [progress, setProgress] = useState<ModelProgress | null>(null);
  const [busyId, setBusyId] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const refresh = useCallback(async (deep = false) => {
    setModels(await listModels(deep));
  }, []);

  useEffect(() => {
    let cancelled = false;
    void listModels()
      .then((list) => {
        if (!cancelled) setModels(list);
      })
      .catch((e) => {
        if (!cancelled) setError(e instanceof Error ? e.message : String(e));
      });
    // If a download was already running when this screen mounted (the user
    // navigated away and back), pick it up rather than showing an idle row.
    void activeInstall().then((id) => {
      if (!cancelled && id !== null) setBusyId(id);
    });
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    const progressOff = listen<ModelProgress>("model-progress", (event) => {
      const p = event.payload;
      setProgress(p.done === null ? p : null);
      if (p.done === null) return;

      setBusyId(null);
      if (p.done.kind === "installed") {
        setNotice(t.modelInstalled);
        setError(null);
      } else if (p.done.kind === "cancelled") {
        setNotice(t.modelCancelled);
        setError(null);
      } else {
        setError(p.done.detail.message);
        setNotice(null);
      }
      void refresh();
    });
    const changedOff = listen("models-changed", () => void refresh());
    return () => {
      void progressOff.then((f) => f());
      void changedOff.then((f) => f());
    };
  }, [refresh, t]);

  async function run(id: string, action: () => Promise<unknown>, successMessage?: string) {
    setBusyId(id);
    setError(null);
    setNotice(null);
    try {
      await action();
      if (successMessage !== undefined) setNotice(successMessage);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      // An install keeps its busy state until the final progress event; every
      // other action is synchronous from the UI's point of view.
      setBusyId((current) => (current === id ? null : current));
      await refresh();
    }
  }

  const installed = useMemo(
    () => (models ?? []).filter((m) => USABLE.has(m.status)),
    [models],
  );
  const available = useMemo(
    () => (models ?? []).filter((m) => !USABLE.has(m.status)),
    [models],
  );

  function renderRow(model: ModelCard) {
    const isBusy = busyId === model.id;
    // The catalogue status is the authoritative snapshot. Progress events are
    // transient, so a screen opened after the install started must still show
    // the cancel action instead of contradicting the "downloading" badge with
    // a second download button.
    const downloading =
      model.status === "downloading" || (progress !== null && progress.id === model.id);
    const usable = USABLE.has(model.status);
    const repairable = REPAIRABLE.has(model.status);

    return (
      <div className="card model-card" key={model.id}>
        <div className="model-head">
          <div className="model-identity">
            <h2 className="card-title model-title" dir="auto">
              {model.name}
              {model.isActive && <span className="badge badge-ok">{t.activeModel}</span>}
              {model.isDefault && !model.isActive && (
                <span className="badge badge-default">{t.defaultModel}</span>
              )}
            </h2>
            <p className="model-meta">
              <span dir="ltr">{model.sizeLabel}</span>
              {" · "}
              <span dir="auto">{model.license}</span>
              {" · "}
              <span>{model.commercialUse ? t.commercialYes : t.commercialNo}</span>
            </p>
            <p className="model-meta">
              <a
                href={`https://huggingface.co/${model.repoId}`}
                target="_blank"
                rel="noreferrer"
                dir="ltr"
              >
                {model.repoId}
              </a>
            </p>
          </div>

          <span className={`badge ${usable ? "badge-ok" : repairable ? "badge-warn" : "badge-dim"}`}>
            {statusLabel(model.status, t)}
          </span>
        </div>

        {downloading && progress !== null && (
          <div className="model-progress">
            <div className="level-track">
              <div className="level-fill" style={{ width: `${progress.percent}%` }} />
            </div>
            <p className="model-meta">
              <span dir="ltr">{progress.percent}%</span>
              {progress.file !== "" && (
                <>
                  {" · "}
                  <span dir="ltr">{progress.file}</span>
                </>
              )}
              {" · "}
              <span dir="ltr">
                {formatMb(progress.receivedBytes)} / {formatMb(progress.totalBytes)} MB
              </span>
            </p>
          </div>
        )}

        <div className="action-row">
          {!usable && !downloading && (
            <button
              type="button"
              className="btn btn-primary"
              disabled={isBusy}
              onClick={() => void run(model.id, () => installModel(model.id))}
            >
              {repairable ? t.repairModel : t.downloadModel}
            </button>
          )}

          {downloading && (
            <button
              type="button"
              className="btn btn-danger"
              onClick={() => void cancelInstall(model.id)}
            >
              {t.cancelDownload}
            </button>
          )}

          {usable && !model.isActive && (
            <button
              type="button"
              className="btn btn-primary"
              disabled={isBusy}
              onClick={() => void run(model.id, () => activateModel(model.id), t.modelActivated)}
            >
              {t.useModel}
            </button>
          )}

          {usable && (
            <button
              type="button"
              className="btn btn-ghost"
              disabled={isBusy}
              onClick={() => void run(model.id, () => verifyModel(model.id), t.modelVerified)}
            >
              {t.verifyModel}
            </button>
          )}

          {(usable || repairable) && (
            <button
              type="button"
              className="btn btn-danger"
              disabled={isBusy}
              onClick={() => void run(model.id, () => removeModel(model.id), t.modelRemoved)}
            >
              {t.removeModel}
            </button>
          )}
        </div>
      </div>
    );
  }

  return (
    <div className="models-screen">
      <h1 className="screen-title">{t.modelsTitle}</h1>

      {models === null && <p className="empty-note">…</p>}

      {notice !== null && (
        <p className="toast inline-toast" role="status">
          {notice}
        </p>
      )}
      {error !== null && (
        <p className="toast inline-toast error-toast" role="alert">
          {error}
        </p>
      )}

      {models !== null && installed.length === 0 && (
        <p className="empty-note">{t.noModelsInstalledHint}</p>
      )}

      {installed.length > 0 && (
        <>
          <h2 className="model-section">{t.installedModels}</h2>
          {installed.map(renderRow)}
        </>
      )}

      {available.length > 0 && (
        <>
          <h2 className="model-section">{t.availableModels}</h2>
          {available.map(renderRow)}
        </>
      )}
    </div>
  );
}

function formatMb(bytes: number): string {
  return (bytes / 1_000_000).toFixed(1);
}

function statusLabel(status: string, t: AtlasStudioStrings): string {
  switch (status) {
    case "installed":
      return t.installed;
    case "downloading":
      return t.statusDownloading;
    case "incomplete":
      return t.statusIncomplete;
    case "corrupted":
      return t.statusCorrupted;
    case "incompatible":
      return t.statusIncompatible;
    default:
      return t.notInstalled;
  }
}
