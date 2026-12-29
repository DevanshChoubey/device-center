//! `dcx input keys <keyboard> keep` on a recording, run as a process: the real conversation with a Razer Huntsman V3 Pro Mini. Its answers are synthetic,
//! as the reading of its firmware has them (`dc-protocol`, `input/razer/hall.rs`); nobody is known to have done this to a real one.
#![cfg(feature = "replay")]
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "integration-test helpers outside #[test] functions"
)]

use std::fmt::Write as _;
use std::path::Path;
use std::process::{Command, Output, Stdio};

const NAME: &str = "Razer Huntsman V3 Pro Mini";
/// The numbers of its keys, in the order they are asked.
const KEYS: [u8; 61] = [
    0x6E, 2, 3, 4, 5, 6, 7, 8, 9, 0x0A, 0x0B, 0x0C, 0x0D, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15,
    0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25,
    0x26, 0x27, 0x28, 0x29, 0x2B, 0x2C, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37,
    0x39, 0x3A, 0x3C, 0x3D, 0x3E, 0x40, 0x7F, 0x81, 0x3B,
];
const A: u8 = 31;
/// Where a key is let go, and where it counts: 1.2 mm in the profile, and 0.8 mm that A has now.
const STORED: [u8; 4] = [0x46, 0x62, 0x4C, 0xC8];
const NOW: [u8; 4] = [0x2B, 0x33, 0x33, 0x33];
/// Rapid trigger is off.
const RAPID: [u8; 5] = [0, 0x1F, 0xFE, 0x1F, 0xFE];
const SENTENCE: &str = "This writes the keyboard's own memory, and as far as we know nobody has tried it on this model.";

fn line(word: &str, status: u8, command: [u8; 2], announced: usize, args: &[u8]) -> String {
    let announced = u8::try_from(announced).unwrap();
    let mut report = vec![status, 0x1F, 0, 0, 0, announced];
    report.extend(command);
    report.extend(args);
    report.resize(88, 0);
    report.push(report[2..].iter().fold(0, |sum, b| sum ^ b));
    report.push(0);
    report.iter().fold(word.to_owned(), |mut line, b| {
        write!(line, " {b:02x}").unwrap();
        line
    }) + "\n"
}

fn asks(command: [u8; 2], announced: usize, question: &[u8], answer: &[u8]) -> String {
    line("out", 0, command, announced, question) + &line("in", 2, command, announced, answer)
}

fn profile() -> String {
    asks([5, 0x84], 2, &[0, 0], &[1, 0])
}

/// How the keys react, in `profile` or now (0), when A has this depth.
fn reacts(profile: u8, a: [u8; 4]) -> String {
    let mut text = String::new();
    let mut groups = |command: u8, of: &dyn Fn(u8) -> Vec<u8>| {
        for keys in KEYS.chunks(13) {
            let question = [&[0, profile], keys].concat();
            let mut answer = vec![0, profile];
            answer.extend(keys.iter().flat_map(|k| [vec![*k], of(*k)].concat()));
            text += &asks([2, command], answer.len(), &question, &answer);
        }
    };
    groups(0x99, &|key| if key == A { a } else { STORED }.to_vec());
    groups(0x9A, &|_| RAPID.to_vec());
    text + &asks([2, 0xA1], 4, &[profile], &[profile, 0, 0, 0])
}

fn whole_reading() -> String {
    let does = |key: &u8| {
        let question = [0, *key, 0];
        asks([2, 0x8D], 80, &question, &[0, *key, 0, 2, 2, 0, 0x68])
    };
    let does: String = KEYS.iter().map(does).collect();
    profile() + &reacts(0, NOW) + &reacts(1, STORED) + &does + &profile()
}

fn dcx(dir: &Path, recording: &str) -> (i32, String, String) {
    let path = dir.join("keyboard.txt");
    // It is there: it knows the question whether rapid trigger goes all the way, and has nothing to say to it.
    let found = line("out", 0, [2, 0xA0], 2, &[]) + &line("in", 5, [2, 0xA0], 2, &[]);
    let start = "no waits\ndevice 1532 02b0\n".to_owned() + &found;
    std::fs::write(&path, start + recording).unwrap();
    let Output {
        status,
        stdout,
        stderr,
    } = Command::new(env!("CARGO_BIN_EXE_dcx"))
        .env("XDG_DATA_HOME", dir.join("data"))
        .env("HOME", dir)
        .env("APPDATA", dir.join("data"))
        .env("TZ", "UTC")
        .arg("--replay")
        .arg(&path)
        .args(["input", "keys", NAME, "keep"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    (
        status.code().unwrap(),
        String::from_utf8(stdout).unwrap(),
        String::from_utf8(stderr).unwrap(),
    )
}

/// What stores the depth of A in profile 1, and nothing else.
fn stores() -> String {
    let args = [&[0, 1, A][..], &NOW].concat();
    asks([2, 0x19], 7, &args, &args)
}

#[test]
fn it_is_said_before_anything_is_written_that_this_writes_its_memory() {
    let dir = tempfile::tempdir().unwrap();
    // It is read for the page, for the copy on the disk, and once more before the change. The recording ends where the message to its memory would go
    // out: anything more is an error.
    let before = whole_reading().repeat(3);
    let (code, out, err) = dcx(dir.path(), &before);
    assert!(err.contains(SENTENCE), "{err}");
    assert_ne!(code, 0, "{out}{err}");
    // And with a keyboard that takes it: one message, read back.
    let dir = tempfile::tempdir().unwrap();
    let all = before + &stores() + &reacts(1, NOW);
    let (code, out, err) = dcx(dir.path(), &all);
    assert_eq!(code, 0, "{out}{err}");
    assert!(err.starts_with(SENTENCE), "{err}");
}
