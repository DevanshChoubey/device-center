//! `dcx input` with a Wooting 60HE+, on recordings, run as a process. Its answers are put together from messages captured from a real one (the audit, "Magnetic
//! keys of Wooting"); no such keyboard was here.
#![cfg(feature = "replay")]
#![allow(
    clippy::unwrap_used,
    reason = "integration-test helpers outside #[test] functions"
)]

use std::fmt::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

const NAME: &str = "Wooting 60HE+";

fn line(word: &str, bytes: &[u8]) -> String {
    let mut line = word.to_owned();
    for byte in bytes {
        write!(line, " {byte:02x}").unwrap();
    }
    line + "\n"
}

/// A question about the first profile, and its answer.
fn asks(command: u8, message: &[u8]) -> String {
    let length = u8::try_from(message.len()).unwrap();
    let head = [3, 0xD1, 0xDA, command, 0x88, length, 0];
    let question = [1, 0xD1, 0xDA, command, 0, 0, 0, 0];
    line("out", &question) + &line("in", &[&head[..], message].concat())
}

/// How the keys react: these depths of their own, no rapid trigger, no pairs.
fn react(depths: &[u8]) -> String {
    asks(0x31, depths) + &asks(0x3D, &[]) + &asks(0x34, &[])
}

/// One whole reading.
fn read() -> String {
    // 1.6 mm, rapid trigger off, 0.4 mm of it.
    let base = [
        0x08, 0x99, 0xB3, 0x01, 0x10, 0x01, 0x18, 0x00, 0x20, 0xE6, 0x8C, 0x01, 0x28, 0x00, 0x30,
        0x02, 0x38, 0x01, 0x48, 0x00,
    ];
    let row = |codes: [u8; 4]| {
        let mut row = vec![0x0A, 23, 0x0A, 21];
        row.extend(codes);
        row.resize(25, 0xFF);
        row
    };
    let none = row([0xFF; 4]);
    // Caps Lock, A, S and D.
    let rows = [&none, &none, &none, &row([0x36, 1, 19, 4]), &none, &none];
    let codes: Vec<u8> = rows.into_iter().flatten().copied().collect();
    let first = asks(0x01, &[2, 14, 1]) + &asks(0x0B, &[0]);
    first + &asks(0x27, &base) + &asks(0x30, &codes) + &react(&[])
}

fn dcx(dir: &Path, recording: &str, args: &[&str]) -> (i32, String, String) {
    let path = dir.join("keyboard.txt");
    std::fs::write(&path, format!("no waits\ndevice 31e3 1320\n{recording}")).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_dcx"))
        .env("XDG_DATA_HOME", dir.join("data"))
        .env("HOME", dir)
        .env("APPDATA", dir.join("data"))
        .env("TZ", "UTC")
        .arg("--replay")
        .arg(&path)
        .arg("input")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    (
        output.status.code().unwrap(),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

/// "Setting key A to 2.5 mm", as it was captured, and stored in the first profile.
const DEPTH: [u8; 8] = [0x22, 0x06, 0x08, 0xE1, 0x80, 0xFC, 0xBF, 0x06];

fn change() -> String {
    let mut report = vec![1, 0xD1, 0xDA, 0x15, 1, 8, 0];
    report.extend(DEPTH);
    report.resize(33, 0);
    // Nothing comes before it and after it: no other program reads the keyboard.
    "silent\n".to_owned() + &line("out", &report)
}

#[test]
fn it_shows_how_its_keys_react_and_what_can_be_changed() {
    let dir = tempfile::tempdir().unwrap();
    let (code, out, err) = dcx(dir.path(), &read(), &["keys", NAME]);
    assert_eq!(code, 0, "{err}");
    let a = out.lines().find(|l| l.contains("column 2: A")).unwrap();
    assert!(a.contains("at 1.60 mm"), "{a}");
    assert!(
        out.contains("0.10 to 4.00 mm") && out.contains("last-wins"),
        "{out}"
    );
}

// `dcx input access` and people come here first; it said "knows no settings of this model yet" and stopped.
#[test]
fn the_status_of_one_with_only_keys_says_where_they_are() {
    let dir = tempfile::tempdir().unwrap();
    let (code, out, err) = dcx(dir.path(), &read(), &["status", NAME]);
    assert_eq!(code, 0, "{out}{err}");
    let text = "Device Center knows no other settings of this device yet. `dcx input keys` shows its keys and how they react.";
    assert!(out.contains(text), "{out}{err}");
}

#[test]
fn a_depth_is_confirmed_by_what_the_keyboard_says_afterwards() {
    let dir = tempfile::tempdir().unwrap();
    let recording = read().repeat(3) + &change() + "silent\n" + &react(&DEPTH) + &asks(0x26, &[]);
    let (code, out, err) = dcx(dir.path(), &recording, &["depth", NAME, "a", "2.5"]);
    assert_eq!((code, out.as_str()), (0, "Confirmed\n"), "{err}");
}

#[test]
fn while_another_program_reads_it_nothing_is_read_and_a_change_is_not_confirmed() {
    let live = line(
        "in",
        &[&[3, 0xD1, 0xDA, 0x4A, 0x88, 0xA8, 0][..], &[0xE7; 168]].concat(),
    );
    let another = "nother program, such as Wootility, is reading this keyboard now. Close it, then try again.";
    // In place of the first answer.
    let dir = tempfile::tempdir().unwrap();
    let question = line("out", &[1, 0xD1, 0xDA, 0x01, 0, 0, 0, 0]);
    let (code, out, err) = dcx(dir.path(), &(question + &live), &["keys", NAME]);
    assert_eq!(code, 1, "{out}");
    assert!((out.clone() + &err).contains(another), "{out}{err}");
    // Right after the change.
    let recording = read().repeat(3) + &change() + &live;
    let (code, out, err) = dcx(dir.path(), &recording, &["depth", NAME, "a", "2.5"]);
    assert_ne!(code, 0);
    assert!(
        out.contains("Not confirmed") && out.contains(another),
        "{out}{err}"
    );
    for bytes in ["e7", "E7", "231"] {
        assert!(!(out.clone() + &err).contains(bytes), "{out}{err}");
    }
}

#[test]
fn where_it_may_not_be_opened_the_rule_names_the_price_first() {
    let dir = tempfile::tempdir().unwrap();
    let (code, out, err) = dcx(dir.path(), "denied\n", &["status", NAME]);
    assert!(
        (out.clone() + &err).contains("not let") || code != 0,
        "{out}{err}"
    );
    if cfg!(target_os = "linux") {
        assert!(
            (out.clone() + &err).contains("so what you type"),
            "{out}{err}"
        );
    }
}
