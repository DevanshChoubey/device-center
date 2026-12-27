//! `dcx` on a computer whose Bluetooth service does not run: a message bus of the test's own, with nobody on it.
#![cfg(target_os = "linux")]
#![expect(clippy::unwrap_used, clippy::expect_used, reason = "a test")]

use std::os::unix::net::UnixStream;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

/// Ended when it is dropped.
struct Bus(Child);

impl Drop for Bus {
    fn drop(&mut self) {
        let _gone = self.0.kill();
        let _gone = self.0.wait();
    }
}

// The sentence is the app's own (design/mock, `connect-noservice`); the exit code is that of every listing that failed.
#[test]
fn the_reason_is_said_and_not_that_there_is_no_adapter() {
    let folder = tempfile::tempdir().unwrap();
    let socket = folder.path().join("bus");
    let address = format!("unix:path={}", socket.display());
    let bus = Command::new("dbus-daemon")
        .args(["--session", "--nofork", "--nopidfile"])
        .arg(format!("--address={address}"))
        .spawn()
        .expect("the program dbus-daemon is needed for this test");
    let _bus = Bus(bus);
    let began = Instant::now();
    while UnixStream::connect(&socket).is_err() {
        assert!(
            began.elapsed() < Duration::from_secs(20),
            "the bus does not start"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    let dcx = |args: &[&str]| {
        let run = Command::new(env!("CARGO_BIN_EXE_dcx"))
            .args(args)
            .env("DBUS_SYSTEM_BUS_ADDRESS", &address)
            .env("XDG_DATA_HOME", folder.path().join("data"))
            .env("XDG_RUNTIME_DIR", folder.path())
            .output()
            .unwrap();
        let said = String::from_utf8(run.stderr).unwrap();
        (run.status.code(), said.trim().to_owned())
    };
    let gone = (Some(1), dc_api::SERVICE_GONE.to_owned());
    assert_eq!(dcx(&["list"]), gone);
    assert_eq!(dcx(&["status", "Studio Cans"]), gone);
}
