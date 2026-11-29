//! `dc` end to end, on replayed fixtures (`--replay`), in real time.
//!
//! The fixtures are built here from the Task 8 init exchange (`xm4_init_derived.txt`,
//! derived-upstream) plus hand-computed frames, each with its provenance next to it. Device ids
//! depend on the per-machine key (a fresh one per test, in a temporary data directory), so they
//! are checked for their shape only, never as literal values (rule A6).
//!
//! `assert_cmd` is not available offline here; the tests run the built binary with
//! `std::process::Command` (`CARGO_BIN_EXE_dc`).

// clippy's test allowances cover `#[test]` functions only; the helpers here are test code too.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::print_stderr,
    reason = "integration-test helpers outside #[test] functions; stderr shows a failing run's output"
)]

#[cfg(unix)]
use std::io::Read as _;
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::process::Child;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

const INIT: &str = include_str!("../../dc-api/tests/fixtures/xm4_init_derived.txt");

// derived-upstream: sonySocketV1.js:setAmbientSoundControl (WH-1000XM4 has wind noise reduction:
// 68 02 11 02 00 01 00 0c for Ambient, voice off, level 12), then our read-back GET
// (_getAmbientSoundControl, asm type 02), each acknowledged by the device; c7d169b, computed by
// hand from the framing algorithm (the frames of the dc-api session test
// `write_confirmed_by_read_back`). Our seq after init is 0. The read-back is our deviation (rule
// A5), not upstream.
const SET_AMBIENT_12: &str = "1000 out 3e 0c 00 00 00 00 08 68 02 11 02 00 01 00 0c 9e 3c\n\
1010 in 3e 01 01 00 00 00 00 02 3c\n\
1010 out 3e 0c 01 00 00 00 02 66 02 77 3c\n\
1020 in 3e 01 00 00 00 00 00 01 3c\n";
// derived-upstream: sonySocketV1.js:_parseAmbientSoundControl (m0 01, m1 02, m2 00 = Ambient,
// voice 00, level 0c), device seq 0, acknowledged with seq 1; c7d169b, computed by hand.
const RET_AMBIENT_12: &str = "1030 in 3e 0c 00 00 00 00 08 67 02 01 02 00 01 00 0c 8d 3c\n\
1030 out 3e 01 01 00 00 00 00 02 3c\n";

/// The message for a busy control channel (plan Task 10, "Copy").
const BUSY: &str = "Another app is using the control channel of Studio Cans (WH-1000XM4). Close it \
(for example: systemctl --user stop sonyd) and try again.";

struct Env {
    dir: tempfile::TempDir,
}

impl Env {
    fn new() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
        }
    }

    /// Writes a fixture into the temporary directory.
    fn fixture(&self, name: &str, text: &str) -> PathBuf {
        let path = self.dir.path().join(name);
        std::fs::write(&path, text).unwrap();
        path
    }

    fn dc(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_dc"));
        // The id key goes to a temporary data directory, never the real one.
        command
            .env("XDG_DATA_HOME", self.dir.path().join("data"))
            .env("HOME", self.dir.path())
            .env("TZ", "UTC")
            .stdin(Stdio::null());
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        let output = self.dc().args(args).output().unwrap();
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

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

fn path(p: &Path) -> &str {
    p.to_str().unwrap()
}

fn is_short_id(word: &str) -> bool {
    word.len() == 8
        && word
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

#[test]
fn status_shows_freshness_for_every_value() {
    let env = Env::new();
    let fixture = env.fixture("init.txt", INIT);
    let out = env.run(&["--replay", path(&fixture), "status", "Studio Cans"]);
    assert_eq!(out.status.code(), Some(0));
    let text = stdout(&out);
    // derived-upstream: the replies of xm4_init_derived.txt (sonySocketV1.js:_parseBatteryStatus
    // 72% not charging, _parseAmbientSoundControl Noise Cancelling level 0 voice off,
    // _parseEqualizer Custom1, _parseDeviceInfoFirmware 2.5.0), each a polled reply
    assert!(text.contains("72%  read "), "{text}");
    assert!(text.contains("Noise Cancelling"), "{text}");
    assert!(text.contains("2.5.0"), "{text}");
    assert!(text.contains("Custom 1"), "{text}");
    assert!(text.contains("WH-1000XM4"), "{text}");
    // Every value line carries its freshness.
    for label in [
        "Battery",
        "Listening mode",
        "Ambient level",
        "Focus on voice",
        "Equalizer",
        "Firmware",
    ] {
        let line = text
            .lines()
            .find(|l| l.trim_start().starts_with(label))
            .unwrap_or_else(|| panic!("no {label} line in {text}"));
        assert!(line.contains("  read "), "{line}");
    }
}

#[test]
fn set_not_confirmed_exits_3() {
    let env = Env::new();
    // The device acknowledges the SET and the read-back GET but never reports the new value.
    let fixture = env.fixture("set.txt", &format!("{INIT}{SET_AMBIENT_12}"));
    let started = Instant::now();
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Studio Cans",
        "mode",
        "ambient",
        "--level",
        "12",
    ]);
    let text = stdout(&out);
    assert!(
        text.contains("Waiting for Studio Cans to confirm…"),
        "{text}"
    );
    // our deviation (rule A5), not upstream: the last confirmed value stays shown
    assert!(
        text.contains("Not confirmed: still on Noise Cancelling"),
        "{text}"
    );
    assert_eq!(out.status.code(), Some(3));
    // The read-back waits 5 s (sonySocketBase.js:waitForResponse default timeout).
    assert!(started.elapsed() >= Duration::from_secs(5));
}

#[test]
fn set_confirmed_by_the_device() {
    let env = Env::new();
    let fixture = env.fixture(
        "set.txt",
        &format!("{INIT}{SET_AMBIENT_12}{RET_AMBIENT_12}"),
    );
    // --voice is not given: it is taken from the confirmed reading (off), never defaulted.
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Studio Cans",
        "mode",
        "ambient",
        "--level",
        "12",
    ]);
    let text = stdout(&out);
    assert!(
        text.contains("Waiting for Studio Cans to confirm…"),
        "{text}"
    );
    assert!(text.lines().any(|l| l == "Confirmed"), "{text}");
    assert_eq!(out.status.code(), Some(0));
}

#[test]
fn ambiguous_device_lists_candidates() {
    let env = Env::new();
    let first = env.fixture("a.txt", INIT);
    let second = env.fixture(
        "b.txt",
        &INIT.replace(
            "# address: 02:00:00:00:00:01",
            "# address: 02:00:00:00:00:02",
        ),
    );
    let out = env.run(&[
        "--replay",
        path(&first),
        "--replay",
        path(&second),
        "status",
        "Studio Cans",
    ]);
    assert_eq!(out.status.code(), Some(2));
    let text = stderr(&out);
    assert!(text.contains("Studio Cans"), "{text}");
    let ids: Vec<&str> = text
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| is_short_id(w))
        .collect();
    assert_eq!(ids.len(), 2, "{text}");
    assert_ne!(ids[0], ids[1]);
}

#[test]
fn busy_channel_message() {
    let env = Env::new();
    let fixture = env.fixture(
        "busy.txt",
        &INIT.replace(
            "# model: WH-1000XM4\n",
            "# model: WH-1000XM4\n# replay: busy\n",
        ),
    );
    let out = env.run(&["--replay", path(&fixture), "status", "Studio Cans"]);
    let all = format!("{}{}", stdout(&out), stderr(&out));
    assert!(all.contains(BUSY), "{all}");
    assert_eq!(out.status.code(), Some(1));
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Studio Cans",
        "eq",
        "bass_boost",
    ]);
    let all = format!("{}{}", stdout(&out), stderr(&out));
    assert!(all.contains(BUSY), "{all}");
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn list_shows_id_name_model_and_link_then_id_prefix_selects() {
    let env = Env::new();
    let fixture = env.fixture("init.txt", INIT);
    let out = env.run(&["--replay", path(&fixture), "list"]);
    assert_eq!(out.status.code(), Some(0));
    let text = stdout(&out);
    let line = text.lines().find(|l| l.contains("Studio Cans")).unwrap();
    let id = line.split_whitespace().next().unwrap();
    assert!(is_short_id(id), "{line}");
    assert!(line.contains("WH-1000XM4"), "{line}");
    assert!(line.contains("connected"), "{line}");
    // An id prefix of at least four hex characters selects the device.
    let out = env.run(&["--replay", path(&fixture), "status", &id[..4]]);
    assert_eq!(out.status.code(), Some(0));
    assert!(stdout(&out).contains("72%  read "));
}

#[test]
fn unknown_device_says_what_to_do() {
    let env = Env::new();
    let fixture = env.fixture("init.txt", INIT);
    let out = env.run(&["--replay", path(&fixture), "status", "Nope"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("dc list"), "{}", stderr(&out));
    // Three hex characters are too short for an id prefix, and are no device's name.
    let out = env.run(&["--replay", path(&fixture), "status", "abc"]);
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn trace_frames_says_so_and_never_prints_address_or_name() {
    let env = Env::new();
    let fixture = env.fixture("init.txt", INIT);
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "--trace-frames",
        "status",
        "Studio Cans",
    ]);
    assert_eq!(out.status.code(), Some(0));
    let text = stderr(&out);
    assert!(text.contains("Frame tracing is on"), "{text}");
    // derived-upstream: the protocol-info GET, the first frame of xm4_init_derived.txt
    assert!(
        text.contains("out 3e 0c 00 00 00 00 02 00 00 0e 3c"),
        "{text}"
    );
    assert!(!text.contains("Studio Cans"), "{text}");
    assert!(!text.contains("02:00:00:00:00:01"), "{text}");
    let out = env.run(&["--replay", path(&fixture), "status", "Studio Cans"]);
    assert!(
        !stderr(&out).contains("3e 0c"),
        "frames printed without --trace-frames"
    );
}

/// Starts a long-running `dc` command with its output piped.
#[cfg(unix)]
fn spawn(env: &Env, args: &[&str]) -> Child {
    env.dc()
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

#[cfg(unix)]
fn wait_until(what: &str, mut condition: impl FnMut() -> bool) {
    let started = Instant::now();
    while !condition() {
        assert!(
            started.elapsed() < Duration::from_secs(30),
            "timed out: {what}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(unix)]
fn interrupt(child: &Child) {
    let status = Command::new("kill")
        .args(["-INT", &child.id().to_string()])
        .status()
        .unwrap();
    assert!(status.success());
}

#[cfg(unix)]
fn finish(mut child: Child) -> (Option<i32>, String, String) {
    let status = child.wait().unwrap();
    let mut out = String::new();
    child
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut out)
        .unwrap();
    let mut err = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut err)
        .unwrap();
    eprintln!("--- stdout\n{out}--- stderr\n{err}");
    (status.code(), out, err)
}

#[cfg(unix)]
#[test]
fn record_writes_a_replayable_fixture_with_address_and_name_replaced() {
    let env = Env::new();
    // A recording of a replay has the fixture's own address and name, so this test uses others
    // to see them replaced.
    let source = INIT
        .replace(
            "# address: 02:00:00:00:00:01",
            "# address: 02:00:00:00:00:09",
        )
        .replace("# name: Studio Cans", "# name: Test Buds Nine");
    let fixture = env.fixture("init.txt", &source);
    let out_path = env.dir.path().join("recorded.txt");
    let expected_lines = INIT.lines().filter(|l| !l.starts_with('#')).count();
    let child = spawn(
        &env,
        &[
            "--replay",
            path(&fixture),
            "record",
            "Test Buds Nine",
            "--out",
            path(&out_path),
        ],
    );
    wait_until("every chunk recorded", || {
        std::fs::read_to_string(&out_path)
            .is_ok_and(|t| t.lines().filter(|l| !l.starts_with('#')).count() >= expected_lines)
    });
    interrupt(&child);
    let (code, out, err) = finish(child);
    assert_eq!(code, Some(0));
    assert!(out.contains("Recording Test Buds Nine"), "{out}");
    assert!(
        err.contains("check") || out.contains("check"),
        "no reminder to check the file: {out}{err}"
    );
    let recorded = std::fs::read_to_string(&out_path).unwrap();
    assert!(recorded.contains("# provenance: observed\n"), "{recorded}");
    assert!(
        recorded.contains("# address: 02:00:00:00:00:01\n"),
        "{recorded}"
    );
    assert!(recorded.contains("# name: Studio Cans\n"), "{recorded}");
    assert!(recorded.contains("# firmware: (fill in)\n"), "{recorded}");
    assert!(!recorded.contains("02:00:00:00:00:09"), "{recorded}");
    assert!(!recorded.contains("Test Buds Nine"), "{recorded}");
    // Same chunks, same directions, same order as the fixture (times are real, so not compared).
    let chunks = |text: &str| -> Vec<String> {
        text.lines()
            .filter(|l| !l.starts_with('#'))
            .map(|l| l.split_once(' ').unwrap().1.to_owned())
            .collect()
    };
    assert_eq!(chunks(&recorded), chunks(INIT));
    // And it replays.
    let out = env.run(&["--replay", path(&out_path), "status", "Studio Cans"]);
    assert_eq!(out.status.code(), Some(0));
    assert!(stdout(&out).contains("72%  read "));
}

#[cfg(unix)]
#[test]
fn watch_prints_changes_until_interrupted() {
    let env = Env::new();
    let fixture = env.fixture("init.txt", INIT);
    let mut child = spawn(&env, &["--replay", path(&fixture), "watch", "Studio Cans"]);
    let mut stdout = child.stdout.take().unwrap();
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        stdout.read_to_string(&mut text).unwrap();
        text
    });
    // Init takes 120 ms of fixture time; give it ample real time, then stop.
    std::thread::sleep(Duration::from_secs(2));
    interrupt(&child);
    let status = child.wait().unwrap();
    let text = reader.join().unwrap();
    eprintln!("{text}");
    assert_eq!(status.code(), Some(0));
    assert!(text.contains("Ctrl-C"), "{text}");
    assert!(text.contains("72%  read "), "{text}");
    assert!(text.contains("Noise Cancelling"), "{text}");
}
