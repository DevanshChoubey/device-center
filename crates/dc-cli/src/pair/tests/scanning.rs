//! `dcx scan`.

use std::time::Duration;

use dc_api::testing::{AdapterState, Nearby, ScanEvent};
use tokio::time::Instant;

use super::*;

fn is_short_id(s: &str) -> bool {
    s.len() == 8 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

#[tokio::test(start_paused = true)]
async fn scan_lists_rows_with_hints() {
    let r = radio(
        vec![
            found(1, "Galaxy Buds Pro", AUDIO_VIDEO, false),
            found(2, "Speaker 3C", AUDIO_VIDEO, false),
            found(3, "WH-1000XM4", AUDIO_VIDEO, true),
        ],
        Vec::new(),
    );
    let m = start(r);
    let mut t = Fake::answering(&[]);
    assert_eq!(scan_for(&m, 3, false, &mut t).await, 0);
    let ids = ids(&m, 3).await;
    let id = |n: &str| ids.iter().find(|(name, _)| name == n).unwrap().1.clone();
    assert!(is_short_id(&id("Speaker 3C")));
    // mock :1109-1113 and Task 12's `RowView`: "Likely <model>" (the brand is the facts block's).
    let lines: Vec<&str> = t.out.lines().collect();
    for want in [
        format!(
            "{}  Galaxy Buds Pro  Likely Galaxy Buds Pro",
            id("Galaxy Buds Pro")
        ),
        format!("{}  Speaker 3C  Not recognised", id("Speaker 3C")),
        format!("{}  WH-1000XM4  Paired", id("WH-1000XM4")),
    ] {
        assert!(
            lines.contains(&want.as_str()),
            "missing {want:?} in {:?}",
            t.out
        );
    }
}

// Rewritten from `an_unported_model_is_tagged_as_such`, which used the Galaxy Buds2 as its example
// of a model whose controls are not ported (the mock's warn tag, :1111). Every Galaxy model has a
// session now, and no other name hint is `NotPorted`, so the Buds2 is listed with no warning.
#[tokio::test(start_paused = true)]
async fn a_galaxy_model_is_not_tagged_as_unported() {
    let m = start(radio(
        vec![found(1, "Galaxy Buds2", AUDIO_VIDEO, false)],
        Vec::new(),
    ));
    let mut t = Fake::answering(&[]);
    scan_for(&m, 3, false, &mut t).await;
    assert!(
        t.out.contains("  Galaxy Buds2  Likely Galaxy Buds2\n"),
        "{}",
        t.out
    );
    assert!(!t.out.contains("not supported yet"), "{}", t.out);
}

#[tokio::test(start_paused = true)]
async fn scan_lists_only_audio_looking_unless_all() {
    let r = radio(
        vec![
            found(1, "Speaker 3C", AUDIO_VIDEO, false),
            found(2, "Living room PC", COMPUTER, false),
        ],
        Vec::new(),
    );
    let m = start(r);
    let mut hidden = Fake::answering(&[]);
    assert_eq!(scan_for(&m, 3, false, &mut hidden).await, 0);
    assert!(hidden.out.contains("Speaker 3C"));
    assert!(!hidden.out.contains("Living room PC"), "{}", hidden.out);
    // mock :1188: other devices seen in this scan are hidden; the footnote says how many.
    assert!(
        hidden
            .out
            .contains("1 other device seen in this scan is hidden; `--all` lists them."),
        "{}",
        hidden.out
    );
    let mut all = Fake::answering(&[]);
    assert_eq!(scan_for(&m, 3, true, &mut all).await, 0);
    // mock :1112: the tag of a row that is not an audio device.
    assert!(
        all.out.contains("Living room PC  Not an audio device"),
        "{}",
        all.out
    );
    assert!(!all.out.contains("hidden"), "{}", all.out);
}

#[tokio::test(start_paused = true)]
async fn only_hidden_rows_do_not_read_as_nothing_found() {
    let m = start(radio(
        vec![found(1, "Living room PC", COMPUTER, false)],
        Vec::new(),
    ));
    let mut t = Fake::answering(&[]);
    scan_for(&m, 3, false, &mut t).await;
    assert!(!t.out.contains("No devices found"), "{}", t.out);
    assert!(
        t.out
            .contains("No audio devices found. 1 other device seen in this scan is hidden"),
        "{}",
        t.out
    );
}

#[tokio::test(start_paused = true)]
async fn an_empty_scan_says_no_devices_found() {
    // mock :1160 ("No devices found yet" and its hint), interim copy G65.
    let m = start(radio(Vec::new(), Vec::new()));
    let mut t = Fake::answering(&[]);
    assert_eq!(scan_for(&m, 3, false, &mut t).await, 0);
    assert!(
        t.out.contains(
            "No devices found. Check that the device is on and in pairing mode, and close to this computer."
        ),
        "{}",
        t.out
    );
}

#[tokio::test(start_paused = true)]
async fn scan_stops_after_the_seconds_given() {
    let m = start(radio(Vec::new(), Vec::new()));
    let begun = Instant::now();
    let mut t = Fake::answering(&[]);
    assert_eq!(scan_for(&m, 4, false, &mut t).await, 0);
    let took = begun.elapsed();
    assert!(
        took >= Duration::from_secs(4) && took < Duration::from_secs(5),
        "{took:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn ctrl_c_stops_the_scan_and_lists_what_it_saw() {
    let m = start(radio(
        vec![found(1, "Speaker 3C", AUDIO_VIDEO, false)],
        Vec::new(),
    ));
    let begun = Instant::now();
    let mut t = Fake::answering(&[]);
    assert_eq!(
        run_scan_with(&m, 30, false, &mut t, ctrl_c_in(2000)).await,
        0
    );
    assert!(begun.elapsed() < Duration::from_secs(3));
    assert!(t.out.contains("Speaker 3C"), "{}", t.out);
}

/// mock :1157-1159, adapted (G62 for a build without a backend). Each ends the scan with exit 1
/// and the reason on stderr.
#[tokio::test(start_paused = true)]
async fn adapter_notices() {
    for (state, want) in [
        (
            AdapterState::PoweredOff,
            "Bluetooth is off. Turn Bluetooth on in your system settings.",
        ),
        (
            AdapterState::NoAdapter,
            "No Bluetooth adapter found. Connect a Bluetooth adapter or check that it is enabled.",
        ),
        (
            AdapterState::ServiceUnavailable {
                error: "the Bluetooth service did not answer".to_owned(),
            },
            "The Bluetooth service of this computer is not running. Devices show up again when it is. \
             Bluetooth error: the Bluetooth service did not answer.",
        ),
        // M2: dc-transport's STUCK text (bluez_scan.rs:257, observed by reading the source). The
        // service runs; Device Center must be restarted.
        (
            AdapterState::ServiceUnavailable {
                error: "Bluetooth discovery is stuck; restart Device Center".to_owned(),
            },
            "Bluetooth discovery is stuck. Restart Device Center, then try again.",
        ),
        (
            AdapterState::NotOnThisPlatform,
            "Adding devices is not available on this system yet.",
        ),
    ] {
        let m = start(radio_with(
            vec![(0, state)],
            vec![(HOLD, ScanEvent::Stopped)],
            Vec::new(),
        ));
        let mut t = Fake::answering(&[]);
        assert_eq!(scan_for(&m, 3, false, &mut t).await, 1, "{want}");
        assert!(t.err.contains(want), "{want:?} not in {:?}", t.err);
        assert!(!t.out.contains("No devices found"), "{}", t.out);
        if want.contains("stuck") {
            assert!(!t.err.contains("not running"), "{}", t.err);
        } else if want.contains("service did not answer") {
            assert!(t.err.contains(dc_api::SERVICE_GONE), "{}", t.err);
        }
    }
}

#[tokio::test(start_paused = true)]
async fn an_adapter_fault_survives_the_scan_ending() {
    // The scan ends 2 s in, which resets the adapter to Unknown; the fault seen before it counts.
    let m = start(radio_with(
        vec![(0, AdapterState::PoweredOff)],
        vec![(2000, ScanEvent::Stopped)],
        Vec::new(),
    ));
    let mut t = Fake::answering(&[]);
    assert_eq!(scan_for(&m, 5, false, &mut t).await, 1, "{}", t.all());
    assert!(t.err.contains("Bluetooth is off."), "{}", t.all());
}

#[tokio::test(start_paused = true)]
async fn a_name_cannot_draw_over_the_list() {
    // Names come from the air (rule D5): a line break and an escape are replaced.
    let m = start(radio(
        vec![found(
            1,
            "Evil\n00000000  Fake  Paired\u{1b}[2J",
            AUDIO_VIDEO,
            false,
        )],
        Vec::new(),
    ));
    let mut t = Fake::answering(&[]);
    scan_for(&m, 3, false, &mut t).await;
    assert!(!t.out.contains('\u{1b}'), "{:?}", t.out);
    assert!(
        t.out
            .contains("Evil\u{fffd}00000000  Fake  Paired\u{fffd}[2J"),
        "{:?}",
        t.out
    );
    // The header, the one row: nothing else.
    assert_eq!(t.out.lines().count(), 2, "{:?}", t.out);
}

/// A device heard over Bluetooth LE only: no Class. The Appearance values are the Bluetooth
/// Assigned Numbers' (0x0941 earbud, 0x03C2 mouse).
fn low_energy(n: u8, name: Option<&str>, appearance: Option<u16>) -> (u64, ScanEvent) {
    let device = Nearby {
        name: name.map(str::to_owned),
        appearance,
        ..nearby(n, "", None, false)
    };
    (0, ScanEvent::Found(device))
}

// The words are the app's (mock `ADD_LE_ROWS`, approved 2027-01-01).
#[tokio::test(start_paused = true)]
async fn scan_counts_nameless_devices_and_says_what_cannot_be_paired() {
    let m = start(radio(
        vec![
            low_energy(1, Some("Buds Air"), Some(0x0941)),
            low_energy(2, Some("Travel Mouse"), Some(0x03C2)),
            low_energy(3, None, None),
            low_energy(4, None, None),
        ],
        Vec::new(),
    ));
    let mut t = Fake::answering(&[]);
    assert_eq!(scan_for(&m, 3, true, &mut t).await, 0);
    assert!(
        t.out
            .contains("  Buds Air  Low Energy only, sound cannot be paired yet\n"),
        "{}",
        t.out
    );
    assert!(
        t.out.contains("  Travel Mouse  Not an audio device\n"),
        "{}",
        t.out
    );
    assert!(t.out.contains("\n2 more without a name\n"), "{}", t.out);
    assert!(!t.out.contains("(no name)"), "{}", t.out);
}

#[tokio::test(start_paused = true)]
async fn pair_refuses_audio_heard_over_low_energy_only() {
    let m = start(radio(
        vec![low_energy(1, Some("Buds Air"), Some(0x0941))],
        Vec::new(),
    ));
    let mut t = Fake::answering(&["y"]);
    assert_eq!(pair(&m, "Buds Air", &mut t).await, 2);
    assert!(
        t.err.contains("only over Bluetooth Low Energy") && t.err.contains("Nothing was paired."),
        "{}",
        t.err
    );
    assert!(!t.out.contains("[y/N]"), "{}", t.out);
}

#[tokio::test(start_paused = true)]
async fn pairing_a_low_energy_mouse_does_not_call_it_an_audio_device() {
    let m = start(radio(
        vec![low_energy(1, Some("Travel Mouse"), Some(0x03C2))],
        Vec::new(),
    ));
    let mut t = Fake::answering(&["n"]);
    assert_eq!(pair(&m, "Travel Mouse", &mut t).await, 2);
    assert!(
        t.out
            .contains("Controls  None. Device Center has no controls for it.\n"),
        "{}",
        t.out
    );
    assert!(!t.out.contains("audio"), "{}", t.out);
}

// A dual-mode device can be heard over Low Energy before it answers the classic inquiry: `pair`
// waits for that answer instead of refusing at once.
#[tokio::test(start_paused = true)]
async fn pair_waits_for_the_classic_answer_of_a_device_heard_over_low_energy() {
    let classic = nearby(1, "Buds Air", AUDIO_VIDEO, false);
    let m = start(radio(
        vec![
            low_energy(1, Some("Buds Air"), Some(0x0941)),
            (4000, ScanEvent::Changed(classic)),
        ],
        Vec::new(),
    ));
    let mut t = Fake::answering(&["n"]);
    assert_eq!(pair(&m, "Buds Air", &mut t).await, 2);
    assert!(
        t.out.contains("Pair Buds Air with this computer? [y/N] "),
        "{}",
        t.out
    );
}
