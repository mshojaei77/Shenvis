import { useCallback, useEffect, useRef, useState } from "react";
import {
  cancelDictation,
  getAppStatus,
  startDictation,
  stopDictation,
  undoLastDictation,
} from "../../lib/ipc";
import { useAtlasStudioEvents } from "../../lib/events";
import type { DictationMode, DictationState } from "../../lib/types";

export interface DeviceLevel {
  rms: number;
}

export function appendTranscript(previous: string, next: string): string {
  const left = previous.trim();
  const right = next.trim();
  if (left === "") {
    return right;
  }
  if (right === "") {
    return left;
  }
  return `${left} ${right}`;
}

export interface DictationError {
  code: string;
  message: string;
}

/**
 * Central dictation state + actions for the main screen.
 * Subscribes to all backend events and keeps UI state in sync.
 */
export function useDictation() {
  const [state, setState] = useState<DictationState>("idle");
  const [mode, setMode] = useState<DictationMode>("toggle");
  const [engineName, setEngineName] = useState<string>("");
  const [partialText, setPartialText] = useState<string>("");
  const [finalText, setFinalText] = useState<string>("");
  const [deviceLevel, setDeviceLevel] = useState<DeviceLevel | null>(null);
  const [error, setError] = useState<DictationError | null>(null);
  const [insertedAt, setInsertedAt] = useState<number | null>(null);
  const committedTextRef = useRef("");

  useEffect(() => {
    void getAppStatus().then((status) => {
      setState(status.engineState);
      setMode(status.mode);
      setEngineName(status.engineName);
    });
  }, []);

  useAtlasStudioEvents(
    useCallback((event) => {
      switch (event.type) {
        case "state":
          setState(event.payload.state);
          setMode(event.payload.mode);
          setEngineName(event.payload.engineName);
          if (event.payload.state !== "listening") {
            setDeviceLevel(null);
          }
          break;
        case "partial":
          setPartialText(event.payload.text);
          break;
        case "final":
          committedTextRef.current = appendTranscript(
            committedTextRef.current,
            event.payload.normalizedText,
          );
          setPartialText("");
          setFinalText(committedTextRef.current);
          break;
        case "error":
          setError({ code: event.payload.code, message: event.payload.message });
          break;
        case "history":
          break;
        case "device":
          setDeviceLevel(event.payload);
          break;
      }
    }, []),
  );

  const start = useCallback(() => {
    setError(null);
    committedTextRef.current = "";
    setPartialText("");
    setFinalText("");
    setInsertedAt(null);
    void startDictation(mode);
  }, [mode]);

  const stop = useCallback(() => {
    void stopDictation();
  }, []);

  const cancel = useCallback(() => {
    committedTextRef.current = "";
    setPartialText("");
    setFinalText("");
    setError(null);
    void cancelDictation();
  }, []);

  const toggle = useCallback(() => {
    if (state === "idle") {
      start();
    } else {
      stop();
    }
  }, [state, start, stop]);

  const undo = useCallback(async (): Promise<string | null> => {
    try {
      return await undoLastDictation();
    } catch {
      return null;
    }
  }, []);

  /** Local no-op for this slice: the real paste action lives in the backend. */
  const paste = useCallback(() => {
    committedTextRef.current = "";
    setFinalText("");
    setInsertedAt(Date.now());
  }, []);

  const updateFinalText = useCallback((text: string) => {
    setFinalText(text);
  }, []);

  const clearError = useCallback(() => {
    setError(null);
  }, []);

  return {
    state,
    mode,
    engineName,
    partialText,
    finalText,
    deviceLevel,
    error,
    insertedAt,
    start,
    stop,
    cancel,
    toggle,
    undo,
    paste,
    updateFinalText,
    clearError,
  };
}
