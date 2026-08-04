import { useEffect, useRef, useState } from "react";
import type { ShenvisStrings } from "../../i18n/strings";
import MicButton from "../../components/MicButton";
import StatusPill from "../../components/StatusPill";
import { useDictation } from "./useDictation";

interface DictationScreenProps {
  strings: ShenvisStrings;
}

export default function DictationScreen({ strings: t }: DictationScreenProps) {
  const dict = useDictation();
  const [notice, setNotice] = useState<string | null>(null);
  const noticeTimerRef = useRef<number | null>(null);

  useEffect(() => {
    return () => {
      if (noticeTimerRef.current !== null) {
        window.clearTimeout(noticeTimerRef.current);
      }
    };
  }, []);

  function showNotice(message: string) {
    if (noticeTimerRef.current !== null) {
      window.clearTimeout(noticeTimerRef.current);
    }
    setNotice(message);
    noticeTimerRef.current = window.setTimeout(() => {
      setNotice(null);
      noticeTimerRef.current = null;
    }, 1800);
  }

  async function handleInsert() {
    dict.paste();
    showNotice(t.inserted);
  }

  async function handleUndo() {
    const undone = await dict.undo();
    showNotice(undone === null ? t.undoEmpty : t.undoDone);
  }

  const busy = dict.state === "processing" || dict.state === "committing";
  const listening = dict.state === "listening";
  const rms = dict.deviceLevel?.rms ?? 0;
  const levelDb = rms > 0 ? Math.max(-60, 20 * Math.log10(rms)) : -60;
  const levelPct = Math.min(100, Math.max(0, ((levelDb + 60) / 60) * 100));
  const vadPct = Math.min(100, Math.max(0, (dict.deviceLevel?.vadProb ?? 0) * 100));
  const speechDetected = vadPct >= 50;
  const levelLabel = levelDb <= -59.5 ? "−∞ dBFS" : `${Math.round(levelDb)} dBFS`;

  const hint = listening
    ? dict.mode === "hold"
      ? t.releaseToStop
      : t.stopDictation
    : dict.mode === "hold"
      ? t.holdHint
      : t.toggleHint;

  return (
    <div className="dictation-screen">
      <div className="dictation-hero">
        <MicButton
          state={dict.state}
          mode={dict.mode}
          disabled={busy}
          onHoldStart={dict.start}
          onHoldEnd={dict.stop}
          onToggle={dict.toggle}
        />
        <div className="dictation-meta">
          <StatusPill state={dict.state} strings={t} />
          {dict.engineName !== "" && <span className="engine-name">{dict.engineName}</span>}
        </div>
        <p className="hint-text">
          {listening && dict.partialText === "" ? t.speakNow : hint}
        </p>
      </div>

      {listening && (
        <div className={`card level-card${speechDetected ? " is-speaking" : ""}`}>
          <div className="level-header">
            <div className="level-title-group">
              <span className="level-kicker">{t.inputLevel}</span>
              <strong className="level-value" dir="ltr">{levelLabel}</strong>
            </div>
            <span className="level-status">
              <span className="level-status-dot" aria-hidden="true" />
              {speechDetected ? t.speechDetected : t.waitingForSpeech}
            </span>
          </div>

          <div
            className="level-track level-track-input"
            role="meter"
            aria-label={t.inputLevel}
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={Math.round(levelPct)}
          >
            <div className="level-fill" style={{ width: `${levelPct}%` }} />
          </div>

          <div className="vad-row">
            <span className="vad-label" dir="ltr">VAD</span>
            <div
              className="level-track level-track-vad"
              role="meter"
              aria-label="VAD"
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={Math.round(vadPct)}
            >
              <div className="vad-fill" style={{ width: `${vadPct}%` }} />
            </div>
            <span className="vad-value" dir="ltr">{Math.round(vadPct)}%</span>
          </div>
        </div>
      )}

      {dict.error !== null && (
        <div className="card error-card" role="alert">
          <span className="error-code" dir="ltr">
            {dict.error.code}
          </span>
          <span>{dict.error.message}</span>
          <button type="button" className="btn btn-ghost btn-small" onClick={dict.clearError}>
            ✕
          </button>
        </div>
      )}

      <div className="card transcript-card">
        <h2 className="card-title">
          {dict.finalText === "" && (listening || dict.partialText !== "") ? t.partialTranscript : t.finalTranscript}
        </h2>

        {dict.partialText !== "" && (
          <p className="partial-text">{dict.partialText}</p>
        )}

        {dict.finalText !== "" && (
          <>
            <textarea
              className="transcript-textarea"
              value={dict.finalText}
              onChange={(event) => dict.updateFinalText(event.currentTarget.value)}
              rows={4}
              placeholder={t.finalTranscript}
            />
            <p className="edit-hint">{t.editBeforeInsert}</p>
          </>
        )}

        {dict.finalText === "" && dict.partialText === "" && !listening && (
          <p className="empty-note">{t.pressToTalk}</p>
        )}
      </div>

      <div className="action-row">
        <button type="button" className="btn btn-primary" disabled={dict.finalText === ""} onClick={handleInsert}>
          {t.insertText}
        </button>
        <button type="button" className="btn" onClick={handleUndo}>
          {t.undo}
        </button>
        <button
          type="button"
          className="btn btn-danger"
          disabled={!busy && !listening && dict.finalText === "" && dict.partialText === ""}
          onClick={dict.cancel}
        >
          {t.cancel}
        </button>
      </div>

      {notice !== null && (
        <div className="toast" role="status">
          {notice}
        </div>
      )}
    </div>
  );
}
