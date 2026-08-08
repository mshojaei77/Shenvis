import type { DictationState } from "../lib/types";
import type { AtlasStudioStrings } from "../i18n/strings";

const STATE_LABEL_KEY: Record<DictationState, keyof AtlasStudioStrings> = {
  idle: "stateIdle",
  listening: "stateListening",
  processing: "stateProcessing",
  committing: "stateCommitting",
};

interface StatusPillProps {
  state: DictationState;
  strings: AtlasStudioStrings;
}

export default function StatusPill({ state, strings }: StatusPillProps) {
  const label = strings[STATE_LABEL_KEY[state]];
  return (
    <span className={`pill pill-${state}`} role="status">
      <span className="pill-dot" aria-hidden="true" />
      {label}
    </span>
  );
}
