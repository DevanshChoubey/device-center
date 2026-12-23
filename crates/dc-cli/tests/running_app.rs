//! `dcx` while the app runs: it asks the app and never goes around it.
//!
//! The app is a device manager over a recording, in this process. `dcx` gets an empty runtime
//! directory of the test's own and no system bus, so it can reach neither the user's app nor any
//! real device.
#![cfg(all(unix, feature = "replay"))]
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration-test helpers outside #[test] functions"
)]

use std::io::{BufRead as _, BufReader, ErrorKind, Read as _, Write as _};
use std::os::unix::fs::DirBuilderExt as _;
use std::os::unix::net::{UnixListener, UnixStream};
use std::process::{Command, Output, Stdio};
use std::sync::Arc;

use dc_api::control::{Claim, claim_in};
use dc_api::testing::{self, ReplayOptions};
use dc_api::{DeviceManager, ManagerConfig};
use dc_core::Clock;

const INIT: &str = include_str!("../../dc-api/tests/fixtures/xm4_init_derived.txt");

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

struct Env(tempfile::TempDir);

impl Env {
    fn new() -> Self {
        // Short: macOS allows 104 bytes for a socket path.
        Self(tempfile::Builder::new().prefix("dc").tempdir().unwrap())
    }

    fn dcx(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_dcx"));
        command
            .args(args)
            .env("XDG_DATA_HOME", self.0.path().join("data"))
            .env("HOME", self.0.path())
            // Where the app listens: the first on Linux, the second on macOS.
            .env("XDG_RUNTIME_DIR", self.0.path())
            .env("TMPDIR", self.0.path())
            .env("DBUS_SYSTEM_BUS_ADDRESS", "unix:path=/nonexistent")
            .stdin(Stdio::null());
        command
    }

    fn run(&self, args: &[&str]) -> (Option<i32>, String, String) {
        let Output {
            status,
            stdout,
            stderr,
        } = self.dcx(args).output().unwrap();
        let text = |bytes| String::from_utf8(bytes).unwrap();
        (status.code(), text(stdout), text(stderr))
    }

    fn start_app(&self, recording: &str) -> DeviceManager {
        let transport = testing::recorded(recording, ReplayOptions::default()).unwrap();
        let config = ManagerConfig::new([0; 32]);
        let manager =
            DeviceManager::start(transport, Clock::system(), Arc::new(|| {}), config).unwrap();
        match claim_in(self.0.path()) {
            Claim::Only(listener) => manager.serve(listener, Arc::new(drop)),
            other @ (Claim::AnotherRuns | Claim::NoPlace(_)) => panic!("{other:?}"),
        }
        manager
    }

    /// An app whose settings file kept its one recorded device as the headphones used last, and
    /// whose manager has connected nothing this run.
    fn start_app_keeping(&self, recording: &str) -> DeviceManager {
        let transport = testing::recorded(recording, ReplayOptions::default()).unwrap();
        let config = ManagerConfig::new([0; 32]);
        let manager =
            DeviceManager::start(transport, Clock::system(), Arc::new(|| {}), config).unwrap();
        manager.listed().wait().unwrap();
        let kept = manager.devices().first().unwrap().id;
        match claim_in(self.0.path()) {
            Claim::Only(listener) => {
                manager.serve_with(listener, Arc::new(drop), Arc::new(move || Some(kept)));
            }
            other @ (Claim::AnotherRuns | Claim::NoPlace(_)) => panic!("{other:?}"),
        }
        manager
    }

    /// `dcx` with this computer's sound system out of reach (test seam).
    fn run_without_sound(&self, args: &[&str]) -> (Option<i32>, String, String) {
        let Output {
            status,
            stdout,
            stderr,
        } = self
            .dcx(args)
            .env("DC_TEST_NO_SYSTEM_SOUND", "1")
            .output()
            .unwrap();
        let text = |bytes| String::from_utf8(bytes).unwrap();
        (status.code(), text(stdout), text(stderr))
    }

    /// A socket where the app's would be.
    fn socket(&self) -> UnixListener {
        let dir = self.0.path().join("device-center");
        std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        UnixListener::bind(dir.join("control.sock")).unwrap()
    }
}

#[test]
fn the_running_app_answers_list_status_and_json() {
    let env = Env::new();
    let _app = env.start_app(INIT);
    let (code, out, err) = env.run(&["list"]);
    assert_eq!(code, Some(0), "{err}");
    assert!(out.contains("Studio Cans"), "{out}");
    // derived-upstream: as `status_shows_freshness_for_every_value` in cli.rs.
    let (code, out, err) = env.run(&["status", "Studio Cans"]);
    assert_eq!(code, Some(0), "{err}");
    for value in [
        "72%  read ",
        "Noise Cancelling",
        "2.5.0",
        "Custom 1",
        "WH-1000XM4",
    ] {
        assert!(out.contains(value), "{value}: {out}");
    }
    let (code, out, _) = env.run(&["--json", "status", "Studio Cans"]);
    let json: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(code, Some(0));
    assert_eq!(
        json["device"]["readings"]["battery"]["value"]["percent"],
        72
    );
}

#[test]
fn a_change_through_the_app_counts_once_the_device_confirms() {
    let env = Env::new();
    let _app = env.start_app(&format!("{INIT}{SET_AMBIENT_12}{RET_AMBIENT_12}"));
    let (code, out, err) = env.run(&["set", "Studio Cans", "mode", "ambient", "--level", "12"]);
    assert_eq!(code, Some(0), "{out}{err}");
    assert!(out.lines().any(|l| l == "Confirmed"), "{out}");
    let (code, out, _) = env.run(&["disconnect", "Studio Cans"]);
    assert_eq!(code, Some(0));
    assert!(out.contains("is disconnected"), "{out}");
}

#[test]
fn a_replay_never_asks_the_app() {
    let env = Env::new();
    let app = env.socket();
    app.set_nonblocking(true).unwrap();
    let recording = env.0.path().join("init.txt");
    std::fs::write(&recording, INIT).unwrap();
    let recording = recording.to_str().unwrap();
    for command in [&["list"][..], &["status", "Studio Cans"]] {
        let args = [&["--replay", recording], command].concat();
        let (code, _, err) = env.run(&args);
        assert_eq!(code, Some(0), "{err}");
    }
    let asked = app.accept().map(drop).map_err(|e| e.kind());
    assert_eq!(asked, Err(ErrorKind::WouldBlock));
}

#[test]
fn an_app_that_does_not_answer_is_not_gone_around() {
    let env = Env::new();
    let app = env.socket();
    let close = std::thread::spawn(move || drop(app.accept().unwrap()));
    let (code, out, err) = env.run(&["list"]);
    close.join().unwrap();
    assert_eq!((code, out.as_str()), (Some(1), ""));
    assert_eq!(
        err,
        "Device Center is running but does not answer. Close it and try again.\n"
    );
}

#[test]
fn without_an_app_dcx_uses_bluetooth_itself() {
    let env = Env::new();
    let (code, out, err) = env
        .dcx(&["list"])
        .env("DC_TEST_NO_SYSTEM_BLUETOOTH", "1")
        .output()
        .map(|o| {
            (
                o.status.code(),
                String::from_utf8(o.stdout).unwrap(),
                String::from_utf8(o.stderr).unwrap(),
            )
        })
        .unwrap();
    // The `testing` seam keeps the system Bluetooth service out of reach on every system, so the
    // run went to Bluetooth itself (not to an app) and could not start there.
    assert_eq!((code, out.as_str()), (Some(1), ""));
    assert_eq!(
        err,
        "device-center could not start: Bluetooth error: Bluetooth stack error: the system \
         Bluetooth service is out of reach (test seam DC_TEST_NO_SYSTEM_BLUETOOTH)\n"
    );
}

#[test]
fn watch_ends_when_the_app_closes() {
    let env = Env::new();
    let app = env.start_app(INIT);
    let mut watch = env
        .dcx(&["watch", "Studio Cans"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut first = String::new();
    let mut out = BufReader::new(watch.stdout.take().unwrap());
    out.read_line(&mut first).unwrap();
    assert!(first.starts_with("Watching Studio Cans"), "{first}");
    app.shutdown().wait().unwrap();
    // Read on, so that `dcx` is never stopped by a full or closed pipe.
    std::io::copy(&mut out, &mut std::io::sink()).unwrap();
    let ended = watch.wait_with_output().unwrap();
    assert_eq!(ended.status.code(), Some(1));
    let err = String::from_utf8(ended.stderr).unwrap();
    assert_eq!(err, "Device Center was closed. Try again.\n");
}

// derived-doc: coordinator ruling 2026-12-06 (dcx shortcut): with sound going nowhere known,
// Connect uses the running app's choice, `last_headphones(manager.last_connected, kept)`; here the
// manager has none and the settings file kept the headphones, which are connected, so they are
// disconnected once the system reports it.
#[test]
fn shortcut_connect_uses_the_headphones_the_app_kept() {
    let env = Env::new();
    let app = env.start_app_keeping(INIT);
    assert_eq!(app.last_connected(), None);
    let (code, out, err) = env.run_without_sound(&["shortcut", "connect"]);
    assert_eq!(code, Some(0), "{out}{err}");
    assert_eq!(out, "Studio Cans disconnected. Confirmed by the system.\n");
}

#[test]
fn shortcut_connect_changes_nothing_when_the_app_kept_no_headphones() {
    let env = Env::new();
    let _app = env.start_app(INIT);
    let (code, out, err) = env.run_without_sound(&["shortcut", "connect"]);
    assert_eq!((code, out.as_str()), (Some(1), ""));
    assert_eq!(
        err,
        "No headphones to connect. Connect your headphones once in Device Center, and this \
         command connects them next time while Device Center is running. Nothing changed.\n"
    );
}

#[test]
fn without_an_app_shortcut_connect_has_no_headphones_to_connect() {
    let env = Env::new();
    let recording = env.0.path().join("init.txt");
    std::fs::write(&recording, INIT).unwrap();
    let recording = recording.to_str().unwrap();
    let (code, out, err) = env.run(&["--replay", recording, "shortcut", "connect"]);
    assert_eq!((code, out.as_str()), (Some(1), ""));
    assert!(err.starts_with("No headphones to connect."), "{err}");
}

/// One message of the local connection: four bytes of length, big-endian, then JSON.
fn send_message(stream: &mut UnixStream, json: &str) -> std::io::Result<()> {
    let length = u32::try_from(json.len()).unwrap().to_be_bytes();
    stream.write_all(&length)?;
    stream.write_all(json.as_bytes())
}

/// The next message, or `None` once the other end has closed.
fn read_message(stream: &mut UnixStream) -> Option<Vec<u8>> {
    let mut length = [0; 4];
    stream.read_exact(&mut length).ok()?;
    let mut body = vec![0; usize::try_from(u32::from_be_bytes(length)).unwrap()];
    stream.read_exact(&mut body).ok()?;
    Some(body)
}

// An app built before `Call::LastConnected`, with the same version string (a build from the same
// release): it says hello, lists no device, and drops the connection on a call it cannot read, as
// `wire::read_request` refuses an unknown variant. The coordinator's wording, 2026-12-06.
#[test]
fn shortcut_connect_against_an_older_app_says_so() {
    let env = Env::new();
    let app = env.socket();
    app.set_nonblocking(true).unwrap();
    let done = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stop = Arc::clone(&done);
    let older = std::thread::spawn(move || {
        // Every connection dcx makes, until it has ended.
        while !stop.load(std::sync::atomic::Ordering::SeqCst) {
            let mut stream = match app.accept() {
                Ok((stream, _)) => stream,
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                    continue;
                }
                Err(e) => panic!("{e}"),
            };
            stream.set_nonblocking(false).unwrap();
            if read_message(&mut stream).is_none() {
                continue;
            }
            // The workspace's crates share one version (dc-cli's, here, is dcx's and dc-api's).
            let hello = format!("{{\"version\":\"{}\"}}", env!("CARGO_PKG_VERSION"));
            let sent = send_message(&mut stream, &hello)
                .and_then(|()| send_message(&mut stream, r#"{"Listed":{"Ok":null}}"#));
            // dcx may hang up as soon as it knows that an app runs. An app drops that connection, too.
            if sent.is_err() {
                continue;
            }
            // A call it cannot read, or the end of the connection: either way, it drops it.
            let _ = read_message(&mut stream);
        }
    });
    let (code, out, err) = env.run_without_sound(&["shortcut", "connect"]);
    done.store(true, std::sync::atomic::Ordering::SeqCst);
    older.join().unwrap();
    assert_eq!((code, out.as_str()), (Some(1), ""));
    assert_eq!(
        err,
        "The running Device Center is older than this dcx and cannot answer this. Update it, or \
         quit it and try again. Nothing changed.\n"
    );
}

// A widget's stream: the app starts and closes while it runs, and the stream goes on. Bluetooth is
// out of reach here, so without the app there is no device; dc-api's passive tests have one on
// both sides of the change-over.
#[test]
fn passive_batteries_follow_the_app_as_it_starts_and_closes() {
    let env = Env::new();
    let mut child = env
        .dcx(&["batteries", "--watch", "--passive", "--json"])
        // Keeps this computer's own mouse out of the test.
        .env("DC_TEST_NO_SYSTEM_SOUND", "1")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut next = |what: &str, done: &dyn Fn(&serde_json::Value) -> bool| {
        for line in lines.by_ref() {
            let line: serde_json::Value = serde_json::from_str(&line.unwrap()).unwrap();
            if done(&line["devices"]) {
                return;
            }
        }
        panic!("the stream ended before: {what}");
    };
    let none = |devices: &serde_json::Value| devices == &serde_json::json!([]);
    let read = |devices: &serde_json::Value| {
        devices[0]["parts"][0]["reading"]["value"]["percent"] == 72
            && devices[0]["noise"]["value"] == "noise-cancelling"
    };
    next("no app", &none);
    for _ in 0..2 {
        let app = env.start_app(INIT);
        next("the app's readings", &read);
        app.shutdown().wait().unwrap();
        next("the app closed", &none);
    }
    child.kill().unwrap();
    child.wait().unwrap();
}
