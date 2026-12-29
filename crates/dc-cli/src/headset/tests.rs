//! derived-upstream: the frames are those of `crates/dc-cli/tests/headset.rs`, with their sources there.

#![allow(clippy::unwrap_used, reason = "test helpers outside #[test] functions")]

use std::sync::Arc;

use dc_core::{Clock, Timestamp};

use super::*;

const NAME: &str = "SteelSeries Arctis Nova 7 Gen 2";
const ON: &str = "out 00 b0\nin b0 03 50 03 64 3c\n";
const SIDETONE_ONE: &str = "out 00 20\nin 20 07 01 00\n";

/// Ten bands, the first with this gain.
fn bands(first: &str) -> String {
    let one = |low: &str, high: &str| format!(" {low} {high} 01 00 86 05");
    let rest = [
        ("40", "00"),
        ("7d", "00"),
        ("fa", "00"),
        ("f4", "01"),
        ("e8", "03"),
        ("d0", "07"),
        ("a0", "0f"),
        ("40", "1f"),
        ("80", "3e"),
    ];
    let rest: String = rest.iter().map(|(low, high)| one(low, high)).collect();
    format!("20 00 01 {first} 86 05{rest}")
}

fn asked(first: &str) -> String {
    format!("out 00 32 00\nin 32 00 {} 00 00\n", bands(first))
}

/// Sends 1.5 dB for the first band, or the old one.
fn told(first: &str) -> String {
    let bands = bands(first);
    format!("out 00 a7 00 01 43 75 73 74 6f 6d\nout 00 33 00 {bands}\nout 00 27\n{ON}")
}

fn headsets(more: &str) -> Headsets {
    let start = format!(
        "dongle 1038 227e\n{ON}{SIDETONE_ONE}out 00 a0\nin a0 1e 03 00\n{}out 00 32 01\nout 00 32 02\n",
        asked("00")
    );
    let headsets = Headsets::replay(
        &(start + more),
        [0; 32],
        Clock::fixed(Timestamp::from_millis(0)),
        Arc::new(|| {}),
    )
    .unwrap();
    headsets.listed().wait().unwrap();
    headsets
}

/// A band that the headset confirms, and that is stored ten seconds later.
fn confirmed_band() -> String {
    format!("{ON}{}{}{}", asked("00"), told("0f"), asked("0f"))
}

const EARLIER: &str = "An earlier change may be lost when the headset is switched off.";

#[test]
fn a_failed_change_says_that_an_earlier_one_may_be_lost_only_when_one_waited() {
    let failed = format!("{ON}out 00 39 03\n{ON}{SIDETONE_ONE}");
    let sidetone = HeadsetSetting::Sidetone(3);
    for (waits, recording) in [(true, confirmed_band() + &failed), (false, failed.clone())] {
        let headsets = headsets(&recording);
        let id = find(&headsets, NAME).unwrap().peripheral.id;
        if waits {
            let band = HeadsetSetting::Extra(Extra::Band(0), 135);
            assert_eq!(headsets.set(&id, band).wait(), Ok(WriteOutcome::Confirmed));
        }
        assert_eq!(
            headsets.set(&id, sidetone).wait(),
            Ok(WriteOutcome::NotConfirmed)
        );
        let text = not_confirmed(&find(&headsets, NAME).unwrap(), sidetone);
        assert!(text.starts_with("Not confirmed by the headset. Its sidetone: 1 of 3"));
        assert_eq!(text.ends_with(EARLIER), waits, "{text}");
        assert_eq!(text.contains("earlier"), waits, "{text}");
    }
}

#[test]
fn a_change_that_moved_more_says_it_too() {
    let moved = asked("0a").replace("40 00 01 00", "40 00 01 0a");
    let change = |now: &str| {
        let recording = [
            ON,
            &asked(now),
            &told("0a"),
            &moved,
            &told(now),
            &asked(now),
        ];
        recording.concat()
    };
    let band = HeadsetChange::Band {
        band: 1,
        decibels: "1".to_owned(),
    };
    let said = "The headset changed more than was asked. The old equalizer was put back.";
    let first = headsets(&change("00"));
    let failure = set(&first, NAME, &band, false).unwrap_err();
    assert_eq!(failure.message, said);
    let second = headsets(&(confirmed_band() + &change("0f")));
    let id = find(&second, NAME).unwrap().peripheral.id;
    let earlier = HeadsetSetting::Extra(Extra::Band(0), 135);
    assert_eq!(second.set(&id, earlier).wait(), Ok(WriteOutcome::Confirmed));
    let failure = set(&second, NAME, &band, false).unwrap_err();
    assert_eq!(failure.message, format!("{said} {EARLIER}"));
}
