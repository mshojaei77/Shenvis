//! SQLite-backed dictation history (TODO 165+).
//!
//! `raw_text` is stored once and never updated — TODO 126 acceptance:
//! "inspect history JSON and verify `raw_text` never changes after creation".
//! The API exposes no update path for raw text.

use chrono::Utc;
use rusqlite::{params, Connection};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptRecord {
    pub id: i64,
    pub raw_text: String,
    pub normalized_text: String,
    pub inserted: bool,
    pub created_at: String,
}

#[derive(Debug, thiserror::Error)]
pub enum HistoryError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("io error: {0}")]
    Io(String),
}

pub struct HistoryStore {
    conn: Connection,
}

impl HistoryStore {
    pub fn open(path: &std::path::Path) -> Result<Self, HistoryError> {
        // The parent directory may not exist on first run (e.g. a fresh
        // %APPDATA%/vox). rusqlite cannot create it implicitly.
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| HistoryError::Io(e.to_string()))?;
        }
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS transcripts (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                raw_text TEXT NOT NULL,
                normalized_text TEXT NOT NULL,
                inserted INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL
            );",
        )?;
        Ok(Self { conn })
    }

    /// Insert a finished dictation. `raw_text` is write-once by design.
    pub fn insert(
        &mut self,
        raw_text: &str,
        normalized_text: &str,
        inserted: bool,
    ) -> Result<TranscriptRecord, HistoryError> {
        let created_at = Utc::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO transcripts (raw_text, normalized_text, inserted, created_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![raw_text, normalized_text, inserted as i64, created_at],
        )?;
        let id = self.conn.last_insert_rowid();
        Ok(TranscriptRecord {
            id,
            raw_text: raw_text.to_string(),
            normalized_text: normalized_text.to_string(),
            inserted,
            created_at,
        })
    }

    pub fn list(&self, limit: usize) -> Result<Vec<TranscriptRecord>, HistoryError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, raw_text, normalized_text, inserted, created_at
                      FROM transcripts ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            Ok(TranscriptRecord {
                id: row.get(0)?,
                raw_text: row.get(1)?,
                normalized_text: row.get(2)?,
                inserted: row.get::<_, i64>(3)? != 0,
                created_at: row.get(4)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn count(&self) -> Result<usize, HistoryError> {
        Ok(self
            .conn
            .query_row("SELECT COUNT(*) FROM transcripts", [], |r| r.get(0))?)
    }

    pub fn clear(&mut self) -> Result<(), HistoryError> {
        self.conn.execute("DELETE FROM transcripts", [])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store() -> (tempfile::TempDir, HistoryStore) {
        let dir = tempfile::tempdir().unwrap();
        let store = HistoryStore::open(&dir.path().join("test.db")).unwrap();
        (dir, store)
    }

    #[test]
    fn insert_list_clear_roundtrip() {
        let (_dir, mut store) = temp_store();
        store.insert("سلام دنیا", "سلام دنیا.", true).unwrap();
        store.insert("hello", "hello.", false).unwrap();

        let all = store.list(10).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].raw_text, "hello"); // newest first
        assert_eq!(store.count().unwrap(), 2);

        store.clear().unwrap();
        assert_eq!(store.count().unwrap(), 0);
    }

    #[test]
    fn raw_text_never_changes() {
        let (_dir, mut store) = temp_store();
        let rec = store.insert("می‌روم", "می‌روم.", true).unwrap();
        let reloaded = store.list(1).unwrap();
        assert_eq!(reloaded[0].raw_text, rec.raw_text);
        // No update API exists for raw_text; the only write path is insert.
        let before = store.list(1).unwrap();
        store.insert("چیز دیگر", "چیز دیگر.", false).unwrap();
        let after = store.list(2).unwrap();
        let old = after.iter().find(|r| r.id == before[0].id).unwrap();
        assert_eq!(old.raw_text, before[0].raw_text);
    }

    #[test]
    fn limit_respected() {
        let (_dir, mut store) = temp_store();
        for i in 0..5 {
            store
                .insert(&format!("t{i}"), &format!("t{i}."), false)
                .unwrap();
        }
        assert_eq!(store.list(3).unwrap().len(), 3);
    }
}
