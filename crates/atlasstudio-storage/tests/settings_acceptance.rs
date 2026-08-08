//! Settings persistence acceptance tests (F-UI-045).
//!
//! These exercise the storage layer plus the desktop's ordering rules without a
//! Tauri runtime: constructing an `App` requires a window and an event loop, so
//! the parts that *can* be tested headlessly are tested here, and the parts that
//! genuinely need a running app are called out in the commit message rather than
//! faked.
//!
//! Covered:
//!   defaults survive first startup
//!   changed settings survive a full process restart
//!   Persian/RTL preference is available before first render
//!   microphone selection restores
//!   hotkeys restore (registration itself needs a live app)
//!   an invalid shortcut does not overwrite the previous one
//!   older settings migrate
//!   unknown enum value falls back safely
//!   a simulated write failure changes neither the DB nor the in-memory copy
//!   CLI and desktop read identical settings

use std::sync::RwLock;

use atlasstudio_core::settings::{
    validate_shortcut, AppSettings, GainSetting, Language, Theme, ZwnjPolicy, SETTINGS_VERSION,
};
use atlasstudio_storage::{SettingsOrigin, SettingsStore};

fn db(dir: &tempfile::TempDir) -> std::path::PathBuf {
    dir.path().join("atlasstudio-history.db")
}

/// Mirror of the desktop's `set_settings` ordering: validate, persist, adopt.
///
/// The real command additionally re-registers shortcuts; that step needs a live
/// `AppHandle`. Everything before it — the part that determines whether state and
/// storage can disagree — is reproduced exactly.
fn set_settings(
    store: &mut SettingsStore,
    in_memory: &RwLock<AppSettings>,
    next: AppSettings,
) -> Result<(), String> {
    if let Err(issues) = next.validate() {
        return Err(issues
            .iter()
            .map(|i| format!("{}: {}", i.field, i.message))
            .collect::<Vec<_>>()
            .join("; "));
    }
    store.save(&next).map_err(|e| e.to_string())?;
    *in_memory.write().unwrap() = next;
    Ok(())
}

#[test]
fn defaults_survive_first_startup() {
    let dir = tempfile::tempdir().unwrap();
    let store = SettingsStore::open(&db(&dir)).unwrap();
    let loaded = store.load().unwrap();

    assert_eq!(loaded.origin, SettingsOrigin::Defaults);
    assert_eq!(loaded.settings, AppSettings::default());
    assert!(
        loaded.warning().is_none(),
        "a clean first run must be quiet"
    );
    // First startup must not write anything: nothing has been chosen yet.
    assert_eq!(store.stored_version().unwrap(), None);
}

#[test]
fn changed_settings_survive_a_full_process_restart() {
    let dir = tempfile::tempdir().unwrap();
    let path = db(&dir);

    let chosen = AppSettings {
        theme: Theme::Light,
        language: Language::En,
        zwnj_policy: ZwnjPolicy::Remove,
        filler_removal: false,
        auto_punctuation: false,
        input_device: Some("Yeti Nano".into()),
        gain: GainSetting::Manual(1.5),
        push_to_talk_hotkey: "Ctrl+Alt+D".into(),
        toggle_hotkey: "Ctrl+Alt+T".into(),
        ..Default::default()
    };

    // "Process" 1: change and save.
    {
        let mut store = SettingsStore::open(&path).unwrap();
        let memory = RwLock::new(store.load().unwrap().settings);
        set_settings(&mut store, &memory, chosen.clone()).unwrap();
    } // every connection dropped — the process is gone

    // "Process" 2: a cold start reads them back.
    let store = SettingsStore::open(&path).unwrap();
    let loaded = store.load().unwrap();
    assert_eq!(loaded.origin, SettingsOrigin::Stored);
    assert_eq!(
        loaded.settings, chosen,
        "a restart must not erase the user's choices"
    );
}

#[test]
fn persian_rtl_preference_is_known_before_first_render() {
    let dir = tempfile::tempdir().unwrap();
    let path = db(&dir);
    {
        let mut store = SettingsStore::open(&path).unwrap();
        store
            .save(&AppSettings {
                language: Language::Fa,
                ..Default::default()
            })
            .unwrap();
    }

    // The load happens before any service or window exists, so direction is
    // available for the first paint rather than applied as a correction.
    let store = SettingsStore::open(&path).unwrap();
    let loaded = store.load().unwrap();
    assert!(loaded.settings.language.is_rtl());
    assert_eq!(loaded.settings.language.direction(), "rtl");

    // And the English case is not accidentally RTL.
    let mut store = SettingsStore::open(&path).unwrap();
    store
        .save(&AppSettings {
            language: Language::En,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(store.load().unwrap().settings.language.direction(), "ltr");
}

#[test]
fn microphone_selection_restores() {
    let dir = tempfile::tempdir().unwrap();
    let path = db(&dir);
    {
        let mut store = SettingsStore::open(&path).unwrap();
        store
            .save(&AppSettings {
                input_device: Some("Microphone Array (Realtek(R) Audio)".into()),
                gain: GainSetting::Quiet,
                ..Default::default()
            })
            .unwrap();
    }
    let loaded = SettingsStore::open(&path).unwrap().load().unwrap();
    assert_eq!(
        loaded.settings.input_device.as_deref(),
        Some("Microphone Array (Realtek(R) Audio)")
    );
    assert_eq!(loaded.settings.gain, GainSetting::Quiet);
}

#[test]
fn hotkeys_restore_and_are_registrable_shapes() {
    let dir = tempfile::tempdir().unwrap();
    let path = db(&dir);
    {
        let mut store = SettingsStore::open(&path).unwrap();
        store
            .save(&AppSettings {
                push_to_talk_hotkey: "Ctrl+Alt+P".into(),
                toggle_hotkey: "Ctrl+Alt+Shift+T".into(),
                ..Default::default()
            })
            .unwrap();
    }
    let loaded = SettingsStore::open(&path).unwrap().load().unwrap();
    assert_eq!(loaded.settings.push_to_talk_hotkey, "Ctrl+Alt+P");
    assert_eq!(loaded.settings.toggle_hotkey, "Ctrl+Alt+Shift+T");

    // Registration needs a live app; what is checkable here is that the restored
    // strings are shapes the validator accepts.
    validate_shortcut(&loaded.settings.push_to_talk_hotkey).unwrap();
    validate_shortcut(&loaded.settings.toggle_hotkey).unwrap();
}

#[test]
fn an_invalid_shortcut_does_not_overwrite_the_previous_one() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = SettingsStore::open(&db(&dir)).unwrap();

    let working = AppSettings {
        push_to_talk_hotkey: "Ctrl+Alt+D".into(),
        ..Default::default()
    };
    let memory = RwLock::new(working.clone());
    set_settings(&mut store, &memory, working.clone()).unwrap();

    for bad in ["Space", "Ctrl+", "", "Ctrl+Shift"] {
        let attempt = AppSettings {
            push_to_talk_hotkey: bad.into(),
            ..working.clone()
        };
        let err = set_settings(&mut store, &memory, attempt).unwrap_err();
        assert!(err.contains("pushToTalkHotkey"), "{bad:?} -> {err}");

        // Neither the database nor the in-memory copy moved.
        assert_eq!(
            store.load().unwrap().settings.push_to_talk_hotkey,
            "Ctrl+Alt+D"
        );
        assert_eq!(
            memory.read().unwrap().push_to_talk_hotkey,
            "Ctrl+Alt+D",
            "in-memory settings must not adopt a rejected shortcut"
        );
    }
}

#[test]
fn older_settings_migrate() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = SettingsStore::open(&db(&dir)).unwrap();
    // A v1 document: no inputDevice, no gain.
    store
        .write_raw(
            1,
            r#"{
                "theme":"light","language":"en","zwnjPolicy":"remove",
                "fillerRemoval":false,"repeatedWordCleanup":false,"autoPunctuation":false,
                "snippets":{"addr":"tehran"},
                "pushToTalkHotkey":"Ctrl+Alt+1","toggleHotkey":"Ctrl+Alt+2"
            }"#,
        )
        .unwrap();

    let loaded = store.load().unwrap();
    assert_eq!(loaded.origin, SettingsOrigin::Migrated { from: 1 });
    // Everything the user had chosen is intact.
    assert_eq!(loaded.settings.theme, Theme::Light);
    assert_eq!(loaded.settings.zwnj_policy, ZwnjPolicy::Remove);
    assert!(!loaded.settings.repeated_word_cleanup);
    assert_eq!(loaded.settings.snippets.get("addr").unwrap(), "tehran");
    assert_eq!(loaded.settings.push_to_talk_hotkey, "Ctrl+Alt+1");
    // New fields arrive at their defaults.
    assert_eq!(loaded.settings.input_device, None);
    assert_eq!(loaded.settings.gain, GainSetting::Neutral);
    assert!(loaded.warning().unwrap().contains("migrated"));

    // Startup persistence stamps the current version so the migration runs once.
    store.persist_migration(&loaded).unwrap();
    assert_eq!(store.stored_version().unwrap(), Some(SETTINGS_VERSION));
    assert_eq!(store.load().unwrap().origin, SettingsOrigin::Stored);
}

#[test]
fn an_unknown_enum_value_falls_back_safely() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = SettingsStore::open(&db(&dir)).unwrap();
    store
        .write_raw(
            SETTINGS_VERSION,
            r#"{
                "theme":"midnight","language":"en","zwnjPolicy":"squash",
                "fillerRemoval":true,"repeatedWordCleanup":true,"autoPunctuation":true,
                "snippets":{},"pushToTalkHotkey":"Ctrl+Alt+P","toggleHotkey":"Ctrl+Alt+T",
                "inputDevice":"Kept Device","gain":{"mode":"neutral"}
            }"#,
        )
        .unwrap();

    let loaded = store.load().unwrap();
    // Bad enums revert individually.
    assert_eq!(loaded.settings.theme, Theme::Dark);
    assert_eq!(loaded.settings.zwnj_policy, ZwnjPolicy::Keep);
    // Good fields survive — this is the difference between a field fallback and
    // discarding the document.
    assert_eq!(loaded.settings.language, Language::En);
    assert_eq!(loaded.settings.input_device.as_deref(), Some("Kept Device"));
    assert_eq!(loaded.settings.push_to_talk_hotkey, "Ctrl+Alt+P");
    assert_eq!(loaded.issues.len(), 2, "{:?}", loaded.issues);
    assert!(loaded.warning().is_some(), "the user must be told");
}

#[test]
fn a_simulated_write_failure_changes_neither_the_db_nor_the_in_memory_copy() {
    let dir = tempfile::tempdir().unwrap();
    let path = db(&dir);
    let mut store = SettingsStore::open(&path).unwrap();

    let committed = AppSettings {
        theme: Theme::Light,
        input_device: Some("Original".into()),
        ..Default::default()
    };
    let memory = RwLock::new(committed.clone());
    set_settings(&mut store, &memory, committed.clone()).unwrap();
    let raw_before = store.raw_document().unwrap().unwrap();

    // Force the write to fail by making the table unwritable: dropping it is the
    // most direct simulation of "the database rejected this write" that does not
    // depend on filesystem permissions (which behave differently on Windows).
    store.force_write_failure_for_tests();

    let attempted = AppSettings {
        theme: Theme::Dark,
        input_device: Some("Should Not Persist".into()),
        ..committed.clone()
    };
    let err = set_settings(&mut store, &memory, attempted).unwrap_err();
    assert!(!err.is_empty(), "a failed write must report an error");

    // In-memory state is unchanged: the user is not shown a value that would
    // vanish on restart.
    assert_eq!(
        *memory.read().unwrap(),
        committed,
        "in-memory settings must not change when the write fails"
    );

    // And the database still holds exactly what it held before.
    store.restore_after_write_failure_for_tests();
    assert_eq!(store.raw_document().unwrap().unwrap(), raw_before);
    assert_eq!(store.load().unwrap().settings, committed);
}

#[test]
fn cli_and_desktop_read_identical_settings() {
    // Same file, two independent connections — the reason for using the existing
    // SQLite store instead of a second settings backend.
    let dir = tempfile::tempdir().unwrap();
    let path = db(&dir);

    let chosen = AppSettings {
        language: Language::En,
        input_device: Some("Shared Mic".into()),
        gain: GainSetting::Manual(0.5),
        toggle_hotkey: "Ctrl+Alt+Y".into(),
        ..Default::default()
    };

    // "Desktop" writes.
    {
        let mut desktop = SettingsStore::open(&path).unwrap();
        desktop.save(&chosen).unwrap();
    }

    // "CLI" reads.
    let cli = SettingsStore::open(&path).unwrap();
    let cli_view = cli.load().unwrap();
    // "Desktop" reads again.
    let desktop = SettingsStore::open(&path).unwrap();
    let desktop_view = desktop.load().unwrap();

    assert_eq!(cli_view.settings, chosen);
    assert_eq!(cli_view.settings, desktop_view.settings);
    assert_eq!(cli_view.origin, desktop_view.origin);
}

#[test]
fn history_and_settings_coexist_in_the_one_database_file() {
    // The desktop opens both stores on the same path; neither may clobber the
    // other's tables.
    let dir = tempfile::tempdir().unwrap();
    let path = db(&dir);

    let mut history = atlasstudio_storage::HistoryStore::open(&path).unwrap();
    history.insert("سلام", "سلام.", true).unwrap();

    let mut settings = SettingsStore::open(&path).unwrap();
    settings
        .save(&AppSettings {
            theme: Theme::Light,
            ..Default::default()
        })
        .unwrap();

    // Reopen both, as a restart would.
    let history = atlasstudio_storage::HistoryStore::open(&path).unwrap();
    let settings = SettingsStore::open(&path).unwrap();
    assert_eq!(history.count().unwrap(), 1);
    assert_eq!(settings.load().unwrap().settings.theme, Theme::Light);
}
