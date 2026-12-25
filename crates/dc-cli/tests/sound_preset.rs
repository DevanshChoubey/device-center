//! `dcx sound-preset` end to end on replayed headphones, in real time. The recordings are written by
//! `crates/dc-app/tests/fixtures/gen.py` (derived; sources in `docs/sound-presets.md`). A request
//! they do not have drops the link.

#![cfg(feature = "replay")]
#![expect(
    clippy::unwrap_used,
    reason = "integration-test helpers outside #[test] functions"
)]

use std::path::Path;
use std::process::{Command, Stdio};

const OPEN: &str = include_str!("../../dc-app/tests/fixtures/xm4_mock_dcx_preset_open_derived.txt");
const STORE: &str =
    include_str!("../../dc-app/tests/fixtures/xm4_mock_dcx_preset_store_derived.txt");
const NOT_KEPT: &str =
    include_str!("../../dc-app/tests/fixtures/xm4_mock_dcx_preset_store_not_kept_derived.txt");
const UNDO: &str = include_str!("../../dc-app/tests/fixtures/xm4_mock_dcx_preset_undo_derived.txt");

const OLD: &str = "Clear Bass +3 · 400 Hz +1 · 1 kHz 0 · 2.5 kHz 0 · 6.3 kHz +2 · 16 kHz +1";
const VOICES: &str = "Clear Bass -3 · 400 Hz -1 · 1 kHz 0 · 2.5 kHz 0 · 6.3 kHz -1 · 16 kHz -3";

/// Runs `dcx sound-preset <args>` with its data in `dir`: exit code, stdout, stderr.
fn dcx(dir: &Path, fixture: &str, args: &[&str]) -> (i32, String, String) {
    let replay = dir.join("replay.txt");
    std::fs::write(&replay, fixture).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_dcx"))
        .env("XDG_DATA_HOME", dir.join("data"))
        .env("HOME", dir)
        .env("APPDATA", dir.join("data"))
        .env("XDG_RUNTIME_DIR", dir)
        .env("TMPDIR", dir)
        .stdin(Stdio::null())
        .arg("--replay")
        .arg(&replay)
        .arg("sound-preset")
        .args(args)
        .output()
        .unwrap();
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
    (
        out.status.code().unwrap(),
        text(out.stdout),
        text(out.stderr),
    )
}

fn dir() -> tempfile::TempDir {
    tempfile::Builder::new().prefix("dc").tempdir().unwrap()
}

#[test]
fn a_preset_is_stored_and_a_later_command_puts_the_original_back() {
    let dir = dir();
    let (code, out, err) = dcx(dir.path(), OPEN, &["open", "Studio Cans"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains(&format!("In Manual now: {OLD}")), "{out}");

    let store = ["store", "Studio Cans", "voices", "--replace"];
    let (code, out, err) = dcx(dir.path(), STORE, &store);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains(&format!("In Manual now: {OLD}")), "{out}");
    assert!(out.contains(&format!("Voices: {VOICES}")), "{out}");
    assert!(out.contains("Studio Cans kept Voices."), "{out}");

    let (code, out, err) = dcx(dir.path(), UNDO, &["undo", "Studio Cans"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains(&format!("Putting back: {OLD}")), "{out}");
    assert!(
        out.contains("The original is back in Manual, and Custom 1 is in use again."),
        "{out}"
    );
    let (code, _, err) = dcx(dir.path(), UNDO, &["undo", "Studio Cans"]);
    assert_eq!(code, 1);
    assert!(err.contains("There is nothing to put back"), "{err}");
}

#[test]
fn a_preset_that_is_not_kept_is_not_called_stored() {
    let dir = dir();
    let store = ["store", "Studio Cans", "voices", "--replace"];
    let (code, out, _) = dcx(dir.path(), NOT_KEPT, &store);
    assert_eq!(code, 3, "{out}");
    // The headphones had confirmed it: only the check found out.
    assert!(out.contains("Checking that Studio Cans kept it…"), "{out}");
    assert!(
        out.contains(&format!(
            "Studio Cans did not confirm that it kept it. Manual has now: {OLD}."
        )),
        "{out}"
    );
}

#[test]
fn without_replace_or_with_another_preset_in_use_nothing_is_changed() {
    let dir = dir();
    let (code, out, err) = dcx(dir.path(), STORE, &["store", "Studio Cans", "night"]);
    assert_eq!(code, 1);
    assert!(out.contains(&format!("In Manual now: {OLD}")), "{out}");
    assert!(
        err.contains("Nothing was changed. Add `--replace`"),
        "{err}"
    );
    let store = ["store", "Studio Cans", "night", "--replace"];
    let (code, _, err) = dcx(dir.path(), OPEN, &store);
    assert_eq!(code, 1);
    assert!(err.contains("Custom 1 is in use."), "{err}");
    let (code, out, err) = dcx(dir.path(), OPEN, &["show", "Studio Cans"]);
    assert_eq!(code, 1);
    assert!(out.contains("Less boom") && err.contains("Custom 1 is in use."));
    assert!(
        !dir.path()
            .join("data/device-center/sound-originals")
            .exists()
    );
}
