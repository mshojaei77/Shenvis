import { useCallback, useEffect, useState } from "react";
import { clearHistory, getHistory } from "../../lib/ipc";
import { useAtlasStudioEvents } from "../../lib/events";
import type { TranscriptRecord } from "../../lib/types";
import type { AtlasStudioStrings } from "../../i18n/strings";

interface HistoryScreenProps {
  strings: AtlasStudioStrings;
}

function formatTimestamp(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) {
    return iso;
  }
  return date.toLocaleString();
}

export default function HistoryScreen({ strings: t }: HistoryScreenProps) {
  const [records, setRecords] = useState<TranscriptRecord[] | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      const list = await getHistory(100);
      setRecords(list);
      setLoadError(null);
    } catch {
      setLoadError("failed");
    }
  }, []);

  useEffect(() => {
    let cancelled = false;
    void getHistory(100)
      .then((list) => {
        if (cancelled) return;
        setRecords(list);
        setLoadError(null);
      })
      .catch(() => {
        if (!cancelled) setLoadError("failed");
      });
    return () => {
      cancelled = true;
    };
  }, []);

  useAtlasStudioEvents(
    useCallback((event) => {
      if (event.type === "history") {
        void load();
      }
    }, [load]),
  );

  async function handleClear() {
    await clearHistory();
    setRecords([]);
  }

  return (
    <div className="history-screen">
      <div className="screen-header">
        <h1 className="screen-title">{t.historyTitle}</h1>
        <button
          type="button"
          className="btn btn-danger"
          disabled={records === null || records.length === 0}
          onClick={handleClear}
        >
          {t.clearHistory}
        </button>
      </div>

      {loadError !== null && <p className="error-text">{loadError}</p>}

      {records !== null && records.length === 0 && <p className="empty-note">{t.emptyHistory}</p>}

      <div className="history-list">
        {records?.map((record) => (
          <div className="card history-item" key={record.id}>
            <div className="history-item-top">
              <span className="history-time" dir="ltr">
                {formatTimestamp(record.createdAt)}
              </span>
              {record.inserted && <span className="badge badge-ok">{t.insertedBadge}</span>}
            </div>
            <p className="history-normalized">{record.normalizedText}</p>
            {record.rawText !== record.normalizedText && (
              <p className="history-raw" dir="auto">
                {record.rawText}
              </p>
            )}
          </div>
        ))}
      </div>
    </div>
  );
}
