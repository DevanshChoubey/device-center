//! `dcx` on a Bose device, end to end, on replayed fixtures (`--replay`), in real time.
//!
//! The fixtures are the dc-api Bose init exchanges (derived-upstream layouts, synthetic values,
//! see their headers) plus the write lines of each test, with their provenance beside them.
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

const QCUE: &str = include_str!("../../dc-api/tests/fixtures/qc_ultra_earbuds_init_derived.txt");
const QCUH: &str = include_str!("../../dc-api/tests/fixtures/qc_ultra_headphones_init_derived.txt");
const QC35II: &str = include_str!("../../dc-api/tests/fixtures/qc35_ii_init_derived.txt");
const QCH2: &str = include_str!("../../dc-api/tests/fixtures/qc_headphones_2_init_derived.txt");

struct Env {
    dir: tempfile::TempDir,
}

impl Env {
    fn new() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
        }
    }

    fn fixture(&self, text: &str) -> PathBuf {
        let path = self.dir.path().join("replay.txt");
        std::fs::write(&path, text).unwrap();
        path
    }

    fn run(&self, fixture: &Path, args: &[&str]) -> Output {
        let output = Command::new(env!("CARGO_BIN_EXE_dcx"))
            .env("XDG_DATA_HOME", self.dir.path().join("data"))
            .env("HOME", self.dir.path())
            .env("TZ", "UTC")
            .stdin(Stdio::null())
            .arg("--replay")
            .arg(fixture)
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

fn stdout(o: &Output) -> String {
    String::from_utf8(o.stdout.clone()).unwrap()
}

fn stderr(o: &Output) -> String {
    String::from_utf8(o.stderr.clone()).unwrap()
}

fn line<'a>(text: &'a str, label: &str) -> &'a str {
    text.lines()
        .find(|l| l.trim_start().starts_with(label))
        .unwrap_or_else(|| panic!("no {label} line in {text}"))
}

#[test]
fn bose_status_shows_every_reading_with_freshness() {
    let env = Env::new();
    let f = env.fixture(QCUE);
    let out = env.run(&f, &["status", "Pocket Buds"]);
    assert_eq!(out.status.code(), Some(0));
    let text = stdout(&out);
    // derived-upstream: the replies of qc_ultra_earbuds_init_derived.txt, laid out per the parse
    // functions of boseBudsSocket.js (c7d169b); values are synthetic, not observed.
    assert!(line(&text, "Mode").contains("Quiet (mode 0)"), "{text}");
    assert!(
        line(&text, "Equalizer").contains("bass 0, mid +2, treble -2"),
        "{text}"
    );
    assert!(line(&text, "Firmware").contains("1.2.3"), "{text}");
    for (label, value) in [
        ("Battery, left", "70%"),
        ("Battery, right", "65%"),
        ("Battery, case", "50%"),
        ("In ear", "Left in ear, right in ear"),
        ("Noise cancelling level", "10 (on), set by the mode"),
        ("Spatial audio", "Off"),
        ("Sidetone", "Low"),
        ("Auto answer", "Off"),
        ("Auto pause", "On"),
        ("Auto transparency", "On"),
        ("Multipoint", "On"),
        ("Voice prompts", "on, English (US), battery announce off"),
    ] {
        assert!(line(&text, label).contains(value), "{label}: {text}");
    }
    for label in [
        "In ear",
        "Noise cancelling level",
        "Mode",
        "Equalizer",
        "Spatial audio",
        "Sidetone",
        "Auto answer",
        "Auto pause",
        "Auto transparency",
        "Multipoint",
        "Voice prompts",
        "Firmware",
    ] {
        assert!(line(&text, label).contains("read "), "{label}: {text}");
    }
    // Lines of other brands are not shown.
    assert!(!text.contains("Listening mode"), "{text}");
    assert!(!text.contains("Speak-to-chat"), "{text}");
}

#[test]
fn qc35_ii_status() {
    let env = Env::new();
    let f = env.fixture(QC35II);
    let out = env.run(&f, &["status", "Studio Cans"]);
    let text = stdout(&out);
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(line(&text, "Noise cancelling").contains("High"), "{text}");
    assert!(
        line(&text, "Auto power off").contains("after 20 minutes"),
        "{text}"
    );
    assert!(line(&text, "Battery").contains("80%"), "{text}");
    // Turned off with its reason (docs/bose-id-audit.md), never shown as off.
    assert!(
        line(&text, "Multipoint").contains("this model has no multipoint switch"),
        "{text}"
    );
    // Features the model lacks are left out, never shown as off.
    assert!(!text.contains("Spatial audio"), "{text}");
    assert!(!text.contains("Equalizer"), "{text}");
    assert!(!text.contains("not available on"), "{text}");
}

#[test]
fn headphones_without_features_show_battery_and_firmware_only() {
    let env = Env::new();
    let f = env.fixture(QCH2);
    let out = env.run(&f, &["status", "Studio Cans"]);
    let text = stdout(&out);
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(text.contains("Firmware"), "{text}");
    assert!(!text.contains("In ear"), "{text}");
    assert!(!text.contains("not available on"), "{text}");
}

// derived-upstream: boseBudsSocket.js setSidetone (SETGET `01 0b`, payload [1, code]: high is 1)
// and the STATUS layout of _parseSidetone, c7d169b; a QuietComfort 35 II was captured taking it
// (docs/bose-id-audit.md). The confirmation is ours.
const SET_SIDETONE_HIGH: &str = "1000 out 01 0b 02 02 01 01\n1020 in 01 0b 03 02 01 01\n";

#[test]
fn set_sidetone_confirmed() {
    let env = Env::new();
    let f = env.fixture(&format!("{QC35II}{SET_SIDETONE_HIGH}"));
    let out = env.run(&f, &["set", "Studio Cans", "bose", "sidetone", "high"]);
    let text = stdout(&out);
    assert!(text.lines().any(|l| l == "Confirmed"), "{text}");
    assert_eq!(out.status.code(), Some(0));
}

#[test]
fn set_not_confirmed_exits_3() {
    let env = Env::new();
    // The device reports the old value, the fixture's (2, medium).
    let f = env.fixture(&format!(
        "{QC35II}1000 out 01 0b 02 02 01 01\n1020 in 01 0b 03 02 01 02\n"
    ));
    let out = env.run(&f, &["set", "Studio Cans", "bose", "sidetone", "high"]);
    let text = stdout(&out);
    assert!(text.contains("Not confirmed: still on Medium"), "{text}");
    assert_eq!(out.status.code(), Some(3));
}

// derived-doc: docs/bose-id-audit.md, "Off": no source shows a pair of the Ultra Earbuds accepting
// these changes. Refused with the reason, nothing sent.
#[test]
fn a_setting_not_confirmed_on_the_model_is_not_sent() {
    let env = Env::new();
    let f = env.fixture(QCUE);
    for change in [["sidetone", "high"], ["multipoint", "off"]] {
        let args = [&["set", "Pocket Buds", "bose"], change.as_slice()].concat();
        let out = env.run(&f, &args);
        assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
        assert!(
            stderr(&out)
                .contains("not confirmed on this model yet, so Device Center only shows it"),
            "{}",
            stderr(&out)
        );
    }
}

// Rule A4: with nobody to ask, two devices at once is not turned off. Were it sent, the replay would answer "not in the
// script" and not this.
#[test]
fn two_devices_at_once_is_not_turned_off_without_a_terminal() {
    let env = Env::new();
    let f = env.fixture(QCUH);
    let out = env.run(&f, &["set", "Harbour Cans", "bose", "multipoint", "off"]);
    assert_eq!(out.status.code(), Some(2), "{}", stderr(&out));
    assert!(stderr(&out).contains("needs a terminal to confirm; nothing was sent"));
}

// derived-doc: docs/bose-id-audit.md, "Turned off": refused with the reason, nothing sent.
#[test]
fn set_noise_cancelling_level_says_why_it_is_off() {
    let env = Env::new();
    let f = env.fixture(QCUE);
    let args = [
        "set",
        "Pocket Buds",
        "bose",
        "noise-cancelling",
        "--level",
        "7",
    ];
    let out = env.run(&f, &args);
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert!(
        stderr(&out).contains("the mode sets the noise cancelling level on this model"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn set_refused_feature_exits_1() {
    let env = Env::new();
    let f = env.fixture(QCH2);
    let out = env.run(&f, &["set", "Studio Cans", "bose", "spatial", "still"]);
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert!(
        stderr(&out).contains("not available on QuietComfort Headphones (2nd Gen)"),
        "{}",
        stderr(&out)
    );
}

// derived-upstream: setEq / _setCustomEq (one SETGET `01 07` per band, payload [gain, band]) and
// _parseEq (records min, max, gain, id), c7d169b. Bass boost is bass 8, mid 0, treble 0; the
// fixture's bands are 0, +2, -2, so all three are written, bass first.
const EQ_BASS_BOOST: &str = "1000 out 01 07 02 02 08 00\n\
1020 in 01 07 03 0c f8 08 08 00 f8 08 02 01 f8 08 fe 02\n\
1021 out 01 07 02 02 00 01\n\
1040 in 01 07 03 0c f8 08 08 00 f8 08 00 01 f8 08 fe 02\n\
1041 out 01 07 02 02 00 02\n\
1060 in 01 07 03 0c f8 08 08 00 f8 08 00 01 f8 08 00 02\n";

#[test]
fn eq_preset_expands_to_bands() {
    let env = Env::new();
    let f = env.fixture(&format!("{QCUE}{EQ_BASS_BOOST}"));
    let out = env.run(
        &f,
        &["set", "Pocket Buds", "bose", "eq-preset", "bass-boost"],
    );
    let text = stdout(&out);
    assert!(text.lines().any(|l| l == "Confirmed"), "{text}");
    assert_eq!(out.status.code(), Some(0));
}

#[test]
fn sony_and_galaxy_status_unchanged() {
    // The full golden outputs are pinned in cli.rs: `sony_status_output_unchanged` (Sony XM4) and
    // `galaxy_status_shows_every_reading_with_freshness` (Galaxy Buds Pro). This keeps the
    // brand-leak check on the Bose fixtures' side.
    let env = Env::new();
    let f = env.fixture(include_str!(
        "../../dc-api/tests/fixtures/xm4_init_derived.txt"
    ));
    let out = env.run(&f, &["status", "Studio Cans"]);
    let text = stdout(&out);
    assert!(text.contains("Listening mode"), "{text}");
    assert!(!text.contains("Noise cancelling level"), "{text}");
}

/// An EQ reply with more bands than the model has releases the queue but cannot be decoded: the
/// reading must settle as an invalid value at once, not stay "not read yet" until the settle limit.
#[test]
fn undecodable_reply_settles_status_promptly() {
    let env = Env::new();
    let bad = QCUE.replace(
        "01 07 03 0c f8 08 00 00 f8 08 02 01 f8 08 fe 02",
        "01 07 03 0d f8 08 00 00 f8 08 02 01 f8 08 fe 02 00",
    );
    assert_ne!(bad, QCUE);
    let f = env.fixture(&bad);
    let start = std::time::Instant::now();
    let out = env.run(&f, &["status", "Pocket Buds"]);
    let text = stdout(&out);
    assert!(
        start.elapsed() < std::time::Duration::from_secs(10),
        "{text}"
    );
    assert_eq!(out.status.code(), Some(0), "{text}");
    let eq = line(&text, "Equalizer");
    assert!(!eq.contains("not read yet"), "{text}");
    assert!(eq.contains("invalid"), "{text}");
}
