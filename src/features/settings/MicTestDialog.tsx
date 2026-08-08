import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  cancelMicTest,
  closeMicTest,
  deleteMicTest,
  micTestPath,
  playMicTest,
  saveMicTest,
  startMicTest,
} from "../../lib/ipc";
import type { MicTestCountdown, MicTestFinished, MicTestLevel } from "../../lib/types";
import type { AtlasStudioStrings } from "../../i18n/strings";

interface MicTestDialogProps {
  strings: AtlasStudioStrings;
  onClose: () => void;
}

type Phase = "idle" | "countdown" | "recording" | "done" | "error";

/**
 * Five-second microphone test (TODO 66).
 *
 * The recording is a temporary file owned by the Rust side. This component must
 * call `closeMicTest` on unmount — that is what deletes the temp WAV when the
 * dialog closes without an explicit save.
 */
export default function MicTestDialog({ strings: t, onClose }: MicTestDialogProps) {
  const [phase, setPhase] = useState<Phase>("idle");
  const [countdown, setCountdown] = useState<number>(0);
  const [level, setLevel] = useState<MicTestLevel | null>(null);
  const [result, setResult] = useState<MicTestFinished | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [playing, setPlaying] = useState(false);
  const [hasRecording, setHasRecording] = useState(false);

  // Close-on-unmount must not depend on React state: the temp file has to go
  // even if the component is torn down mid-recording.
  useEffect(() => {
    return () => {
      void closeMicTest();
    };
  }, []);

  useEffect(() => {
    const offCountdown = listen<MicTestCountdown>("mic-test-countdown", (e) => {
      setCountdown(e.payload.remaining);
      setPhase(e.payload.remaining > 0 ? "countdown" : "recording");
    });
    const offLevel = listen<MicTestLevel>("mic-test-level", (e) => {
      setLevel(e.payload);
      setPhase("recording");
    });
    const offFinished = listen<MicTestFinished>("mic-test-finished", (e) => {
      const p = e.payload;
      if (p.error !== null) {
        setError(p.error);
        setPhase("error");
        setHasRecording(false);
        return;
      }
      setResult(p);
      setError(null);
      setPhase("done");
      setHasRecording(true);
    });
    return () => {
      void offCountdown.then((f) => f());
      void offLevel.then((f) => f());
      void offFinished.then((f) => f());
    };
  }, []);

  const record = useCallback(async () => {
    setError(null);
    setNotice(null);
    setResult(null);
    setLevel(null);
    setHasRecording(false);
    setPhase("countdown");
    try {
      await startMicTest();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
      setPhase("error");
    }
  }, []);

  async function play() {
    setPlaying(true);
    setError(null);
    setNotice(null);
    try {
      await playMicTest();
    } catch (e) {
      // A playback failure is shown, not swallowed: "no output device" is
      // exactly what the user needs to hear.
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setPlaying(false);
    }
  }

  async function save() {
    setError(null);
    try {
      // The destination is resolved in Rust: joining paths in the frontend is
      // how you get `C:\Users\<user>Music` and an access-denied error.
      const written = await saveMicTest();
      setNotice(`${t.micTestSaved} — ${written}`);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  }

  async function discard() {
    setError(null);
    setNotice(null);
    try {
      await deleteMicTest();
      // Re-read from Rust rather than trusting local state: the assertion the
      // acceptance test cares about is "no temporary WAV remains".
      const remaining = await micTestPath();
      setHasRecording(remaining !== null);
      setResult(null);
      setLevel(null);
      setPhase("idle");
      setNotice(t.micTestDeleted);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  }

  const busy = phase === "countdown" || phase === "recording";
  const peakLabel =
    result?.summary?.peakDbfs != null
      ? `${result.summary.peakDbfs.toFixed(1)} dBFS`
      : level?.peakDbfs != null
        ? `${level.peakDbfs.toFixed(1)} dBFS`
        : t.micTestSilent;
  // Clipping is only known once the sink finalises, so it comes from the summary.
  const clipped = result?.summary?.clippedSamples ?? 0;
  const meterPeak = level?.peak ?? result?.summary?.peak ?? 0;

  return (
    <div className="modal-backdrop" role="presentation">
      <div
        className="modal card"
        role="dialog"
        aria-modal="true"
        aria-label={t.micTestTitle}
      >
        <h2 className="card-title">{t.micTestTitle}</h2>
        <p className="model-meta">{t.micTestHint}</p>

        {phase === "countdown" && countdown > 0 && (
          <p className="mic-test-countdown" aria-live="assertive">
            {countdown}
          </p>
        )}

        {(phase === "recording" || phase === "done") && (
          <div className="mic-test-meter">
            <div className="level-track">
              <div
                className="level-fill"
                style={{ width: `${Math.min(100, Math.round(meterPeak * 100))}%` }}
              />
            </div>
            <p className="model-meta">
              <span>{t.micTestPeak}: </span>
              <span dir="ltr">{peakLabel}</span>
              {" · "}
              <span className={clipped > 0 ? "clip-warn" : undefined}>
                {clipped > 0 ? `${t.micTestClipping}: ${clipped}` : t.micTestNoClipping}
              </span>
            </p>
            {phase === "recording" && (
              <div className="level-track level-track-thin">
                <div
                  className="level-fill level-fill-progress"
                  style={{ width: `${Math.round((level?.progress ?? 0) * 100)}%` }}
                />
              </div>
            )}
          </div>
        )}

        {result?.fellBack === true && (
          <p className="toast inline-toast" role="status">
            {t.micTestFellBack}
            {result.device !== null && <span dir="auto"> ({result.device})</span>}
          </p>
        )}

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

        <div className="action-row">
          {!busy && (
            <button type="button" className="btn btn-primary" onClick={() => void record()}>
              {hasRecording ? t.micTestRecordAgain : t.micTestRecord}
            </button>
          )}
          {busy && (
            <button type="button" className="btn btn-danger" onClick={() => void cancelMicTest()}>
              {t.cancel}
            </button>
          )}
          {hasRecording && !busy && (
            <>
              <button
                type="button"
                className="btn btn-ghost"
                disabled={playing}
                onClick={() => void play()}
              >
                {playing ? t.micTestPlaying : t.micTestPlay}
              </button>
              <button type="button" className="btn btn-ghost" onClick={() => void save()}>
                {t.micTestSave}
              </button>
              <button type="button" className="btn btn-danger" onClick={() => void discard()}>
                {t.micTestDelete}
              </button>
            </>
          )}
          <button
            type="button"
            className="btn btn-ghost"
            onClick={() => {
              void closeMicTest();
              onClose();
            }}
          >
            {t.close}
          </button>
        </div>
      </div>
    </div>
  );
}
