//! `dc` on a Cambridge Audio device, end to end on replayed fixtures (`--replay`), in real time.
//!
//! The fixtures are the dc-api session fixtures (`a100_init_derived.txt` and
//! `a100_builtin_eq_derived.txt`, derived-upstream, BudsLink c7d169b) with their 3000 ms status
//! push cut, so the battery is the value the init read. Write frames are the plan's, laid out per
//! the upstream setters (`cambridgeBudsSocket.js` :272-322). Device ids depend on the per-machine
//! key and times on the wall clock, so ids are not asserted and times are masked or matched by
//! prefix.
// Every test drives `--replay`; the file is empty in a build without the `replay` feature.
#![cfg(feature = "replay")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::print_stderr,
    reason = "integration-test helpers outside #[test] functions; stderr shows a failing run's output"
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const INIT: &str = include_str!("../../dc-api/tests/fixtures/a100_init_derived.txt");
const BUILTIN: &str = include_str!("../../dc-api/tests/fixtures/a100_builtin_eq_derived.txt");
const NAME: &str = "Melomania A100 Desk";

/// The fixture without its trailing status push.
fn without_push(text: &str) -> String {
    let cut = text.rfind("3000 in").unwrap();
    text[..cut].to_owned()
}

struct Env {
    dir: tempfile::TempDir,
}

impl Env {
    fn new() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
        }
    }

    fn fixture(&self, name: &str, text: &str) -> PathBuf {
        let path = self.dir.path().join(name);
        std::fs::write(&path, text).unwrap();
        path
    }

    fn run(&self, args: &[&str]) -> Output {
        let output = Command::new(env!("CARGO_BIN_EXE_dc"))
            .env("XDG_DATA_HOME", self.dir.path().join("data"))
            .env("HOME", self.dir.path())
            .env("TZ", "UTC")
            .stdin(Stdio::null())
            .args(args)
            .output()
            .unwrap();
        eprintln!(
            "dc {args:?} -> {:?}\n--- stdout\n{}--- stderr\n{}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        output
    }
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn path(p: &Path) -> &str {
    p.to_str().unwrap()
}

/// The text of the status line `label`, after its padding.
fn line<'a>(text: &'a str, label: &str) -> &'a str {
    let prefix = format!("  {label:<26} ");
    text.lines()
        .find_map(|l| l.strip_prefix(prefix.as_str()))
        .unwrap_or_else(|| panic!("no {label} line in {text}"))
}

#[test]
fn cambridge_status_shows_every_reading_with_freshness() {
    let env = Env::new();
    let fixture = env.fixture("a100.txt", &without_push(INIT));
    let out = env.run(&["--replay", path(&fixture), "status", NAME]);
    assert_eq!(out.status.code(), Some(0));
    let text = stdout(&out);
    assert!(
        text.contains("Melomania A100 Desk (Melomania A100)"),
        "{text}"
    );
    // derived-upstream: the values are the init fixture's replies (cambridgeBudsSocket.js
    // :143-265, c7d169b), as the dc-api session test `init_reads_every_reading_as_snapshot` reads
    // them; each is a polled reply, so "read <time>"
    for (label, value) in [
        ("Battery, left", "72%"),
        ("Battery, right", "65%"),
        ("Battery, case", "40%"),
        ("Firmware", "1.2.0"),
        ("Noise control", "Transparency"),
        ("Equalizer", "Rock (+1.4 +4.8 +1.1 +0.4 +1.4 +0.8 -1.7 dB)"),
        ("Dynamic EQ", "On"),
        ("Gaming mode", "Off"),
        ("Wear detection", "On"),
        ("Mono", "Off"),
        ("Sleep mode", "Off"),
        ("Voice prompts", "English"),
        ("Auto power off", "60 minutes"),
        ("LDAC", "On (read only; change it in the maker's app)"),
        ("Touch: left single", "Play/pause"),
        ("Touch: right single", "Play/pause"),
        ("Touch: left double", "Next track"),
        ("Touch: right double", "Previous track"),
        ("Touch: left triple", "Nothing"),
        ("Touch: right triple", "Nothing"),
        ("Touch: left long", "Noise control"),
        ("Touch: right long", "Voice assistant"),
    ] {
        let shown = line(&text, label);
        assert!(
            shown.starts_with(&format!("{value}  read ")),
            "{label}: {shown}"
        );
    }
    // none of the Sony lines is shown for a Cambridge device
    for sony in ["Listening mode", "Focus on voice", "DSEE", "Paired devices"] {
        assert!(!text.contains(sony), "{sony} in {text}");
    }
}

#[test]
fn cambridge_builtin_eq_status_says_bands_not_in_use() {
    let env = Env::new();
    let fixture = env.fixture("a100.txt", &without_push(BUILTIN));
    let out = env.run(&["--replay", path(&fixture), "status", NAME]);
    assert_eq!(out.status.code(), Some(0));
    let text = stdout(&out);
    assert!(
        line(&text, "Equalizer")
            .starts_with("built-in preset 0x01; the user bands are not in use  read "),
        "{text}"
    );
}

#[test]
fn eq_bands_takes_tenths_and_refuses_a_second_decimal() {
    let env = Env::new();
    // the stream holds no SET frame: a refusal sends nothing
    let fixture = env.fixture("a100.txt", &without_push(INIT));
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        NAME,
        "cambridge",
        "eq-bands",
        "1.25",
        "0",
        "0",
        "0",
        "0",
        "0",
        "-1.7",
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("\"1.25\""),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

// derived-upstream: setNoiseControl :272-274 (SET 0x000e [mode]), GET 0x000d, replies 0x010e and
// 0x010d (config :60-81), c7d169b; the same frames as the dc-api test
// `noise_control_confirmed_by_get_reply`.
const SET_ANC: &str = "ff 04 00 01 0b 9e 00 0e 01";
const SET_ANC_REPLY: &str = "ff 04 00 01 0b 9e 01 0e 01";
const GET_NOISE: &str = "ff 04 00 00 0b 9e 00 0d";

#[test]
fn set_noise_control_confirmed() {
    let env = Env::new();
    let tail = format!(
        "3100 out {SET_ANC}\n3120 in {SET_ANC_REPLY}\n3200 out {GET_NOISE}\n\
         3220 in ff 04 00 01 0b 9e 01 0d 01\n"
    );
    let fixture = env.fixture("a100.txt", &format!("{}{tail}", without_push(INIT)));
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        NAME,
        "cambridge",
        "noise-control",
        "anc",
    ]);
    let text = stdout(&out);
    assert!(
        text.contains("Waiting for Melomania A100 Desk to confirm…"),
        "{text}"
    );
    assert!(text.lines().any(|l| l == "Confirmed"), "{text}");
    assert_eq!(out.status.code(), Some(0));
}

#[test]
fn set_not_confirmed_exits_3_and_names_the_value_it_is_still_on() {
    let env = Env::new();
    // the GET still says 02 (Transparency)
    let tail = format!(
        "3100 out {SET_ANC}\n3120 in {SET_ANC_REPLY}\n3200 out {GET_NOISE}\n\
         3220 in ff 04 00 01 0b 9e 01 0d 02\n"
    );
    let fixture = env.fixture("a100.txt", &format!("{}{tail}", without_push(INIT)));
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        NAME,
        "cambridge",
        "noise-control",
        "anc",
    ]);
    assert_eq!(out.status.code(), Some(3));
    assert!(
        stdout(&out).contains("Not confirmed: still on Transparency (read "),
        "{}",
        stdout(&out)
    );
}

#[test]
fn set_touch_custom_is_not_offered() {
    let env = Env::new();
    let fixture = env.fixture("a100.txt", &without_push(INIT));
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        NAME,
        "cambridge",
        "touch",
        "--side",
        "left",
        "--gesture",
        "single",
        "custom",
    ]);
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn a_sony_setting_on_a_cambridge_device_is_refused_with_its_reason() {
    let env = Env::new();
    // nothing flattened into `dc set`: `dsee on` is the Sony command, refused here
    let fixture = env.fixture("a100.txt", &without_push(INIT));
    let out = env.run(&["--replay", path(&fixture), "set", NAME, "dsee", "on"]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("is not available on Melomania A100"),
        "{stderr}"
    );
}
