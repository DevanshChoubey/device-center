//! `dcx headset` on recordings, run as a process.
#![cfg(feature = "replay")]
#![allow(
    clippy::unwrap_used,
    reason = "integration-test helpers outside #[test] functions"
)]

use std::process::{Command, Output, Stdio};

/// Runs `dcx --replay <recording> headset <args>`, with the id key in a temporary directory.
fn dcx(recording: &str, args: &[&str]) -> (i32, String, String) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("headset.txt");
    std::fs::write(&path, recording).unwrap();
    let Output {
        status,
        stdout,
        stderr,
    } = Command::new(env!("CARGO_BIN_EXE_dcx"))
        .env("XDG_DATA_HOME", dir.path().join("data"))
        .env("HOME", dir.path())
        .env("APPDATA", dir.path().join("data"))
        .env("TZ", "UTC")
        .arg("--replay")
        .arg(&path)
        .arg("headset")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    (
        status.code().unwrap(),
        String::from_utf8(stdout).unwrap(),
        String::from_utf8(stderr).unwrap(),
    )
}

// derived-upstream: the layout of docs/headset-id-audit.md, "Frames": a Nova 7 Gen 2 at 80 %, sidetone 1,
// 30 minutes.
const NOVA: &str = "dongle 1038 227e
out 00 b0
in b0 03 50 03 64 3c 00 00 00 00
out 00 20
in 20 07 01 00
out 00 a0
in a0 1e 03 00
";
const NAME: &str = "SteelSeries Arctis Nova 7 Gen 2";
const ON: &str = "out 00 b0\nin b0 03 50 03 64 3c\n";

#[test]
fn list_and_status_show_what_the_headset_said() {
    let (code, out, _) = dcx(NOVA, &["list"]);
    assert_eq!(code, 0);
    assert!(
        out.contains(NAME) && out.contains("  on  80%  read "),
        "{out}"
    );
    let (code, out, _) = dcx(NOVA, &["status", NAME]);
    assert_eq!(code, 0);
    for text in [
        "80%  read ",
        "1 of 3  read ",
        "off or 1 to 3",
        "after 30 minutes  read ",
        "minutes: never, 1, 5, 10, 15, 30, 45, 60, 75, 90",
        "game 100%, chat 60%  read ",
    ] {
        assert!(out.contains(text), "{text}: {out}");
    }
}

#[test]
fn set_waits_for_the_headset() {
    let set = |says: &str| {
        let recording =
            format!("{NOVA}{ON}out 00 39 03\nout 00 09\n{ON}out 00 20\nin 20 07 {says} 00\n");
        dcx(&recording, &["set", NAME, "sidetone", "3"])
    };
    let (code, out, _) = set("03");
    assert_eq!((code, out.as_str()), (0, "Confirmed\n"));
    let (code, out, _) = set("01");
    assert_eq!(code, 3);
    assert!(
        out.starts_with(
            "Not confirmed by the headset. Its sidetone: 1 of 3 (change to 3 of 3 not confirmed)"
        ),
        "{out}"
    );
}

#[test]
fn a_wrong_value_or_name_or_model_is_said_and_nothing_is_sent() {
    // Nothing is in the recording after the first reading, so a write would fail.
    let (code, _, err) = dcx(NOVA, &["set", NAME, "power-off", "17"]);
    assert_eq!(code, 2);
    assert!(err.contains("Give never, 1, 5, 10"), "{err}");
    let (code, _, err) = dcx(NOVA, &["set", NAME, "sidetone", "4"]);
    assert_eq!(code, 2);
    assert!(err.contains("Give off or 1 to 3."), "{err}");
    let (code, _, err) = dcx(NOVA, &["set", NAME, "sidetone", "loud"]);
    assert_eq!(code, 2);
    assert!(err.contains("give \"off\" or a number"), "{err}");
    let (code, _, err) = dcx(NOVA, &["status", "Other"]);
    assert_eq!(code, 2);
    assert!(err.starts_with("No headset matches \"Other\""), "{err}");

    let old = "dongle 1038 2202\nout 00 b0\nin b0 03 02 03 64 64\n";
    let name = "SteelSeries Arctis Nova 7 or 7X";
    let (code, _, err) = dcx(old, &["set", name, "sidetone", "off"]);
    assert_eq!(code, 1);
    assert_eq!(
        err,
        "This headset does not say what it is set to, so a change could not be checked.\n"
    );
    let (_, out, _) = dcx(old, &["list"]);
    assert!(
        out.contains("  on  normal  read ") && !out.contains("50%"),
        "{out}"
    );
}

#[test]
fn a_headset_that_is_off_has_no_battery_and_no_access_says_what_to_do() {
    let (code, out, _) = dcx("dongle 1038 227e\nout 00 b0\nin b0 01 00 00\n", &["list"]);
    assert_eq!(code, 0);
    assert!(out.contains("off or out of reach  —"), "{out}");
    assert!(!out.contains('%'), "{out}");
    let (code, out, err) = dcx("dongle 1038 227e\ndenied\n", &["list"]);
    assert_eq!(code, 1);
    assert!(out.contains("no access"), "{out}");
    assert!(
        err.contains("Unplug the dongle and plug it in again."),
        "{err}"
    );
}

#[test]
fn what_is_no_recording_is_refused() {
    let (code, _, err) = dcx("hello\n", &["list"]);
    assert_eq!(
        (code, err.as_str()),
        (2, "This is not a headset recording.\n")
    );
}

#[test]
fn send_never_says_that_the_headset_has_it() {
    let is_on = "out 00 b0\nin b0 03 02 03 64 64\n";
    let old = format!("dongle 1038 2202\n{is_on}{is_on}out 00 a3 1e\n{is_on}out 00 09\n");
    let name = "SteelSeries Arctis Nova 7 or 7X";
    let (code, out, _) = dcx(&old, &["send", name]);
    assert_eq!(code, 0);
    assert!(
        out.contains("sidetone: off, low, medium, high\npower-off: never, 10, 30, 60, 90"),
        "{out}"
    );
    let (code, out, err) = dcx(&old, &["send", name, "power-off", "30", "--keep"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(
        out.contains(
            "Sent: switch off after 30 minutes. The headset does not say whether it took it."
        ),
        "{out}"
    );
    assert!(out.contains("Sent: keep what it has now."), "{out}");
    let (code, _, err) = dcx(&old, &["send", name, "sidetone", "loud"]);
    assert_eq!(code, 2);
    assert!(err.contains("Give off, low, medium, high."), "{err}");
    let (code, _, err) = dcx(NOVA, &["send", NAME, "power-off", "30"]);
    assert_eq!(code, 1);
    assert!(err.contains("status"), "{err}");
}
