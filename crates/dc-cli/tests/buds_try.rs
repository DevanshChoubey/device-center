//! `dcx try`, end to end, on a replayed device (`--replay`): what it says, and that nothing goes out without a person at a terminal.
#![cfg(feature = "replay")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration-test helpers outside #[test] functions"
)]

use std::path::Path;
use std::process::{Command, Stdio};

/// The W200BT Plus at connect. derived-doc: frames of the W820NB Double Gold (`mEDIFIER` 10056b5 `W820NB_Double_Gold.txt` L172-L194),
/// which speaks the same version 1, without the questions the W200BT Plus is not asked. Any other request ends the link.
const DEVICE: &str = "# provenance: derived-doc\n# model: W200BT Plus\n# address: 02:00:00:00:00:01\n# name: W200BT Plus\n\
    0 out aa 01 c6 21 8a\n50 in bb 04 c6 03 00 02 21 a3\n350 out aa 01 d0 21 94\n400 in bb 02 d0 4d 21 f3\n\
    700 out aa 01 d5 21 99\n750 in bb 02 d5 00 21 ab\n";

fn dcx(dir: &Path, recording: &str, args: &[&str]) -> (i32, String, String) {
    let path = dir.join("device.txt");
    std::fs::write(&path, recording).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_dcx"))
        .env("XDG_DATA_HOME", dir.join("data"))
        .env("HOME", dir)
        .env("APPDATA", dir.join("data"))
        .env("TZ", "UTC")
        .arg("--replay")
        .arg(&path)
        .args(["try", "W200BT Plus"])
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let text = |bytes| String::from_utf8(bytes).unwrap();
    (
        out.status.code().unwrap(),
        text(out.stdout),
        text(out.stderr),
    )
}

#[test]
fn it_says_what_is_not_certain_and_asks_only_a_person() {
    let dir = tempfile::tempdir().unwrap();
    let (code, out, _) = dcx(dir.path(), DEVICE, &[]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("Equalizer") && out.contains("Only one project"),
        "{out}"
    );
    let (code, out, err) = dcx(dir.path(), DEVICE, &["start"]);
    assert_eq!((code, out.as_str()), (2, ""), "{err}");
    assert!(err.contains("so nothing was sent"), "{err}");
    let (code, _, err) = dcx(dir.path(), DEVICE, &["set", "rock"]);
    assert!(
        code == 1 && err.contains("not open on this device"),
        "{err}"
    );
    let (code, _, err) = dcx(dir.path(), DEVICE, &["put-back"]);
    assert!(
        code == 1 && err.contains("No trial of this device was cut off"),
        "{err}"
    );
    let (code, _, err) = dcx(dir.path(), DEVICE, &["close"]);
    assert!(code == 1 && err.contains("Nothing was opened"), "{err}");
}
