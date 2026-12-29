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

/// The stored list of second jobs, then a check that this is still the first profile.
fn jobs_in_use(jobs: &[u8]) -> String {
    asks(0x34, jobs) + &asks(0x0B, &[0])
}

fn react(depths: &[u8], jobs: &[u8]) -> String {
    asks(0x31, depths) + &asks(0x3D, &[]) + &jobs_in_use(jobs)
}

/// One whole reading.
fn read() -> String {
    read_with(&[2, 14, 1], &[])
}

fn read_with(firmware: &[u8; 3], jobs: &[u8]) -> String {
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
    // W, Caps Lock, A, S and D.
    let w = row([0xFF, 0xFF, 23, 0xFF]);
    let rows = [&none, &none, &w, &row([0x36, 1, 19, 4]), &none, &none];
    let codes: Vec<u8> = rows.into_iter().flatten().copied().collect();
    let first = asks(0x01, firmware) + &asks(0x0B, &[0]);
    first + &asks(0x27, &base) + &asks(0x30, &codes) + &react(&[], jobs)
}

fn dcx(dir: &Path, recording: &str, args: &[&str]) -> (i32, String, String) {
    on(dir, 0x1320, recording, args)
}

fn on(dir: &Path, product: u16, recording: &str, args: &[&str]) -> (i32, String, String) {
    let path = dir.join("keyboard.txt");
    std::fs::write(
        &path,
        format!("no waits\ndevice 31e3 {product:04x}\n{recording}"),
    )
    .unwrap();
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
    let recording = read().repeat(3)
        + &change()
        + "silent\n"
        + &react(&DEPTH, &[])
        + &asks(0x26, &[])
        + &jobs_in_use(&[]);
    let (code, out, err) = dcx(dir.path(), &recording, &["depth", NAME, "a", "2.5"]);
    assert_eq!((code, out.as_str()), (0, "Confirmed\n"), "{err}");
}

// observed: 60HE+, 2.13.0, Wootility 5.4.2, A and D in a pair. See the Wooting audit and
// dc-protocol/src/input/wooting/tests.rs for the source of these two jobs.
const PAIR: [u8; 18] = [
    0x0A, 0x0C, 0x2A, 0x06, 0x08, 0x63, 0x10, 0x04, 0x18, 0x00, 0x40, 0x61, 0x48, 0x00, 0x10, 0x00,
    0x18, 0x01,
];
// observed: 60HE+, 2.14.1, W with Left Shift all the way down (docs/captures/README.md lines 124–127 there).
const RUN: [u8; 24] = [
    0x0A, 0x12, 0x0A, 0x0C, 0x0A, 0x04, 0x17, 0x64, 0xFF, 0xFF, 0x12, 0x04, 0xA9, 0xA4, 0xA8, 0xAA,
    0x40, 0x42, 0x48, 0x00, 0x10, 0x00, 0x18, 0x01,
];
const WALK: &str = "w=press,nothing,nothing,let-go";
const SHIFT: &str = "shift=let-go,press,let-go,let-go";

fn pair_and_run() -> Vec<u8> {
    // Keep both entries exactly as they are, then one trailer counting both jobs.
    let entries = PAIR.iter().take(14).chain(RUN.iter().take(20));
    entries.copied().chain([0x10, 0, 0x18, 2]).collect()
}

/// The request to replace one complete list with the other, up to the final verification.
fn replace_jobs(was: &[u8], now: &[u8], reads: usize) -> String {
    let (number, size) = if now.len() <= 26 { (1, 33) } else { (2, 63) };
    let length = u8::try_from(now.len()).unwrap();
    let mut report = vec![number, 0xD1, 0xDA, 0x18, 0, length, 0];
    report.extend(now);
    report.resize(size, 0);
    read_with(&[2, 14, 1], was).repeat(reads)
        + "silent\n"
        + &jobs_in_use(was)
        + &line("out", &report)
        + "silent\n"
        + &asks(0x0B, &[0])
        + &asks(0x35, &[])
        + &react(&[], now)
        + &asks(0x26, &[])
}

#[test]
fn by_depth_keeps_the_existing_pair_and_needs_the_whole_list_even_after_reload() {
    let both = pair_and_run();
    let recording = replace_jobs(&PAIR, &both, 3);
    let job = ["job", NAME, "w", "by-depth", WALK, SHIFT];
    let dir = tempfile::tempdir().unwrap();
    let good = recording.clone() + &jobs_in_use(&both);
    let (code, out, err) = dcx(dir.path(), &good, &job);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(out, "Confirmed\n");
    assert!(err.contains("with Device Center yet"), "{err}");

    // A separate process restores the original pair from the copy on disk.
    let back = replace_jobs(&both, &PAIR, 2) + &jobs_in_use(&PAIR);
    let (code, out, err) = dcx(dir.path(), &back, &["keys", NAME, "restore", "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    let saved: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(saved["outcome"], "confirmed");
    assert_eq!(saved["device"]["keys"]["has_copy"], true);
    assert!(err.contains("with Device Center yet"), "{err}");

    // W is correct after reload, but A and D lost their pair.
    let dir = tempfile::tempdir().unwrap();
    let bad = recording + &asks(0x34, &RUN);
    let (code, out, err) = dcx(dir.path(), &bad, &job);
    assert_eq!(code, 3, "{out}{err}");
    assert!(out.contains("Not confirmed"), "{out}{err}");
}

#[test]
fn taking_a_job_off_and_restoring_it_both_warn_before_replacing_the_list() {
    let dir = tempfile::tempdir().unwrap();
    let both = pair_and_run();
    let off = replace_jobs(&both, &PAIR, 3) + &jobs_in_use(&PAIR);
    let back = replace_jobs(&PAIR, &both, 2) + &jobs_in_use(&both);
    for (recording, args) in [
        (off, &["job", NAME, "w", "off"][..]),
        (back, &["keys", NAME, "restore"]),
    ] {
        let (code, out, err) = dcx(dir.path(), &recording, args);
        assert_eq!((code, out.as_str()), (0, "Confirmed\n"), "{err}");
        assert!(err.contains("with Device Center yet"), "{err}");
    }
}

#[test]
fn by_depth_has_four_actions_per_key_and_no_distances_to_set() {
    let dir = tempfile::tempdir().unwrap();
    let reading = read_with(&[2, 14, 1], &RUN);
    let (code, out, err) = dcx(dir.path(), &reading, &["keys", NAME]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("by-depth") && out.contains("leave out --at"),
        "{out}"
    );
    assert!(out.contains("with Device Center yet"), "{out}");
    let (code, out, err) = dcx(dir.path(), &reading, &["keys", NAME, "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    let all: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(all["device"]["by"], "cable");
    let keys = &all["device"]["keys"];
    assert_eq!(keys["jobs_not_tried"], true);
    let depths = keys["depths"].as_array().unwrap();
    let w = depths.iter().find(|d| d["position"] == 44).unwrap();
    assert_eq!(w["job"]["kind"], "by-depth");
    assert_eq!(w["job"].get("points"), Some(&serde_json::Value::Null));
    assert_eq!(
        w["job"]["typed"][0]["does"],
        serde_json::json!(["press", "nothing", "nothing", "let-go"])
    );
    assert_eq!(
        w["job"]["typed"][1]["does"],
        serde_json::json!(["let-go", "press", "let-go", "let-go"])
    );

    for (arguments, why) in [
        (&[WALK, "--at", "0.8", "3"][..], "points are not chosen"),
        (&["w=press,nothing,let-go,nothing"], "could stay pressed"),
    ] {
        let job = [&["job", NAME, "w", "by-depth"][..], arguments].concat();
        let (code, out, err) = dcx(dir.path(), &read(), &job);
        assert_eq!(code, 1, "{out}{err}");
        assert!(err.contains(why), "{out}{err}");
    }
}

#[test]
fn by_depth_is_absent_on_another_model_firmware_or_unknown_second_depth() {
    let mut second = RUN.to_vec();
    second.splice(16..16, [0x18, 0x05]);
    (second[1], second[3]) = (0x14, 0x0E);
    for (product, name, firmware, jobs) in [
        (0x1340, "Wooting 60HE v2", [2, 14, 1], &[][..]),
        (0x1320, NAME, [2, 14, 3], &[]),
        (0x1320, NAME, [2, 14, 1], &second),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let recording = read_with(&firmware, jobs);
        let (code, out, err) = on(dir.path(), product, &recording, &["keys", name]);
        assert_eq!(code, 0, "{out}{err}");
        assert!(!out.contains("by-depth"), "{out}");
        let change = ["job", name, "w", "by-depth", WALK];
        let (code, out, err) = on(dir.path(), product, &recording, &change);
        assert_eq!(code, 1, "{out}{err}");
        let closed = "it is not changed";
        assert!(out.is_empty() && err.contains(closed), "{out}{err}");
        if !jobs.is_empty() {
            for (key, job, why) in [
                ("w", "off", "depending on how it is pressed"),
                ("a", "stays", closed),
            ] {
                let change = ["job", name, key, job];
                let (code, out, err) = on(dir.path(), product, &recording, &change);
                assert_eq!(code, 1, "{out}{err}");
                assert!(out.is_empty() && err.contains(why), "{out}{err}");
            }
        }
    }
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
