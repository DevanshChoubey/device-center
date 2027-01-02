//! `dcx` end to end, on replayed fixtures (`--replay`), in real time.
//!
//! The fixtures are built here from the Task 8 init exchange (`xm4_init_derived.txt`,
//! derived-upstream) plus hand-computed frames, each with its provenance next to it. Device ids
//! depend on the per-machine key (a fresh one per test, in a temporary data directory), so they
//! are checked for their shape only, never as literal values (rule A6).
//!
//! `assert_cmd` is not available offline here; the tests run the built binary with
//! `std::process::Command` (`CARGO_BIN_EXE_dcx`).
// Every test drives `--replay`; the file is empty in a build without the `replay` feature.
#![cfg(feature = "replay")]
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

use std::fmt::Write as _;
#[cfg(unix)]
use std::io::{BufRead as _, Read as _};
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::process::Child;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

const INIT: &str = include_str!("../../dc-api/tests/fixtures/xm4_init_derived.txt");
const XM5_INIT: &str = include_str!("../../dc-api/tests/fixtures/xm5_init_derived.txt");
const HOSTS_INIT: &str = include_str!("../../dc-api/tests/fixtures/xm4_settings_hosts_derived.txt");

// derived-upstream: sonySocketV1.js:setAmbientSoundControl (WH-1000XM4 has wind noise reduction:
// 68 02 11 02 00 01 00 0c for Ambient, voice off, level 12), then our read-back GET
// (_getAmbientSoundControl, asm type 02), each acknowledged by the device; c7d169b, computed by
// hand from the framing algorithm (the frames of the dc-api session test
// `write_confirmed_by_read_back`). Our seq after init is 0. The read-back is our deviation (rule
// A5), not upstream.
const SET_AMBIENT_12: &str = "1000 out 3e 0c 01 00 00 00 08 68 02 11 02 00 01 00 0c 9f 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0c 00 00 00 00 02 66 02 76 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n";
// derived-upstream: sonySocketV1.js:_parseAmbientSoundControl (m0 01, m1 02, m2 00 = Ambient,
// voice 00, level 0c), device seq 0, acknowledged with seq 1; c7d169b, computed by hand.
const RET_AMBIENT_12: &str = "1030 in 3e 0c 01 00 00 00 08 67 02 01 02 00 01 00 0c 8e 3c\n\
1030 out 3e 01 00 00 00 00 00 01 3c\n";

/// The message for a busy control channel (plan Task 10, "Copy").
const BUSY: &str = "Another app is using the control channel of Studio Cans (WH-1000XM4). Close it \
(for example: systemctl --user stop sonyd) and try again.";

struct Env {
    dir: tempfile::TempDir,
}

impl Env {
    fn new() -> Self {
        Self {
            // Short: macOS allows 104 bytes for a socket path under TMPDIR.
            dir: tempfile::Builder::new().prefix("dc").tempdir().unwrap(),
        }
    }

    /// Writes a fixture into the temporary directory.
    fn fixture(&self, name: &str, text: &str) -> PathBuf {
        let path = self.dir.path().join(name);
        std::fs::write(&path, text).unwrap();
        path
    }

    fn dc(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_dcx"));
        // The id key goes to a temporary data directory, never the real one.
        command
            .env("XDG_DATA_HOME", self.dir.path().join("data"))
            .env("HOME", self.dir.path())
            .env("APPDATA", self.dir.path().join("data"))
            // Where a running app listens: the first on Linux, the second on macOS. Kept in the
            // temporary directory, so `dcx` never reaches the user's own running app (seen
            // 2026-12-07: with Device Center 0.1.8 running, `dcx list` here asked it instead).
            .env("XDG_RUNTIME_DIR", self.dir.path())
            .env("TMPDIR", self.dir.path())
            .env("TZ", "UTC")
            .stdin(Stdio::null());
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        let output = self.dc().args(args).output().unwrap();
        eprintln!(
            "dcx {args:?} -> {:?}\n--- stdout\n{}--- stderr\n{}",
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

/// With the system Bluetooth service out of reach (the `testing` seam, so no run of this test
/// reaches a real radio on any system), `dcx` says it could not start.
#[test]
fn without_a_bluetooth_service_dcx_could_not_start() {
    let env = Env::new();
    let out = env
        .dc()
        .env("DC_TEST_NO_SYSTEM_BLUETOOTH", "1")
        // Belt and braces on Linux: no system bus either, should the seam ever break.
        .env("DBUS_SYSTEM_BUS_ADDRESS", "unix:path=/nonexistent")
        .arg("list")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(stdout(&out), "");
    assert_eq!(
        stderr(&out),
        "device-center could not start: Bluetooth error: Bluetooth stack error: the system \
         Bluetooth service is out of reach (test seam DC_TEST_NO_SYSTEM_BLUETOOTH)\n"
    );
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

/// The busy-channel remedy for a Galaxy device. Provenance: owner-approved copy, 2026-11-30.
const GALAXY_BUSY: &str =
    "Another app is using the earbuds' control channel; close it and try again";

#[test]
fn galaxy_busy_does_not_mention_sonyd() {
    let env = Env::new();
    let fixture = env.fixture("busy_buds.txt", &format!("{GALAXY_HEADER}# replay: busy\n"));
    for args in [
        &["status", "Pocket Buds"][..],
        &["set", "Pocket Buds", "noise-control", "ambient"][..],
    ] {
        let mut full = vec!["--replay", path(&fixture)];
        full.extend_from_slice(args);
        let out = env.run(&full);
        let all = format!("{}{}", stdout(&out), stderr(&out));
        assert!(all.contains(GALAXY_BUSY), "{all}");
        assert!(!all.contains("sonyd"), "{all}");
        assert_eq!(out.status.code(), Some(1), "{all}");
    }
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
    assert!(stderr(&out).contains("dcx list"), "{}", stderr(&out));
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

/// Starts a long-running `dcx` command with its output piped.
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
    // Rule A6: a recording of a replay is our own session's output re-recorded, not captured
    // from a device, so it is never stamped observed (the earlier assertion encoded the wrong
    // behaviour). It is pending until a person gives it real provenance.
    assert!(recorded.contains("# provenance: pending\n"), "{recorded}");
    assert!(!recorded.contains("observed"), "{recorded}");
    assert!(recorded.contains("# recorded-from: replay"), "{recorded}");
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

/// Reads what the child prints, and interrupts it once `shown` is true of the text so far. After
/// a minute it is interrupted anyway, and the caller's assertions say what is missing.
#[cfg(unix)]
fn interrupt_after(
    child: &mut std::process::Child,
    shown: impl Fn(&str) -> bool,
) -> (std::process::ExitStatus, String) {
    let stdout = std::io::BufReader::new(child.stdout.take().unwrap());
    let (send, lines) = std::sync::mpsc::channel();
    let reader = std::thread::spawn(move || {
        for line in stdout.lines() {
            if send.send(line.unwrap()).is_err() {
                break;
            }
        }
    });
    let deadline = Instant::now() + Duration::from_secs(60);
    let mut text = String::new();
    while !shown(&text) {
        let left = deadline.saturating_duration_since(Instant::now());
        let Ok(line) = lines.recv_timeout(left) else {
            break;
        };
        text.push_str(&line);
        text.push('\n');
    }
    interrupt(child);
    let status = child.wait().unwrap();
    for line in lines {
        text.push_str(&line);
        text.push('\n');
    }
    reader.join().unwrap();
    (status, text)
}

#[cfg(unix)]
#[test]
fn watch_prints_changes_until_interrupted() {
    let env = Env::new();
    let fixture = env.fixture("init.txt", INIT);
    let mut child = spawn(&env, &["--replay", path(&fixture), "watch", "Studio Cans"]);
    let (status, text) = interrupt_after(&mut child, |text| {
        text.contains("72%  read ") && text.contains("Noise Cancelling")
    });
    eprintln!("{text}");
    assert_eq!(status.code(), Some(0));
    assert!(text.contains("Ctrl-C"), "{text}");
    assert!(text.contains("72%  read "), "{text}");
    assert!(text.contains("Noise Cancelling"), "{text}");
}

/// A Sony v1 frame, by the upstream algorithm (sonySocketBase.js `_encodeSonyMessage`, c7d169b):
/// `3E ‖ esc(kind, seq, len u32 BE, payload, checksum) ‖ 3C`, checksum the byte sum mod 256,
/// and 3C/3D/3E escaped as `3D, b & EF`.
#[cfg(unix)]
fn sony_frame(kind: u8, seq: u8, payload: &[u8]) -> Vec<u8> {
    let mut body = vec![kind, seq];
    body.extend_from_slice(&u32::try_from(payload.len()).unwrap().to_be_bytes());
    body.extend_from_slice(payload);
    let sum = body.iter().fold(0u8, |s, &b| s.wrapping_add(b));
    body.push(sum);
    let mut out = vec![0x3e];
    for b in body {
        if (0x3c..=0x3e).contains(&b) {
            out.extend([0x3d, b & 0xef]);
        } else {
            out.push(b);
        }
    }
    out.push(0x3c);
    out
}

#[cfg(unix)]
fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The phone a multipoint headset reports in its paired-host list (fictional, rule E8 range).
#[cfg(unix)]
const PHONE_MAC: &str = "02:00:00:AB:CD:EF";
#[cfg(unix)]
const PHONE_NAME: &str = "Pixel Phone";

/// derived-upstream: sonySocketV1.js `_parseDeviceList` (:724-790) and the `PERI_NTFY_PARAM` case of
/// `handleMessageType2` (:915-920), sonyConfig.js `PTV1T2.PERI_NTFY_PARAM` = 0x39, BudsLink commit
/// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5: a command-2 frame with payload `39 01 <count>`, then
/// per host 17 ASCII address bytes, a connected byte, a name length and the name, then one
/// playback byte. The host's address and name are fictional.
#[cfg(unix)]
fn device_list_frame() -> Vec<u8> {
    let mut payload = vec![0x39, 0x01, 0x01];
    payload.extend_from_slice(PHONE_MAC.as_bytes());
    payload.push(0x01);
    payload.push(u8::try_from(PHONE_NAME.len()).unwrap());
    payload.extend_from_slice(PHONE_NAME.as_bytes());
    payload.push(0x01);
    sony_frame(0x0e, 0x00, &payload)
}

/// Records `extra` lines after the init exchange and returns (code, stdout, stderr, file).
#[cfg(unix)]
fn record_with(env: &Env, extra: &str) -> (Option<i32>, String, String, String) {
    let source = format!("{INIT}{extra}");
    let fixture = env.fixture("extra.txt", &source);
    let out_path = env.dir.path().join("recorded.txt");
    let expected_lines = source.lines().filter(|l| !l.starts_with('#')).count();
    let child = spawn(
        env,
        &[
            "--replay",
            path(&fixture),
            "record",
            "Studio Cans",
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
    (code, out, err, std::fs::read_to_string(&out_path).unwrap())
}

#[cfg(unix)]
#[test]
fn record_masks_paired_host_addresses_and_names_inside_frames() {
    let env = Env::new();
    // Our ACK of the device's seq-0 command is seq 1 with an empty payload (as in INIT).
    let extra = format!(
        "200 in {}\n200 out 3e 01 01 00 00 00 00 02 3c\n",
        hex(&device_list_frame())
    );
    let (code, _, err, recorded) = record_with(&env, &extra);
    assert_eq!(code, Some(0));
    assert!(!recorded.contains(&hex(PHONE_MAC.as_bytes())), "{recorded}");
    // No part of the host's own digits is left (its `02:00:00` prefix is the rule E8 range,
    // which every placeholder shares).
    assert!(
        !recorded.contains(&hex(&PHONE_MAC.as_bytes()[8..])),
        "{recorded}"
    );
    assert!(
        !recorded.contains(&hex(PHONE_NAME.as_bytes())),
        "{recorded}"
    );
    assert!(recorded.contains(&hex(b"02:00:00:00:00:02")), "{recorded}");
    assert!(!recorded.contains("# warning:"), "{recorded}");
    assert!(
        recorded.contains("header address and name replaced"),
        "{recorded}"
    );
    assert!(err.contains("masked"), "{err}");
    // The masked frame is still a valid frame: same length, checksum recomputed, so the
    // session acknowledges it on replay and the exchange replays to the end.
    let masked = recorded
        .lines()
        .find(|l| l.contains(" in ") && l.contains(&hex(b"02:00:00:00:00:02")))
        .unwrap();
    let bytes: Vec<u8> = masked
        .split(' ')
        .skip(2)
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect();
    assert_eq!(bytes.len(), device_list_frame().len());
    let mut payload = vec![0x39, 0x01, 0x01];
    payload.extend_from_slice(b"02:00:00:00:00:02");
    payload.extend_from_slice(&[0x01, 0x0b]);
    payload.extend_from_slice(b"***********");
    payload.push(0x01);
    assert_eq!(bytes, sony_frame(0x0e, 0x00, &payload));
    let out_path = env.dir.path().join("recorded.txt");
    let out = env.run(&["--replay", path(&out_path), "status", "Studio Cans"]);
    assert_eq!(out.status.code(), Some(0));
}

#[cfg(unix)]
#[test]
fn record_flags_the_file_when_an_address_cannot_be_masked() {
    let env = Env::new();
    // Bytes outside any frame (the session discards them), holding an address split over two
    // chunks: they cannot be masked as part of a frame, so the file must say so.
    let mac = PHONE_MAC.as_bytes();
    let extra = format!("200 in {}\n210 in {}\n", hex(&mac[..6]), hex(&mac[6..]));
    let (code, _, err, recorded) = record_with(&env, &extra);
    assert_eq!(code, Some(0));
    assert!(recorded.contains("# warning:"), "{recorded}");
    assert!(err.contains("could not be confirmed fully masked"), "{err}");
    // The warning is a header line: the file still parses and replays.
    let out_path = env.dir.path().join("recorded.txt");
    let out = env.run(&["--replay", path(&out_path), "status", "Studio Cans"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
}

// Frames of the writes below, copied from the dc-api session tests (`settings.rs`, "Frames of the
// writes below"), which computed them by hand from the framing algorithm. derived-upstream: the
// SET payloads are laid out as sonySocketV1.js builds them (setPauseWhenTakenOff F8 03 00 <v>,
// setAudioUpsampling E8 02 00 <v>, setSpeakToChatConfig FC 05 00 <sens> 00 <timeout>), the
// read-back GETs and the replies as the init reads them and the parse functions read them
// (F6 03 / F7 03, E6 02 / E7 02, FA 05 / FB 05), commit c7d169b. The read-back is our deviation
// (rule A5), not upstream.
// Pause on to off, then the reply says off.
const SET_PAUSE_OFF: &str = "1000 out 3e 0c 01 00 00 00 04 f8 03 00 00 0c 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0c 00 00 00 00 02 f6 03 07 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n";
const RET_PAUSE_OFF: &str = "1030 in 3e 0c 01 00 00 00 04 f7 03 00 00 0b 3c\n\
1030 out 3e 01 00 00 00 00 00 01 3c\n";
// DSEE off to on, but the reply says off (E7 02 00 00).
const SET_DSEE_ON: &str = "1000 out 3e 0c 01 00 00 00 04 e8 02 00 01 fc 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0c 00 00 00 00 02 e6 02 f6 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n";
const RET_DSEE_OFF: &str = "1030 in 3e 0c 01 00 00 00 04 e7 02 00 00 fa 3c\n\
1030 out 3e 01 00 00 00 00 00 01 3c\n";
// Speak-to-chat configuration Low (02), Long (02): the same frames as the dc-api High/Long ones
// with the sensitivity byte 01 -> 02 and the checksum +1 (0x17 -> 0x18 for the SET, 0x16 -> 0x17
// for the reply), computed by hand. The init reads High/Long, so Long is the part the command
// does not give and must keep.
const SET_CONFIG_LOW_LONG: &str = "1000 out 3e 0c 01 00 00 00 06 fc 05 00 02 00 02 18 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0c 00 00 00 00 02 fa 05 0d 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n";
const RET_CONFIG_LOW_LONG: &str = "1030 in 3e 0c 01 00 00 00 06 fb 05 00 02 00 02 17 3c\n\
1030 out 3e 01 00 00 00 00 00 01 3c\n";

/// The label of a status line: the text before the first double space.
fn label_of(line: &str) -> &str {
    line.trim_start().split("  ").next().unwrap_or("")
}

fn status_line<'a>(text: &'a str, label: &str) -> &'a str {
    text.lines()
        .find(|l| label_of(l) == label)
        .unwrap_or_else(|| panic!("no {label} line in {text}"))
}

#[test]
fn status_shows_new_settings_with_freshness() {
    let env = Env::new();
    let fixture = env.fixture("init.txt", INIT);
    let out = env.run(&["--replay", path(&fixture), "status", "Studio Cans"]);
    assert_eq!(out.status.code(), Some(0));
    let text = stdout(&out);
    // derived-upstream: the settings replies of xm4_init_derived.txt (header "settings-reads"),
    // laid out as sonySocketV1.js reads them (_parseSpeakToChatEnable off, _parseSpeakToChatConfig
    // High/Long, _parseAudioUpsampling off, _parsePauseWhenTakenOff on, _parseAutomaticPowerOff
    // enabled and not by time on the XM4, _parseVoiceNotifications on, _parseDeviceList empty),
    // c7d169b
    for (label, value) in [
        ("Speak-to-chat", "Off"),
        ("Speak-to-chat sensitivity", "High"),
        ("Speak-to-chat duration", "Long"),
        ("DSEE", "Off"),
        ("Pause when taken off", "On"),
        ("Auto power off", "When taken off"),
        ("Voice notifications", "On"),
        ("Paired devices", "none connected"),
    ] {
        let line = status_line(&text, label);
        let shown = line.trim_start()[label.len()..].trim_start();
        assert!(
            shown.starts_with(&format!("{value}  read ")),
            "{label}: {line}"
        );
    }
}

#[test]
fn set_pause_confirmed() {
    let env = Env::new();
    let fixture = env.fixture("set.txt", &format!("{INIT}{SET_PAUSE_OFF}{RET_PAUSE_OFF}"));
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Studio Cans",
        "pause-when-taken-off",
        "off",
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
fn set_dsee_not_confirmed_says_what_it_is_still_on() {
    let env = Env::new();
    let fixture = env.fixture("set.txt", &format!("{INIT}{SET_DSEE_ON}{RET_DSEE_OFF}"));
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Studio Cans",
        "dsee",
        "on",
    ]);
    let text = stdout(&out);
    // our deviation (rule A5), not upstream: the last confirmed value stays shown
    assert!(
        text.contains("Not confirmed: still on Off (read "),
        "{text}"
    );
    assert_eq!(out.status.code(), Some(3));
}

#[test]
fn set_speak_to_chat_config_keeps_known_part() {
    let env = Env::new();
    // --duration is not given: it is taken from the confirmed reading (Long), never defaulted; a
    // different duration would be a frame the lockstep replay does not hold.
    let fixture = env.fixture(
        "set.txt",
        &format!("{INIT}{SET_CONFIG_LOW_LONG}{RET_CONFIG_LOW_LONG}"),
    );
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Studio Cans",
        "speak-to-chat-config",
        "--sensitivity",
        "low",
    ]);
    let text = stdout(&out);
    assert!(text.lines().any(|l| l == "Confirmed"), "{text}");
    assert_eq!(out.status.code(), Some(0));
}

#[test]
fn set_speak_to_chat_config_refuses_unknown_part() {
    let env = Env::new();
    // The configuration reply (and its ACK) never arrives, so the reading is "no reply" and the
    // duration cannot be kept.
    let mut silent = String::new();
    for line in INIT.lines().filter(|l| !l.starts_with("240 ")) {
        silent.push_str(line);
        silent.push('\n');
    }
    let fixture = env.fixture("silent.txt", &silent);
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Studio Cans",
        "speak-to-chat-config",
        "--sensitivity",
        "low",
    ]);
    let err = stderr(&out);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        err.contains("speak-to-chat configuration of Studio Cans (WH-1000XM4) is not known"),
        "{err}"
    );
    assert!(err.contains("--duration"), "{err}");
    assert!(!stdout(&out).contains("Waiting"), "{}", stdout(&out));
}

#[test]
fn speak_to_chat_config_needs_a_flag() {
    let env = Env::new();
    let fixture = env.fixture("init.txt", INIT);
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Studio Cans",
        "speak-to-chat-config",
    ]);
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn auto_power_off_times_refused_on_xm4() {
    let env = Env::new();
    // The stream holds no SET frame: a frame written would never be answered.
    let fixture = env.fixture("init.txt", INIT);
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Studio Cans",
        "auto-power-off",
        "30m",
    ]);
    // derived-upstream: deviceConfigs/WH-1000XM4.js has "when taken off", not timed power off
    // (c7d169b). The exit code is the one every FeatureNotOnModel refusal returns (1).
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).contains("Timed auto power off is not available on WH-1000XM4."),
        "{}",
        stderr(&out)
    );
    // The refusal is made before anything is sent, so no "Waiting for ..." line is printed;
    // nothing is confirmed and the exit code is 1, not 3.
    assert!(!stdout(&out).contains("Waiting for"), "{}", stdout(&out));
    assert!(!stdout(&out).contains("Confirmed"), "{}", stdout(&out));
}

#[test]
fn paired_devices_line_has_no_address() {
    let env = Env::new();
    let fixture = env.fixture("hosts.txt", HOSTS_INIT);
    let out = env.run(&["--replay", path(&fixture), "status", "Studio Cans"]);
    assert_eq!(out.status.code(), Some(0));
    let text = stdout(&out);
    // derived-upstream: _parseDeviceList of the reply in xm4_settings_hosts_derived.txt: Test
    // Laptop (connected, playing) and Test Phone (not connected), made-up names and addresses;
    // only connected hosts are shown (c7d169b)
    let line = status_line(&text, "Paired devices");
    assert!(
        line.trim_start()["Paired devices".len()..]
            .trim_start()
            .starts_with("Test Laptop (playing)  read "),
        "{line}"
    );
    assert!(!text.contains("Test Phone"), "{text}");
    for shown in [text, stderr(&out)] {
        assert!(!shown.contains("02:00:00:aa"), "{shown}");
    }
}

/// [`INIT`] with every frame from the battery reply on (80 ms) delayed by `by_ms`, so the first
/// answers arrive and the battery's does not for a while. Only the times change: the frames and
/// the header (`derived-upstream`, commit c7d169b) are the fixture's own.
#[cfg(unix)]
fn init_with_delayed_battery(by_ms: u64) -> String {
    INIT.lines()
        .map(|line| {
            let (at, rest) = line.split_once(' ').unwrap_or((line, ""));
            match at.parse::<u64>() {
                Ok(t) if t >= 80 => format!("{} {rest}\n", t + by_ms),
                Ok(_) | Err(_) => format!("{line}\n"),
            }
        })
        .collect()
}

/// `line` without the `HH:MM:SS  ` prefix `watch` puts on the lines it prints after the first
/// block (the first block has none).
#[cfg(unix)]
fn without_stamp(line: &str) -> &str {
    let line = line.trim_start();
    let bytes = line.as_bytes();
    let stamped = bytes.len() > 10
        && bytes[..8].iter().enumerate().all(|(i, b)| {
            if i % 3 == 2 {
                *b == b':'
            } else {
                b.is_ascii_digit()
            }
        })
        && &bytes[8..10] == b"  ";
    if stamped {
        line[10..].trim_start()
    } else {
        line
    }
}

/// The last line of `text` that shows the reading `label`, stamped or not.
#[cfg(unix)]
fn last_line_for<'a>(text: &'a str, label: &str) -> Option<&'a str> {
    text.lines().rfind(|l| without_stamp(l).starts_with(label))
}

// derived-doc: the stamp format is `dcx watch`'s own: follow.rs prints `{time}` before
// `render::value_line` (render.rs:352, two spaces then the label), `time` being `HH:MM:SS`
// (2026-11-30). The transcript is made up in that format.
#[cfg(unix)]
#[test]
fn last_line_for_sees_stamped_lines() {
    let text = "  Listening mode             —  the device is not connected\n\
                06:31:46  Studio Cans (WH-1000XM4), id df010f9c: connected since 06:31:46\n\
                06:31:46  Listening mode             —  not read yet\n";
    let line = last_line_for(text, "Listening mode");
    assert_eq!(
        line.map(without_stamp),
        Some("Listening mode             —  not read yet")
    );
}

// our rule A1 (specified behaviour): while the link is up and the battery has not answered, the
// readings say "not read yet", never "not connected". The fixture's replies are
// derived-upstream (xm4_init_derived.txt header, commit c7d169b); only the battery's time moves.
#[cfg(unix)]
#[test]
fn status_during_init_says_not_read_yet() {
    let env = Env::new();
    let fixture = env.fixture("slow.txt", &init_with_delayed_battery(200));
    let mut child = spawn(&env, &["--replay", path(&fixture), "watch", "Studio Cans"]);
    let mut stdout = child.stdout.take().unwrap();
    let seen = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let sink = std::sync::Arc::clone(&seen);
    let reader = std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        while let Ok(n) = stdout.read(&mut buf) {
            if n == 0 {
                break;
            }
            sink.lock()
                .unwrap()
                .push_str(&String::from_utf8_lossy(&buf[..n]));
        }
    });
    // The link comes up at once; the battery answers 200 ms later (the session waits 300 ms
    // for an ack, so a longer delay would end the replayed link). Stop once it has answered.
    wait_until("the battery answered", || {
        seen.lock().unwrap().contains("72%  read ")
    });
    interrupt(&child);
    let status = child.wait().unwrap();
    reader.join().unwrap();
    let text = seen.lock().unwrap().clone();
    eprintln!("{text}");
    assert_eq!(status.code(), Some(0));
    // The first block is printed when `watch` starts, which may be before the link is up (then it
    // truthfully says "connecting" and "not connected"). Only what follows "connected since" is
    // about the link being up; there, up to the battery's answer, the part's last line is the
    // stamped "not read yet".
    let after_link_up = text
        .lines()
        .skip_while(|l| !l.contains("connected since"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(after_link_up.contains("connected since"), "{text}");
    let before = after_link_up.split("72%  read ").next().unwrap_or_default();
    // The split cuts the battery's own answer line in two; drop that partial line.
    let before = before.rsplit_once('\n').map_or("", |(lines, _)| lines);
    for label in ["Listening mode", "Battery"] {
        let line = last_line_for(before, label)
            .unwrap_or_else(|| panic!("no {label} line before the battery answered: {text}"));
        assert!(line.contains("—  not read yet"), "{line}");
    }
    // Once the session's link is up, nothing says the device is not connected.
    assert!(
        !after_link_up.contains("the device is not connected"),
        "{text}"
    );
    assert!(text.contains("72%  read "), "{text}");
}

#[test]
fn log_never_prints_address_or_name() {
    let env = Env::new();
    // INIT is the fixture above (address 02:00:00:00:00:01, name "Studio Cans", model
    // WH-1000XM4); dc_api::testing builds the modalias from its `# model:` header.
    let fixture = env.fixture("init.txt", INIT);
    let out = env.run(&["--replay", path(&fixture), "--log", "debug", "list"]);
    let err = stderr(&out);
    assert!(err.contains("listed"), "{err}");
    assert!(err.contains("bluetooth:v054Cp0D58"), "{err}"); // built from the model header
    assert!(err.contains("matched"), "{err}");
    assert!(
        !err.contains("02:00:00:00:00:01")
            && !err.contains("02_00_00_00_00_01")
            && !err.contains("02-00-00-00-00-01"),
        "{err}"
    );
    assert!(!err.contains("Studio Cans"), "{err}");
}

#[test]
fn no_log_by_default() {
    let env = Env::new();
    let fixture = env.fixture("init.txt", INIT);
    assert!(!stderr(&env.run(&["--replay", path(&fixture), "list"])).contains("listed"));
}

// ---- Galaxy Buds Pro -------------------------------------------------------------------------

const GALAXY_HEADER: &str = "# provenance: derived-upstream\n# model: Galaxy Buds Pro\n\
# address: 02:00:00:00:00:01\n# name: Pocket Buds\n";
// derived-upstream: galaxyBudsSocket.js:postConnectInitialization (0x61, empty payload) and
// _sendManagerInfo ([01 01 22]), c7d169b; CRC-16/XMODEM of the id and payload, low byte first,
// computed with an independent python script (the same frames as the dc-api session tests).
const GALAXY_OUT_STATUS: &str = "fd 03 00 61 87 7c dd";
const GALAXY_OUT_MANAGER_INFO: &str = "fd 06 00 88 01 01 22 da 58 dd";
// derived-doc: GalaxyBudsClient `DEBUG_GET_ALL_DATA = 38`, commit 591e7243; CRC by an
// independent script. The session asks for it once after the manager info.
const GALAXY_OUT_ALL_DATA: &str = "fd 03 00 26 a4 44 dd";
// derived-upstream: _parseExtendedStatusUpdate :526-690 (Pro branch, revision 9, 37 bytes), c7d169b.
// Bytes 2, 3, 7 = 72, 65, 40 percent; byte 6 = 0x13: left high nibble 1 (Wearing), right low nibble
// 3 (Case) per GalaxyBudsEarDetectionState (galaxyBudsConfig.js :134-140); byte 12 = 0x02 Ambient
// sound; 23 = ambient level 2; 24 = noise-cancelling level 1; 9 = 3 -> EQ Dynamic; 10 = 0 touch
// lock off; 11 = 0x21 touch and hold left noise control, right voice assistant (GalaxyBudsPro.js
// touchOptions); 21 = 0x56 noise cycle (left off+anc, right ambient+anc); 26, 27 = 01 01 detect
// conversations on, 10 s (configureWindow.js:249-250); 29 = 0x10 stereo balance 16; 31 = 01 double
// tap volume on; 32 = 00 one earbud off; 33-35 = 01 32 02 ambient customization on, left 3, right
// 2, tone 2; 36 = 00 sidetone off. Values fictional; CRC by the same independent script.
const GALAXY_STATUS: &str = "fd 28 00 61 09 00 48 41 01 00 13 28 00 03 00 21 02 00 00 00 00 00 00 \
00 00 56 00 02 01 00 01 01 00 10 00 01 00 01 32 02 00 6e be dd";
// derived-upstream: the same frame as a revision 4 status of 29 bytes, which carries no sidetone
// (_parseExtendedStatusUpdate :630-642 needs revision 9), c7d169b; CRC by the same script.
const GALAXY_STATUS_REV4: &str = "fd 20 00 61 04 00 48 41 01 00 12 28 00 03 00 21 02 00 00 00 00 \
00 00 00 00 56 00 02 01 00 01 01 00 00 b2 dd";
// derived-upstream: setNCModes :727-731 sends [1] for noise reduction (id 0x78); the device
// answers with a 0x77 update (processData :142-218), c7d169b; CRCs by the same script.
const GALAXY_SET_NOISE_REDUCTION: &str = "fd 04 00 78 01 d1 91 dd";
const GALAXY_PUSH_NOISE_REDUCTION: &str = "fd 04 00 77 01 ef 81 dd";

fn galaxy_init(status: &str) -> String {
    format!(
        "{GALAXY_HEADER}0 out {GALAXY_OUT_STATUS}\n40 in {status}\n41 out {GALAXY_OUT_MANAGER_INFO}\n41 out {GALAXY_OUT_ALL_DATA}\n"
    )
}

/// The text of the Galaxy status line `label`, after its padding.
fn galaxy_line<'a>(text: &'a str, label: &str) -> &'a str {
    let prefix = format!("  {label:<26} ");
    text.lines()
        .find_map(|l| l.strip_prefix(prefix.as_str()))
        .unwrap_or_else(|| panic!("no {label} line in {text}"))
}

#[test]
fn galaxy_status_shows_every_reading_with_freshness() {
    let env = Env::new();
    let fixture = env.fixture("buds.txt", &galaxy_init(GALAXY_STATUS));
    let out = env.run(&["--replay", path(&fixture), "status", "Pocket Buds"]);
    assert_eq!(out.status.code(), Some(0));
    let text = stdout(&out);
    assert!(text.contains("Pocket Buds (Galaxy Buds Pro)"), "{text}");
    // every value but the wear is one the dc-api session tests read from the same layout (reads.rs,
    // init_reads_every_pro_reading_as_snapshot, which has wear byte 0x12); here wear byte 6 is
    // 0x13. Each is a polled reply: "read <time>"
    for (label, value) in [
        ("Battery, left", "72%"),
        ("Battery, right", "65%"),
        ("Battery, case", "40%"),
        ("Wear", "Left in ear, right in case"),
        ("Noise control", "Ambient Sound"),
        ("Ambient level", "2"),
        ("Noise reduction level", "1"),
        (
            "Noise control cycle",
            "Left Off, Noise Cancelling; right Ambient Sound, Noise Cancelling",
        ),
        ("Detect conversations", "On"),
        ("Conversation timeout", "10 seconds"),
        ("Equalizer", "Dynamic"),
        ("Stereo balance", "16 of 32"),
        ("Touch lock", "Off"),
        (
            "Touch and hold",
            "Left noise control, right voice assistant",
        ),
        ("Sidetone", "Off"),
        ("Noise control with one earbud", "Off"),
        ("Double tap volume", "On"),
        ("Ambient customization", "On, left 3, right 2, tone 2"),
        // derived-doc: GalaxyBudsClient ExtendedStatusUpdateDecoder.cs:340 (byte 8), 9896f5e; it is 00
        ("Low latency", "Off"),
    ] {
        let shown = galaxy_line(&text, label);
        assert!(
            shown.starts_with(&format!("{value}  read ")),
            "{label}: {shown}"
        );
    }
    // Two sources and no real pair: the last line says so, in the words the app has.
    assert!(
        text.trim_end().ends_with(
            "As far as we know, nobody has tried these changes on this model yet: equalizer, low latency, noise control \
             cycle. A change counts only when the earbuds confirm it."
        ),
        "{text}"
    );
    // no 0x68 push in this fixture: the firmware says why it has no value, never a default
    assert!(galaxy_line(&text, "Firmware").starts_with("—  "), "{text}");
    // none of the Sony lines is shown for a Galaxy device
    for sony in ["Listening mode", "Focus on voice", "DSEE", "Paired devices"] {
        assert!(!text.contains(sony), "{sony} in {text}");
    }
}

#[test]
fn set_noise_control_confirmed() {
    let env = Env::new();
    let tail = format!(
        "1000 out {GALAXY_SET_NOISE_REDUCTION}\n1000 out {GALAXY_OUT_STATUS}\n\
         1100 in {GALAXY_PUSH_NOISE_REDUCTION}\n"
    );
    let fixture = env.fixture("buds.txt", &format!("{}{tail}", galaxy_init(GALAXY_STATUS)));
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Pocket Buds",
        "noise-control",
        "anc",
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
fn set_not_confirmed_exits_3_and_names_the_value_it_is_still_on() {
    let env = Env::new();
    // the device answers the 0x61 with the unchanged status: Ambient Sound, not Noise Cancelling
    let tail = format!(
        "1000 out {GALAXY_SET_NOISE_REDUCTION}\n1000 out {GALAXY_OUT_STATUS}\n\
         1100 in {GALAXY_STATUS}\n"
    );
    let fixture = env.fixture("buds.txt", &format!("{}{tail}", galaxy_init(GALAXY_STATUS)));
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Pocket Buds",
        "noise-control",
        "anc",
    ]);
    assert_eq!(out.status.code(), Some(3));
    assert!(
        stdout(&out).contains("Not confirmed: still on Ambient Sound (read "),
        "{}",
        stdout(&out)
    );
}

#[test]
fn set_refused_when_not_in_revision_exits_1() {
    let env = Env::new();
    // the stream holds no SET frame: a refusal sends nothing
    let fixture = env.fixture("buds.txt", &galaxy_init(GALAXY_STATUS_REV4));
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Pocket Buds",
        "sidetone",
        "on",
    ]);
    assert_eq!(out.status.code(), Some(1));
    // plan call 8 (our deviation): a field this firmware does not report cannot be confirmed
    assert!(
        stderr(&out).contains(
            "this firmware does not report this setting, so a change could not be confirmed"
        ),
        "{}",
        stderr(&out)
    );
    assert!(!stdout(&out).contains("Confirmed"), "{}", stdout(&out));
    // nothing was sent, so nothing is waiting for the device
    assert!(!stdout(&out).contains("Waiting for"), "{}", stdout(&out));
}

// derived-doc: PairFree data/samsung/test_vectors.json (46e760b), `SM-R180` (Buds Live), the
// recording GalaxyBudsClient (754b6fd, `BudsLive/ExtendedStatusUpdateTests.cs`) tests its parser
// with: revision 9, left 15, right 97, case 100, noise cancelling on.
const GALAXY_LIVE_STATUS: &str = "fd 1c 10 61 09 01 0f 61 01 00 11 64 00 00 00 22 01 00 17 01 17 01 00 00 03 00 10 00 00 02 81 dd";

fn live_init() -> String {
    format!(
        "# provenance: derived-doc\n# model: Galaxy Buds Live\n\
         # address: 02:00:00:00:00:02\n# name: Pocket Live\n\
         0 out {GALAXY_OUT_STATUS}\n40 in {GALAXY_LIVE_STATUS}\n41 out {GALAXY_OUT_MANAGER_INFO}\n\
         41 out {GALAXY_OUT_ALL_DATA}\n"
    )
}

// Rewritten from `unported_model_status_says_not_ported`: every layout is decoded now, so a Buds
// Live is read like the Pro: its batteries are values, and only what the model lacks says so.
#[test]
fn a_live_status_shows_its_batteries_and_what_it_lacks() {
    let env = Env::new();
    let fixture = env.fixture("live.txt", &live_init());
    let out = env.run(&["--replay", path(&fixture), "status", "Pocket Live"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let text = stdout(&out);
    for (label, value) in [
        ("Battery, left", "15%"),
        ("Battery, right", "97%"),
        ("Battery, case", "100%"),
    ] {
        let shown = galaxy_line(&text, label);
        assert!(
            shown.starts_with(&format!("{value}  read ")),
            "{label}: {shown}"
        );
    }
    // derived-upstream: deviceConfigs/GalaxyBudsLive.js features (no `noiseControl`, no
    // `ambientSidetone`), c7d169b: the mode cycle and sidetone are not on this model
    let lacks = "—  not available on Galaxy Buds Live";
    for label in ["Noise control cycle", "Sidetone"] {
        assert_eq!(galaxy_line(&text, label), lacks, "{label}");
    }
    assert!(!text.contains("not supported yet"), "{text}");
}

/// `text` with every `HH:MM:SS` replaced by `hh:mm:ss` (the times are the wall clock of the run).
fn mask_times(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::new();
    let mut i = 0;
    while i < bytes.len() {
        let is_time = bytes.get(i..i + 8).is_some_and(|w| {
            w.iter().enumerate().all(|(k, b)| match k {
                2 | 5 => *b == b':',
                _ => b.is_ascii_digit(),
            })
        });
        if is_time {
            out.push_str("hh:mm:ss");
            i += 8;
        } else {
            out.push(char::from(bytes[i]));
            i += 1;
        }
    }
    out
}

// Expected `dcx status` output for xm4_init_derived.txt, derived by hand (provenance:
// derived-upstream, BudsLink c7d169b, src/lib/devices/sony/). Frame layout: `3e 0c seq len(4)
// payload sum 3e`; payload[0] is the command id. Each value is the parse of one fixture frame
// (line numbers of xm4_init_derived.txt):
//   Battery 72%             line 23, payload 11 00 48 00: _parseBatteryStatus type=payload[1]=0
//                           (single), level=payload[2]=0x48=72, charging=payload[3]=0
//   Listening mode          line 30, payload 67 02 01 02 02 01 00 00: _parseAmbientSoundControl
//                           m0=01, m1=02, m2=02 (not 00/01) gives ANC_ON
//   Ambient level 0 of 20   same frame: level=payload[7]=0 (valid 0..=20)
//   Focus on voice off      same frame: payload[6]=00
//   Equalizer               line 27, payload 57 01 a1 06 0a 0c 0d 0a 09 0b: _parseEqualizer
//                           preset=payload[2]=0xa1 (sonyConfig.js EqualizerPreset.CUSTOM_1), six
//                           bands payload[4..10] minus 10 = 0 +2 +3 0 -1 +1
//   Firmware 2.5.0          line 15, payload 05 02 05 32 2e 35 2e 30: _parseDeviceInfoFirmware
//                           len=payload[2]=5, bytes "2.5.0"
//   Speak-to-chat Off       line 51, payload f7 05 01 00: _parseSpeakToChatEnable
//                           payload[2]=01, payload[3]=00
//   ... sensitivity High    line 55, payload fb 05 00 01 00 02: _parseSpeakToChatConfig
//                           payload[3]=01 (Speak2ChatSensitivity.HIGH)
//   ... duration Long       same frame: payload[5]=02 (Speak2ChatTimeout.LONG)
//   DSEE Off                line 39, payload e7 02 00 00: _parseAudioUpsampling payload[3]=00
//   Pause when taken off On line 43, payload f7 03 00 01: _parsePauseWhenTakenOff payload[3]=01
//   Auto power off          line 47, payload f7 04 01 10 00: _parseAutomaticPowerOff
//                           state=payload[3]=0x10 (AutoPowerOffState.ENABLE), time=payload[4]=0;
//                           WH-1000XM4 has no automaticPowerOffByTime, so no time is shown
//   Voice notifications On  line 35, payload 47 01 01 01: _parseVoiceNotifications payload[3]=01
//   Paired devices          line 58, payload 37 01 00 00: _parseDeviceList deviceCount=payload[2]=0
// Label, layout and wording (column width, "read hh:mm:ss", "Noise Cancelling", "0 of 20",
// "Custom 1, bands ...", "none connected", "When taken off") are copied from
// crates/dc-cli/src/render.rs (its Sony lines are the same at e04c812 and now; only Galaxy
// gating and visibility changed). The header
// line's name and model come from the fixture header (lines 3-5); the id and times are masked.
const SONY_STATUS_BASELINE: &str = "\
Studio Cans (WH-1000XM4), id <ID>: connected since hh:mm:ss
  Battery                    72%  read hh:mm:ss
  Listening mode             Noise Cancelling  read hh:mm:ss
  Ambient level              0 of 20  read hh:mm:ss
  Focus on voice             off  read hh:mm:ss
  Equalizer                  Custom 1, bands 0 +2 +3 0 -1 +1  read hh:mm:ss
  Firmware                   2.5.0  read hh:mm:ss
  Speak-to-chat              Off  read hh:mm:ss
  Speak-to-chat sensitivity  High  read hh:mm:ss
  Speak-to-chat duration     Long  read hh:mm:ss
  DSEE                       Off  read hh:mm:ss
  Pause when taken off       On  read hh:mm:ss
  Auto power off             When taken off  read hh:mm:ss
  Voice notifications        On  read hh:mm:ss
  Paired devices             none connected  read hh:mm:ss
";

#[test]
fn sony_status_output_unchanged() {
    let env = Env::new();
    let fixture = env.fixture("init.txt", INIT);
    let out = env.run(&["--replay", path(&fixture), "status", "Studio Cans"]);
    assert_eq!(out.status.code(), Some(0));
    let text = mask_times(&stdout(&out));
    // the id depends on the per-machine key: checked for its shape, then masked
    let (head, rest) = text.split_once('\n').unwrap();
    let id = head
        .split_once(", id ")
        .unwrap()
        .1
        .split(':')
        .next()
        .unwrap();
    assert!(is_short_id(id), "{head}");
    assert_eq!(
        format!("{}\n{rest}", head.replace(id, "<ID>")),
        SONY_STATUS_BASELINE
    );
    assert_eq!(stderr(&out), "");
}

#[test]
fn a_sony_setting_on_a_galaxy_device_is_refused_with_its_reason() {
    let env = Env::new();
    // the stream holds no SET frame: a refusal sends nothing
    let fixture = env.fixture("buds.txt", &galaxy_init(GALAXY_STATUS));
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Pocket Buds",
        "dsee",
        "on",
    ]);
    assert_eq!(out.status.code(), Some(1));
    // plan call 11 (our design): a Galaxy session has no Sony settings; FeatureNotOnModel names
    // the feature and the model (dc-api `begin`)
    assert!(
        stderr(&out).contains("Sony headphone settings is not available on Galaxy Buds Pro."),
        "{}",
        stderr(&out)
    );
    assert!(!stdout(&out).contains("Waiting for"), "{}", stdout(&out));
}

// galaxy-rf-hotfix: BudsLink's equalizer id (0x56) is Samsung's RF test command. On a model with no two sources for the right
// one, `dcx` refuses the change and says why. The stream holds no SET frame: a refusal sends nothing. (Moved from the Buds Pro,
// which takes it since 2026-12-25.)
// derived-upstream: a first Galaxy Buds' status, as in dc-api session/galaxy/tests/layouts.rs `BUDS`.
#[test]
fn a_galaxy_equalizer_change_is_refused_with_its_reason() {
    let env = Env::new();
    // The older frame (fe .. ee), and no request for the debug data, whose reply this model has in another form.
    let fixture = env.fixture(
        "buds.txt",
        &format!(
            "{}0 out fe 00 03 61 87 7c ee\n40 in fe 01 12 61 03 00 46 5f 01 00 00 00 00 02 01 07 00 22 01 a5 75 ee\n\
             41 out fe 00 06 88 01 01 22 da 58 ee\n",
            GALAXY_HEADER.replace("Galaxy Buds Pro", "Galaxy Buds")
        ),
    );
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Pocket Buds",
        "eq-preset",
        "bass-boost",
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).contains(
            "cannot change Pocket Buds (Galaxy Buds): equalizer changes are turned off in this version while a safety fix is checked."
        ),
        "{}",
        stderr(&out)
    );
    assert!(!stdout(&out).contains("Waiting for"), "{}", stdout(&out));
}

// derived-doc: PairFree data/samsung/test_vectors.json (46e760b), `SM-R177` (Buds2), revision 10,
// equalizer Dynamic (byte 9 is 3).
const GALAXY_BUDS2_STATUS: &str = "fd 28 10 61 0a 03 64 64 01 01 11 33 00 03 3f 22 01 00 3c 01 3c 01 02 00 03 66 00 01 00 10 00 00 00 00 11 02 01 01 00 00 00 be a3 dd";
// observed: dc-protocol galaxy/captures/buds2_equalizer.txt, a real Galaxy Buds2.
const GALAXY_SET_BASS: &str = "fd 04 00 86 01 1f a1 dd";
const GALAXY_ACK_BASS: &str = "fd 05 54 42 86 01 d2 d2 dd";

// A model the equalizer is shown to work on: sent once, and confirmed by the earbuds' answer.
#[test]
fn a_buds2_equalizer_change_is_sent_and_confirmed() {
    let env = Env::new();
    let fixture = env.fixture(
        "buds2.txt",
        &format!(
            "# provenance: derived-doc\n# model: Galaxy Buds2\n\
             # address: 02:00:00:00:00:03\n# name: Pocket Two\n\
             0 out {GALAXY_OUT_STATUS}\n40 in {GALAXY_BUDS2_STATUS}\n\
             41 out {GALAXY_OUT_MANAGER_INFO}\n41 out {GALAXY_OUT_ALL_DATA}\n\
             1000 out {GALAXY_SET_BASS}\n1000 out {GALAXY_OUT_STATUS}\n1100 in {GALAXY_ACK_BASS}\n"
        ),
    );
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Pocket Two",
        "eq-preset",
        "bass-boost",
    ]);
    let text = stdout(&out);
    assert!(text.lines().any(|l| l == "Confirmed"), "{text}");
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
}

// Rewritten from `set_on_an_unported_model_is_refused_with_its_reason`: a Buds Live has a session,
// so a setting it has no feature for is refused by the model's table, with nothing sent (the fixture
// holds no SET frame).
#[test]
fn set_on_a_setting_the_live_lacks_is_refused_with_its_model() {
    let env = Env::new();
    let fixture = env.fixture("live.txt", &live_init());
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Pocket Live",
        "sidetone",
        "on",
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).contains("Sidetone is not available on Galaxy Buds Live"),
        "{}",
        stderr(&out)
    );
    assert!(!stdout(&out).contains("Waiting for"), "{}", stdout(&out));
}

// derived-upstream: sonySocketV2.js setPauseWhenTakenOff (`F8 01 d`, 01 = off), GET `F6 01`, reply
// of _parsePauseWhenTakenOff `F7 01 01`; c7d169b (frames as in the dc-api v2 write tests)
const V2_SET_PAUSE_OFF: &str = "1000 out 3e 0c 01 00 00 00 03 f8 01 01 0a 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0c 00 00 00 00 02 f6 01 05 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n\
1030 in 3e 0c 01 00 00 00 03 f7 01 01 09 3c\n\
1030 out 3e 01 00 00 00 00 00 01 3c\n";

#[test]
fn status_on_a_v2_replay() {
    let env = Env::new();
    let fixture = env.fixture("xm5.txt", XM5_INIT);
    let out = env.run(&["--replay", path(&fixture), "status", "Studio Cans"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let text = stdout(&out);
    // synthetic: the values of xm5_init_derived.txt are hand-picked inputs, not observed and not
    // copied from upstream (its note says so): firmware 1.2.3, battery 80 percent, Ambient voice
    // on level 12, Bright, auto power off when taken off, empty paired-host list. Only the
    // message layouts they are encoded in are derived-upstream (sonySocketV2.js, c7d169b).
    for (label, value) in [
        ("Battery", "80%"),
        ("Listening mode", "Ambient Sound"),
        ("Equalizer", "Bright, bands 0 +2 +3 0 -1 +1"),
        ("Firmware", "1.2.3"),
        ("Auto power off", "When taken off"),
        ("Paired devices", "none connected"),
    ] {
        let line = status_line(&text, label);
        let shown = line.trim_start()[label.len()..].trim_start();
        assert!(
            shown.starts_with(&format!("{value}  read ")),
            "{label}: {line}"
        );
    }
    assert!(!text.contains("not supported yet"), "{text}");
}

#[test]
fn set_pause_on_v2_confirmed() {
    let env = Env::new();
    let fixture = env.fixture("set.txt", &format!("{XM5_INIT}{V2_SET_PAUSE_OFF}"));
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Studio Cans",
        "pause-when-taken-off",
        "off",
    ]);
    let text = stdout(&out);
    assert!(text.lines().any(|l| l == "Confirmed"), "{text}");
    assert_eq!(out.status.code(), Some(0));
}

#[cfg(unix)]
#[test]
fn record_of_a_v1_replay_writes_no_protocol_line() {
    // An absent `# protocol:` header means v1 (the rule v2 recordings are told apart by).
    let env = Env::new();
    let (code, _, _, recorded) = record_with(&env, "");
    assert_eq!(code, Some(0));
    assert!(recorded.contains("# model: "), "{recorded}");
    assert!(
        !recorded.lines().any(|l| l.starts_with("# protocol")),
        "{recorded}"
    );
}

#[cfg(unix)]
#[test]
fn record_of_a_v2_replay_writes_protocol_v2() {
    let env = Env::new();
    let fixture = env.fixture("xm5.txt", XM5_INIT);
    let out_path = env.dir.path().join("recorded.txt");
    let expected_lines = XM5_INIT.lines().filter(|l| !l.starts_with('#')).count();
    let child = spawn(
        &env,
        &[
            "--replay",
            path(&fixture),
            "record",
            "Studio Cans",
            "--out",
            path(&out_path),
        ],
    );
    wait_until("every chunk recorded", || {
        std::fs::read_to_string(&out_path)
            .is_ok_and(|t| t.lines().filter(|l| !l.starts_with('#')).count() >= expected_lines)
    });
    interrupt(&child);
    let (code, _, _) = finish(child);
    assert_eq!(code, Some(0));
    let recorded = std::fs::read_to_string(&out_path).unwrap();
    assert!(
        recorded.contains("# model: WH-1000XM5\n# protocol: v2\n"),
        "{recorded}"
    );
    let direct = env.run(&["--replay", path(&fixture), "status", "Studio Cans"]);
    let again = env.run(&["--replay", path(&out_path), "status", "Studio Cans"]);
    assert_eq!(again.status.code(), Some(0), "{}", stderr(&again));
    // Wall-clock times differ between runs; everything else must match line for line.
    let strip = |t: String| -> Vec<String> {
        t.lines()
            .map(|l| {
                let cut = l.rfind(" read ").or_else(|| l.rfind(" since "));
                cut.map_or(l, |i| &l[..i]).to_owned()
            })
            .collect()
    };
    assert_eq!(strip(stdout(&again)), strip(stdout(&direct)));
}

// Pairing is a sensitive action (rule A4): without a terminal to confirm on, `dcx pair` stops before
// it starts a scan. Stdin is not a terminal here (`Stdio::null`). The message is the plan's Task 13
// brief; no Bluetooth is touched, so the test needs no radio.
#[test]
fn pair_refuses_without_a_terminal() {
    let env = Env::new();
    let output = env.run(&["pair", "Galaxy Buds Pro"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        stderr(&output).trim_end(),
        "dcx pair needs a terminal to confirm; nothing was paired"
    );
    assert_eq!(stdout(&output), "");
}

// ---- Nothing and CMF ----------------------------------------------------------------------
//
// The fixtures are dc-api's Nothing exchanges (`nothing_ear_init_derived.txt`,
// `nothing_ear_writes_derived.txt`; derived-upstream, nothingBudsSocket.js at c7d169b, device
// bytes copied from the host encoder, not observed). The write tests drop the two push frames
// (`700 in`, `800 in`) of the writes fixture: in real time a push that arrives after the SET was
// built would end the write as not confirmed, which is the right answer but not what these
// tests are about.

const NOTHING_INIT: &str = include_str!("../../dc-api/tests/fixtures/nothing_ear_init_derived.txt");
const NOTHING_WRITES: &str =
    include_str!("../../dc-api/tests/fixtures/nothing_ear_writes_derived.txt");

/// The writes fixture without its two pushes and without the bass exchange: init, then the
/// noise control one (SET, GET, reply).
fn nothing_noise_fixture() -> String {
    let mut text = String::new();
    for line in NOTHING_WRITES.lines() {
        if line.starts_with("700 in ") || line.starts_with("800 in ") {
            continue;
        }
        if line.starts_with("2000 ") || line.starts_with("2020 ") || line.starts_with("2040 ") {
            break;
        }
        text.push_str(line);
        text.push('\n');
    }
    text
}

// The timed power off is the CMF Headphone Pro's alone: another model has no line for it and refuses it before a byte is sent.
#[test]
fn a_nothing_model_without_the_timed_power_off_refuses_it() {
    let env = Env::new();
    let fixture = env.fixture("ear.txt", NOTHING_INIT);
    let out = env.run(&["--replay", path(&fixture), "status", "Pocket Buds"]);
    let text = stdout(&out);
    assert!(!text.contains("Power-off timer"), "{text}");
    let args = [
        "--replay",
        path(&fixture),
        "set",
        "Pocket Buds",
        "nothing",
        "power-off-timer",
        "120",
    ];
    let out = env.run(&args);
    let text = String::from_utf8_lossy(&out.stderr).into_owned();
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(
        text.contains("Power-off timer is not available on Nothing Ear"),
        "{text}"
    );
}

#[test]
fn status_shows_nothing_lines() {
    let env = Env::new();
    let fixture = env.fixture("ear.txt", NOTHING_INIT);
    let out = env.run(&["--replay", path(&fixture), "status", "Pocket Buds"]);
    assert_eq!(out.status.code(), Some(0));
    let text = stdout(&out);
    assert!(text.contains("Pocket Buds (Nothing Ear)"), "{text}");
    // the values are the ones the dc-api replay test reads from the same frames
    for (label, value) in [
        ("Battery, left", "72%  read "),
        ("Battery, right", "65%  read "),
        ("Battery, case", "40% (charging)  read "),
        ("Noise control", "Transparency  read "),
        // Preset 03 (`guard::OFF_PRESETS`).
        ("Equalizer", "More bass  read "),
        ("Enhanced bass", "On, level 3  read "),
        ("Low latency mode", "Off  read "),
        ("In-ear detection", "On  read "),
    ] {
        let line = status_line(&text, label);
        let shown = line
            .trim_start()
            .strip_prefix(label)
            .unwrap_or(line)
            .trim_start();
        assert!(shown.starts_with(value), "{label}: {line}");
    }
    // none of the Sony lines is shown for a Nothing device
    for sony in ["Listening mode", "Focus on voice", "DSEE", "Paired devices"] {
        assert!(!text.contains(sony), "{sony} in {text}");
    }
}
// ---- OPPO-family earbuds (Realme Buds Air 7) ----------------------------------------------------

/// The Air 7 init exchange: derived-upstream (opoBudsSocket.js, c7d169b), see the fixture header
/// for the byte-level provenance and the synthetic inputs.
const OPPO_AIR7: &str = include_str!("../../dc-api/tests/fixtures/oppo_air7_init_derived.txt");

#[test]
fn dc_status_on_oppo_air7_fixture() {
    let env = Env::new();
    let fixture = env.fixture("air7.txt", OPPO_AIR7);
    let out = env.run(&["--replay", path(&fixture), "status", "Studio Cans"]);
    let text = stdout(&out);
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(text.contains("Studio Cans (Realme Buds Air 7)"), "{text}");
    // values are the synthetic inputs named in the fixture header
    for (label, value) in [
        ("Noise control", "noise cancelling, high"),
        ("EQ preset", "deep bass"),
        ("Game mode", "Off"),
        ("In-ear detection", "On"),
    ] {
        let shown = galaxy_line(&text, label);
        assert!(shown.starts_with(value), "{label}: {shown}");
    }
    for sony in ["Listening mode", "Focus on voice", "DSEE", "Paired devices"] {
        assert!(!text.contains(sony), "{sony} in {text}");
    }
}

// The fixture's synthetic gesture table (layout derived-private: PN-OPPO-248): double tap next,
// triple tap previous, hold the noise cycle; the Air 7 has no single tap (PN-OPPO-301).
#[test]
fn dc_status_shows_oppo_gestures() {
    let env = Env::new();
    let fixture = env.fixture("air7.txt", OPPO_AIR7);
    let out = env.run(&["--replay", path(&fixture), "status", "Studio Cans"]);
    let text = stdout(&out);
    assert_eq!(out.status.code(), Some(0), "{text}");
    for (label, value) in [
        ("Left double tap", "next track"),
        ("Right triple tap", "previous track"),
        ("Right long press", "noise control cycle"),
        ("Left single tap", "—  not on Buds Air 7"),
    ] {
        let shown = galaxy_line(&text, label);
        assert!(shown.starts_with(value), "{label}: {shown}");
    }
}

/// The Air 7 exchange with the realme Buds Air7 Pro's captured handshake answer (bit 3 set;
/// hakimifr/realme-buds tests/test_real_capture.py:17-19, b8122f9), then the left double tap set
/// to play/pause at 1 s (`0401 01 01 01 02 01`, PN-OPPO-248), acknowledged, and the table read back
/// with it (synthetic values).
fn air7_gesture_set(read_back_left_double: &str) -> String {
    format!(
        "{}1000 out aa 0c 00 00 01 04 0d 05 00 01 01 01 02 01\n\
         1010 in aa 08 00 00 01 84 0d 01 00 00\n\
         1020 out aa 07 00 00 08 01 0e 00 00\n\
         1030 in aa 29 00 00 08 81 0e 22 00 00 08 01 01 01 01 01 01 02 {read_back_left_double} 01 01 03 05 \
         01 01 04 08 02 01 01 01 02 01 02 06 02 01 03 05 02 01 04 08\n",
        air7_with_bitmap()
    )
}

/// The Air 7 fixture with the realme Buds Air7 Pro's captured handshake answer (hakimifr/realme-buds
/// tests/test_real_capture.py:17-19, b8122f9), used for its bits 3 (gesture changes) and 34 (custom
/// curves). With bit 34 the custom equalizer list is read after the gestures (`0122`, no payload,
/// seq `0b`; derived-private: PN-OPPO-368, BudsLink opoBudsSocket.js:706-708, the Air 7's
/// `customEqSupport` at RealmeBudsAir7.js:17). Its answer is synthetic in the layout of PN-OPPO-368:
/// one preset, id 4, "C", not selected, `FA 06`, 62 Hz -6 and 16000 Hz +6. With bit 29 the dual
/// connection list is read last (`0112`, no payload, seq `0c`; derived-private: PN-OPPO-415,
/// PN-OPPO-418). Its answer is synthetic in the layout of PN-OPPO-415: one device,
/// 02:00:00:00:00:21 written reversed, connected, this computer, "Desk Laptop".
fn air7_with_bitmap() -> String {
    let handshake = "10 in aa 10 00 00 00 81 01 09 00 00 bf 4f 5a e6 65 dc 40 04";
    let custom = "200 out aa 07 00 00 22 01 0b 00 00\n\
                  210 in aa 16 00 00 22 81 0b 0f 00 00 01 00 fa 06 04 01 43 02 3e 00 fa 80 3e 06\n\
                  220 out aa 07 00 00 12 01 0c 00 00\n\
                  230 in aa 1e 00 00 12 81 0c 17 00 00 01 21 00 00 00 00 02 0e 02 01 0b 44 65 73 6b \
                  20 4c 61 70 74 6f 70\n";
    OPPO_AIR7
        .lines()
        .map(|l| {
            if l.starts_with("10 in ") {
                format!("{handshake}\n")
            } else if l.starts_with("190 in ") {
                format!("{l}\n{custom}")
            } else {
                format!("{l}\n")
            }
        })
        .collect()
}

// The dual connection list as the earbuds reported it (the synthetic answer of
// `air7_with_bitmap`): a count line and one line per device, with no address.
#[test]
fn dc_status_shows_the_dual_connection_devices() {
    let env = Env::new();
    let fixture = env.fixture("hosts.txt", &air7_with_bitmap());
    let out = env.run(&["--replay", path(&fixture), "status", "Studio Cans"]);
    let text = stdout(&out);
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(
        galaxy_line(&text, "Dual connection devices").starts_with("1 device  "),
        "{text}"
    );
    assert!(
        galaxy_line(&text, "Dual connection device 1")
            .starts_with("\"Desk Laptop\", connected, this computer  "),
        "{text}"
    );
    assert!(!text.contains("02:00:00:00:00:21"), "{text}");
}

// The custom equalizer list as the earbuds reported it: a count line and one line per preset, in
// the earbuds' own steps with their range. The Air 7's hearing profile is not ported yet
// (PN-OPPO-252, PN-OPPO-373).
#[test]
fn dc_status_shows_the_custom_equalizer_list() {
    let env = Env::new();
    let fixture = env.fixture("custom.txt", &air7_with_bitmap());
    let out = env.run(&["--replay", path(&fixture), "status", "Studio Cans"]);
    let text = stdout(&out);
    assert_eq!(out.status.code(), Some(0), "{text}");
    let line = |label: &str| {
        text.lines()
            .find(|l| l.trim_start().starts_with(label))
            .unwrap_or_else(|| panic!("no {label} in {text}"))
            .to_owned()
    };
    assert!(line("Custom EQ ").contains("1 custom preset"), "{text}");
    assert!(
        line("Custom EQ 4").contains("\"C\", steps -6 to 6: 62 Hz -6, 16000 Hz +6"),
        "{text}"
    );
    assert!(
        line("Hearing profile").contains("—  not supported yet"),
        "{text}"
    );
}

// A curve with other bands than its model has (two here) is refused before anything is sent, with
// the reason. The fixture has no SET for it.
#[test]
fn dc_set_oppo_eq_custom_is_refused_and_sends_nothing() {
    let env = Env::new();
    let fixture = env.fixture("custom.txt", &air7_with_bitmap());
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Studio Cans",
        "oppo",
        "eq-custom",
        "4",
        "-6",
        "6",
    ]);
    let text = format!("{}{}", stdout(&out), String::from_utf8_lossy(&out.stderr));
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(
        text.contains("other bands or another range for this curve"),
        "{text}"
    );
    assert!(!text.contains("Confirmed"), "{text}");
    // A gain outside the range the earbuds reported is named as such.
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Studio Cans",
        "oppo",
        "eq-custom",
        "4",
        "-7",
        "6",
    ]);
    let text = format!("{}{}", stdout(&out), String::from_utf8_lossy(&out.stderr));
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(text.contains("custom equalizer gain"), "{text}");
}

// The Air 7's owner line names a hearing profile (PN-OPPO-252) but its entry does not ask `0B`
// (PN-OPPO-373): not ported yet, refused before anything is sent.
#[test]
fn dc_set_oppo_hearing_profile_is_refused_where_the_model_lacks_it() {
    let env = Env::new();
    let fixture = env.fixture("custom.txt", &air7_with_bitmap());
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Studio Cans",
        "oppo",
        "hearing-profile",
        "on",
    ]);
    let text = format!("{}{}", stdout(&out), String::from_utf8_lossy(&out.stderr));
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(text.contains("not supported yet"), "{text}");
    assert!(!text.contains("Confirmed"), "{text}");
}

// Dual connection off on the Air 7, whose owner line names it (derived-private: PN-OPPO-252), on a
// link whose bitmap lists switch changes (bit 7 of the Air7 Pro's capture): `0403 [11 00]` at 1 s
// (realme-buds-control protocol.py L45, L80), acknowledged, the switch read gives `11` off, then the
// dual connection list is read again. The answers are synthetic.
#[test]
fn dc_set_oppo_dual_connection_is_confirmed_by_the_switch_read() {
    let env = Env::new();
    let fixture = env.fixture(
        "dual.txt",
        &format!(
            "{}1000 out aa 09 00 00 03 04 0d 02 00 11 00\n\
             1010 in aa 08 00 00 03 84 0d 01 00 00\n\
             1020 out aa 11 00 00 0d 01 0e 0a 00 09 04 06 11 1a 09 1b 18 1d 08\n\
             1030 in aa 1b 00 00 0d 81 0e 14 00 00 09 04 01 06 00 11 00 1a 01 09 01 1b 01 18 01 1d 01 \
             08 01\n\
             1040 out aa 07 00 00 12 01 0f 00 00\n\
             1050 in aa 1e 00 00 12 81 0f 17 00 00 01 21 00 00 00 00 02 0e 00 01 0b 44 65 73 6b 20 4c \
             61 70 74 6f 70\n",
            air7_with_bitmap()
        ),
    );
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Studio Cans",
        "oppo",
        "dual-connection",
        "off",
    ]);
    let text = stdout(&out);
    assert!(text.lines().any(|l| l == "Confirmed"), "{text}");
    assert_eq!(out.status.code(), Some(0), "{text}");
}

// Find my earbuds, stop: `0400 00`, both buds, sent once and confirmed by the acknowledgement
// `8400 00` (derived-private: PN-OPPO-420; `PairFree` docs/oneplus/PROTOCOL.md L122). The Air 7's
// owner line names it (PN-OPPO-252) and the bitmap of `air7_with_bitmap` has bit 5 (PN-OPPO-421).
#[test]
fn dc_set_oppo_find_stop_is_confirmed_by_the_acknowledgement() {
    let env = Env::new();
    let fixture = env.fixture(
        "find.txt",
        &format!(
            "{}1000 out aa 08 00 00 00 04 0d 01 00 00\n\
             1010 in aa 08 00 00 00 84 0d 01 00 00\n",
            air7_with_bitmap()
        ),
    );
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Studio Cans",
        "oppo",
        "find",
        "stop",
    ]);
    let text = stdout(&out);
    assert!(text.lines().any(|l| l == "Confirmed"), "{text}");
    assert_eq!(out.status.code(), Some(0), "{text}");
}

// Find my earbuds on Galaxy Buds, stop: 0xA1 without a payload, confirmed when the earbuds send 0xA1
// themselves. provenance: BudsLink a7fce99 galaxyBudsSocket.js:889-899; GalaxyBudsClient 9896f5e
// SppMessageEnums.cs:191 and SppMessageReceiver.cs:79-80. CRC by the same independent script.
#[test]
fn dc_set_galaxy_find_stop_is_confirmed_by_the_earbuds_stop() {
    let env = Env::new();
    let tail = "1000 out fd 03 00 a1 cb a5 dd\n1100 in fd 03 00 a1 cb a5 dd\n";
    let fixture = env.fixture("buds.txt", &format!("{}{tail}", galaxy_init(GALAXY_STATUS)));
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Pocket Buds",
        "find",
        "stop",
    ]);
    let text = stdout(&out);
    assert!(text.lines().any(|l| l == "Confirmed"), "{text}");
    assert_eq!(out.status.code(), Some(0), "{text}");
}

#[test]
fn dc_set_galaxy_find_start_needs_a_terminal() {
    let env = Env::new();
    let fixture = env.fixture("buds.txt", &galaxy_init(GALAXY_STATUS));
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Pocket Buds",
        "find",
        "start",
    ]);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(
        stderr(&out).trim_end(),
        "dcx set … find start needs a terminal to confirm; nothing was sent"
    );
    assert_eq!(stdout(&out), "");
}

// A start asks first (rule A4): with no terminal it is refused before the device manager starts,
// so nothing is sent; the replay would answer a start, which shows it was never asked for.
#[test]
fn dc_set_oppo_find_start_needs_a_terminal() {
    let env = Env::new();
    let fixture = env.fixture(
        "find.txt",
        &format!(
            "{}1000 out aa 08 00 00 00 04 0d 01 00 01\n\
             1010 in aa 08 00 00 00 84 0d 01 00 00\n",
            air7_with_bitmap()
        ),
    );
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Studio Cans",
        "oppo",
        "find",
        "start",
    ]);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(
        stderr(&out).trim_end(),
        "dcx set … oppo find start needs a terminal to confirm; nothing was sent"
    );
    assert_eq!(stdout(&out), "");
}

// One earbud cannot be rung alone: the command has no side byte (derived-private: PN-OPPO-420).
// Refused as a usage error, start or stop, before anything is sent.
#[test]
fn dc_set_oppo_find_for_one_earbud_is_refused() {
    let env = Env::new();
    let fixture = env.fixture("find.txt", &air7_with_bitmap());
    for action in ["start", "stop"] {
        let out = env.run(&[
            "--replay",
            path(&fixture),
            "set",
            "Studio Cans",
            "oppo",
            "find",
            action,
            "--part",
            "left",
        ]);
        assert_eq!(out.status.code(), Some(2), "{action}");
        assert!(
            stderr(&out).contains("these earbuds have no command to ring only one"),
            "{}",
            stderr(&out)
        );
    }
}

#[test]
fn dc_set_oppo_gesture_is_confirmed_by_the_table() {
    let env = Env::new();
    let fixture = env.fixture("gesture.txt", &air7_gesture_set("01"));
    let set = [
        "set",
        "Studio Cans",
        "oppo",
        "gesture",
        "left",
        "double-tap",
        "play-pause",
    ];
    let mut args = vec!["--replay", path(&fixture)];
    args.extend(set);
    let out = env.run(&args);
    let text = stdout(&out);
    assert!(text.lines().any(|l| l == "Confirmed"), "{text}");
    assert_eq!(out.status.code(), Some(0), "{text}");
}

// An action the Air 7's double tap does not offer (581 has no volume, PN-OPPO-301) is refused
// before anything is sent: the fixture has no SET for it.
#[test]
fn dc_set_oppo_gesture_refuses_what_the_model_does_not_offer() {
    let env = Env::new();
    let fixture = env.fixture("gesture.txt", &air7_gesture_set("01"));
    let set = [
        "set",
        "Studio Cans",
        "oppo",
        "gesture",
        "left",
        "double-tap",
        "volume-up",
    ];
    let mut args = vec!["--replay", path(&fixture)];
    args.extend(set);
    let out = env.run(&args);
    let text = format!("{}{}", stdout(&out), String::from_utf8_lossy(&out.stderr));
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(!text.contains("Confirmed"), "{text}");
}

// Voice assistant is on the Air 7's double tap (581 has bit 1, PN-OPPO-301) and is still refused
// before anything is sent, with the reason: its byte is disputed (BudsLink writes `04`,
// the capture and the maker's table `03`, docs/oppo-id-audit.md "Disputed bytes").
#[test]
fn dc_set_oppo_gesture_refuses_voice_assistant_as_disputed() {
    let env = Env::new();
    let fixture = env.fixture("gesture.txt", &air7_gesture_set("01"));
    let set = [
        "set",
        "Studio Cans",
        "oppo",
        "gesture",
        "left",
        "double-tap",
        "voice-assistant",
    ];
    let mut args = vec!["--replay", path(&fixture)];
    args.extend(set);
    let out = env.run(&args);
    let text = format!("{}{}", stdout(&out), String::from_utf8_lossy(&out.stderr));
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(
        text.contains("not confirmed on this model yet, so Device Center does not set it"),
        "{text}"
    );
    assert!(!text.contains("Confirmed"), "{text}");
}

/// An OPPO Enco W11 (derived-private: PN-OPPO-180), an unconfirmed model whose row gives nothing to
/// read: the Air 7 fixture's exchange up to the battery read, with the product id reply `00 10 10
/// 06` (PN-OPPO-11). Nothing else is asked.
fn enco_w11() -> String {
    let id = "50 in aa 0b 00 00 03 81 03 04 00 00 10 10 06\n";
    OPPO_AIR7
        .lines()
        .filter(|l| {
            l.starts_with('#')
                || l.split(' ')
                    .next()
                    .and_then(|t| t.parse::<u32>().ok())
                    .is_some_and(|t| t <= 90)
        })
        .map(|l| {
            if l.starts_with("50 in ") {
                id.to_owned()
            } else {
                format!("{l}\n")
            }
        })
        .collect()
}

// Every setting of a model with no data reads "no data for this model yet", never "not on" it,
// and a change is refused as not confirmed.
#[test]
fn an_unconfirmed_model_with_no_data_says_so() {
    let env = Env::new();
    let fixture = env.fixture("w11.txt", &enco_w11());
    let out = env.run(&["--replay", path(&fixture), "status", "Studio Cans"]);
    let text = stdout(&out);
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(text.contains("Studio Cans (OPPO Enco W11)"), "{text}");
    for label in [
        "Noise control",
        "EQ preset",
        "Bass level",
        "Game mode",
        "In-ear detection",
    ] {
        let shown = galaxy_line(&text, label);
        assert_eq!(shown, "—  no data for this model yet", "{label}");
    }
    assert!(!text.contains("not on"), "{text}");

    let set = ["set", "Studio Cans", "oppo", "game-mode", "on"];
    let mut args = vec!["--replay", path(&fixture)];
    args.extend(set);
    let out = env.run(&args);
    let text = format!("{}{}", stdout(&out), String::from_utf8_lossy(&out.stderr));
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(text.contains("not confirmed on this model yet"), "{text}");
}

/// A realme Buds Wireless 2S (derived-private: PN-OPPO-217), an unconfirmed neckband without
/// `oneButton` and with no setting data: the Air 7 fixture's exchange up to the battery read, with
/// the product id reply `00 12 04 05` (PN-OPPO-11) and a battery reply of one entry, part 1 at 30
/// (`00 01 01 1E`, the layout of PN-OPPO-241 and PN-OPPO-243; no capture of this model).
fn wireless_2s() -> String {
    enco_w11()
        .replace(
            "50 in aa 0b 00 00 03 81 03 04 00 00 10 10 06",
            "50 in aa 0b 00 00 03 81 03 04 00 00 12 04 05",
        )
        .replace(
            "90 in aa 0f 00 00 06 81 05 08 00 00 03 01 48 02 c1 03 28",
            "90 in aa 0b 00 00 06 81 05 04 00 00 01 01 1e",
        )
}

// A neckband whose parts come from its reply shows one battery line, never a case, and never
// "model not recognised" before or after the reply.
#[test]
fn a_neckband_shows_the_one_battery_its_reply_carries() {
    let env = Env::new();
    let fixture = env.fixture("wireless2s.txt", &wireless_2s());
    let out = env.run(&["--replay", path(&fixture), "status", "Studio Cans"]);
    let text = stdout(&out);
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(
        text.contains("Studio Cans (Realme Buds Wireless 2S)"),
        "{text}"
    );
    assert!(galaxy_line(&text, "Battery").starts_with("30%"), "{text}");
    assert!(!text.contains("case"), "{text}");
    assert!(!text.contains("not recognised"), "{text}");
    assert_eq!(
        galaxy_line(&text, "Noise control"),
        "—  no data for this model yet"
    );
}

// ---- Cambridge Audio Melomania A100 --------------------------------------------------------------

/// A battery message and the mono answer of a real A100 (see the fixture header).
const A100: &str = include_str!("../../dc-api/tests/fixtures/cambridge_a100_init_derived.txt");

// The mode frames are in the second source named in docs/cambridge-id-audit.md.
#[test]
fn a100_status_and_noise_control() {
    let env = Env::new();
    let fixture = env.fixture("a100.txt", A100);
    let out = env.run(&["--replay", path(&fixture), "status", "Melomania A100"]);
    let text = stdout(&out);
    assert_eq!(out.status.code(), Some(0), "{text}");
    for (label, value) in [
        ("Battery, left", "98%"),
        (
            "Noise control",
            "—  the earbuds do not say which mode is on",
        ),
        ("Mono", "Off"),
    ] {
        let shown = galaxy_line(&text, label);
        assert!(shown.starts_with(value), "{label}: {shown}");
    }
    assert!(!text.contains("Listening mode"), "{text}");

    let set = ["set", "Melomania A100", "cambridge", "noise-control", "anc"];
    let request = "101 out ff 03 00 01 0b 9e 00 0e 01\n";
    for (reply, code, says) in [
        ("110 in ff 03 00 01 0b 9e 01 0e 01\n", 0, "Confirmed"),
        ("", 3, "Not confirmed; the current value is not known"),
    ] {
        let fixture = env.fixture("set.txt", &format!("{A100}{request}{reply}"));
        let mut args = vec!["--replay", path(&fixture)];
        args.extend(set);
        let out = env.run(&args);
        let text = format!("{}{}", stdout(&out), String::from_utf8_lossy(&out.stderr));
        assert_eq!(out.status.code(), Some(code), "{text}");
        assert!(text.contains(says), "{text}");
    }
}

// ---- Xiaomi and Redmi ----------------------------------------------------------------------------

/// The official app's handshake with a Redmi Buds 6 Play and its target info (see the fixture
/// header).
const SIX_PLAY: &str =
    include_str!("../../dc-api/tests/fixtures/redmi_buds_6_play_init_derived.txt");

// derived-doc: the values are those of the fixture; the change frames follow the layouts in
// docs/xiaomi-id-audit.md.
#[test]
fn redmi_status_and_a_preset_read_back() {
    let env = Env::new();
    let fixture = env.fixture("six.txt", SIX_PLAY);
    let out = env.run(&["--replay", path(&fixture), "status", "Redmi Buds 6 Play"]);
    let text = stdout(&out);
    assert_eq!(out.status.code(), Some(0), "{text}");
    for (label, value) in [
        ("Battery, left", "100%"),
        ("EQ preset", "Standard"),
        ("Low latency", "Off"),
        ("Double tap", "left play/pause, right play/pause"),
        ("Touch and hold", "left volume up, right volume down"),
    ] {
        let shown = galaxy_line(&text, label);
        assert!(shown.starts_with(value), "{label}: {shown}");
    }
    assert!(text.contains("Firmware"), "{text}");
    assert!(!text.contains("Listening mode"), "{text}");

    // `dcx` sends the change before the fixture's battery report at 300 ms, so these replays leave the report
    // and our answer to it out.
    let (before_report, _) = SIX_PLAY.split_once("300 in ").expect("the report");
    let set = ["set", "Redmi Buds 6 Play", "xiaomi", "eq", "bass"];
    let change = "301 out fe dc ba c4 f2 00 05 04 03 00 07 05 ef\n\
                  310 in fe dc ba 04 f2 00 02 00 04 ef\n\
                  310 out fe dc ba c4 f3 00 03 05 00 07 ef\n";
    for (reply, code, says) in [
        (
            "320 in fe dc ba 04 f3 00 06 00 05 03 00 07 05 ef\n",
            0,
            "Confirmed",
        ),
        // The acknowledgement alone: the earbuds acknowledge what they ignore too.
        ("", 3, "Not confirmed: still on Standard"),
    ] {
        let fixture = env.fixture("set.txt", &format!("{before_report}{change}{reply}"));
        let mut args = vec!["--replay", path(&fixture)];
        args.extend(set);
        let out = env.run(&args);
        let text = format!("{}{}", stdout(&out), String::from_utf8_lossy(&out.stderr));
        assert_eq!(out.status.code(), Some(code), "{text}");
        assert!(text.contains(says), "{text}");
    }
}

// ---- Sennheiser ------------------------------------------------------------------------------

/// A real Momentum 4's model id, battery and noise control (see the fixture header).
const MOMENTUM_4: &str = include_str!("../../dc-api/tests/fixtures/momentum_4_init_derived.txt");

// derived-doc: the values are those of the fixture; the change frames follow the layouts in
// docs/sennheiser-id-audit.md.
#[test]
fn momentum_4_status_and_noise_cancelling_read_back() {
    let env = Env::new();
    let fixture = env.fixture("m4.txt", MOMENTUM_4);
    let out = env.run(&["--replay", path(&fixture), "status", "MOMENTUM 4"]);
    let text = stdout(&out);
    assert_eq!(out.status.code(), Some(0), "{text}");
    for (label, value) in [
        ("Battery", "90%"),
        ("Noise cancelling", "On"),
        ("Adaptive", "On"),
        ("Anti-wind", "Auto"),
        ("Transparency level", "100%"),
        ("On-head detection", "On"),
        ("Auto power off", "After 15 minutes"),
        ("Equalizer", "+6.0, +6.0, +2.2, +2.2, 0.0 dB"),
        ("Paired devices", "PC-A (connected)"),
    ] {
        let shown = galaxy_line(&text, label);
        assert!(shown.starts_with(value), "{label}: {shown}");
    }
    // provenance: derived-doc, DanSmith888/omarchy-momentum4 PROTOCOL.md:125 (3710f15), which does not
    // name the middle.
    assert!(
        galaxy_line(&text, "Transparency level")
            .ends_with("(0% is full noise cancelling, 100% full transparency)"),
        "{text}"
    );
    assert!(text.contains("Momentum 4 Wireless"), "{text}");
    assert!(!text.contains("Listening mode"), "{text}");

    let set = ["set", "MOMENTUM 4", "sennheiser", "noise-cancelling", "off"];
    let change = "301 out ff 03 00 01 04 95 1a 04 00\n\
                  310 in ff 03 00 00 04 95 1b 04\n\
                  310 out ff 03 00 00 04 95 1a 05\n";
    for (reply, code, says) in [
        ("320 in ff 03 00 01 04 95 1b 05 00\n", 0, "Confirmed"),
        // The acknowledgement alone confirms nothing.
        ("", 3, "Not confirmed: still on On"),
    ] {
        let fixture = env.fixture("set.txt", &format!("{MOMENTUM_4}{change}{reply}"));
        let mut args = vec!["--replay", path(&fixture)];
        args.extend(set);
        let out = env.run(&args);
        let text = format!("{}{}", stdout(&out), String::from_utf8_lossy(&out.stderr));
        assert_eq!(out.status.code(), Some(code), "{text}");
        assert!(text.contains(says), "{text}");
    }
}

// ---- vivo ------------------------------------------------------------------------------------

/// A real vivo TWS 4's reports (see the fixture header).
const VIVO_TWS_4: &str = include_str!("../../dc-api/tests/fixtures/vivo_tws_4_init_derived.txt");

// provenance: derived-doc: the values are those of the fixture; the change is ex1side/vivo-tws
// docs/superpowers/specs/2026-12-07-vivo-tws-design.md L69-L71 at 1394938, read 2026-12-21.
#[test]
fn vivo_tws_4_status_and_noise_control_read_back() {
    let env = Env::new();
    let fixture = env.fixture("tws4.txt", VIVO_TWS_4);
    let out = env.run(&["--replay", path(&fixture), "status", "vivo TWS 4"]);
    let text = stdout(&out);
    assert_eq!(out.status.code(), Some(0), "{text}");
    for (label, value) in [
        ("Battery, left", "100%"),
        ("Battery, right", "95%"),
        ("Noise control", "Off"),
        ("Noise cancelling level", "Mild"),
        ("Transparency", "Standard"),
        ("Equalizer", "Bass"),
        ("Game mode", "On"),
        ("Wear detection", "On"),
    ] {
        let shown = galaxy_line(&text, label);
        assert!(shown.starts_with(value), "{label}: {shown}");
    }
    assert!(text.contains("left out, right in the ear"), "{text}");
    assert!(!text.contains("Listening mode"), "{text}");

    let set = [
        "set",
        "vivo TWS 4",
        "vivo",
        "noise-control",
        "noise-cancelling",
    ];
    // `dcx` asks for the change once every value is read, while the session still registers for reports.
    // The change goes right after the request in flight (`session/vivo.rs`), so the first registration
    // is answered late here, and the change comes before the other four.
    let (reads, reports) = VIVO_TWS_4
        .split_once("90 in ff 03 00 01 00 1b 82 02 00\n")
        .unwrap();
    let change = "1000 in ff 03 00 01 00 1b 82 02 00\n\
                  1000 out ff 03 00 03 00 1b 01 30 00 01 01\n\
                  1010 in ff 03 00 04 00 1b 81 30 00 00 01 01\n\
                  1010 out ff 03 00 00 00 1b 02 30\n";
    let registration = reports.lines().next().unwrap();
    assert_eq!(registration, "90 out ff 04 00 00 00 1b 02 03");
    let next = registration.replacen("90", "1020", 1);
    for (reply, code, says) in [
        (
            "1020 in ff 03 00 04 00 1b 82 30 00 00 01 01\n",
            0,
            "Confirmed",
        ),
        // The acknowledgement alone confirms nothing.
        ("", 3, "Not confirmed: still on Off"),
    ] {
        let fixture = env.fixture("set.txt", &format!("{reads}{change}{reply}{next}\n"));
        let mut args = vec!["--replay", path(&fixture)];
        args.extend(set);
        let out = env.run(&args);
        let text = format!("{}{}", stdout(&out), String::from_utf8_lossy(&out.stderr));
        assert_eq!(out.status.code(), Some(code), "{text}");
        assert!(text.contains(says), "{text}");
    }
}

// A model of the maker's list whose earbuds answered nothing: no value is made up, and it says that nobody
// is known to have tried the changes.
#[test]
fn an_iqoo_model_that_answered_nothing_has_no_values() {
    let env = Env::new();
    let fixture = env.fixture(
        "iqoo.txt",
        "# provenance: derived-doc\n# model: iQOO TWS 2\n# address: 02:00:00:00:00:01\n\
         # name: iQOO TWS 2\n",
    );
    let out = env.run(&["--replay", path(&fixture), "status", "iQOO TWS 2"]);
    let text = stdout(&out);
    assert_eq!(out.status.code(), Some(0), "{text}");
    for name in ["Battery, left", "Noise control", "Equalizer", "Game mode"] {
        assert!(
            galaxy_line(&text, name).contains("not read yet"),
            "{name}: {text}"
        );
    }
    assert!(
        galaxy_line(&text, "Noise cancelling level").contains("not confirmed on this model yet"),
        "{text}"
    );
    assert!(
        galaxy_line(&text, "Changes").contains("nobody has tried these changes on this model yet"),
        "{text}"
    );
}

const AIRPODS_PRO_2: &str =
    include_str!("../../dc-api/tests/fixtures/airpods_pro_2_init_derived.txt");

// derived-doc: the values are those of the fixture; a change is answered with the same packet
// (librepods docs/AAP Definitions.md L206), docs/airpods-id-audit.md.
#[test]
fn airpods_pro_2_status_and_noise_control_report() {
    let env = Env::new();
    // provenance: observed (upstream capture), one earbud out of the case on an AirPods Pro 2 USB-C,
    // CAPod AirPodsPro2UsbcAapSessionTest.kt:216 at 1c2bb94.
    // First of the reports: `status` does not wait for it.
    let battery = "260 in 04 00 04 00 04 00";
    let with_ear = AIRPODS_PRO_2.replacen(
        battery,
        &format!("260 in 04 00 04 00 06 00 01 02\n{battery}"),
        1,
    );
    let fixture = env.fixture("pro2.txt", &with_ear);
    let out = env.run(&["--replay", path(&fixture), "status", "AirPods Pro"]);
    let text = stdout(&out);
    assert_eq!(out.status.code(), Some(0), "{text}");
    for (label, value) in [
        ("Battery, left", "99% (charging)"),
        ("Battery, right", "100%"),
        ("Battery, case", "17%"),
        ("Noise control", "Noise cancelling"),
        // Reported once at connect, never on a change (librepods L138): dated, not live.
        ("Conversational awareness", "On"),
        ("Ear detection", "One out of the ear, one in the case"),
    ] {
        let shown = galaxy_line(&text, label);
        assert!(shown.starts_with(value), "{label}: {shown}");
    }
    assert!(text.contains("AirPods Pro 2nd Gen"), "{text}");
    assert!(!text.contains("Listening mode"), "{text}");

    let set = [
        "set",
        "AirPods Pro",
        "airpods",
        "noise-control",
        "transparency",
    ];
    let change = "301 out 04 00 04 00 09 00 0d 03 00 00 00\n";
    for (reply, code, says) in [
        ("310 in 04 00 04 00 09 00 0d 03 00 00 00\n", 0, "Confirmed"),
        // Another mode confirms nothing.
        (
            "310 in 04 00 04 00 09 00 0d 04 00 00 00\n",
            3,
            "Not confirmed: still on Adaptive",
        ),
    ] {
        let fixture = env.fixture("set.txt", &format!("{AIRPODS_PRO_2}{change}{reply}"));
        let mut args = vec!["--replay", path(&fixture)];
        args.extend(set);
        let out = env.run(&args);
        let text = format!("{}{}", stdout(&out), String::from_utf8_lossy(&out.stderr));
        assert_eq!(out.status.code(), Some(code), "{text}");
        assert!(text.contains(says), "{text}");
    }
}

// derived-doc: librepods docs/control_commands.md L81-L83 and L107-L109.
#[test]
fn airpods_settings_that_are_only_sent() {
    let env = Env::new();
    for (words, packet, says) in [
        (
            ["ear-detection", "off"],
            "301 out 04 00 04 00 09 00 0a 02 00 00 00\n",
            "Sent. The earbuds can't confirm it. Music won't pause when you take an earbud out.",
        ),
        (
            ["press-and-hold", "noise-cancelling,transparency"],
            "301 out 04 00 04 00 09 00 1a 06 00 00 00\n",
            "Sent. The earbuds can't confirm it.",
        ),
    ] {
        let fixture = env.fixture("send.txt", &format!("{AIRPODS_PRO_2}{packet}"));
        let mut args = vec!["--replay", path(&fixture), "set", "AirPods Pro", "airpods"];
        args.extend(words);
        let out = env.run(&args);
        let text = stdout(&out);
        assert_eq!(out.status.code(), Some(0), "{text}");
        assert_eq!(text.trim_end(), says);
    }
}

#[test]
fn set_nothing_noise_confirmed() {
    let env = Env::new();
    let fixture = env.fixture("ear.txt", &nothing_noise_fixture());
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Pocket Buds",
        "nothing",
        "noise",
        "anc-high",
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
fn set_nothing_not_confirmed_names_the_value_it_is_still_on() {
    let env = Env::new();
    // the device takes the SET and the GET but never reports the new value
    let mut text = nothing_noise_fixture();
    text = text
        .lines()
        .filter(|l| !l.starts_with("1020 in "))
        .collect::<Vec<_>>()
        .join("\n");
    text.push('\n');
    let fixture = env.fixture("ear.txt", &text);
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Pocket Buds",
        "nothing",
        "noise",
        "anc-high",
    ]);
    assert_eq!(out.status.code(), Some(3));
    assert!(
        stdout(&out).contains("Not confirmed: still on Transparency (read "),
        "{}",
        stdout(&out)
    );
}

// Rule H3: a feature turned off on the model has a status line that says why, and setting it is
// refused with the same reason. The row is `nothing/guard/lists.rs` (B171, personalised noise
// cancelling); the stream holds no SET frame.
#[test]
fn a_turned_off_nothing_feature_says_why() {
    let env = Env::new();
    let fixture = env.fixture("ear.txt", NOTHING_INIT);
    let why = "not confirmed on this model yet, so Device Center does not show it";
    let out = env.run(&["--replay", path(&fixture), "status", "Pocket Buds"]);
    let text = stdout(&out);
    let line = status_line(&text, "Personalised ANC");
    assert!(line.contains(why), "{line}");
    // Spatial audio is simply not on this model: no line.
    assert!(!text.contains("Spatial audio"), "{text}");
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Pocket Buds",
        "nothing",
        "personalized-anc",
        "on",
    ]);
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert!(stderr(&out).contains(why), "{}", stderr(&out));
}

#[test]
fn set_unknown_value_lists_choices() {
    let env = Env::new();
    // the stream holds no SET frame: a refusal sends nothing
    let fixture = env.fixture("ear.txt", NOTHING_INIT);
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Pocket Buds",
        "nothing",
        "noise",
        "anc",
    ]);
    // the Ear has the levels (derived-upstream: models.rs NC_LEVELS, NothingEar.js), not the
    // single noise cancelling byte
    assert_eq!(out.status.code(), Some(1));
    let err = stderr(&out);
    assert!(
        err.contains("Pocket Buds (Nothing Ear) has no noise control \"anc\". It has: "),
        "{err}"
    );
    assert!(err.contains("transparency"), "{err}");
    assert!(!stdout(&out).contains("Waiting for"), "{}", stdout(&out));
}

#[test]
fn set_nothing_bass_above_the_model_is_refused_before_sending() {
    let env = Env::new();
    let fixture = env.fixture("ear.txt", NOTHING_INIT);
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Pocket Buds",
        "nothing",
        "bass",
        "9",
    ]);
    // clap's own range check (1 to 5): the usage exit code, nothing sent
    assert_eq!(out.status.code(), Some(2));
    assert!(!stdout(&out).contains("Waiting for"), "{}", stdout(&out));
}

#[test]
fn set_nothing_on_sony_is_refused() {
    let env = Env::new();
    let fixture = env.fixture("init.txt", INIT);
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Studio Cans",
        "nothing",
        "latency",
        "on",
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("WH-1000XM4"), "{}", stderr(&out));
    assert!(!stdout(&out).contains("Waiting for"), "{}", stdout(&out));
    assert!(!stdout(&out).contains("Confirmed"), "{}", stdout(&out));
}

#[test]
fn help_lists_nothing_subcommand() {
    let env = Env::new();
    let out = env.run(&["set", "x", "--help"]);
    assert_eq!(out.status.code(), Some(0));
    assert!(
        stdout(&out)
            .lines()
            .any(|l| l.trim_start().starts_with("nothing")),
        "{}",
        stdout(&out)
    );
}

// ---- Anker Soundcore -------------------------------------------------------------------------

const SOUNDCORE_INIT: &str =
    include_str!("../../dc-api/tests/fixtures/liberty_4_nc_init_derived.txt");
// derived-upstream: soundcoreSocket.js setFlag :255-259 (touch tone is command `01 83`, one body
// byte), buildPacket, c7d169b; the checksum is the sum of the other bytes, summed by hand (the
// frame of the dc-api session test `a_flag_write_is_confirmed_by_the_state`).
const SOUNDCORE_SET_TOUCH_TONE_OFF: &str = "08 ee 00 00 00 01 83 0b 00 00 85";
const SOUNDCORE_OUT_STATE: &str = "08 ee 00 00 00 01 01 0a 00 02";
// derived-upstream: the state frame of the init fixture (soundcoreSocket.js _handleState
// :133-171, c7d169b) with the touch-tone byte (body offset 144) 1 -> 0 and the checksum, the sum
// of the other bytes, recomputed by an independent python script.
const SOUNDCORE_STATE_TOUCH_TONE_OFF: &str = "09 ff 00 00 01 01 01 a9 00 00 01 04 03 00 01 30 38 \
2e 36 31 30 38 2e 36 30 33 39 34 37 46 49 43 54 49 4f 4e 30 30 30 30 31 00 00 00 00 00 02 00 a0 \
96 82 78 78 78 78 78 78 00 ff ff ff ff ff ff ff ff ff ff 00 00 ff ff ff ff ff ff ff ff ff ff ff \
ff ff ff ff ff ff ff ff ff 00 00 00 00 00 ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff \
ff ff 00 00 00 01 06 01 06 01 03 01 02 01 04 01 04 01 0f 01 f5 33 00 32 00 01 00 01 00 00 00 00 \
00 00 00 05 00 01 00 00 00 00 00 01 00 00 5a 00 01 00 01 02 00 01 00 d4";

/// The text of the Soundcore status line `label`, after its padding.
fn soundcore_line<'a>(text: &'a str, label: &str) -> &'a str {
    galaxy_line(text, label)
}

// our rule D7: a person pastes a trace into a report as easily as a recording. The owner's R50i VI showed its serial number
// in one on 2026-12-31.
#[test]
fn trace_frames_masks_a_serial_number_and_paired_devices() {
    let env = Env::new();
    let fixture = env.fixture("soundcore.txt", SOUNDCORE_INIT);
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "--trace-frames",
        "status",
        "Pocket Earbuds",
    ]);
    let text = stderr(&out);
    assert!(text.contains("out 08 ee 00 00 00 01 01 0a 00 02"), "{text}");
    // the state is there, with the firmware and the model code, without the rest of the serial number ("FICTION00001")
    assert!(text.contains("30 38 2e 36 31 30 38 2e 36 30"), "{text}");
    assert!(!text.contains("46 49 43 54 49 4f 4e"), "{text}");
    // "Desk Laptop", a computer the earbuds are paired with
    assert!(!text.contains("44 65 73 6b"), "{text}");
}

#[test]
fn soundcore_status_shows_every_reading_with_freshness() {
    let env = Env::new();
    let fixture = env.fixture("liberty.txt", SOUNDCORE_INIT);
    let out = env.run(&["--replay", path(&fixture), "status", "Pocket Earbuds"]);
    assert_eq!(out.status.code(), Some(0));
    let text = stdout(&out);
    assert!(text.contains("Pocket Earbuds (Liberty 4 NC)"), "{text}");
    // the values are the fictional state of the fixture, as the dc-api session tests read them
    // (reads.rs); every one is a polled reply, "read <time>"
    for (label, value) in [
        ("Battery, left", "80%"),
        ("Battery, right", "60% (charging)"),
        ("Battery, case", "100%"),
        ("Firmware", "08.61 / 08.60"),
        ("Noise control", "Noise Cancelling"),
        ("Noise cancelling type", "Adaptive"),
        ("Noise cancelling level", "3 of 5"),
        ("Transparency", "Fully transparent"),
        ("Wind noise reduction", "Off"),
        ("Environment detection", "On"),
        ("Equalizer", "Bass Booster"),
        ("Double press, left", "next track"),
        ("Noise control cycle", "Noise Cancelling, Transparency"),
        ("Touch tone", "On"),
        ("Gaming mode", "Off"),
        ("Auto power off", "After 30 min"),
        ("Volume limit", "Off (read-only here)"),
        ("LDAC", "Off"),
        ("Dual connection", "On"),
        ("Paired devices", "Desk Laptop"),
    ] {
        let shown = soundcore_line(&text, label);
        assert!(
            shown.starts_with(&format!("{value}  read ")),
            "{label}: {shown}"
        );
    }
    // none of the Sony lines is shown for a Soundcore device
    for sony in ["Listening mode", "Focus on voice", "DSEE", "Speak-to-chat"] {
        assert!(!text.contains(sony), "{sony} in {text}");
    }
}

// A model that is recognised and sent nothing (docs/soundcore-id-audit.md): its settings are one
// line with the reason, and a change is refused with the same reason.
#[test]
fn a_soundcore_model_that_is_turned_off_says_why() {
    const REASON: &str =
        "this model uses a newer Soundcore protocol that this app does not have yet";
    let env = Env::new();
    let text = "# provenance: derived-upstream\n# address: 02:00:00:00:00:07\n\
                # name: Pocket Pro\n# model: Liberty 5 Pro\n";
    let fixture = env.fixture("pro.txt", text);
    let out = env.run(&["--replay", path(&fixture), "status", "Pocket Pro"]);
    let text = stdout(&out);
    assert_eq!(soundcore_line(&text, "Settings"), format!("—  {REASON}"));
    assert_eq!(text.matches(REASON).count(), 5, "{text}");
    let set = ["set", "Pocket Pro", "soundcore", "touch-tone", "on"];
    let out = env.run(&[&["--replay", path(&fixture)][..], &set[..]].concat());
    assert_ne!(out.status.code(), Some(0));
    assert!(stderr(&out).contains(REASON), "{}", stderr(&out));
}

// docs/soundcore-id-audit.md: the Rock curve is disputed. Nothing is sent (the fixture has no more
// frames) and the reason is shown.
#[test]
fn the_disputed_soundcore_preset_is_refused_with_its_reason() {
    let env = Env::new();
    let fixture = env.fixture("liberty.txt", SOUNDCORE_INIT);
    let set = ["set", "Pocket Earbuds", "soundcore", "eq-preset", "rock"];
    let out = env.run(&[&["--replay", path(&fixture)][..], &set[..]].concat());
    assert_ne!(out.status.code(), Some(0));
    let text = stderr(&out);
    assert!(
        text.contains("not confirmed on this model yet, so Device Center does not set it"),
        "{text}"
    );
}

#[test]
fn soundcore_set_is_confirmed_by_the_state_it_asks_for() {
    let env = Env::new();
    let tail = format!(
        "1000 out {SOUNDCORE_SET_TOUCH_TONE_OFF}\n1250 out {SOUNDCORE_OUT_STATE}\n\
         1300 in {SOUNDCORE_STATE_TOUCH_TONE_OFF}\n"
    );
    let fixture = env.fixture("liberty.txt", &format!("{SOUNDCORE_INIT}{tail}"));
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Pocket Earbuds",
        "soundcore",
        "touch-tone",
        "off",
    ]);
    let text = stdout(&out);
    assert!(
        text.contains("Waiting for Pocket Earbuds to confirm…"),
        "{text}"
    );
    assert!(text.lines().any(|l| l == "Confirmed"), "{text}");
    assert_eq!(out.status.code(), Some(0));
}

#[test]
fn soundcore_set_not_confirmed_exits_3_and_names_the_value_it_is_still_on() {
    let env = Env::new();
    // the earbuds report the state unchanged: touch tone still on
    let state = SOUNDCORE_INIT
        .lines()
        .find_map(|l| l.strip_prefix("140 in "))
        .unwrap();
    // the state is read again while it has the old value, and it keeps it
    let mut tail = format!("1000 out {SOUNDCORE_SET_TOUCH_TONE_OFF}\n");
    for asked in [1_250, 1_800, 2_850, 4_900] {
        let at = asked + 50;
        let _ = writeln!(tail, "{asked} out {SOUNDCORE_OUT_STATE}\n{at} in {state}");
    }
    let fixture = env.fixture("liberty.txt", &format!("{SOUNDCORE_INIT}{tail}"));
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Pocket Earbuds",
        "soundcore",
        "touch-tone",
        "off",
    ]);
    assert_eq!(out.status.code(), Some(3));
    assert!(
        stdout(&out).contains("Not confirmed: still on On (read "),
        "{}",
        stdout(&out)
    );
}

#[test]
fn soundcore_set_with_no_reply_exits_3_and_sends_nothing_more() {
    let env = Env::new();
    // no state reply: the write is not confirmed, and the fixture holds no second SET
    let tail = format!("1000 out {SOUNDCORE_SET_TOUCH_TONE_OFF}\n1250 out {SOUNDCORE_OUT_STATE}\n");
    let fixture = env.fixture("liberty.txt", &format!("{SOUNDCORE_INIT}{tail}"));
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Pocket Earbuds",
        "soundcore",
        "touch-tone",
        "off",
    ]);
    assert_eq!(out.status.code(), Some(3));
    assert!(
        stdout(&out).contains("Not confirmed: still on On (read "),
        "{}",
        stdout(&out)
    );
}

#[test]
fn soundcore_refusals_send_nothing_and_say_why() {
    let env = Env::new();
    // the stream holds no SET frame: a refusal sends nothing
    let fixture = env.fixture("liberty.txt", SOUNDCORE_INIT);
    let refused = |args: &[&str]| {
        let mut all = vec![
            "--replay",
            path(&fixture),
            "set",
            "Pocket Earbuds",
            "soundcore",
        ];
        all.extend_from_slice(args);
        env.run(&all)
    };
    // a cycle needs two modes
    let out = refused(&["noise-cycle", "normal"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).contains("is not a value Pocket Earbuds (Liberty 4 NC) accepts"),
        "{}",
        stderr(&out)
    );
    // a time the model lacks
    let out = refused(&["auto-power-off", "45m"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).contains("is not available on Liberty 4 NC"),
        "{}",
        stderr(&out)
    );
    // a band past the model's range
    let out = refused(&["eq-custom", "7,0,0,0,0,0,0,0"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("equalizer band"), "{}", stderr(&out));
    assert!(!stdout(&out).contains("Waiting for"), "{}", stdout(&out));
    // not eight bands is a usage error
    let out = refused(&["eq-custom", "1,2,3"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("exactly eight"), "{}", stderr(&out));
}

#[test]
fn soundcore_has_no_command_for_the_read_only_readings() {
    let env = Env::new();
    let fixture = env.fixture("liberty.txt", SOUNDCORE_INIT);
    for name in ["volume-limit", "ldac", "hosts"] {
        let out = env.run(&[
            "--replay",
            path(&fixture),
            "set",
            "Pocket Earbuds",
            "soundcore",
            name,
            "on",
        ]);
        assert_eq!(out.status.code(), Some(2), "{name}");
    }
}

#[test]
fn a_sony_setting_on_a_soundcore_device_is_refused() {
    let env = Env::new();
    let fixture = env.fixture("liberty.txt", SOUNDCORE_INIT);
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Pocket Earbuds",
        "dsee",
        "on",
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).contains("is not available on Liberty 4 NC"),
        "{}",
        stderr(&out)
    );
    assert!(!stdout(&out).contains("Waiting for"), "{}", stdout(&out));
}

// Our rule A5 and the wording of `dcx`: the replayed system reports each change.
#[test]
fn connect_and_disconnect_say_what_the_system_reported() {
    let env = Env::new();
    let fixture = env.fixture("xm4.txt", INIT);
    let other = env.fixture(
        "other.txt",
        "# provenance: derived-upstream\n# address: 02:00:00:00:00:02\n# name: Other Cans\n",
    );
    let run = |command: &str, device: &str| {
        env.run(&[
            "--replay",
            path(&other),
            "--replay",
            path(&fixture),
            command,
            device,
        ])
    };
    let out = run("disconnect", "Studio Cans");
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        stdout(&out),
        "Disconnecting Studio Cans (WH-1000XM4)…\nStudio Cans (WH-1000XM4) is disconnected.\n"
    );
    let out = run("connect", "Studio Cans");
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        stdout(&out),
        "Connecting Studio Cans (WH-1000XM4)…\nStudio Cans (WH-1000XM4) was already connected.\n"
    );
    let out = run("disconnect", "Nobody");
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(stdout(&out), "");
}

#[test]
fn json_is_one_object_on_stdout() {
    let env = Env::new();
    let fixture = env.fixture("xm4.txt", INIT);
    let json = |args: &[&str]| -> serde_json::Value {
        let out = env.run(&[&["--replay", path(&fixture), "--json"], args].concat());
        assert_eq!(out.status.code(), Some(0));
        serde_json::from_str(&stdout(&out)).unwrap()
    };
    let list = json(&["list"]);
    let status = json(&["status", "Studio Cans"]);
    assert_eq!(list["devices"][0]["id"], status["device"]["id"]);
    // The values are those of the fixture header (xm4_init_derived.txt).
    let battery = &status["device"]["readings"]["battery"];
    assert_eq!(battery["value"]["percent"], 72);

    // The id is one `dcx` accepts.
    let id = list["devices"][0]["id"].as_str().unwrap();
    assert_eq!(json(&["status", id])["device"]["id"], id);
    // Only the commands that print a state have it, and nothing is sent.
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "--json",
        "disconnect",
        "Studio Cans",
    ]);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(stdout(&out), "");
}

#[test]
fn json_status_of_a_busy_device_exits_1_like_the_text() {
    let env = Env::new();
    let fixture = env.fixture("busy.txt", &format!("# replay: busy\n{INIT}"));
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "--json",
        "status",
        "Studio Cans",
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(stderr(&out).trim_end(), BUSY);
    let status: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();
    assert_eq!(
        status["device"]["readings"]["battery"]["error"],
        "control-channel-busy"
    );
}

#[cfg(unix)]
#[test]
fn json_watch_prints_the_whole_device_on_each_line() {
    let env = Env::new();
    let fixture = env.fixture("xm4.txt", INIT);
    let args = ["--replay", path(&fixture), "--json", "watch", "Studio Cans"];
    let mut child = spawn(&env, &args);
    let (status, text) = interrupt_after(&mut child, |text| {
        text.lines()
            .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
            .any(|l| l["device"]["readings"]["battery"]["value"]["percent"] == 72)
    });
    assert_eq!(status.code(), Some(0));
    let lines: Vec<serde_json::Value> = text
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let last = &lines.last().unwrap()["device"];
    assert_eq!(last["readings"]["battery"]["value"]["percent"], 72);
    assert!(lines.iter().all(|l| l["device"]["id"] == last["id"]));
    assert!(lines.windows(2).all(|w| w[0] != w[1]), "{text}");
}

const EDIFIER_X5_PRO: &str =
    include_str!("../../dc-api/tests/fixtures/edifier_x5_pro_observed.txt");

/// The X5 Pro fixture's first answers only (up to 137 ms), so a change can follow them.
fn edifier_init_only() -> String {
    let kept: Vec<&str> = EDIFIER_X5_PRO
        .lines()
        .filter(|l| {
            l.split_whitespace()
                .next()
                .and_then(|t| t.parse::<u64>().ok())
                .is_none_or(|t| t <= 137)
        })
        .collect();
    format!("{}\n", kept.join("\n"))
}

// observed: the values and frames are those of the X5 Pro fixture (BudsLink pull request 76,
// 2026-08-17): the change to off, the report that confirms it, and a report of another mode built
// from the same layout.
#[test]
fn edifier_status_and_noise_control_report() {
    let env = Env::new();
    let fixture = env.fixture("x5.txt", &edifier_init_only());
    let out = env.run(&["--replay", path(&fixture), "status", "EDIFIER X5 Pro"]);
    let text = stdout(&out);
    assert_eq!(out.status.code(), Some(0), "{text}");
    for (label, value) in [
        ("Battery, left", "100%  live, "),
        ("Battery, right", "100%  live, "),
        ("Firmware", "1.0.1  read "),
        ("Noise control", "Noise cancelling  live, "),
    ] {
        let shown = galaxy_line(&text, label);
        assert!(shown.starts_with(value), "{label}: {shown}");
    }
    assert!(!galaxy_line(&text, "Battery, case").contains('%'), "{text}");
    assert!(text.contains("Edifier headphones or earbuds"), "{text}");
    assert!(!text.contains("Listening mode"), "{text}");

    let set = ["set", "EDIFIER X5 Pro", "edifier", "noise-control", "off"];
    let change = "301 out aa ec c1 00 02 b2 a6 b1\n";
    for (reply, code, says) in [
        ("310 in bb ec cc 00 02 b2 a6 cd\n", 0, "Confirmed"),
        // Another mode confirms nothing.
        (
            "310 in bb ec cc 00 02 b2 a7 ce\n",
            3,
            "Not confirmed: still on Ambient sound",
        ),
    ] {
        let init = edifier_init_only();
        let fixture = env.fixture("set.txt", &format!("{init}{change}{reply}"));
        let mut args = vec!["--replay", path(&fixture)];
        args.extend(set);
        let out = env.run(&args);
        let text = format!("{}{}", stdout(&out), String::from_utf8_lossy(&out.stderr));
        assert_eq!(out.status.code(), Some(code), "{text}");
        assert!(text.contains(says), "{text}");
    }
}

// derived-doc: the layout of real devices' frames, values of ours. Review of 4171751, 1: earbuds with touch controls and no noise
// control group are waited for, by `status` and by a change.
const EDIFIER_TAPS: &str = "# provenance: derived-doc\n# model: X5 Lite\n# address: 02:00:00:00:00:04\n# name: EDIFIER X5 Lite\n\
0 out aa ec c6 00 00 5c\n50 in bb ec c6 00 03 01 00 01 72\n350 out aa ec f2 00 00 88\n400 in bb ec f2 00 06 03 39 39 46 00 00 5a\n700 out aa ec d8 00 00 6e\n750 in bb ec d8 00 11 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 01 91\n1100 out aa ec f0 00 01 01 88\n1150 in bb ec f0 00 02 01 02 9c\n1450 out aa ec f0 00 01 02 89\n1500 in bb ec f0 00 02 02 03 9e\n";

#[test]
fn edifier_taps_are_waited_for_without_a_noise_group() {
    let env = Env::new();
    let fixture = env.fixture("taps.txt", EDIFIER_TAPS);
    let out = env.run(&["--replay", path(&fixture), "status", "EDIFIER X5 Lite"]);
    let text = stdout(&out);
    assert_eq!(out.status.code(), Some(0), "{text}");
    let shown = galaxy_line(&text, "Left earbud, double tap");
    assert!(shown.starts_with("Play or pause"), "{shown}");

    // The change gets as far as reading the tap once more. A replay keeps nothing on the disk, so it ends there: before this the
    // taps were not waited for, and the change said they had not been reported.
    let change = "1600 out aa ec f0 00 01 01 88\n1610 in bb ec f0 00 02 01 02 9c\n";
    let fixture = env.fixture("set.txt", &format!("{EDIFIER_TAPS}{change}"));
    let args = [
        "--replay",
        path(&fixture),
        "set",
        "EDIFIER X5 Lite",
        "edifier",
        "touch",
        "left-double",
        "previous-track",
    ];
    let out = env.run(&args);
    let text = format!("{}{}", stdout(&out), String::from_utf8_lossy(&out.stderr));
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(text.contains("could not keep"), "{text}");
}

// derived-doc: the layout of real devices' frames and of PairFree 67877f47 `docs/edifier/PROTOCOL.md` L119-L134, values of ours.
const EDIFIER_TIMER: &str = "# provenance: derived-doc\n# model: X5 Lite\n# address: 02:00:00:00:00:04\n# name: EDIFIER X5 Lite\n\
0 out aa ec c6 00 00 5c\n50 in bb ec c6 00 03 01 00 01 72\n350 out aa ec f2 00 00 88\n400 in bb ec f2 00 06 03 39 39 46 00 00 5a\n700 out aa ec d8 00 00 6e\n750 in bb ec d8 00 11 00 00 00 00 00 00 00 00 00 01 00 00 00 00 00 00 00 91\n1100 out aa ec d3 00 00 69\n1150 in bb ec d3 00 02 00 1e 9a\n";

#[test]
fn the_edifier_power_off_timer_is_shown_and_changed_by_dcx() {
    let env = Env::new();
    let fixture = env.fixture("timer.txt", EDIFIER_TIMER);
    let out = env.run(&["--replay", path(&fixture), "status", "EDIFIER X5 Lite"]);
    let text = stdout(&out);
    assert_eq!(out.status.code(), Some(0), "{text}");
    let shown = galaxy_line(&text, "Power-off timer");
    assert!(shown.starts_with("30 minutes"), "{shown}");
    assert!(
        shown.contains("We do not know if it also turns off while music plays."),
        "{shown}"
    );

    // A replay keeps nothing on the disk, so the change ends after the read before it.
    let change = "1600 out aa ec d3 00 00 69\n1610 in bb ec d3 00 02 00 1e 9a\n";
    let fixture = env.fixture("set.txt", &format!("{EDIFIER_TIMER}{change}"));
    let args = [
        "--replay",
        path(&fixture),
        "set",
        "EDIFIER X5 Lite",
        "edifier",
        "power-off-timer",
        "60",
    ];
    let out = env.run(&args);
    let text = format!("{}{}", stdout(&out), String::from_utf8_lossy(&out.stderr));
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(text.contains("could not keep"), "{text}");
}

// derived-doc: the frames are those of real W820NB Double Gold headphones, mEDIFIER
// doc/KnownCommands/W820NB_Double_Gold.txt (10056b5) L102-L103 and L172-L195; the times are ours.
#[test]
fn edifier_headphones_with_a_known_name_show_what_they_have() {
    let env = Env::new();
    let fixture = env.fixture(
        "gold.txt",
        "# provenance: derived-doc\n# model: W820NB Double Gold\n\
         # address: 02:00:00:00:00:02\n# name: EDIFIER W820NB Double Gold\n\
         0 out aa 01 c6 21 8a\n20 in bb 04 c6 03 00 02 21 a3\n\
         350 out aa 01 d0 21 94\n370 in bb 02 d0 4d 21 f3\n\
         700 out aa 01 cc 21 90\n720 in bb 03 cc 01 06 21 aa\n\
         1050 out aa 01 08 20 cc\n1070 in bb 02 08 00 20 de\n\
         1400 out aa 01 d5 21 99\n1420 in bb 02 d5 00 21 ab\n\
         1750 out aa 01 48 21 0c\n1770 in bb 02 48 01 21 1f\n",
    );
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "status",
        "EDIFIER W820NB Double Gold",
    ]);
    let text = stdout(&out);
    assert_eq!(out.status.code(), Some(0), "{text}");
    for (label, value) in [
        ("Battery", "77%  read "),
        ("Firmware", "3.0.2  read "),
        ("Noise control", "Off  live, "),
        ("Sound mode", "Music  read "),
        ("Equalizer", "Classic  read "),
        ("LDAC", "Up to 48 kHz  read "),
    ] {
        let shown = galaxy_line(&text, label);
        assert!(shown.starts_with(value), "{label}: {shown}");
    }
}

// provenance: derived-upstream: GalaxyBudsClient (9896f5e), Buds4Pro_rev4.bin, the frame recorded from
// a Buds4 Pro: left 70, right 89, noise cancelling, cycle left noise cancelling and ambient, right noise
// cancelling and adaptive (Buds4Pro/ExtendedStatusUpdateTests.cs:160-191).
const GALAXY_BUDS4_PRO_STATUS: &str = "fd 41 10 61 04 0d 46 59 01 01 11 00 00 00 ff 22 01 00 67 01 67 01 07 00 04 9a 00 02 04 10 00 00 00 00 11 02 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 01 01 00 00 00 ff 01 01 00 00 00 0c 00 01 38 25 dd";

/// The question for the own equalizer curve, which this model has (0x69, no payload).
const GALAXY_OUT_CURVES: &str = "fd 03 00 69 8f fd dd";

fn buds4_pro_init() -> String {
    format!(
        "# provenance: derived-doc\n# model: Galaxy Buds4 Pro\n\
         # address: 02:00:00:00:00:02\n# name: Pocket Four\n\
         0 out {GALAXY_OUT_STATUS}\n40 in {GALAXY_BUDS4_PRO_STATUS}\n\
         41 out {GALAXY_OUT_MANAGER_INFO}\n41 out {GALAXY_OUT_CURVES}\n"
    )
}

#[test]
fn a_buds4_pro_shows_and_takes_adaptive() {
    let env = Env::new();
    let fixture = env.fixture("four.txt", &buds4_pro_init());
    let out = env.run(&["--replay", path(&fixture), "status", "Pocket Four"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let text = stdout(&out);
    let cycle = galaxy_line(&text, "Noise control cycle");
    assert!(
        cycle.starts_with(
            "Left Ambient Sound, Noise Cancelling; right Noise Cancelling, Adaptive  read "
        ),
        "{cycle}"
    );

    // 0x78 with mode 3 (BudsLink galaxyBudsConfig.js:127-132, a7fce99), and its acknowledgement
    let tail = format!(
        "1000 out fd 04 00 78 03 93 b1 dd\n1000 out {GALAXY_OUT_STATUS}\n\
         1100 in fd 05 00 42 78 03 5e c2 dd\n"
    );
    let fixture = env.fixture("four-set.txt", &format!("{}{tail}", buds4_pro_init()));
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Pocket Four",
        "noise-control",
        "adaptive",
    ]);
    let text = stdout(&out);
    assert!(text.lines().any(|l| l == "Confirmed"), "{text}");
    assert_eq!(out.status.code(), Some(0));
}

#[test]
fn set_adaptive_on_a_buds_pro_is_refused_and_sends_nothing() {
    let env = Env::new();
    // the stream holds no SET frame: a refusal sends nothing
    let fixture = env.fixture("buds.txt", &galaxy_init(GALAXY_STATUS));
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        "Pocket Buds",
        "noise-control",
        "adaptive",
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).contains("daptive noise control is not available on Galaxy Buds Pro"),
        "{}",
        stderr(&out)
    );
    assert!(!stdout(&out).contains("Waiting for"), "{}", stdout(&out));
}

// derived-doc: the fixture's header names the sources of its frames; the changes are those of
// docs/jbl-id-audit.md.
const JBL_LIVE: &str = include_str!("../../dc-api/tests/fixtures/jbl_live_770nc_init_derived.txt");

#[test]
fn jbl_status_and_changes() {
    let env = Env::new();
    let fixture = env.fixture("jbl.txt", JBL_LIVE);
    let out = env.run(&["--replay", path(&fixture), "status", "JBL Live 770NC"]);
    let text = stdout(&out);
    assert_eq!(out.status.code(), Some(0), "{text}");
    for (label, value) in [
        ("Battery", "90%"),
        ("Firmware", "4.9.0  read "),
        ("Noise control", "Noise cancelling  read "),
        ("Equalizer", "Bass  read "),
        ("Spatial sound", "Music  read "),
        ("Low-volume equalizer", "Off  read "),
        ("Balance", "Middle  read "),
        ("Voice prompts", "On  read "),
        ("VoiceAware", "Off  read "),
        ("Automatic power off", "Never  read "),
    ] {
        let shown = galaxy_line(&text, label);
        assert!(shown.starts_with(value), "{label}: {shown}");
    }
    let level = galaxy_line(&text, "Noise cancelling level");
    assert!(level.contains("not confirmed on this model yet"), "{level}");
    assert!(!text.contains("Listening mode"), "{text}");

    let set = ["set", "JBL Live 770NC", "jbl"];
    for (change, frames, code, says) in [
        (
            ["noise-control", "talkthru"],
            "4200 out aa 91 07 10 01 00 02 00 03 01\n4250 in aa 91 07 12 01 00 02 00 03 01\n",
            0,
            "Confirmed",
        ),
        (
            ["low-volume-equalizer", "on"],
            "4200 out aa 9e 02 00 01\n4250 in aa ee 02 9e 01\n",
            1,
            "the device refused the change",
        ),
        (
            ["balance", "-3"],
            "4200 out aa a8 05 00 01 01 02 61\n4250 in aa a8 05 02 01 01 02 61\n",
            0,
            "Confirmed",
        ),
        (
            ["auto-power-off", "30"],
            "4200 out aa 33 03 01 1e 00\n4250 in aa 22 0d 30 00 00 9e 00 00 00 00 00 00 01 1e 00\n",
            0,
            "Confirmed",
        ),
        (
            ["noise-cancelling-level", "3"],
            "",
            1,
            "this setting is not confirmed on this model yet",
        ),
    ] {
        let fixture = env.fixture("set.txt", &format!("{JBL_LIVE}{frames}"));
        let mut args = vec!["--replay", path(&fixture)];
        args.extend(set);
        args.extend(change);
        let out = env.run(&args);
        let text = format!("{}{}", stdout(&out), String::from_utf8_lossy(&out.stderr));
        assert_eq!(out.status.code(), Some(code), "{text}");
        assert!(text.contains(says), "{text}");
    }
    // clap refuses a level the device does not have
    for wrong in [
        ["noise-cancelling-level", "8"],
        ["balance", "16"],
        ["auto-power-off", "15"],
    ] {
        let out = env.run(&["set", "x", "jbl", wrong[0], wrong[1]]);
        assert_eq!(out.status.code(), Some(2), "{wrong:?}");
    }
}

// provenance: observed by others: `FreeBuds` 5 frames of librebuds c7b0833 test-vectors/round2 (its
// serial numbers were made up there); the change and its answer are HuaweiPods bb3ffac
// HuaweiWearDetectionControllerTest.kt:28-36. The times are ours.
const FREEBUDS_5: &str = "\
# provenance: derived-doc
# model: HUAWEI FreeBuds 5
# address: 02:00:00:00:00:03
# name: HUAWEI FreeBuds 5
0 out 5a 00 43 00 01 07 00 00 01 00 02 00 03 00 04 00 05 00 06 00 07 00 08 00 09 00 0a 00 0b 00 0c 00 0d 00 0e 00 0f 00 10 00 11 00 12 00 13 00 14 00 15 00 16 00 17 00 18 00 19 00 1a 00 1b 00 1c 00 1d 00 1e 00 1f 00 8b e9
0 out 5a 00 09 00 01 08 01 00 02 00 03 00 fb b9
40 in 5a 00 76 00 01 07 02 02 01 41 03 09 48 4c 31 52 48 45 49 4e 4d 07 20 48 61 72 6d 6f 6e 79 4f 53 20 35 2e 30 2e 30 2e 32 30 38 28 46 30 30 31 48 30 30 33 43 39 30 29 09 10 54 45 53 54 53 45 52 49 41 4c 30 30 30 30 30 31 0a 0f 42 54 46 54 30 30 31 33 2d 30 30 30 31 34 31 0f 08 42 54 46 54 30 30 31 33 18 10 54 45 53 54 42 55 44 53 45 52 49 41 4c 30 30 31 19 01 00 a9 83
40 out 5a 00 05 00 2b 2a 01 00 42 7e
40 out 5a 00 05 00 2b 11 01 00 77 2a
40 out 5a 00 05 00 2b 6c 02 00 b8 20
40 out 5a 00 05 00 2b 4a 02 00 8c 46
40 out 5a 00 07 00 01 20 01 00 02 00 e8 97
40 out 5a 00 07 00 01 26 01 00 02 00 25 12
40 out 5a 00 07 00 2b 17 01 00 02 00 30 a7
40 out 5a 00 07 00 2b 1f 01 00 02 00 32 8a
50 in 5a 00 14 00 01 08 01 01 64 02 03 64 64 59 03 03 00 00 00 04 02 14 0a a5 88
50 in 5a 00 07 00 2b 2a 01 02 03 01 50 43
60 in 5a 00 06 00 2b 11 01 01 01 df e2
60 in 5a 00 06 00 2b 6c 02 01 00 ed 60
60 in 5a 00 14 00 2b 4a 01 01 01 02 01 01 03 04 01 02 03 09 04 01 01 08 00 74 2d
60 in 5a 00 10 00 01 20 01 01 01 02 01 02 03 05 01 07 02 00 ff d4 05
60 in 5a 00 0e 00 01 26 01 01 07 02 01 02 03 03 02 07 ff 37 2b
60 in 5a 00 0e 00 2b 17 01 01 03 02 01 03 03 03 03 0f ff a6 8c
60 in 5a 00 0a 00 2b 1f 01 01 00 03 02 00 ff 9e 79
";

#[test]
fn freebuds_status_and_a_change_confirmed_by_reading_it_back() {
    let env = Env::new();
    let device = "HUAWEI FreeBuds 5";
    let fixture = env.fixture("freebuds.txt", FREEBUDS_5);
    let out = env.run(&["--replay", path(&fixture), "status", device]);
    let text = stdout(&out);
    assert_eq!(out.status.code(), Some(0), "{text}");
    for (label, value) in [
        ("Battery, case", "89%"),
        ("Noise control", "Noise cancelling  live, "),
        ("Noise cancelling level", "Dynamic  live, "),
        ("Wearing detection", "On  read "),
        ("Low latency", "Off  read "),
        ("Equalizer", "Default  read "),
    ] {
        let shown = galaxy_line(&text, label);
        assert!(shown.starts_with(value), "{label}: {shown}");
    }
    assert!(!text.contains("TESTSERIAL"), "{text}");

    // The answer to the change confirms nothing; the value read back does, or does not.
    for (value, code, says) in [
        ("00 cf c3", 0, "Confirmed"),
        ("01 df e2", 3, "Not confirmed: still on On"),
    ] {
        let tail = format!(
            "300 out 5a 00 06 00 2b 10 01 01 00 b9 77\n\
             310 in 5a 00 09 00 2b 10 7f 04 00 01 86 a0 72 9d\n\
             310 out 5a 00 05 00 2b 11 01 00 77 2a\n\
             320 in 5a 00 06 00 2b 11 01 01 {value}\n"
        );
        let fixture = env.fixture("wear.txt", &format!("{FREEBUDS_5}{tail}"));
        let args = ["--replay", path(&fixture), "set", device, "huawei"];
        let out = env.run(&[&args[..], &["wear-detection", "off"]].concat());
        let text = format!("{}{}", stdout(&out), String::from_utf8_lossy(&out.stderr));
        assert_eq!(out.status.code(), Some(code), "{text}");
        assert!(text.contains(says), "{text}");
    }
}

const FREEBUDS_6I: &str =
    include_str!("../../dc-app/tests/fixtures/huawei_freebuds_6i_gestures_derived.txt");

// provenance: the fixture's own header: recorded answers of real earbuds in OpenFreebuds d362277
#[test]
fn freebuds_6i_gestures_are_shown_and_one_is_changed() {
    let env = Env::new();
    let device = "HUAWEI FreeBuds 6i";
    // Without the changes that the app's test makes.
    let start = FREEBUDS_6I.lines().take_while(|l| !l.starts_with("5000"));
    let start: String = start.flat_map(|l| [l, "\n"]).collect();
    let fixture = env.fixture("gestures.txt", &start);
    let out = env.run(&["--replay", path(&fixture), "status", device]);
    let text = stdout(&out);
    for (label, value) in [
        ("Double tap, left", "Play or pause  read "),
        ("Triple tap, right", "Next track  read "),
        ("Press and hold, right", "Noise control  read "),
        ("Swipe", "Volume  read "),
    ] {
        let shown = galaxy_line(&text, label);
        assert!(shown.starts_with(value), "{label}: {shown}");
    }
    let out = env.run(&["--replay", path(&fixture), "status", device, "--json"]);
    let json = stdout(&out);
    assert!(
        json.contains("\"gesture_press_and_hold_modes_left\""),
        "{json}"
    );
    assert!(json.contains("\"all-modes\""), "{json}");
    // The left double tap to the next track: asked for, changed, answered and read back; the second time the earbuds keep the old one.
    let taps =
        "in 5a 00 17 00 01 20 01 01 01 02 01 02 03 05 01 07 02 00 ff 04 01 ff 06 02 00 ff cf 60";
    let ask = "out 5a 00 07 00 01 20 01 00 02 00 e8 97";
    for (args, code) in [
        (["double-tap-left", "play-pause"], 0),
        (["double-tap-left", "next-track"], 3),
        (["swipe", "track"], 1),
    ] {
        let tail = format!(
            "300 {ask}\n310 {taps}\n310 out 5a 00 06 00 01 1f 01 01 02 03 c1\n\
             320 in 5a 00 06 00 01 1f 03 01 00 4d e3\n320 {ask}\n330 {taps}\n"
        );
        let fixture = env.fixture("tap.txt", &format!("{start}{tail}"));
        let set = [
            "--replay",
            path(&fixture),
            "set",
            device,
            "huawei",
            "gesture",
        ];
        let out = env.run(&[&set[..], &args].concat());
        let text = format!("{}{}", stdout(&out), String::from_utf8_lossy(&out.stderr));
        assert_eq!(out.status.code(), Some(code), "{args:?}: {text}");
    }
}

const EARBUDS_3_PRO: &str =
    include_str!("../../dc-app/tests/fixtures/honor_earbuds_3_pro_derived.txt");

// provenance: the fixture's own header; the double tap is OpenFreebuds d362277 test_honor_3_pro.py:161-168
#[test]
fn honor_earbuds_3_pro_status_and_gestures() {
    let env = Env::new();
    let device = "HONOR Earbuds 3 Pro";
    // Without the change that the app's test makes.
    let mut start: Vec<_> = EARBUDS_3_PRO
        .lines()
        .filter(|l| !l.starts_with('5'))
        .collect();
    start.push("");
    let start = start.join("\n");
    let fixture = env.fixture("honor.txt", &start);
    let out = env.run(&["--replay", path(&fixture), "status", device]);
    let text = stdout(&out);
    assert_eq!(out.status.code(), Some(0), "{text}");
    for (label, value) in [
        ("Battery, case", "66%"),
        ("Noise cancelling level", "Intelligent  live, "),
        ("AI awareness", "On  read "),
        ("AI awareness goes back after", "10 seconds  read "),
        ("Double tap, right", "Play or pause  read "),
        ("Press and hold", "Noise control  read "),
        (
            "Press and hold steps through",
            "Noise cancelling, awareness and off  read ",
        ),
        ("Equalizer", "\u{2014}  this model has no equalizer"),
    ] {
        let shown = galaxy_line(&text, label);
        assert!(shown.starts_with(value), "{label}: {shown}");
    }
    // The earbuds answer, and then say what they have.
    for (tap, code) in [("next-track", 0), ("play-pause", 0), ("sleep", 2)] {
        let tail = "300 out 5a 00 06 00 01 1f 02 01 02 5a 91\n\
                    310 in 5a 00 06 00 01 1f 03 01 02 6d a1\n\
                    310 out 5a 00 07 00 01 20 01 00 02 00 e8 97\n\
                    320 in 5a 00 10 00 01 20 01 01 01 02 01 02 03 05 01 02 07 00 ff 83 b0\n";
        let fixture = env.fixture("tap.txt", &format!("{start}{tail}"));
        let args = ["--replay", path(&fixture), "set", device, "huawei"];
        let out = env.run(&[&args[..], &["double-tap", "right", tap]].concat());
        let text = format!("{}{}", stdout(&out), String::from_utf8_lossy(&out.stderr));
        assert_eq!(out.status.code(), Some(code), "{text}");
    }
}

const ELITE_8_ACTIVE: &str =
    include_str!("../../dc-api/tests/fixtures/elite_8_active_init_derived.txt");

// derived-doc: the values and frames are those of the Elite 8 Active fixture and of
// Kindleshard/unofficial-jabra-elite-8-active `jabra-protocol-notes.md` L113 and L132 (cb19218):
// the change to off, its acknowledgement, and the mode read back.
#[test]
fn jabra_status_and_noise_control() {
    let env = Env::new();
    let fixture = env.fixture("elite8.txt", ELITE_8_ACTIVE);
    let name = "Jabra Elite 8 Active";
    let out = env.run(&["--replay", path(&fixture), "status", name]);
    let text = stdout(&out);
    assert_eq!(out.status.code(), Some(0), "{text}");
    for (label, value) in [
        ("Battery, left", "80%  read "),
        ("Battery, right", "85%  read "),
        ("Battery, case", "90%  read "),
        ("Firmware", "4.6.0  read "),
        ("Noise control", "Noise cancelling  read "),
        ("HearThrough level", "3 of 4  read "),
        ("Equalizer", "Bass boost  read "),
        ("In-ear detection", "On  read "),
        ("Pause when taken out", "Off  read "),
        ("Wind noise reduction", "On  read "),
        ("Hear your own voice in calls", "4  read "),
        ("Turn off when not used", "30 minutes  read "),
    ] {
        let shown = galaxy_line(&text, label);
        assert!(shown.starts_with(value), "{label}: {shown}");
    }
    assert!(!text.contains("Listening mode"), "{text}");

    let change = "301 out 04 09 17 88 13 be 01 01\n310 in 09 04 17 ca ff 04 09 17 88 13\n\
                  310 out 04 09 18 47 13 be 01\n320 in 09 04 18 c7 13 be 01\n";
    let fixture = env.fixture("set.txt", &format!("{ELITE_8_ACTIVE}{change}"));
    let set = ["set", name, "jabra", "noise-control", "off"];
    let mut args = vec!["--replay", path(&fixture)];
    args.extend(set);
    let out = env.run(&args);
    let text = format!("{}{}", stdout(&out), stderr(&out));
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(text.contains("Confirmed"), "{text}");

    // the same notes, L339-L346: the pause, written and read back
    let change = "301 out 04 09 17 88 13 8e 00 01\n310 in 09 04 17 ca ff 04 09 17 88 13\n\
                  310 out 04 09 18 46 13 8e\n320 in 09 04 18 c8 13 8e 00 01\n";
    let fixture = env.fixture("pause.txt", &format!("{ELITE_8_ACTIVE}{change}"));
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        name,
        "jabra",
        "auto-pause",
        "on",
    ]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert!(stdout(&out).contains("Confirmed"), "{}", stdout(&out));

    // Not one of the five levels: refused before anything is sent.
    let fixture = env.fixture("level.txt", ELITE_8_ACTIVE);
    let out = env.run(&[
        "--replay",
        path(&fixture),
        "set",
        name,
        "jabra",
        "hear-through-level",
        "5",
    ]);
    assert_eq!(out.status.code(), Some(2), "{}", stderr(&out));
}

// `dcx batteries` on a replayed device. The level is the fixture's (derived-upstream,
// xm4_init_derived.txt: 72%, not charging), the shape docs/json.md's. The system's own devices are
// left out of a replay, so the machine that runs this does not matter.
#[test]
fn batteries_lists_a_replayed_device_as_text_and_json() {
    let env = Env::new();
    let fixture = env.fixture("init.txt", INIT);
    let out = env.run(&["--replay", path(&fixture), "batteries"]);
    assert_eq!(out.status.code(), Some(0));
    let text = stdout(&out);
    assert!(
        text.starts_with("Studio Cans  headphones  connected since "),
        "{text}"
    );
    assert!(text.contains("72%  read "), "{text}");
    assert_eq!(stderr(&out), "");

    let out = env.run(&["--replay", path(&fixture), "batteries", "--json"]);
    assert_eq!(out.status.code(), Some(0));
    let json: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();
    assert_eq!(json["format"], 1);
    let device = &json["devices"][0];
    assert_eq!(json["devices"].as_array().unwrap().len(), 1);
    assert_eq!(device["source"], "bluetooth");
    assert_eq!(device["kind"], "headphones");
    assert_eq!(device["link"]["state"], "connected");
    let part = &device["parts"][0];
    assert_eq!(part["part"], "single");
    assert_eq!(part["reading"]["state"], "read");
    assert_eq!(
        part["reading"]["value"],
        serde_json::json!({ "percent": 72, "charging": false })
    );
    // The fixture's mode; the command may end before it is read.
    let noise = &device["noise"];
    assert!(
        noise["value"] == "noise-cancelling" || noise["error"] == "not-read-yet",
        "{noise}"
    );
}

/// A computer without Bluetooth and without a system list: nothing can be read, and it says so.
#[test]
fn batteries_with_nothing_to_read_fails_and_says_why() {
    let env = Env::new();
    let out = env
        .dc()
        .env("DC_TEST_NO_SYSTEM_BLUETOOTH", "1")
        // Keeps this computer's own mouse out of the test.
        .env("DC_TEST_NO_SYSTEM_SOUND", "1")
        .args(["batteries", "--json"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(stdout(&out), "");
    let said = stderr(&out);
    assert!(said.contains("over Bluetooth are not listed"), "{said}");
    assert!(said.ends_with("No battery can be read.\n"), "{said}");
}

#[cfg(unix)]
#[test]
fn batteries_watch_prints_the_whole_list_on_a_line_until_interrupted() {
    let env = Env::new();
    let fixture = env.fixture("init.txt", INIT);
    let mut child = env
        .dc()
        .args(["--replay", path(&fixture), "batteries", "--watch", "--json"])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    // Kept until the end: with the pipe closed, a line printed before the interrupt could not be written.
    let mut lines = std::io::BufReader::new(child.stdout.take().unwrap()).lines();
    let mut seen = Vec::new();
    for line in lines.by_ref() {
        let line: serde_json::Value = serde_json::from_str(&line.unwrap()).unwrap();
        let reading = line["devices"][0]["parts"][0]["reading"].clone();
        seen.push(line);
        if reading["value"]["percent"] == 72 {
            break;
        }
    }
    assert!(seen.iter().all(|l| l["format"] == 1), "{seen:?}");
    interrupt(&child);
    assert_eq!(child.wait().unwrap().code(), Some(0));
    drop(lines);
}

// `--passive` never opens the control channel: the replayed headphones are connected, and what only
// their channel tells (the 72% and Noise Cancelling of the fixture) is an error with its reason.
#[test]
fn passive_batteries_say_what_only_the_app_can_read() {
    let env = Env::new();
    let fixture = env.fixture("init.txt", INIT);
    let args = ["--replay", path(&fixture), "batteries", "--passive"];
    let out = env.run(&[&args[..], &["--json"]].concat());
    assert_eq!(out.status.code(), Some(0));
    let json: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();
    assert_eq!(json["devices"].as_array().unwrap().len(), 1);
    let device = &json["devices"][0];
    assert_eq!(device["link"]["state"], "connected");
    for reading in [&device["parts"][0]["reading"], &device["noise"]] {
        assert_eq!(reading["state"], "error");
        assert_eq!(reading["error"], "app-not-running");
    }
    let text = stdout(&env.run(&args));
    assert!(text.contains("only Device Center can read this"), "{text}");
}

/// `dcx check` prints the app's report (`dc_api::check`, whose own tests cover every failure): the
/// report alone on stdout, the device's name only on stderr, and an exit code that says whether
/// all is well.
#[test]
fn check_prints_a_report_without_the_devices_name() {
    let env = Env::new();
    let busy = env.fixture("busy.txt", &format!("# replay: busy\n{INIT}"));
    let out = env.run(&["--replay", path(&busy), "check", "Studio Cans"]);
    assert_eq!(out.status.code(), Some(1));
    let text = stdout(&out);
    assert!(
        text.starts_with("The device is connected, but its channel did not open"),
        "{text}"
    );
    assert!(
        text.contains("\nSTEPS\n") && text.contains("FAILED"),
        "{text}"
    );
    assert!(!text.contains("Studio Cans"), "{text}");
    assert!(
        stderr(&out).contains("Checking Studio Cans"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn a_recording_has_a_text_and_no_link() {
    let env = Env::new();
    let fixture = env.fixture("init.txt", INIT);
    let run = |more: &[&str]| {
        let mut args = vec!["--replay", path(&fixture), "report", "Studio Cans"];
        args.extend(more);
        env.run(&args)
    };
    let out = run(&["--works", "battery"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let text = stdout(&out);
    assert!(
        text.starts_with("Brand and model: Sony WH-1000XM4\n"),
        "{text}"
    );
    assert!(
        text.contains("- Battery: works\n- Noise control: not tried\n"),
        "{text}"
    );
    assert!(
        !text.contains("http") && !text.contains("Studio Cans"),
        "{text}"
    );
    assert!(stderr(&out).contains("This is a recording"));
    assert_eq!(run(&["--works", "dpi"]).status.code(), Some(2));
    assert_eq!(run(&["--works", "nothing"]).status.code(), Some(2));
}

#[test]
fn check_without_bluetooth_says_so_on_stdout() {
    let env = Env::new();
    let out = env
        .dc()
        .env("DC_TEST_NO_SYSTEM_BLUETOOTH", "1")
        .env("DBUS_SYSTEM_BUS_ADDRESS", "unix:path=/nonexistent")
        .args(["check", "Studio Cans"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let text = stdout(&out);
    assert!(
        text.starts_with("This app could not reach the computer's Bluetooth"),
        "{text}"
    );
    assert_eq!(stderr(&out), "");
}

// Windows gives the main thread 1 MiB of stack, and commands of a debug build needed more (PR 249). Half of that here.
#[cfg(target_os = "linux")]
#[test]
fn a_command_does_not_need_the_stack_of_the_main_thread() {
    let env = Env::new();
    let fixture = env.fixture("small-stack.txt", INIT);
    for args in [
        &["--help"][..],
        &["--replay", path(&fixture), "status", "Studio Cans"][..],
    ] {
        let own = env.dc();
        let out = Command::new("sh")
            .args(["-c", "ulimit -s 512; exec \"$0\" \"$@\""])
            .arg(own.get_program())
            .args(args)
            .envs(own.get_envs().filter_map(|(k, v)| Some((k, v?))))
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(0), "{args:?}: {}", stderr(&out));
    }
}
