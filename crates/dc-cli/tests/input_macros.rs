//! `dcx input macros`, run as a process: what is refused before a mouse is asked, and a mouse that says that it stores none.
//! Its answers are synthetic, in the layout `docs/research/stored-macros.md` describes. The whole way of a macro into a mouse
//! is tested in dc-api, with the same conversations.
#![cfg(feature = "replay")]
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "integration-test helpers outside #[test] functions"
)]

use std::fmt::Write as _;
use std::process::{Command, Output, Stdio};

const NAME: &str = "Razer Basilisk V3 Pro";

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

fn asks(status: u8, command: [u8; 2], question: &[u8], answer: &[u8]) -> String {
    line("out", 0, command, question) + &line("in", status, command, answer)
}

/// A mouse without a memory for macros: it answers "not supported", also when it is asked again, or yes with zeros.
fn without_memory(refuses: bool) -> String {
    let ask = |status| asks(status, [0x06, 0x8E], &[0; 14], &[0; 14]);
    let said = if refuses { ask(5).repeat(2) } else { ask(2) };
    "device 1532 00ab\n".to_owned()
        + &asks(2, [0x07, 0x80], &[0, 0], &[0, 0xD9])
        + &asks(2, [0x07, 0x84], &[0, 0], &[0, 0])
        + &said
}

fn dcx(args: &[&str]) -> (i32, String, String) {
    dcx_on(&without_memory(true), args)
}

fn dcx_on(recording: &str, args: &[&str]) -> (i32, String, String) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mouse.txt");
    std::fs::write(&path, recording).unwrap();
    let Output {
        status,
        stdout,
        stderr,
    } = Command::new(env!("CARGO_BIN_EXE_dcx"))
        .env("XDG_DATA_HOME", dir.path().join("data"))
        .env("HOME", dir.path())
        .env("APPDATA", dir.path().join("data"))
        .arg("--replay")
        .arg(&path)
        .args(["input", "macros"])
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

#[test]
fn a_mouse_without_the_memory_says_so() {
    for refuses in [true, false] {
        let (code, out, err) = dcx_on(&without_memory(refuses), &[NAME]);
        assert_eq!(code, 1, "{out}{err}");
        assert!(err.contains("no memory for macros"), "{err}");
        assert!(!out.contains("Room for"), "{out}");
    }

    let (code, out, _) = dcx(&[NAME, "--json"]);
    assert_eq!(code, 1);
    let said: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(said["device"]["macros"]["reading"]["state"], "unsupported");
}

#[test]
fn what_is_no_macro_is_refused_before_the_mouse_is_asked() {
    for (steps, why) in [
        (&["dpi-up"][..], "not a step of a macro"),
        (&["ctrl+nothing"], "not a step of a macro"),
        (&["a:5001"], "A wait can be at most 5 s"),
        (&["a", "--times", "21"], "played 1 to 20 times"),
        (&["a:5000", "--times", "7"], "at most 30 s"),
        (
            &["a", "--times", "2", "--while-held"],
            "cannot be used with",
        ),
        (&[], "required"),
    ] {
        let args: Vec<&str> = [NAME, "store", "thumb-button"]
            .into_iter()
            .chain(steps.iter().copied())
            .collect();
        let (code, out, err) = dcx(&args);
        assert_eq!((code, out.as_str()), (2, ""), "{steps:?}: {err}");
        assert!(err.contains(why), "{steps:?}: {err}");
    }
}

#[test]
fn the_help_says_what_is_never_deleted_and_never_sent() {
    let (code, out, _) = dcx(&["delete", "--help"]);
    assert_eq!(code, 0);
    assert!(
        out.contains("Macros of other programs are never deleted"),
        "{out}"
    );
    let (code, out, _) = dcx(&["forget", "--help"]);
    assert_eq!(code, 0);
    assert!(out.contains("Nothing is sent to the mouse"), "{out}");
}
