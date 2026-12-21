//! `dcx pair`: how it ends.

use dc_api::testing::{PairError, Uuid128};
use dc_api::{PairDone, Recognition, Support};
use dc_core::{Brand, DeviceId};

use super::super::run::{model_lines, paired_lines};
use super::*;

fn done(connected: bool, listed: bool) -> PairDone {
    PairDone {
        device: DeviceId::from_bytes([1; 16]),
        listed,
        connected,
        recognised: Recognition::Checking,
    }
}

#[tokio::test(start_paused = true)]
async fn model_check_recognised() {
    // mock :1169; the Galaxy Buds Pro matches by its MEP and SPP UUIDs (BudsLink c7d169b).
    let m = start(buds_radio(bond(galaxy_uuids(), Some(3000))));
    let mut t = Fake::answering(&["y"]);
    assert_eq!(pair(&m, "Galaxy Buds Pro", &mut t).await, 0, "{}", t.out);
    let checking = t.out.find("Checking the model…").expect("checking line");
    let recognised = t
        .out
        .find("Recognised as Samsung Galaxy Buds Pro")
        .expect("recognised line");
    assert!(checking < recognised, "{}", t.out);
    assert!(
        t.out.contains("Controls are untested on hardware."),
        "{}",
        t.out
    );
}

#[tokio::test(start_paused = true)]
async fn model_check_cli_only() {
    // Task 12 copy table, `CliOnly` success (G52, ruling 16). The Sony v2 UUID is derived-upstream
    // (sonyDevice.js SonyUUIDv2, c7d169b); the modalias prefix is deviceConfigs/WH-1000XM5.js.
    let v2 = Uuid128::parse("956c7b26-d49a-4ba8-b03f-b17d393cb6e2").unwrap();
    let steps = vec![
        (0, PairStep::Uuids(vec![v2])),
        (0, PairStep::Bond),
        (0, PairStep::Trust(true)),
        (0, PairStep::Connect(Some(0))),
        (0, PairStep::ServicesResolved),
        (
            2000,
            PairStep::Modalias("bluetooth:v054Cp0DF0d0C00".to_owned()),
        ),
    ];
    let m = start(radio(
        vec![found(1, "WH-1000XM5", AUDIO_VIDEO, false)],
        vec![(addr(1), steps)],
    ));
    let mut t = Fake::answering(&["y"]);
    assert_eq!(pair(&m, "WH-1000XM5", &mut t).await, 0, "{}", t.out);
    assert!(
        t.out.contains("Recognised as Sony WH-1000XM5\n"),
        "{}",
        t.out
    );
    assert!(
        t.out.contains(
            "Matched by the model information it reported. Its settings are in the dcx command-line tool for now."
        ),
        "{}",
        t.out
    );
}

#[tokio::test(start_paused = true)]
async fn model_check_no_match() {
    // mock :1175.
    let m = start(radio(
        vec![found(1, "Speaker 3C", AUDIO_VIDEO, false)],
        vec![(addr(1), bond(Vec::new(), Some(3000)))],
    ));
    let mut t = Fake::answering(&["y"]);
    assert_eq!(pair(&m, "Speaker 3C", &mut t).await, 0, "{}", t.out);
    assert!(t.out.contains("Checking the model…"), "{}", t.out);
    assert!(
        t.out
            .contains("Paired. Speaker 3C matches no model Device Center supports."),
        "{}",
        t.out
    );
}

#[tokio::test(start_paused = true)]
async fn model_check_not_reported_after_15_s() {
    // mock :1179, ruling 12: 15 s from the end of pairing.
    let m = start(radio(
        vec![found(1, "Speaker 3C", AUDIO_VIDEO, false)],
        vec![(addr(1), bond(Vec::new(), None))],
    ));
    let mut t = Fake::answering(&["y"]);
    let begun = Instant::now();
    assert_eq!(pair(&m, "Speaker 3C", &mut t).await, 0, "{}", t.out);
    assert!(
        t.out
            .contains("Paired. Speaker 3C did not report its model."),
        "{}",
        t.out
    );
    // 2 s to settle the search, then 15 s of checking.
    let took = begun.elapsed();
    assert!(
        took >= Duration::from_secs(15) && took < Duration::from_secs(20),
        "{took:?}"
    );
}

// derived-doc: docs/superpowers/plans/2026-11-30-brand-nothing.md Task 1 and call 9: the label is
// "Nothing", 2026-11-30.
#[test]
fn nothing_brand_label() {
    assert_eq!(super::super::brand_label(Brand::Nothing), "Nothing");
}

// derived-doc: docs/superpowers/plans/2026-11-30-brand-soundcore.md "Owner rulings" 3: the label
// is "Soundcore", the product brand upstream uses, 2026-11-30.
#[test]
fn soundcore_brand_label() {
    assert_eq!(super::super::brand_label(Brand::Soundcore), "Soundcore");
}

#[test]
fn recognised_lines_by_support() {
    // Ruling 6 (G51): a recognised model with no controls. mock :1169 and the copy table for the rest.
    let model = |support| Recognition::Model {
        name: "Galaxy Buds2",
        brand: Brand::Samsung,
        support,
    };
    assert_eq!(
        model_lines(model(Support::NotPorted), "x"),
        [
            "Recognised as Samsung Galaxy Buds2",
            "Controls for this model are not supported yet."
        ]
    );
    assert_eq!(
        model_lines(model(Support::InApp), "x"),
        [
            "Recognised as Samsung Galaxy Buds2",
            "Matched by the model information it reported. Controls are untested on hardware."
        ]
    );
}

#[test]
fn a_pairing_that_did_not_connect_or_list_says_so() {
    // Task 12 ruling (progress.md): "Not connected yet. Connect it from its page in the sidebar."
    // (the CLI has no sidebar); G64 for not listed.
    let lines = paired_lines(&done(false, false), "Galaxy Buds Pro");
    assert_eq!(
        lines[0],
        "Paired with this computer. Galaxy Buds Pro is now paired."
    );
    assert_eq!(
        lines[1],
        "Not connected yet. Connect it from your system's Bluetooth settings."
    );
    assert_eq!(
        lines[2],
        "Not listed yet. It appears in `dcx list` when Bluetooth reports it."
    );
    assert_eq!(paired_lines(&done(true, true), "x").len(), 1);
}

/// N1: dc-api ends `Done(Ok{connected:false})` when the link fails after the bond; `dcx pair`
/// must say so (exit 0, the pairing is real) and not claim a connection.
#[tokio::test(start_paused = true)]
async fn bond_then_connect_failure_says_not_connected() {
    let m = start(buds_radio(vec![
        (0, PairStep::Bond),
        (0, PairStep::Fail(PairError::Rejected)),
    ]));
    let mut t = Fake::answering(&["y"]);
    let begun = Instant::now();
    assert_eq!(pair(&m, "Galaxy Buds Pro", &mut t).await, 0, "{}", t.all());
    // I1 (delta review 5/13): never connected, so no model was reported and none is awaited.
    assert!(
        begun.elapsed() < Duration::from_secs(5),
        "waited {:?} for a model",
        begun.elapsed()
    );
    assert!(!t.out.contains("Checking the model"), "{}", t.out);
    assert!(!t.out.contains("did not report its model"), "{}", t.out);
    assert!(!t.out.contains("Recognised as"), "{}", t.out);
    assert!(!t.out.contains("matches no model"), "{}", t.out);
    assert!(t.out.contains("Paired with this computer."), "{}", t.out);
    assert!(
        t.out
            .contains("Not connected yet. Connect it from your system's Bluetooth settings."),
        "{}",
        t.out
    );
    assert!(!t.out.contains("Not listed yet"), "{}", t.out);
}

#[tokio::test(start_paused = true)]
async fn timeout_message() {
    // mock :1183; dc-api ends the attempt at 60 s (PAIR_TIMEOUT).
    let m = start(buds_radio(vec![(100_000_000, PairStep::Bond)]));
    let mut t = Fake::answering(&["y"]);
    assert_eq!(pair(&m, "Galaxy Buds Pro", &mut t).await, 1, "{}", t.all());
    assert!(
        t.err.contains(
            "Pairing timed out. Galaxy Buds Pro did not finish pairing within 60 seconds. Nothing was paired."
        ),
        "{}",
        t.err
    );
}

/// Each failure the transport can report, with the sentence and exit code it gets. mock
/// :1184-1185 for the first two; G63 for the rest (interim); L1: the same fact exits the same.
#[tokio::test(start_paused = true)]
async fn failure_sentences_and_exit_codes() {
    let cases = [
        (
            PairError::NotReached,
            "Could not reach Galaxy Buds Pro. It may be switched off, out of range or not in pairing mode. Device Center cannot tell which. Nothing was paired.",
            1,
        ),
        (
            PairError::Rejected,
            "Pairing was rejected. Galaxy Buds Pro refused the pairing, or did not accept the code it was given. Nothing was paired.",
            1,
        ),
        (
            PairError::Busy,
            "Another pairing is in progress. Nothing was paired.",
            1,
        ),
        (
            PairError::AlreadyPaired,
            "Galaxy Buds Pro is already paired with this computer. `dcx list` shows it.",
            2,
        ),
        (
            PairError::Transport("the Bluetooth service did not answer".to_owned()),
            "Bluetooth error: the Bluetooth service did not answer. Nothing was paired.",
            1,
        ),
        (
            PairError::NotOnThisPlatform,
            "Adding devices is not available on this system yet.",
            1,
        ),
    ];
    for (error, want, code) in cases {
        let m = start(buds_radio(vec![(0, PairStep::Fail(error.clone()))]));
        let mut t = Fake::answering(&["y"]);
        assert_eq!(pair(&m, "Galaxy Buds Pro", &mut t).await, code, "{error:?}");
        assert!(t.err.contains(want), "{error:?}: {:?}", t.err);
    }
}

/// Rule D7: the typed code and the passkey are never logged. `dcx pair` has no logging at all; this
/// keeps it that way.
#[test]
fn the_pair_modules_log_nothing() {
    for source in [include_str!("../../pair.rs"), include_str!("../run.rs")] {
        for forbidden in ["tracing", "log::", "dbg!", "eprintln!", "println!"] {
            assert!(
                !source.contains(forbidden),
                "{forbidden} in the pair modules"
            );
        }
    }
}
