//! Persisted application settings (F-UI-045), SQLite-backed.
//!
//! One versioned document in the **same database** the CLI and desktop already
//! share, so both read identical settings and get transactional writes and
//! migrations for free. No JSON file, no second store.
//!
//! ```text
//! settings(id=1, version INTEGER, document TEXT)   -- single-row document
//! settings_backup(...)                             -- last known-good
//! ```
//!
//! ## Failure behaviour
//!
//! | situation                | outcome                                        |
//! |--------------------------|------------------------------------------------|
//! | database missing         | defaults, nothing written until first save     |
//! | row missing              | defaults                                       |
//! | older `version`          | migrated forward, then rewritten               |
//! | newer `version`          | read as far as serde allows; unknown keys kept |
//! | corrupt / invalid values | last known-good, else defaults, plus a warning |
//! | write fails              | `Err`; database and caller's state untouched   |
//!
//! Every load returns a [`LoadedSettings`] carrying both the settings and the
//! issues found, so the caller can surface an actionable warning instead of
//! silently starting with something the user did not choose.

use atlasstudio_core::settings::{AppSettings, SettingsIssue, SETTINGS_VERSION};
use rusqlite::{params, Connection, OptionalExtension};

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("io error: {0}")]
    Io(String),
    #[error("serialisation error: {0}")]
    Serde(String),
    #[error("settings rejected: {}", format_issues(.0))]
    Invalid(Vec<SettingsIssue>),
}

fn format_issues(issues: &[SettingsIssue]) -> String {
    issues
        .iter()
        .map(|i| format!("{}: {}", i.field, i.message))
        .collect::<Vec<_>>()
        .join("; ")
}

/// Where a loaded document came from — the honest provenance of what the app is
/// about to run with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsOrigin {
    /// No database or no row yet.
    Defaults,
    /// Read at the current version.
    Stored,
    /// Read at an older version and migrated forward.
    Migrated { from: u32 },
    /// Stored document was unusable; recovered from the backup row.
    RecoveredFromBackup,
    /// Stored document was unusable and no backup existed.
    RecoveredToDefaults,
}

#[derive(Debug, Clone)]
pub struct LoadedSettings {
    pub settings: AppSettings,
    pub origin: SettingsOrigin,
    /// Non-fatal problems worth showing the user.
    pub issues: Vec<SettingsIssue>,
}

impl LoadedSettings {
    /// A single user-facing warning line, or `None` when everything was clean.
    pub fn warning(&self) -> Option<String> {
        match self.origin {
            SettingsOrigin::Defaults | SettingsOrigin::Stored if self.issues.is_empty() => None,
            SettingsOrigin::Migrated { from } if self.issues.is_empty() => {
                Some(format!("settings migrated from version {from}"))
            }
            SettingsOrigin::RecoveredFromBackup => Some(format!(
                "settings file was unreadable; restored the last valid settings ({})",
                format_issues(&self.issues)
            )),
            SettingsOrigin::RecoveredToDefaults => Some(format!(
                "settings file was unreadable and no backup existed; reverted to defaults ({})",
                format_issues(&self.issues)
            )),
            _ => Some(format_issues(&self.issues)),
        }
    }
}

pub struct SettingsStore {
    conn: Connection,
}

impl SettingsStore {
    /// Open (creating if needed) the settings tables in `path`.
    pub fn open(path: &std::path::Path) -> Result<Self, SettingsError> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| SettingsError::Io(e.to_string()))?;
            }
        }
        let conn = Connection::open(path)?;
        Self::from_connection(conn)
    }

    /// In-memory store, for tests.
    pub fn open_in_memory() -> Result<Self, SettingsError> {
        Self::from_connection(Connection::open_in_memory()?)
    }

    fn from_connection(conn: Connection) -> Result<Self, SettingsError> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS settings (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                version INTEGER NOT NULL,
                document TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS settings_backup (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                version INTEGER NOT NULL,
                document TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );",
        )?;
        Ok(Self { conn })
    }

    /// Load settings, repairing or recovering as needed. Never fails on bad data.
    pub fn load(&self) -> Result<LoadedSettings, SettingsError> {
        let row: Option<(u32, String)> = self
            .conn
            .query_row(
                "SELECT version, document FROM settings WHERE id = 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;

        let Some((version, document)) = row else {
            return Ok(LoadedSettings {
                settings: AppSettings::default(),
                origin: SettingsOrigin::Defaults,
                issues: Vec::new(),
            });
        };

        match decode(version, &document) {
            Ok(decoded) => Ok(LoadedSettings {
                settings: decoded.settings,
                origin: match decoded.migrated_from {
                    Some(from) => SettingsOrigin::Migrated { from },
                    None => SettingsOrigin::Stored,
                },
                issues: decoded.issues,
            }),
            Err(mut issues) => {
                // The stored document is unusable. Try the last known-good row
                // before falling back to defaults — the user's configuration is
                // worth more than a clean slate.
                let backup: Option<(u32, String)> = self
                    .conn
                    .query_row(
                        "SELECT version, document FROM settings_backup WHERE id = 1",
                        [],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()?;

                if let Some((bver, bdoc)) = backup {
                    if let Ok(decoded) = decode(bver, &bdoc) {
                        if decoded.issues.is_empty() {
                            return Ok(LoadedSettings {
                                settings: decoded.settings,
                                origin: SettingsOrigin::RecoveredFromBackup,
                                issues: issues.clone(),
                            });
                        }
                    }
                    issues.push(SettingsIssue::new(
                        "settingsBackup",
                        "backup settings were also unreadable",
                    ));
                }

                Ok(LoadedSettings {
                    settings: AppSettings::default(),
                    origin: SettingsOrigin::RecoveredToDefaults,
                    issues,
                })
            }
        }
    }

    /// Persist a successfully loaded migration so it is only reported once.
    ///
    /// Loading remains read-only for callers that need to inspect settings, while
    /// startup callers can explicitly commit the migrated document after they
    /// have accepted the loaded values.
    pub fn persist_migration(&mut self, loaded: &LoadedSettings) -> Result<(), SettingsError> {
        if matches!(loaded.origin, SettingsOrigin::Migrated { .. }) {
            self.save(&loaded.settings)?;
        }
        Ok(())
    }

    /// Validate then commit in one transaction.
    ///
    /// Validation runs **before** the transaction opens, so a rejected document
    /// touches neither the current row nor the backup. The previous row is
    /// copied to `settings_backup` inside the same transaction, so the backup can
    /// never be a half-written state.
    pub fn save(&mut self, settings: &AppSettings) -> Result<(), SettingsError> {
        settings.validate().map_err(SettingsError::Invalid)?;
        let document =
            serde_json::to_string(settings).map_err(|e| SettingsError::Serde(e.to_string()))?;
        let now = chrono::Utc::now().to_rfc3339();

        let tx = self.conn.transaction()?;
        // Preserve the row being replaced as the recovery point.
        tx.execute(
            "INSERT INTO settings_backup (id, version, document, updated_at)
             SELECT 1, version, document, updated_at FROM settings WHERE id = 1
             ON CONFLICT(id) DO UPDATE SET
                version = excluded.version,
                document = excluded.document,
                updated_at = excluded.updated_at",
            [],
        )?;
        tx.execute(
            "INSERT INTO settings (id, version, document, updated_at)
             VALUES (1, ?1, ?2, ?3)
             ON CONFLICT(id) DO UPDATE SET
                version = excluded.version,
                document = excluded.document,
                updated_at = excluded.updated_at",
            params![SETTINGS_VERSION, document, now],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Stored schema version, if a row exists.
    pub fn stored_version(&self) -> Result<Option<u32>, SettingsError> {
        Ok(self
            .conn
            .query_row("SELECT version FROM settings WHERE id = 1", [], |r| {
                r.get(0)
            })
            .optional()?)
    }

    /// Write a raw document at a given version. Test/migration helper: it
    /// deliberately skips validation so older and corrupt states can be staged.
    pub fn write_raw(&mut self, version: u32, document: &str) -> Result<(), SettingsError> {
        let now = chrono::Utc::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO settings (id, version, document, updated_at)
             VALUES (1, ?1, ?2, ?3)
             ON CONFLICT(id) DO UPDATE SET
                version = excluded.version,
                document = excluded.document,
                updated_at = excluded.updated_at",
            params![version, document, now],
        )?;
        Ok(())
    }

    /// Raw stored document, for assertions about what actually hit the disk.
    pub fn raw_document(&self) -> Result<Option<String>, SettingsError> {
        Ok(self
            .conn
            .query_row("SELECT document FROM settings WHERE id = 1", [], |r| {
                r.get(0)
            })
            .optional()?)
    }

    /// Make the next `save` fail, by renaming the table out from under it.
    ///
    /// Test-only. Renaming is used rather than filesystem permissions because
    /// read-only flags on Windows do not reliably block an already-open SQLite
    /// handle, which would make the test pass for the wrong reason.
    #[doc(hidden)]
    pub fn force_write_failure_for_tests(&mut self) {
        let _ = self
            .conn
            .execute_batch("ALTER TABLE settings RENAME TO settings_hidden_for_test;");
    }

    /// Undo [`Self::force_write_failure_for_tests`].
    #[doc(hidden)]
    pub fn restore_after_write_failure_for_tests(&mut self) {
        let _ = self
            .conn
            .execute_batch("ALTER TABLE settings_hidden_for_test RENAME TO settings;");
    }
}

/// A successfully decoded document, possibly with individually-repaired fields.
struct Decoded {
    settings: AppSettings,
    /// Version this was migrated from, when migration happened.
    migrated_from: Option<u32>,
    /// Fields that were unusable and fell back to their defaults. Non-empty here
    /// means "usable but degraded" — the document is *not* discarded.
    issues: Vec<SettingsIssue>,
}

/// Decode a stored document, migrating forward when needed.
///
/// `Err` means the document is structurally unusable (not JSON, not an object, no
/// migration path) and the caller should recover from the backup. A bad *field*
/// is not a reason to discard the whole document, so those come back as `Ok`
/// with `issues` populated — that distinction is what makes "unknown enum value
/// falls back safely" behave differently from "corrupt file".
fn decode(version: u32, document: &str) -> Result<Decoded, Vec<SettingsIssue>> {
    let value: serde_json::Value = serde_json::from_str(document).map_err(|e| {
        vec![SettingsIssue::new(
            "document",
            format!("not valid JSON: {e}"),
        )]
    })?;

    let (value, migrated_from) = if version < SETTINGS_VERSION {
        (migrate(version, value)?, Some(version))
    } else {
        (value, None)
    };

    let (settings, issues) = deserialise_with_field_recovery(value);
    // An unrecoverable document reports on the `document` field; anything else is
    // a per-field fallback the app can run with.
    if issues.iter().any(|i| i.field == "document") {
        return Err(issues);
    }
    Ok(Decoded {
        settings,
        migrated_from,
        issues,
    })
}

/// Bring an older document up to [`SETTINGS_VERSION`].
///
/// v1 → v2: added `inputDevice` (null) and `gain` (neutral).
/// v2 → v3: added the balanced endpoint preset IDs.
pub fn migrate(
    from: u32,
    mut value: serde_json::Value,
) -> Result<serde_json::Value, Vec<SettingsIssue>> {
    if from > SETTINGS_VERSION {
        // Written by a newer build. Migration cannot invent a downgrade path;
        // the caller reads what serde can and preserves the rest via `unknown`.
        return Err(vec![SettingsIssue::new(
            "version",
            format!("document version {from} is newer than supported {SETTINGS_VERSION}"),
        )]);
    }
    let mut version = from;
    while version < SETTINGS_VERSION {
        match version {
            0 | 1 => {
                if let Some(obj) = value.as_object_mut() {
                    obj.entry("inputDevice").or_insert(serde_json::Value::Null);
                    obj.entry("gain")
                        .or_insert(serde_json::json!({ "mode": "neutral" }));
                }
                version = 2;
            }
            2 => {
                if let Some(obj) = value.as_object_mut() {
                    obj.entry("detectionPreset")
                        .or_insert(serde_json::json!("balanced"));
                    obj.entry("pausePreset")
                        .or_insert(serde_json::json!("balanced"));
                }
                version = 3;
            }
            other => {
                // Unreachable today: every version below SETTINGS_VERSION has an
                // arm. Kept so adding version 3 without a migration arm fails
                // loudly here instead of looping forever.
                return Err(vec![SettingsIssue::new(
                    "version",
                    format!("no migration path from version {other}"),
                )]);
            }
        }
    }
    Ok(value)
}

/// A field name paired with a predicate that accepts its valid JSON shapes.
type FieldProbe = (&'static str, fn(&serde_json::Value) -> bool);

/// Deserialise, replacing individually-bad fields with their defaults.
///
/// serde is all-or-nothing per document, so each field is decoded on its own and
/// a failure degrades just that field. This is what makes "unknown enum value
/// falls back safely" true rather than aspirational.
fn deserialise_with_field_recovery(value: serde_json::Value) -> (AppSettings, Vec<SettingsIssue>) {
    // Fast path: a fully valid document.
    if let Ok(settings) = serde_json::from_value::<AppSettings>(value.clone()) {
        return (settings, Vec::new());
    }

    let mut issues = Vec::new();
    let Some(obj) = value.as_object() else {
        issues.push(SettingsIssue::new("document", "not a JSON object"));
        return (AppSettings::default(), issues);
    };

    // Rebuild by dropping only the fields that fail to decode, then letting
    // serde's own defaults fill the holes.
    let mut repaired = obj.clone();
    let probes: &[FieldProbe] = &[
        ("theme", |v| {
            serde_json::from_value::<atlasstudio_core::settings::Theme>(v.clone()).is_ok()
        }),
        ("language", |v| {
            serde_json::from_value::<atlasstudio_core::settings::Language>(v.clone()).is_ok()
        }),
        ("zwnjPolicy", |v| {
            serde_json::from_value::<atlasstudio_core::settings::ZwnjPolicy>(v.clone()).is_ok()
        }),
        ("gain", |v| {
            serde_json::from_value::<atlasstudio_core::settings::GainSetting>(v.clone()).is_ok()
        }),
        ("fillerRemoval", |v| v.is_boolean()),
        ("repeatedWordCleanup", |v| v.is_boolean()),
        ("autoPunctuation", |v| v.is_boolean()),
        ("pushToTalkHotkey", |v| v.is_string()),
        ("toggleHotkey", |v| v.is_string()),
        ("snippets", |v| v.is_object()),
        ("inputDevice", |v| v.is_string() || v.is_null()),
        ("detectionPreset", |v| {
            serde_json::from_value::<atlasstudio_core::settings::DetectionPreset>(v.clone()).is_ok()
        }),
        ("pausePreset", |v| {
            serde_json::from_value::<atlasstudio_core::settings::PausePreset>(v.clone()).is_ok()
        }),
        ("dictationVadEnabled", |v| v.is_boolean()),
    ];

    for (field, ok) in probes {
        if let Some(v) = repaired.get(*field) {
            if !ok(v) {
                issues.push(SettingsIssue::new(
                    *field,
                    format!("unsupported value {v}; using the default"),
                ));
                repaired.remove(*field);
            }
        }
    }

    // These have no serde default, so removing them would fail the whole
    // decode; reinstate them explicitly.
    let defaults = serde_json::to_value(AppSettings::default()).unwrap();
    for field in [
        "theme",
        "language",
        "zwnjPolicy",
        "fillerRemoval",
        "repeatedWordCleanup",
        "autoPunctuation",
        "snippets",
        "pushToTalkHotkey",
        "toggleHotkey",
    ] {
        if !repaired.contains_key(field) {
            repaired.insert(field.to_string(), defaults[field].clone());
        }
    }

    match serde_json::from_value::<AppSettings>(serde_json::Value::Object(repaired)) {
        Ok(settings) => (settings, issues),
        Err(e) => {
            issues.push(SettingsIssue::new(
                "document",
                format!("unrecoverable: {e}"),
            ));
            (AppSettings::default(), issues)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use atlasstudio_core::settings::{GainSetting, Language, Theme};

    fn store() -> SettingsStore {
        SettingsStore::open_in_memory().unwrap()
    }

    #[test]
    fn a_fresh_database_yields_defaults_and_writes_nothing() {
        let s = store();
        let loaded = s.load().unwrap();
        assert_eq!(loaded.origin, SettingsOrigin::Defaults);
        assert_eq!(loaded.settings, AppSettings::default());
        assert!(loaded.warning().is_none());
        // Loading must not create a row.
        assert_eq!(s.stored_version().unwrap(), None);
    }

    #[test]
    fn saved_settings_round_trip_at_the_current_version() {
        let mut s = store();
        let want = AppSettings {
            theme: Theme::Light,
            language: Language::En,
            input_device: Some("Microphone Array".into()),
            gain: GainSetting::Manual(2.0),
            ..Default::default()
        };
        s.save(&want).unwrap();

        let loaded = s.load().unwrap();
        assert_eq!(loaded.origin, SettingsOrigin::Stored);
        assert_eq!(loaded.settings, want);
        assert_eq!(s.stored_version().unwrap(), Some(SETTINGS_VERSION));
    }

    #[test]
    fn an_invalid_document_is_rejected_and_changes_nothing() {
        let mut s = store();
        let good = AppSettings::default();
        s.save(&good).unwrap();
        let before = s.raw_document().unwrap().unwrap();

        let mut bad = good.clone();
        bad.push_to_talk_hotkey = "Ctrl+".into(); // malformed
        let err = s.save(&bad).unwrap_err();
        assert!(matches!(err, SettingsError::Invalid(_)), "{err}");

        // Neither the row nor the loaded value moved.
        assert_eq!(s.raw_document().unwrap().unwrap(), before);
        assert_eq!(s.load().unwrap().settings, good);
    }

    #[test]
    fn an_invalid_shortcut_does_not_overwrite_the_previous_one() {
        let mut s = store();
        let first = AppSettings {
            push_to_talk_hotkey: "Ctrl+Alt+D".into(),
            ..Default::default()
        };
        s.save(&first).unwrap();

        let mut second = first.clone();
        second.push_to_talk_hotkey = "Space".into(); // no modifier
        assert!(s.save(&second).is_err());

        assert_eq!(
            s.load().unwrap().settings.push_to_talk_hotkey,
            "Ctrl+Alt+D",
            "the working shortcut must survive a rejected update"
        );
    }

    #[test]
    fn a_v1_document_migrates_forward() {
        let mut s = store();
        // v1 had no inputDevice and no gain.
        let v1 = r#"{
            "theme":"light","language":"fa","zwnjPolicy":"remove",
            "fillerRemoval":false,"repeatedWordCleanup":true,"autoPunctuation":false,
            "snippets":{"e":"e@x.com"},
            "pushToTalkHotkey":"Ctrl+Alt+P","toggleHotkey":"Ctrl+Alt+T"
        }"#;
        s.write_raw(1, v1).unwrap();

        let loaded = s.load().unwrap();
        assert_eq!(loaded.origin, SettingsOrigin::Migrated { from: 1 });
        // Old fields preserved.
        assert_eq!(loaded.settings.theme, Theme::Light);
        assert!(!loaded.settings.filler_removal);
        assert_eq!(loaded.settings.push_to_talk_hotkey, "Ctrl+Alt+P");
        // New fields defaulted.
        assert_eq!(loaded.settings.input_device, None);
        assert_eq!(loaded.settings.gain, GainSetting::Neutral);
        assert!(loaded
            .warning()
            .unwrap()
            .contains("migrated from version 1"));
    }

    #[test]
    fn an_unknown_enum_value_falls_back_to_the_default_field_only() {
        let mut s = store();
        let doc = r#"{
            "theme":"solarized","language":"en","zwnjPolicy":"keep",
            "fillerRemoval":true,"repeatedWordCleanup":true,"autoPunctuation":true,
            "snippets":{},"pushToTalkHotkey":"Ctrl+Alt+P","toggleHotkey":"Ctrl+Alt+T",
            "inputDevice":null,"gain":{"mode":"neutral"}
        }"#;
        s.write_raw(SETTINGS_VERSION, doc).unwrap();

        let loaded = s.load().unwrap();
        // The bad field reverts, everything else is kept.
        assert_eq!(loaded.settings.theme, Theme::Dark, "theme fell back");
        assert_eq!(loaded.settings.language, Language::En, "language survived");
        assert_eq!(loaded.settings.push_to_talk_hotkey, "Ctrl+Alt+P");
        assert!(
            loaded.issues.iter().any(|i| i.field == "theme"),
            "{:?}",
            loaded.issues
        );
        assert!(loaded.warning().is_some());
    }

    #[test]
    fn corrupt_json_recovers_the_last_valid_settings() {
        let mut s = store();
        let good = AppSettings {
            push_to_talk_hotkey: "Ctrl+Alt+G".into(),
            ..Default::default()
        };
        s.save(&good).unwrap();
        // A second save moves `good` into the backup row.
        let newer = AppSettings {
            theme: Theme::Light,
            ..good.clone()
        };
        s.save(&newer).unwrap();

        // Now corrupt the live row.
        s.write_raw(SETTINGS_VERSION, "{not json at all").unwrap();

        let loaded = s.load().unwrap();
        assert_eq!(loaded.origin, SettingsOrigin::RecoveredFromBackup);
        assert_eq!(loaded.settings.push_to_talk_hotkey, "Ctrl+Alt+G");
        let warning = loaded.warning().unwrap();
        assert!(
            warning.contains("restored the last valid settings"),
            "{warning}"
        );
    }

    #[test]
    fn corrupt_json_with_no_backup_falls_back_to_defaults() {
        let mut s = store();
        s.write_raw(SETTINGS_VERSION, "\u{0}garbage").unwrap();
        let loaded = s.load().unwrap();
        assert_eq!(loaded.origin, SettingsOrigin::RecoveredToDefaults);
        assert_eq!(loaded.settings, AppSettings::default());
        assert!(loaded.warning().unwrap().contains("reverted to defaults"));
    }

    #[test]
    fn a_newer_version_keeps_its_unknown_fields() {
        let mut s = store();
        let future = r#"{
                "theme":"light","language":"en","zwnjPolicy":"keep",
                "fillerRemoval":true,"repeatedWordCleanup":true,"autoPunctuation":true,
                "snippets":{},"pushToTalkHotkey":"Ctrl+Alt+P","toggleHotkey":"Ctrl+Alt+T",
                "inputDevice":null,"gain":{"mode":"neutral"},
                "unreleasedKnob":{"level":7}
            }"#;
        s.write_raw(SETTINGS_VERSION + 5, future).unwrap();

        let loaded = s.load().unwrap();
        assert_eq!(loaded.origin, SettingsOrigin::Stored);
        assert!(
            loaded.settings.unknown.contains_key("unreleasedKnob"),
            "{:?}",
            loaded.settings.unknown
        );

        // Saving must not drop the newer build's key.
        let mut s2 = s;
        s2.save(&loaded.settings).unwrap();
        let raw = s2.raw_document().unwrap().unwrap();
        assert!(raw.contains("unreleasedKnob"), "{raw}");
    }

    #[test]
    fn no_migration_path_is_reported_rather_than_guessed() {
        // A version newer than we support cannot be migrated down.
        let issues = migrate(SETTINGS_VERSION + 1, serde_json::json!({})).unwrap_err();
        assert_eq!(issues[0].field, "version");
        assert!(
            issues[0].message.contains("newer than supported"),
            "{issues:?}"
        );
    }

    #[test]
    fn settings_persist_across_reopening_the_same_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("atlasstudio.db");

        let want = AppSettings {
            language: Language::En,
            input_device: Some("USB Mic".into()),
            toggle_hotkey: "Ctrl+Alt+T".into(),
            ..Default::default()
        };
        {
            let mut s = SettingsStore::open(&path).unwrap();
            s.save(&want).unwrap();
        } // connection closed — simulates process exit

        let s = SettingsStore::open(&path).unwrap();
        let loaded = s.load().unwrap();
        assert_eq!(loaded.settings, want, "settings must survive a restart");
        assert_eq!(loaded.origin, SettingsOrigin::Stored);
    }

    #[test]
    fn two_connections_read_identical_settings() {
        // The CLI-and-desktop guarantee: one database, one document.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("shared.db");
        let mut writer = SettingsStore::open(&path).unwrap();
        let want = AppSettings {
            theme: Theme::Light,
            input_device: Some("Shared Device".into()),
            ..Default::default()
        };
        writer.save(&want).unwrap();

        let reader = SettingsStore::open(&path).unwrap();
        assert_eq!(reader.load().unwrap().settings, want);
    }

    #[test]
    fn the_settings_table_shares_the_database_with_history() {
        // Both stores must coexist in one file without clobbering each other.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("atlasstudio.db");

        let mut history = crate::history::HistoryStore::open(&path).unwrap();
        history.insert("سلام", "سلام.", true).unwrap();

        let mut settings = SettingsStore::open(&path).unwrap();
        let want = AppSettings {
            theme: Theme::Light,
            ..Default::default()
        };
        settings.save(&want).unwrap();

        assert_eq!(settings.load().unwrap().settings.theme, Theme::Light);
        assert_eq!(history.count().unwrap(), 1);
    }
}
