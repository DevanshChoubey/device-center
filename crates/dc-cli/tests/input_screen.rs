//! `dcx input screen` on recordings, run as a process: a `SteelSeries` Apex Pro TKL that says when it has its own screen back. The recordings are
//! synthetic, as `mdapex` 2d194462 `PROTOCOL.md` L68-L69 has them; nobody did this with Device Center on a real one.
#![cfg(feature = "replay")]
#![allow(
    clippy::unwrap_used,
    reason = "integration-test helpers outside #[test] functions"
)]

use std::fmt::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

const PICTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../dc-app/tests/pictures/holiday.png"
);
const DEVICE: &str = "device 1038 1628\n";
const NAME: &str = "SteelSeries Apex Pro TKL (2023)";

fn line(word: &str, head: &[u8], length: usize) -> String {
    let mut line = word.to_owned();
    for at in 0..length {
        write!(line, " {:02x}", head.get(at).unwrap_or(&0)).unwrap();
    }
    line + "\n"
}

/// The keyboard, and that it is there: it says what one key does.
fn there() -> String {
    DEVICE.to_owned() + &line("out", &[0xB6, 0, 1, 4], 644) + &line("in", &[0xB6, 0, 0, 1, 4], 644)
}

/// The keyboard is asked for its own screen, and says that it has it.
fn back() -> String {
    line("out", &[0, 0x1F, 0x82], 65) + &line("in", &[0, 0x1F, 0, 0x82], 65)
}

fn dcx(dir: &Path, recording: &str, args: &[&str]) -> Command {
    let path = dir.join("keyboard.txt");
    std::fs::write(&path, recording).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_dcx"));
    command
        .env("XDG_DATA_HOME", dir.join("data"))
        .env("HOME", dir)
        .env("APPDATA", dir.join("data"))
        .env("TZ", "UTC")
        .arg("--replay")
        .arg(path)
        .args(["input", "screen"])
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command
}

fn run(recording: &str, args: &[&str]) -> (i32, String, String) {
    let dir = tempfile::tempdir().unwrap();
    let out = dcx(dir.path(), recording, args).output().unwrap();
    let text = |bytes| String::from_utf8(bytes).unwrap();
    (
        out.status.code().unwrap(),
        text(out.stdout),
        text(out.stderr),
    )
}

#[test]
fn it_says_what_it_does_and_who_tried_it() {
    let (code, out, err) = run(&there(), &[NAME]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("Nothing is stored in the keyboard"), "{out}");
    assert!(out.contains("Others have done this on this model; we have not."));
}

#[test]
fn a_device_without_a_screen_says_so() {
    let (code, _, err) = run("device 1038 1836\n", &["SteelSeries Aerox 3", "back"]);
    assert_eq!(code, 1, "{err}");
}

#[test]
fn its_own_screen_comes_back_and_the_keyboard_says_so() {
    let (code, out, err) = run(&(there() + &back()), &[NAME, "back"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("The keyboard confirmed that it has its own screen back."));
    // It says nothing.
    let silent = there() + &line("out", &[0, 0x1F, 0x82], 65) + "silent\n";
    let (code, out, err) = run(&silent, &[NAME, "back"]);
    assert_eq!(code, 3, "{out}{err}");
    assert!(err.contains("did not confirm"), "{err}");
}

#[test]
fn what_is_no_picture_is_never_sent() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
    let (code, _, err) = run(&there(), &[NAME, "show", path]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("not a PNG. Save it as PNG first"), "{err}");
    let (code, _, _) = run(&there(), &[NAME, "show", PICTURE, "--for", "2"]);
    assert_eq!(code, 2);
}

/// Ctrl-C, a terminal that is closed, and a system that shuts down.
#[cfg(unix)]
#[test]
fn a_picture_stays_until_it_is_to_end_and_then_the_screen_goes_back() {
    use std::io::{BufRead as _, BufReader, Read as _};

    let picture = dc_api::input_devices::read_picture(Path::new(PICTURE)).unwrap();
    let head = [&[0x1F, 0x81][..], picture.swapped().rows()].concat();
    let recording = there() + &line("out", &head, 644) + &back();
    for signal in ["-INT", "-HUP", "-TERM"] {
        let dir = tempfile::tempdir().unwrap();
        let args = [NAME, "show", PICTURE, "--swap", "--for", "60"];
        let mut child = dcx(dir.path(), &recording, &args).spawn().unwrap();
        let mut out = BufReader::new(child.stdout.take().unwrap());
        let mut said = String::new();
        out.read_line(&mut said).unwrap();
        assert!(said.contains("does not say whether it shows it"), "{said}");
        let note =
            || std::fs::read_to_string(dir.path().join("data/device-center/input-screens.json"));
        assert_ne!(note().unwrap(), "[]");
        let pid = child.id().to_string();
        let sent = Command::new("kill").args([signal, &pid]).status().unwrap();
        assert!(sent.success());
        out.read_to_string(&mut said).unwrap();
        assert_eq!(child.wait().unwrap().code(), Some(0), "{signal}: {said}");
        assert!(
            said.contains("confirmed that it has its own screen back"),
            "{signal}: {said}"
        );
        assert_eq!(note().unwrap(), "[]");
    }
}
