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
  const levelPct = dict.deviceLevel === null ? 0 : Math.min(100, Math.max(0, dict.deviceLevel.rms * 100));
  const vadPct = dict.deviceLevel === null ? 0 : Math.min(100, Math.max(0, dict.deviceLevel.vadProb * 100));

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
        <div className="card level-card">
          <div className="level-labels">
            <span>{t.inputLevel}</span>
            <span dir="ltr">VAD {Math.round(vadPct)}%</span>
          </div>
          <div className="level-track">
            <div className="level-fill" style={{ width: `${levelPct}%` }} />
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
