import type { AtlasStudioLogEntry } from "../lib/events";
import { formatLogTime } from "../lib/events";
import type { AtlasStudioStrings } from "../i18n/strings";

interface EventLogProps {
  entries: readonly AtlasStudioLogEntry[];
  strings: AtlasStudioStrings;
}

const KIND_LABEL: Record<AtlasStudioLogEntry["kind"], string> = {
  partial: "partial",
  final: "final",
  error: "error",
  state: "state",
};

export default function EventLog({ entries, strings }: EventLogProps) {
  if (entries.length === 0) {
    return <p className="empty-note">{strings.noEvents}</p>;
  }

  return (
    <div className="event-log" role="log" aria-live="polite">
      {entries.map((entry) => (
        <div className="event-row" key={entry.id}>
          <span className="event-time" dir="ltr">
            {formatLogTime(entry.ts)}
          </span>
          <span className={`event-kind event-kind-${entry.kind}`}>{KIND_LABEL[entry.kind]}</span>
          <span className="event-text">{entry.text}</span>
        </div>
      ))}
    </div>
  );
}
