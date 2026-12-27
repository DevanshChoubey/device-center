//! `dcx input access`, run as a process on recordings. A recording does not say what the interface is for, so there is no rule. The rule itself is
//! tested where it is made (`dc_api::input_devices::rule`).
#![cfg(all(feature = "replay", target_os = "linux"))]
#![allow(clippy::unwrap_used, reason = "integration-test helpers")]

use std::process::{Command, Stdio};

#[test]
fn it_says_why_there_is_no_rule_and_changes_nothing() {
    for (recording, says) in [
        (
            "via 3434 0230 Board\ndenied\n",
            "Linux does not say for certain",
        ),
        ("via 3434 ffff Board\ndenied\n", "no rule of its own"),
        (
            "via 3434 0230 Board\nout 00 01 00*31\nin 00 01 00 0c 00*29\n",
            "can open this device already",
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("keyboard.txt");
        std::fs::write(&path, recording).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_dcx"))
            .env("XDG_DATA_HOME", dir.path().join("data"))
            .env("HOME", dir.path())
            .arg("--replay")
            .arg(&path)
            .args(["input", "access", "Board"])
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let err = String::from_utf8(out.stderr).unwrap();
        assert_eq!((out.status.code(), out.stdout.len()), (Some(1), 0), "{err}");
        assert!(err.contains(says), "{err}");
    }
}
