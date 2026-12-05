//! `dcx` on Pixel Buds, end to end, on replayed fixtures (`--replay`), in real time.
#![cfg(feature = "replay")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::print_stderr,
    reason = "integration-test helpers outside #[test] functions; stderr shows a failing run's output"
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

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
        let output = Command::new(env!("CARGO_BIN_EXE_dcx"))
            .env("XDG_DATA_HOME", self.dir.path().join("data"))
            .env("HOME", self.dir.path())
            .env("TZ", "UTC")
            .stdin(Stdio::null())
            .args(args)
            .output()
            .unwrap();
        eprintln!(
            "dcx {args:?} -> {:?}\n--- stdout\n{}--- stderr\n{}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        output
    }
}

fn path(p: &Path) -> &str {
    p.to_str().unwrap()
}

fn stdout(o: &Output) -> String {
    String::from_utf8(o.stdout.clone()).unwrap()
}

fn stderr(o: &Output) -> String {
    String::from_utf8(o.stderr.clone()).unwrap()
}

/// The text after `label` on its status line.
fn status_line<'a>(text: &'a str, label: &str) -> &'a str {
    let prefix = format!("  {label:<26} ");
    text.lines()
        .find_map(|l| l.strip_prefix(prefix.as_str()))
        .unwrap_or_else(|| panic!("no {label} line in {text}"))
}

const PIXEL_INIT: &str = include_str!("../../dc-api/tests/fixtures/pixel_buds_init_derived.txt");

/// The init exchange of the Pixel fixture (up to the last read, at 240 ms), without its pushes,
/// so a write can follow it.
fn pixel_init_only() -> String {
    let kept: Vec<&str> = PIXEL_INIT
        .lines()
        .filter(|l| {
            l.split_whitespace()
                .next()
                .and_then(|t| t.parse::<u64>().ok())
                .is_none_or(|t| t <= 240)
        })
        .collect();
    format!("{}\n", kept.join("\n"))
}

// derived-upstream: googleBudsProtocol.js and googleBudsSocket.js:325-398, c7d169b, computed by an
// independent script (the same frames as the dc-api session tests `writes.rs`): write ANC state 1
// (off) with call id 101, its reply, the read of setting 13 with call id 102 and the reply that
// holds ANC state 1.
const PIXEL_WRITE_OFF: &str = "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 1d 9a 8c 9e 2a 04 22 02 68 01 30 00 38 65 e0 bf f8 e1 7e";
const PIXEL_WRITE_OK: &str =
    "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 1d 9a 8c 9e 2a 00 30 00 38 65 ae 9d 33 76 7e";
const PIXEL_READ_BACK: &str = "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 0d 30 00 38 66 86 73 c5 14 7e";
const PIXEL_BACK_OFF: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 04 22 02 68 01 30 00 38 66 7a b9 15 5e 7e";
// the same read-back with ANC state 2 (noise cancelling): the buds kept the old mode
const PIXEL_BACK_OLD: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 04 22 02 68 02 30 00 38 66 aa c3 b5 19 7e";

fn pixel_write(back: &str) -> String {
    format!(
        "{}1000 out {PIXEL_WRITE_OFF}\n1040 in {PIXEL_WRITE_OK}\n1041 out {PIXEL_READ_BACK}\n\
         1100 in {back}\n",
        pixel_init_only()
    )
}

// derived-upstream: the replies of pixel_buds_init_derived.txt (googleBudsSocket.js:69-196 chain,
// c7d169b): software info 1.2.300, runtime L72 not charging, R65 charging, case 40, gesture loop of
// off, transparency and noise cancelling, ANC state 2, volume EQ on, EQ [5,3,0,0,0] (BassBoost per
// googleBudsConfig.js:65-70), last saved [-1,0,4,2,0]; each a polled reply except the battery.
#[test]
fn pixel_status_shows_every_reading_with_freshness() {
    let env = Env::new();
    let fixture = env.fixture("buds.txt", &pixel_init_only());
    let out = env.run(&["--replay", path(&fixture), "status", "Pocket Buds"]);
    assert_eq!(out.status.code(), Some(0));
    let text = stdout(&out);
    assert!(text.contains("Pocket Buds (Pixel Buds)"), "{text}");
    for (label, value, how) in [
        ("Battery, left", "72%", "live, "),
        ("Battery, right", "65% (charging)", "live, "),
        ("Battery, case", "40%", "live, "),
        ("Firmware", "1.2.300", "read "),
        ("Noise control", "Noise cancelling", "read "),
        (
            "Noise control modes",
            "Off, Transparency, Noise cancelling",
            "read ",
        ),
        ("Volume EQ", "On", "read "),
        ("Equalizer", "Bass Boost (+5 +3 0 0 0 dB)", "read "),
        ("Last saved equalizer", "-1 0 +4 +2 0 dB", "read "),
    ] {
        let shown = status_line(&text, label);
        assert!(
            shown.starts_with(&format!("{value}  {how}")),
            "{label}: {shown}"
        );
    }
    // none of the Sony lines is shown for a Pixel device
    for sony in ["Listening mode", "Focus on voice", "DSEE", "Paired devices"] {
        assert!(!text.contains(sony), "{sony} in {text}");
    }
}

#[test]
fn set_pixel_noise_control_confirmed() {
    let env = Env::new();
    let fixture = env.fixture("buds.txt", &pixel_write(PIXEL_BACK_OFF));
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Pocket Buds",
        "pixel",
        "noise-control",
        "off",
    ]);
    let text = stdout(&out);
    assert!(
        text.contains("Waiting for Pocket Buds to confirm…"),
        "{text}"
    );
    assert!(text.lines().any(|l| l == "Confirmed"), "{text}");
    assert_eq!(out.status.code(), Some(0));
}

#[test]
fn set_pixel_not_confirmed_exits_3_and_names_the_value_it_is_still_on() {
    let env = Env::new();
    let fixture = env.fixture("buds.txt", &pixel_write(PIXEL_BACK_OLD));
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Pocket Buds",
        "pixel",
        "noise-control",
        "off",
    ]);
    assert_eq!(out.status.code(), Some(3));
    assert!(
        stdout(&out).contains("Not confirmed: still on Noise cancelling (read "),
        "{}",
        stdout(&out)
    );
}

#[test]
fn set_pixel_eq_bands_rejects_seven_before_any_connection() {
    let env = Env::new();
    // no fixture exists: clap refuses first, and nothing is opened
    let out = env.run(&[
        "--replay",
        "/nonexistent/buds.txt",
        "set",
        "Pocket Buds",
        "pixel",
        "eq-bands",
        "1,2,3,4,5,6,0",
    ]);
    assert_eq!(out.status.code(), Some(2));
    assert!(!stdout(&out).contains("Waiting for"), "{}", stdout(&out));
}

#[test]
fn set_pixel_adaptive_not_offered_exits_1() {
    let env = Env::new();
    // the stream holds no write frame: a refusal sends nothing
    let fixture = env.fixture("buds.txt", &pixel_init_only());
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Pocket Buds",
        "pixel",
        "noise-control",
        "adaptive",
    ]);
    assert_eq!(out.status.code(), Some(1));
    // the fixture's gesture loop offers off, transparency and noise cancelling only
    assert!(
        stderr(&out).contains("Adaptive noise control is not available on Pixel Buds."),
        "{}",
        stderr(&out)
    );
    assert!(!stdout(&out).contains("Waiting for"), "{}", stdout(&out));
}

#[test]
fn a_sony_setting_on_a_pixel_device_is_refused_with_its_reason() {
    let env = Env::new();
    let fixture = env.fixture("buds.txt", &pixel_init_only());
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Pocket Buds",
        "dsee",
        "on",
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).contains("Sony headphone settings is not available on Pixel Buds."),
        "{}",
        stderr(&out)
    );
}
