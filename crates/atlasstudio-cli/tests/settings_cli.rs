//! `atlasstudio settings` acceptance tests (F-UI-045).
//!
//! These drive the **real binary** against a throwaway database, so they cover
//! what the desktop cannot test headlessly: that a value written by one process
//! is read back by a separate process. That is the restart guarantee, minus the
//! GUI.

use std::path::Path;
use std::process::Command;

/// Path to the `atlasstudio` binary under test.
///
/// Cargo builds integration-test dependencies next to the test binary, so the
/// sibling `atlasstudio` executable is the one belonging to this build profile.
fn atlasstudio_bin() -> std::path::PathBuf {
    let mut dir = std::env::current_exe().expect("test exe path");
    dir.pop(); // deps/
    dir.pop(); // debug/ or release/
    dir.join(format!("atlasstudio{}", std::env::consts::EXE_SUFFIX))
}

fn run(db: &Path, args: &[&str]) -> (String, String, bool) {
    let out = Command::new(atlasstudio_bin())
        .args(args)
        .arg("--db")
        .arg(db)
        .output()
        .expect("run atlasstudio");
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.success(),
    )
}

#[test]
fn a_fresh_database_shows_defaults_without_writing() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("t.db");

    let (stdout, stderr, ok) = run(&db, &["settings", "show"]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("origin=Defaults"), "{stdout}");
    assert!(stdout.contains("\"language\": \"fa\""), "{stdout}");
    assert!(stdout.contains("\"inputDevice\": null"), "{stdout}");
}

#[test]
fn a_value_written_by_one_process_is_read_by_the_next() {
    // This is the restart guarantee: two separate OS processes, one database.
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("t.db");

    let (_, stderr, ok) = run(&db, &["settings", "set", "device", "Yeti Nano"]);
    assert!(ok, "stderr: {stderr}");
    let (_, stderr, ok) = run(&db, &["settings", "set", "ptt", "Ctrl+Alt+D"]);
    assert!(ok, "stderr: {stderr}");
    let (_, stderr, ok) = run(&db, &["settings", "set", "gain", "quiet"]);
    assert!(ok, "stderr: {stderr}");

    let (stdout, _, ok) = run(&db, &["settings", "show"]);
    assert!(ok);
    assert!(stdout.contains("origin=Stored"), "{stdout}");
    assert!(
        stdout.contains("\"inputDevice\": \"Yeti Nano\""),
        "{stdout}"
    );
    assert!(
        stdout.contains("\"pushToTalkHotkey\": \"Ctrl+Alt+D\""),
        "{stdout}"
    );
    assert!(stdout.contains("\"mode\": \"quiet\""), "{stdout}");
}

#[test]
fn an_invalid_shortcut_is_rejected_and_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("t.db");

    run(&db, &["settings", "set", "ptt", "Ctrl+Alt+D"]);

    for bad in ["Space", "Ctrl+", "Ctrl+Shift"] {
        let (_, stderr, ok) = run(&db, &["settings", "set", "ptt", bad]);
        assert!(!ok, "{bad:?} should have been rejected");
        assert!(
            stderr.contains("pushToTalkHotkey"),
            "the error must name the field: {stderr}"
        );

        let (stdout, _, _) = run(&db, &["settings", "show"]);
        assert!(
            stdout.contains("\"pushToTalkHotkey\": \"Ctrl+Alt+D\""),
            "a rejected shortcut must not overwrite the previous one: {stdout}"
        );
    }
}

#[test]
fn an_out_of_range_gain_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("t.db");

    // In range.
    let (_, stderr, ok) = run(&db, &["settings", "set", "gain", "2.0"]);
    assert!(ok, "stderr: {stderr}");

    // Out of range: 0.25–4.0 is the documented window.
    let (_, stderr, ok) = run(&db, &["settings", "set", "gain", "9.0"]);
    assert!(!ok, "9.0x must be rejected");
    assert!(stderr.contains("gain"), "{stderr}");

    let (stdout, _, _) = run(&db, &["settings", "show"]);
    assert!(stdout.contains("\"value\": 2.0"), "{stdout}");
}

#[test]
fn clearing_the_device_preference_stores_null_not_an_empty_string() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("t.db");

    run(&db, &["settings", "set", "device", "Yeti Nano"]);
    let (_, stderr, ok) = run(&db, &["settings", "set", "device", "-"]);
    assert!(ok, "stderr: {stderr}");

    let (stdout, _, _) = run(&db, &["settings", "show"]);
    // An empty string would be a device named "", which fails validation.
    assert!(stdout.contains("\"inputDevice\": null"), "{stdout}");
}

#[test]
fn an_unknown_field_is_reported_rather_than_silently_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("t.db");

    let (_, stderr, ok) = run(&db, &["settings", "set", "nonsense", "x"]);
    assert!(!ok);
    assert!(stderr.contains("unknown field"), "{stderr}");
    assert!(
        stderr.contains("device"),
        "the error lists valid fields: {stderr}"
    );
}

#[test]
fn settings_and_history_share_the_one_database() {
    // Both subcommands point at the same file; neither may break the other.
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("t.db");

    run(&db, &["settings", "set", "theme", "light"]);
    let (stdout, stderr, ok) = run(&db, &["history", "--limit", "5"]);
    assert!(ok, "history must still work: {stderr}");
    assert!(stdout.is_empty(), "no transcripts yet: {stdout}");

    let (stdout, _, _) = run(&db, &["settings", "show"]);
    assert!(stdout.contains("\"theme\": \"light\""), "{stdout}");
}
