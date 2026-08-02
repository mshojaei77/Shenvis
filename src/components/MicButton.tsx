import { useRef } from "react";
import type { DictationMode, DictationState } from "../lib/types";

interface MicButtonProps {
  state: DictationState;
  mode: DictationMode;
  disabled?: boolean;
  onHoldStart: () => void;
  onHoldEnd: () => void;
  onToggle: () => void;
}

/**
 * Big circular mic button.
 * - hold mode: press-and-hold to talk (mouse + touch)
 * - toggle mode: click to start/stop
 */
export default function MicButton({
  state,
  mode,
  disabled = false,
  onHoldStart,
  onHoldEnd,
  onToggle,
}: MicButtonProps) {
  const pressedRef = useRef(false);

  const visual =
    state === "listening" ? "listening" : state === "processing" ? "processing" : state === "committing" ? "committing" : "idle";

  function handleMouseDown() {
    if (disabled || mode !== "hold") return;
    if (pressedRef.current) return;
    pressedRef.current = true;
    onHoldStart();
  }

  function handleMouseUp() {
    if (mode !== "hold") return;
    if (!pressedRef.current) return;
    pressedRef.current = false;
    onHoldEnd();
  }

  function handleTouchStart(event: React.TouchEvent) {
    if (mode !== "hold") return;
    event.preventDefault();
    if (pressedRef.current) return;
    pressedRef.current = true;
    onHoldStart();
  }

  function handleTouchEnd(event: React.TouchEvent) {
    if (mode !== "hold") return;
    event.preventDefault();
    if (!pressedRef.current) return;
    pressedRef.current = false;
    onHoldEnd();
  }

  function handleClick() {
    if (disabled || mode !== "toggle") return;
    onToggle();
  }

  return (
    <button
      type="button"
      className={`mic-button mic-${visual}`}
      disabled={disabled}
      aria-label={mode === "hold" ? "Hold to talk" : "Toggle dictation"}
      aria-pressed={state === "listening"}
      onMouseDown={handleMouseDown}
      onMouseUp={handleMouseUp}
      onMouseLeave={handleMouseUp}
      onTouchStart={handleTouchStart}
      onTouchEnd={handleTouchEnd}
      onClick={handleClick}
    >
      <svg viewBox="0 0 24 24" width="44" height="44" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
        <rect x="9" y="2" width="6" height="12" rx="3" />
        <path d="M5 10a7 7 0 0 0 14 0" />
        <path d="M12 17v4" />
        <path d="M8 21h8" />
      </svg>
    </button>
  );
}
