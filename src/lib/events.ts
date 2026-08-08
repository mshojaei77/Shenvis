/**
 * Typed event layer: subscribes to all six backend events and exposes a
 * lightweight, capped event-log accumulator for the Diagnostics screen.
 */
import { useEffect, useLayoutEffect, useRef } from "react";
import { isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { UnlistenFn } from "@tauri-apps/api/event";
import type {
  DeviceLevelPayload,
  DictationStateChangedPayload,
  FinalTranscriptPayload,
  HistoryChangedPayload,
  PartialTranscriptPayload,
  ShenvisErrorPayload,
} from "./types";

export const EVENT_NAMES = {
  stateChanged: "dictation-state-changed",
  partial: "partial-transcript",
  final: "final-transcript",
  error: "error",
  historyChanged: "history-changed",
  deviceLevel: "device-level",
} as const;

/** Discriminated union of every event the backend can emit. */
export type ShenvisEvent =
  | { type: "state"; payload: DictationStateChangedPayload }
  | { type: "partial"; payload: PartialTranscriptPayload }
  | { type: "final"; payload: FinalTranscriptPayload }
  | { type: "error"; payload: ShenvisErrorPayload }
  | { type: "history"; payload: HistoryChangedPayload }
  | { type: "device"; payload: DeviceLevelPayload };

export type ShenvisEventHandler = (event: ShenvisEvent) => void;

/** Event-log entry kinds shown in the Diagnostics screen. */
export type ShenvisLogKind = "partial" | "final" | "error" | "state";

export interface ShenvisLogEntry {
  id: number;
  ts: number;
  kind: ShenvisLogKind;
  text: string;
}

/**
 * Subscribes to all six backend events and forwards them to `onEvent`.
 * The callback is kept in a ref, so re-renders do not re-subscribe.
 * Outside a Tauri runtime this is a no-op.
 */
export function useShenvisEvents(onEvent: ShenvisEventHandler): void {
  const onEventRef = useRef<ShenvisEventHandler>(onEvent);

  useLayoutEffect(() => {
    onEventRef.current = onEvent;
  }, [onEvent]);

  useEffect(() => {
    if (!isTauri()) {
      return;
    }
    let cancelled = false;
    const unlisteners: UnlistenFn[] = [];

    const handlers: ReadonlyArray<readonly [string, (payload: unknown) => void]> = [
      [EVENT_NAMES.stateChanged, (payload) => onEventRef.current({ type: "state", payload: payload as DictationStateChangedPayload })],
      [EVENT_NAMES.partial, (payload) => onEventRef.current({ type: "partial", payload: payload as PartialTranscriptPayload })],
      [EVENT_NAMES.final, (payload) => onEventRef.current({ type: "final", payload: payload as FinalTranscriptPayload })],
      [EVENT_NAMES.error, (payload) => onEventRef.current({ type: "error", payload: payload as ShenvisErrorPayload })],
      [EVENT_NAMES.historyChanged, (payload) => onEventRef.current({ type: "history", payload: payload as HistoryChangedPayload })],
      [EVENT_NAMES.deviceLevel, (payload) => onEventRef.current({ type: "device", payload: payload as DeviceLevelPayload })],
    ];

    void Promise.all(
      handlers.map(([name, handle]) => listen<unknown>(name, (event) => handle(event.payload))),
    ).then((fns) => {
      if (cancelled) {
        fns.forEach((fn) => fn());
        return;
      }
      unlisteners.push(...fns);
    });

    return () => {
      cancelled = true;
      unlisteners.forEach((fn) => fn());
    };
  }, []);
}

/**
 * Pure accumulator: appends an entry to an event-log array, capping the length
 * at `max` (default 100). Returns a new array.
 */
export function appendLogEntry(
  entries: readonly ShenvisLogEntry[],
  kind: ShenvisLogKind,
  text: string,
  max = 100,
): ShenvisLogEntry[] {
  const last = entries.length > 0 ? entries[entries.length - 1] : undefined;
  const id = last === undefined ? 1 : last.id + 1;
  const entry: ShenvisLogEntry = { id, ts: Date.now(), kind, text };
  const next = [...entries, entry];
  return next.length > max ? next.slice(next.length - max) : next;
}

/** Formats a timestamp as HH:MM:SS for the event log. */
export function formatLogTime(ts: number): string {
  const d = new Date(ts);
  const pad = (n: number): string => String(n).padStart(2, "0");
  return `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
}
