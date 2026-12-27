//! `dcx input keys` and `dcx input key` on recordings, run as a process: the real conversation with a Basilisk V3
//! Pro. Its answers are synthetic, in the layout `docs/research/input/remapping.md` describes.
#![cfg(feature = "replay")]
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "integration-test helpers outside #[test] functions"
)]

use std::fmt::Write as _;
use std::path::Path;
use std::process::{Command, Output, Stdio};

const NAME: &str = "Razer Basilisk V3 Pro";
/// The buttons in the order they are asked.
const BUTTONS: [u8; 13] = [1, 2, 3, 4, 5, 0x0F, 0x34, 0x35, 0x60, 9, 10, 0x6A, 0x0E];
const BACK: u8 = 4;
type Block = [u8; 7];
const OFF: Block = [0; 7];

fn click(button: u8) -> Block {
    [1, 1, button, 0, 0, 0, 0]
}

fn line(word: &str, status: u8, command: [u8; 2], args: &[u8]) -> String {
    let length = u8::try_from(args.len()).unwrap();
    let mut report = vec![status, 0x1F, 0, 0, 0, length];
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

/// A question and its answer.
fn asks(command: [u8; 2], question: &[u8], answer: &[u8]) -> String {
    line("out", 0, command, question) + &line("in", 2, command, answer)
}

/// What a button does, asked of `profile`.
fn button(profile: u8, layer: u8, button: u8, does: Block) -> String {
    let mut question = [0; 10];
    question[..3].copy_from_slice(&[profile, button, layer]);
    let mut answer = question;
    answer[3..].copy_from_slice(&does);
    asks([0x02, 0x8C], &question, &answer)
}

fn profile() -> String {
    asks([0x05, 0x84], &[0, 0], &[1, 0])
}

/// All buttons of the layers up to `layers`; the back button does `back` in the normal one.
fn map(layers: u8, back: Block) -> String {
    let mut text = String::new();
    for layer in 0..layers {
        for b in BUTTONS {
            let does = match b {
                BACK if layer == 0 => back,
                1..=5 | 9 | 10 => click(b),
                0x6A => [0x12, 1, 1, 0, 0, 0, 0],
                _ => [6, 1, 6, 0, 0, 0, 0],
            };
            text += &button(1, layer, b, does);
        }
    }
    text
}

fn start() -> String {
    "device 1532 00ab\n".to_owned()
        + &asks([0x07, 0x80], &[0, 0], &[0, 0xD9])
        + &asks([0x07, 0x84], &[0, 0], &[0, 0])
}

fn reads(back: Block) -> String {
    profile() + &map(2, back) + &profile()
}

/// The back button is changed from `from` to `to`, and does `then` afterwards.
fn changes(from: Block, to: Block, then: Block) -> String {
    let mut args = vec![1, BACK, 0];
    args.extend(to);
    profile()
        + &map(2, from)
        + &profile()
        + &asks([0x02, 0x0C], &args, &args)
        + &map(2, then)
        + &button(0, 0, BACK, then)
}

fn dcx(dir: &Path, recording: &str, args: &[&str]) -> (i32, String, String) {
    let path = dir.join("mouse.txt");
    std::fs::write(&path, "no waits\n".to_owned() + recording).unwrap();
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
        .arg("input")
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

fn json(text: &str) -> serde_json::Value {
    serde_json::from_str(text).unwrap()
}

#[test]
fn keys_shows_what_each_button_does() {
    let dir = tempfile::tempdir().unwrap();
    let recording = start() + &reads([2, 2, 1, 6, 0, 0, 0]);
    let (code, out, err) = dcx(dir.path(), &recording, &["keys", NAME]);
    assert_eq!((code, err.as_str()), (0, ""));
    let row = |name: &str| {
        out.lines()
            .find(|l| l.trim_start().starts_with(name))
            .unwrap()
    };
    assert!(
        row("Keys").contains("never changed from here  read "),
        "{out}"
    );
    assert!(row("Back button").ends_with(" ctrl+c"), "{out}");
    assert!(row("Forward button").ends_with(" mouse-forward"), "{out}");
    assert!(row("DPI button").ends_with(" dpi-next"), "{out}");
    // What nobody can choose is in brackets.
    let mode = row("Wheel mode button");
    assert!(mode.contains(" (wheel-mode)  (read only: "), "{out}");
    assert!(out.contains("Layer 2, Back button"), "{out}");
    let left = row("Left button");
    assert!(left.contains("mouse-left  (read only: "), "{out}");

    let (code, out, _) = dcx(dir.path(), &recording, &["keys", NAME, "--json"]);
    assert_eq!(code, 0);
    let device = &json(&out)["device"];
    assert!(device.get("settings").is_none());
    let keys = &device["keys"];
    assert_eq!(keys["has_copy"], false);
    assert_eq!(keys["map"]["value"]["profile"], 1);
    let does = &keys["map"]["value"]["keys"];
    assert_eq!(
        does[3],
        serde_json::json!({ "position": 4, "does": "ctrl+c" })
    );
    assert_eq!(does[8]["does"], "dpi-next");
    assert_eq!(does[11]["does"]["other"], "wheel-mode");
    assert_eq!(keys["places"][3]["name"], "Back button");
    assert!(keys["places"][0]["read_only"].is_string());
}

#[test]
fn a_key_is_changed_and_all_are_put_back_by_a_later_run() {
    let dir = tempfile::tempdir().unwrap();
    let was = click(BACK);
    // Read to find the button, read again for the first copy, then changed.
    let first = start() + &reads(was) + &reads(was) + &changes(was, OFF, OFF);
    let (code, out, err) = dcx(dir.path(), &first, &["key", NAME, "back-button", "off"]);
    assert_eq!((code, out.as_str(), err.as_str()), (0, "Confirmed\n", ""));
    let kept = dir
        .path()
        .join("data")
        .join("device-center")
        .join("key-backups");
    if cfg!(target_os = "linux") {
        assert_eq!(std::fs::read_dir(kept).unwrap().count(), 1);
    }
    // The memory of the mouse rests for a second between two changes. Putting back does not wait for it.
    let mut args = vec![1, BACK, 0];
    args.extend(was);
    let back = profile()
        + &map(2, OFF)
        + &profile()
        + &asks([0x02, 0x0C], &args, &args)
        + &map(2, was)
        + &button(0, 0, BACK, was);
    let recording = start() + &reads(OFF) + &back;
    let (code, out, err) = dcx(dir.path(), &recording, &["keys", NAME, "restore", "--json"]);
    assert_eq!((code, err.as_str()), (0, ""));
    let told = json(&out);
    assert_eq!(told["outcome"], "confirmed");
    assert_eq!(told["device"]["keys"]["has_copy"], true);
    assert_eq!(
        told["device"]["keys"]["map"]["value"]["keys"][3]["does"],
        "mouse-back"
    );
}

#[test]
fn an_older_copy_is_shown_and_used_only_when_chosen() {
    let dir = tempfile::tempdir().unwrap();
    let was = click(BACK);
    let first = start() + &reads(was) + &reads(was) + &changes(was, OFF, OFF);
    assert_eq!(dcx(dir.path(), &first, &["key", NAME, "#4", "off"]).0, 0);
    // The mouse as it was made at another USB port: the same file under another id.
    let app = if cfg!(target_os = "macos") {
        dir.path().join("Library").join("Application Support")
    } else {
        dir.path().join("data")
    };
    let folder = app.join("device-center").join("key-backups");
    let file = std::fs::read_dir(&folder)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let old = "a1b2c3d4".repeat(4);
    std::fs::rename(&file, folder.join(format!("{old}-1.json"))).unwrap();

    let now = start() + &reads(OFF);
    let (code, out, _) = dcx(dir.path(), &now, &["keys", NAME]);
    assert_eq!(code, 0);
    let row = out.lines().find(|l| l.contains("Older copy")).unwrap();
    assert!(
        row.contains("a1b2c3d4, of 20") && row.ends_with("different now: Back button"),
        "{out}"
    );
    let (_, out, _) = dcx(dir.path(), &now, &["keys", NAME, "--json"]);
    let older = &json(&out)["device"]["keys"]["older_copies"];
    assert_eq!(
        (&older[0]["id"], &older[0]["differing"][0]),
        (&old.into(), &4.into())
    );
    assert!(older[0]["made_ms"].is_i64());

    // Nothing is sent before somebody chose.
    let twice = now.clone() + &reads(OFF);
    let (code, _, err) = dcx(dir.path(), &twice, &["key", NAME, "Forward button", "off"]);
    assert_eq!(code, 1);
    assert!(err.contains("There is an older copy"), "{err}");
    let (code, _, err) = dcx(dir.path(), &now, &["keys", NAME, "use-copy", "ffffffff"]);
    assert_eq!(code, 2, "{err}");

    // Read to find the copy, read to choose it, then put back.
    let mut args = vec![1, BACK, 0];
    args.extend(was);
    let back = profile()
        + &map(2, OFF)
        + &profile()
        + &asks([0x02, 0x0C], &args, &args)
        + &map(2, was)
        + &button(0, 0, BACK, was);
    let chosen = twice + &back;
    let restore = ["keys", NAME, "restore", "--copy", "a1b2c3d4"];
    let (code, out, err) = dcx(dir.path(), &chosen, &restore);
    assert_eq!((code, out.as_str(), err.as_str()), (0, "Confirmed\n", ""));
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 2);
}

#[test]
fn a_mouse_has_no_depth() {
    let dir = tempfile::tempdir().unwrap();
    let recording = start() + &reads(click(BACK));
    let (code, _, err) = dcx(
        dir.path(),
        &recording,
        &["depth", NAME, "Back button", "1.5"],
    );
    assert_eq!(code, 1);
    assert!(
        err.contains("How far the keys of this device are pressed cannot be changed"),
        "{err}"
    );
}

#[test]
fn a_button_that_does_not_change_is_named() {
    let dir = tempfile::tempdir().unwrap();
    let was = click(BACK);
    let recording = start() + &reads(was) + &reads(was) + &changes(was, OFF, was);
    let (code, out, _) = dcx(dir.path(), &recording, &["key", NAME, "#4", "off"]);
    assert_eq!(code, 3);
    assert_eq!(
        out,
        "Not confirmed by the device. Back button does mouse-back.\n"
    );
}

#[test]
fn what_cannot_be_done_is_said_and_nothing_is_sent() {
    // Nothing is in the recording after the first reading, or the one for the copy.
    let was = click(BACK);
    let once = start() + &reads(was);
    for (args, code, says) in [
        (
            &["key", NAME, "back button", "fly"][..],
            2,
            "not something a key can do",
        ),
        (
            &["key", NAME, "Side button", "off"],
            2,
            "It has: Left button; Right button",
        ),
        (&["key", NAME, "Left button", "off"], 1, "stay as they are"),
        (
            &["keys", NAME, "restore"],
            1,
            "there is nothing to put back",
        ),
        (&["keys", "Other"], 2, "No mouse or keyboard matches"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let (got, out, err) = dcx(dir.path(), &once, args);
        assert_eq!((got, out.as_str()), (code, ""), "{args:?}: {err}");
        assert!(err.contains(says), "{args:?}: {err}");
    }
    let dir = tempfile::tempdir().unwrap();
    let twice = once + &reads(was);
    let (code, _, err) = dcx(
        dir.path(),
        &twice,
        &["key", NAME, "Back button", "original"],
    );
    assert_eq!(code, 1);
    assert!(err.contains("there is nothing to put back"), "{err}");
}
