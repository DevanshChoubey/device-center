//! `dcx` on a Google Fast Pair device, end to end, on replayed fixtures (`--replay`), in real time.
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

// derived-upstream: gfpsSocket.js :48-165 (the init exchange), gfpsDevice.js :59-85, c7d169b; the
// levels, text and model ID are the fixture's synthetic inputs (see the fixture's note)
const GFPS_BUDS: &str = include_str!("../../dc-api/tests/fixtures/gfps_buds_init_derived.txt");
const GFPS_HEADPHONES: &str =
    include_str!("../../dc-api/tests/fixtures/gfps_headphones_init_derived.txt");
// observed: Pixel Buds Pro 2, dc-protocol gfps/captures/noise_control.txt (08 12 with the notification's
// version, UI toggles and settable byte, the target bit, then 16 zero bytes)
const GFPS_SET_TRANSPARENCY: &str =
    "08 12 00 14 01 e8 e8 80 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00";
// derived-upstream: gfpsSocket.js:_parseData :129-149 (08 13 reports the state), c7d169b
const GFPS_NOTIFY_TRANSPARENCY: &str = "08 13 00 04 01 e8 e8 80";

#[test]
fn gfps_status_shows_every_reading_with_freshness() {
    let env = Env::new();
    let fixture = env.fixture("buds.txt", GFPS_BUDS);
    let out = env.run(&["--replay", path(&fixture), "status", "Trail Buds"]);
    assert_eq!(out.status.code(), Some(0));
    let text = stdout(&out);
    assert!(text.contains("Trail Buds (Fast Pair device)"), "{text}");
    for (label, value, how) in [
        // pushes are "live", our GET's answer is "read"
        ("Battery, left", "87%", "live, "),
        ("Battery, right", "65%", "live, "),
        ("Noise control", "Noise Cancelling", "read "),
        (
            "Noise control modes",
            "Off, Transparency, Adaptive, Noise Cancelling",
            "read ",
        ),
        ("Fast Pair model ID", "0xAABBCC", "live, "),
    ] {
        let shown = status_line(&text, label);
        assert!(
            shown.starts_with(&format!("{value}  {how}")),
            "{label}: {shown}"
        );
    }
    // the case level is 0x7f: the device does not know it, which is neither 0% nor a value
    assert!(
        status_line(&text, "Battery, case").starts_with("—  "),
        "{text}"
    );
    // none of the Sony or Galaxy lines is shown
    for other in ["Listening mode", "Focus on voice", "DSEE", "Wear"] {
        assert!(!text.contains(other), "{other} in {text}");
    }
}

#[test]
fn gfps_without_a_noise_control_answer_says_so() {
    let env = Env::new();
    let fixture = env.fixture("cans.txt", GFPS_HEADPHONES);
    let out = env.run(&["--replay", path(&fixture), "status", "Desk Cans"]);
    assert_eq!(out.status.code(), Some(0));
    let text = stdout(&out);
    assert!(
        status_line(&text, "Battery").starts_with("82% (charging)  live, "),
        "{text}"
    );
    assert_eq!(
        status_line(&text, "Noise control"),
        "—  the device did not reply"
    );
}

#[test]
fn gfps_set_noise_confirmed() {
    let env = Env::new();
    let tail = format!("1000 out {GFPS_SET_TRANSPARENCY}\n1100 in {GFPS_NOTIFY_TRANSPARENCY}\n");
    let fixture = env.fixture("buds.txt", &format!("{GFPS_BUDS}{tail}"));
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Trail Buds",
        "fast-pair",
        "noise-control",
        "transparency",
    ]);
    let text = stdout(&out);
    assert!(
        text.contains("Waiting for Trail Buds to confirm…"),
        "{text}"
    );
    assert!(text.lines().any(|l| l == "Confirmed"), "{text}");
    assert_eq!(out.status.code(), Some(0));
}

#[test]
fn gfps_set_unsettable_exits_1() {
    let env = Env::new();
    // the device offers off and noise cancelling only (0x28); the stream holds no SET frame, so a
    // refusal sends nothing
    let text = GFPS_BUDS.replace("08 13 00 04 01 e8 e8 08", "08 13 00 04 01 28 28 08");
    let fixture = env.fixture("buds.txt", &text);
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Trail Buds",
        "fast-pair",
        "noise-control",
        "adaptive",
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).contains("Adaptive noise control is not available on Fast Pair device."),
        "{}",
        stderr(&out)
    );
}

// observed: Pixel Buds Pro 2, dc-protocol gfps/captures/noise_control.txt (the modes stay listed and
// none is settable while nobody wears them, and a SET is then refused)
#[test]
fn gfps_set_while_not_worn_says_so_and_sends_nothing() {
    let env = Env::new();
    let text = GFPS_BUDS.replace("08 13 00 04 01 e8 e8 08", "08 13 00 04 01 e8 00 20");
    let fixture = env.fixture("buds.txt", &text);
    let args = ["--replay", path(&fixture)];
    let out = env.run(&[&args[..], &["status", "Trail Buds"]].concat());
    assert!(
        status_line(&stdout(&out), "Noise control modes")
            .starts_with("Off, Transparency, Adaptive, Noise Cancelling  read "),
    );
    let set = [
        "set",
        "Trail Buds",
        "fast-pair",
        "noise-control",
        "adaptive",
    ];
    let out = env.run(&[&args[..], &set].concat());
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).contains(
            "was not changed: the device does not allow this change right now; it may have to be worn."
        ),
        "{}",
        stderr(&out)
    );
}

#[test]
fn gfps_set_refused_by_the_device_exits_1() {
    let env = Env::new();
    // observed: a Pixel Buds Pro refuses a SET with reason 0 (the same file)
    let tail = format!("1000 out {GFPS_SET_TRANSPARENCY}\n1100 in ff 02 00 03 00 08 12\n");
    let fixture = env.fixture("buds.txt", &format!("{GFPS_BUDS}{tail}"));
    let set = [
        "--replay",
        path(&fixture),
        "set",
        "Trail Buds",
        "fast-pair",
        "noise-control",
        "transparency",
    ];
    let out = env.run(&set);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).contains("was not changed: the device refused the change"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn gfps_set_not_confirmed_exits_3() {
    let env = Env::new();
    // the device answers with the unchanged state: Noise Cancelling, not Transparency
    let tail = format!("1000 out {GFPS_SET_TRANSPARENCY}\n1100 in 08 13 00 04 01 e8 e8 08\n");
    let fixture = env.fixture("buds.txt", &format!("{GFPS_BUDS}{tail}"));
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Trail Buds",
        "fast-pair",
        "noise-control",
        "transparency",
    ]);
    assert_eq!(out.status.code(), Some(3));
    assert!(
        stdout(&out).contains("Not confirmed: still on Noise Cancelling ("),
        "{}",
        stdout(&out)
    );
}

#[test]
fn gfps_set_before_any_notification_says_it_has_not_reported() {
    let env = Env::new();
    let fixture = env.fixture("cans.txt", GFPS_HEADPHONES);
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Desk Cans",
        "fast-pair",
        "noise-control",
        "off",
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).contains("has not reported its current noise control yet"),
        "{}",
        stderr(&out)
    );
}
