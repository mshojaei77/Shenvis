import { useCallback, useEffect, useRef, useState } from "react";
import type { AtlasStudioStrings } from "../../i18n/strings";
import { useAtlasStudioEvents } from "../../lib/events";
import { startLongTranscription, stopDictation } from "../../lib/ipc";
import type { DeviceLevelPayload } from "../../lib/types";

interface LongTranscriptionScreenProps {
  strings: AtlasStudioStrings;
}

interface Segment {
  text: string;
  timestamp: number;
  speaker: string | null;
}

type SessionStatus = "idle" | "listening" | "finishing" | "paused" | "finished";

function formatDuration(seconds: number): string {
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  const remaining = seconds % 60;
  return [hours, minutes, remaining].map((part) => String(part).padStart(2, "0")).join(":");
}

function timestampToMilliseconds(timestamp: number): number {
  // Rust emits Unix seconds; accepting milliseconds keeps this export resilient
  // if the event contract is upgraded without breaking old sessions.
  return timestamp < 10_000_000_000 ? timestamp * 1000 : timestamp;
}

function safeFileName(value: string): string {
  const cleaned = value.trim().replace(/[<>:"/\\|?*\u0000-\u001f]/g, "-");
  return cleaned === "" ? "atlasstudio-transcription" : cleaned.slice(0, 80);
}

function formatSegment(segment: Segment): string {
  return segment.speaker === null ? segment.text : `${segment.speaker}: ${segment.text}`;
}

function downloadText(fileName: string, content: string, mimeType: string): void {
  const blob = new Blob([content], { type: `${mimeType};charset=utf-8` });
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = fileName;
  document.body.appendChild(anchor);
  anchor.click();
  anchor.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export default function LongTranscriptionScreen({ strings: t }: LongTranscriptionScreenProps) {
  const [status, setStatus] = useState<SessionStatus>("idle");
  const [active, setActive] = useState(false);
  const [title, setTitle] = useState("");
  const [transcript, setTranscript] = useState("");
  const [partial, setPartial] = useState("");
  const [segments, setSegments] = useState<Segment[]>([]);
  const [startedAt, setStartedAt] = useState<number | null>(null);
  const [elapsed, setElapsed] = useState(0);
  const [deviceLevel, setDeviceLevel] = useState<DeviceLevelPayload | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const activeRef = useRef(false);
  const finishRequestedRef = useRef(false);

  useEffect(() => {
    if (!activeRef.current || startedAt === null) {
      return;
    }
    const update = () => setElapsed(Math.max(0, Math.floor((Date.now() - startedAt) / 1000)));
    update();
    const timer = window.setInterval(update, 1000);
    return () => window.clearInterval(timer);
  }, [startedAt, status]);

  useAtlasStudioEvents(
    useCallback((event) => {
      if (event.type === "state") {
        if (event.payload.state === "listening" && activeRef.current) {
          setStatus("listening");
        } else if (event.payload.state === "idle" && activeRef.current) {
          const finished = finishRequestedRef.current;
          finishRequestedRef.current = false;
          activeRef.current = false;
          setActive(false);
          setStatus(finished ? "finished" : "paused");
          setPartial("");
          setDeviceLevel(null);
        }
        return;
      }

      if (!activeRef.current) {
        return;
      }

      if (event.type === "partial") {
        setPartial(event.payload.text);
      } else if (event.type === "final") {
        const text = event.payload.normalizedText.trim();
        if (text !== "") {
          const segment = {
            text,
            timestamp: event.payload.timestamp,
            speaker: event.payload.speaker ?? null,
          };
          const dialogText = formatSegment(segment);
          setTranscript((current) => (current.trim() === "" ? dialogText : `${current.trim()}\n\n${dialogText}`));
          setSegments((current) => [...current, segment]);
        }
        setPartial("");
      } else if (event.type === "error") {
        setError(event.payload.message);
      } else if (event.type === "device") {
        setDeviceLevel(event.payload);
      }
    }, []),
  );

  async function handleStart() {
    if (status === "finished") return;
    setError(null);
    finishRequestedRef.current = false;
    activeRef.current = true;
    setActive(true);
    setStatus("listening");
    if (startedAt === null) {
      setStartedAt(Date.now());
    }
    try {
      await startLongTranscription();
    } catch {
      activeRef.current = false;
      setActive(false);
      setStatus("paused");
      setError(t.longStartFailed);
    }
  }

  async function stopSession(finish: boolean) {
    if (!activeRef.current) return;
    finishRequestedRef.current = finish;
    setStatus("finishing");
    try {
      await stopDictation();
    } catch {
      finishRequestedRef.current = false;
      activeRef.current = false;
      setActive(false);
      setStatus(finish ? "finished" : "paused");
    }
  }

  function handleNewSession() {
    if (activeRef.current) return;
    setTitle("");
    setTranscript("");
    setPartial("");
    setSegments([]);
    setStartedAt(null);
    setElapsed(0);
    setDeviceLevel(null);
    setError(null);
    setNotice(null);
    finishRequestedRef.current = false;
    setStatus("idle");
  }

  async function handleCopy() {
    if (transcript.trim() === "") return;
    try {
      await navigator.clipboard.writeText(transcript);
      setNotice(t.longCopyDone);
    } catch {
      const fallback = document.createElement("textarea");
      fallback.value = transcript;
      fallback.setAttribute("readonly", "true");
      fallback.style.position = "fixed";
      fallback.style.opacity = "0";
      document.body.appendChild(fallback);
      fallback.select();
      const copied = document.execCommand("copy");
      fallback.remove();
      setNotice(copied ? t.longCopyDone : t.longCopy);
    }
  }

  function handleExport(extension: "txt" | "md") {
    if (transcript.trim() === "") return;
    const name = safeFileName(title);
    const segmentTranscript = segments.map(formatSegment).join("\n\n");
    const canUseTimestamps = extension === "md"
      && segments.length > 0
      && segmentTranscript.trim() === transcript.trim();
    const markdownBody = canUseTimestamps
      ? segments.map((segment) => {
          const sessionStart = startedAt ?? timestampToMilliseconds(segment.timestamp);
          const offset = Math.max(
            0,
            Math.round((timestampToMilliseconds(segment.timestamp) - sessionStart) / 1000),
          );
          const speaker = segment.speaker === null ? "" : ` · ${segment.speaker}`;
          return `**${formatDuration(offset)}${speaker}**\n\n${segment.text}`;
        }).join("\n\n")
      : transcript.trim();
    const content = extension === "md"
      ? `# ${title.trim() || t.longTitle}\n\n_Duration: ${formatDuration(elapsed)} · Segments: ${segments.length}_\n\n${markdownBody}\n`
      : `${title.trim() === "" ? "" : `${title.trim()}\n\n`}${transcript.trim()}\n`;
    downloadText(`${name}.${extension}`, content, extension === "md" ? "text/markdown" : "text/plain");
    setNotice(t.longExported);
  }

  const running = active;
  const hasText = transcript.trim() !== "";
  const rms = deviceLevel?.rms ?? 0;
  const levelDb = rms > 0 ? Math.max(-60, 20 * Math.log10(rms)) : -60;
  const levelPct = Math.min(100, Math.max(0, ((levelDb + 60) / 60) * 100));
  const vadPct = Math.min(100, Math.max(0, (deviceLevel?.vadProb ?? 0) * 100));
  const statusLabel = status === "listening"
    ? t.longListening
    : status === "finishing"
      ? t.longFinishing
      : status === "finished"
        ? t.longFinished
        : status === "paused"
          ? t.longPaused
          : t.longStart;

  return (
    <div className="long-screen">
      <div className="screen-header long-screen-header">
        <div>
          <h1 className="screen-title">{t.longTitle}</h1>
          <p className="long-description">{t.longDescription}</p>
        </div>
        <span className={`long-status long-status-${status}`} role="status">
          <span className="long-status-dot" aria-hidden="true" />
          {statusLabel}
        </span>
      </div>

      <div className="long-toolbar card">
        <div className="long-stats">
          <div>
            <span className="long-stat-label">{t.longDuration}</span>
            <strong dir="ltr">{formatDuration(elapsed)}</strong>
          </div>
          <div>
            <span className="long-stat-label">{t.longSegments}</span>
            <strong dir="ltr">{segments.length}</strong>
          </div>
        </div>
        <div className="long-signal" aria-label={t.inputLevel}>
          <div className="long-signal-topline">
            <span>{t.inputLevel}</span>
            <span dir="ltr">{Math.round(vadPct)}% VAD</span>
          </div>
          <div
            className="long-signal-track"
            role="meter"
            aria-label={t.inputLevel}
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={Math.round(levelPct)}
          >
            <div className="long-signal-fill" style={{ width: `${levelPct}%` }} />
          </div>
        </div>
        <div className="long-controls">
          {running ? (
            <button type="button" className="btn" onClick={() => void stopSession(false)} disabled={status === "finishing"}>
              {t.longPause}
            </button>
          ) : status !== "finished" ? (
            <button type="button" className="btn btn-primary" onClick={handleStart}>
              {status === "paused" ? t.longResume : t.longStart}
            </button>
          ) : null}
          {running && (
            <button type="button" className="btn btn-danger" onClick={() => void stopSession(true)} disabled={status === "finishing"}>
              {t.longStop}
            </button>
          )}
          {!running && hasText && (
            <button type="button" className="btn btn-ghost" onClick={handleNewSession}>
              {t.longNew}
            </button>
          )}
        </div>
      </div>

      {error !== null && <div className="banner banner-warning long-error" role="alert">{error}</div>}

      <div className="long-workspace">
        <section className="card long-transcript-card" aria-labelledby="long-transcript-heading">
          <div className="long-card-header">
            <div>
              <span className="long-card-kicker">{t.longFinal}</span>
              <h2 id="long-transcript-heading" className="card-title">{title.trim() || t.longTitle}</h2>
            </div>
            {partial !== "" && <span className="long-live-badge">{t.longLive}</span>}
          </div>
          <p className="long-speaker-hint">{t.longSpeakerHint}</p>
          {partial !== "" && (
            <div className="long-partial" aria-live="polite" dir="auto">
              {partial}
            </div>
          )}
          <textarea
            className="long-transcript-editor"
            value={transcript}
            onChange={(event) => setTranscript(event.currentTarget.value)}
            placeholder={t.longEmpty}
            aria-label={t.longFinal}
            dir="auto"
          />
        </section>

        <aside className="long-sidebar">
          <div className="card long-session-card">
            <label className="field-label" htmlFor="long-session-title">{t.longTitle}</label>
            <input
              id="long-session-title"
              className="input"
              value={title}
              onChange={(event) => setTitle(event.currentTarget.value)}
              placeholder={t.longTitlePlaceholder}
            />
            <div className="long-export-actions">
              <button type="button" className="btn" disabled={!hasText} onClick={() => handleExport("txt")}>
                {t.longExportText}
              </button>
              <button type="button" className="btn" disabled={!hasText} onClick={() => handleExport("md")}>
                {t.longExportMarkdown}
              </button>
              <button type="button" className="btn btn-ghost" disabled={!hasText} onClick={() => void handleCopy()}>
                {t.longCopy}
              </button>
            </div>
          </div>
          <p className="long-privacy-note">{t.longPrivacy}</p>
        </aside>
      </div>

      {notice !== null && <div className="toast" role="status">{notice}</div>}
    </div>
  );
}
