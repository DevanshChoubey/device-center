//! A trial of the Bluetooth equalizer of a made-up Nova 5, from the old value on the disk to the report.
//!
//! derived-upstream: the frames are those of `docs/headset-id-audit.md`; the answer to `10` is the one that `loteran/Arctis-Sound-Manager` 86ab0ef
//! measured on a real 2232 (`tests/test_nova_5_probe_queries.py`). The gains are synthetic. Nobody is known to have seen `34` on a real one.

use std::path::Path;
use std::sync::Arc;

use dc_core::Timestamp;
use dc_transport::hid::RecordedHid;

use super::*;
use crate::WriteOutcome;
use crate::headsets::{HeadsetSetting, HeadsetSnapshot, Headsets};

const FIVE: &str = "dongle 1038 2232\n";
const ON: &str = "out 00 b0\nin b0 03 00 4c 03 64 64 00\n";
const OFF: &str = "out 00 b0\nin b0 02 00 00 00 00 00 00\n";

fn bands(gains: [u8; 10]) -> String {
    let one = |gain: u8| format!("7d 00 01 {gain:02x} 86 05");
    gains.map(one).join(" ")
}
const FLAT: [u8; 10] = [20; 10];
/// The lowest three 6 dB lower.
const LESS: [u8; 10] = [8, 8, 8, 20, 20, 20, 20, 20, 20, 20];

fn says(gains: [u8; 10]) -> String {
    format!("out 00 22\nin 22 {} 00 00 00\n", bands(gains))
}

fn sends(gains: [u8; 10]) -> String {
    format!("{ON}out 00 34 {}\n{ON}", bands(gains))
}

/// `000000001.07` and `0.01.022.000`, as a real one says them; another headset firmware with `last`.
fn version(last: char) -> String {
    let hex = |text: &str| {
        let all = text.bytes().map(|b| format!("{b:02x}"));
        all.collect::<Vec<_>>().join(" ")
    };
    let nothing = "00 ".repeat(12);
    format!(
        "out 00 10\nin 10 {} {nothing}{}\n",
        hex("0.01.022.000"),
        hex(&format!("000000001.0{last}"))
    )
}

/// Everything a Nova 5 is asked when it is switched on.
fn first(gains: [u8; 10]) -> String {
    let sound = format!("out 00 20\nin 20 {} 04 00 01\n", bands(FLAT));
    format!(
        "{FIVE}{ON}{sound}out 00 a0\nin a0 1e 04 00 00\n{}",
        says(gains)
    )
}

/// What a trial sends and hears until the person is asked.
fn asked() -> String {
    format!(
        "{ON}{}{}{}{}",
        version('7'),
        says(FLAT),
        sends(LESS),
        says(LESS)
    )
}

/// What a put back asks and sends.
fn put_back() -> String {
    format!(
        "{ON}{}{}{}{}",
        version('7'),
        says(LESS),
        sends(FLAT),
        says(FLAT)
    )
}

struct Rig {
    headsets: Headsets,
    recorded: RecordedHid,
    clock: Clock,
}

impl Rig {
    fn new(recording: &str, dir: &Path) -> Self {
        let recorded = RecordedHid::parse(recording).unwrap();
        let clock = Clock::fixed(Timestamp::from_millis(1_000_000));
        let bus = Box::new(recorded.clone());
        let headsets = Headsets::on(bus, [7; 32], clock.clone(), Arc::new(|| {})).unwrap();
        headsets.listed().wait().unwrap();
        headsets.keep_trials_in(dir);
        headsets.listed().wait().unwrap();
        Self {
            headsets,
            recorded,
            clock,
        }
    }

    fn one(&self) -> HeadsetSnapshot {
        self.headsets.snapshots().remove(0)
    }

    fn then(&self, recording: &str) {
        let more = format!("{FIVE}{recording}");
        self.recorded.then(&more).unwrap();
    }

    fn step(&self, recording: &str, step: HeadsetTry) -> Result<(), ApiError> {
        self.then(recording);
        let end = self.headsets.try_it(step).wait();
        assert!(self.recorded.finished(), "everything was asked and sent");
        end
    }

    fn start(&self, recording: &str) -> Result<(), ApiError> {
        self.step(recording, HeadsetTry::Start(self.one().peripheral.id))
    }

    fn stage(&self) -> TrialStage {
        self.headsets.trial().unwrap().stage
    }

    /// The gains for Bluetooth that the page shows, in half decibels.
    fn shown(&self) -> Vec<u8> {
        let extras = self.one().extras.into_iter();
        let of = extras.filter(|e| is_tried(e.offer.what));
        of.map(|e| *e.reading.value().unwrap().shown()).collect()
    }
}

fn on_disk(dir: &Path) -> String {
    std::fs::read_to_string(dir.join(FILE)).unwrap()
}

#[test]
fn a_yes_opens_it_for_this_firmware_and_the_bands_can_be_changed() {
    let dir = tempfile::tempdir().unwrap();
    let rig = Rig::new(&first(FLAT), dir.path());
    assert_eq!(rig.one().trial, HeadsetTrial::Can);
    rig.start(&asked()).unwrap();
    let view = rig.headsets.trial().unwrap();
    assert!(matches!(view.stage, TrialStage::Asking { .. }), "{view:?}");
    assert_eq!(view.old, "all ten bands at 0 dB");
    assert_eq!(view.value, "-6, -6, -6, 0, 0, 0, 0, 0, 0, 0 dB");
    assert!(
        on_disk(dir.path()).contains("\"running\":{"),
        "the old value is kept"
    );
    assert_eq!(rig.shown(), LESS, "the page shows what it has now");
    // Nobody else changes it meanwhile.
    let band = |v| HeadsetSetting::Extra(Extra::BluetoothBand(4), v);
    let id = rig.one().peripheral.id;
    assert_eq!(
        rig.headsets.set(&id, band(22)).wait(),
        Err(ApiError::WritePending)
    );

    rig.step("", HeadsetTry::Answer(true)).unwrap();
    assert_eq!(rig.stage(), TrialStage::Kept);
    let report = rig.headsets.trial().unwrap().report.unwrap();
    for part in [
        "It works.",
        "Arctis Nova 5",
        "headset 1.7, dongle 0.1.22.0",
        "Before: all ten bands at 0 dB",
        "Put back: no, it was kept",
    ] {
        assert!(report.contains(part), "{part}: {report}");
    }
    let HeadsetTrial::Opened(opened) = rig.one().trial else {
        panic!("it is open");
    };
    assert!(rig.one().extras.iter().all(|e| e.only_shown.is_none()));

    let mut more = LESS;
    more[4] = 22;
    let recording = format!(
        "{ON}{}out 00 34 {}\n{ON}{}",
        says(LESS),
        bands(more),
        says(more)
    );
    rig.then(&recording);
    assert_eq!(
        rig.headsets.set(&id, band(22)).wait(),
        Ok(WriteOutcome::Confirmed)
    );
    assert!(rig.recorded.finished());

    rig.step("", HeadsetTry::Close(opened)).unwrap();
    assert_eq!(rig.one().trial, HeadsetTrial::Can);
    let refused = rig.headsets.set(&id, band(20)).wait();
    assert!(
        matches!(refused, Err(ApiError::Refused { .. })),
        "{refused:?}"
    );
}

#[test]
fn a_no_and_a_late_answer_put_the_old_value_back() {
    let dir = tempfile::tempdir().unwrap();
    let rig = Rig::new(&first(FLAT), dir.path());
    rig.start(&asked()).unwrap();
    rig.step(&put_back(), HeadsetTry::Answer(false)).unwrap();
    assert_eq!(rig.stage(), TrialStage::Back(Because::No));
    assert_eq!(rig.shown(), FLAT);
    assert!(on_disk(dir.path()).contains("\"running\":null"));

    // The worker hears of the time that is over by itself.
    rig.headsets.limit_trials(Duration::from_millis(50));
    rig.then(&format!("{}{}", asked(), put_back()));
    let start = HeadsetTry::Start(rig.one().peripheral.id);
    rig.headsets.try_it(start).wait().unwrap();
    let end = Instant::now().checked_add(Duration::from_secs(20)).unwrap();
    while rig.stage() != TrialStage::Back(Because::Late) && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(rig.stage(), TrialStage::Back(Because::Late));
    assert_eq!(rig.one().trial, HeadsetTrial::Can);
}

#[test]
fn one_that_did_not_take_it_is_asked_and_has_its_old_value() {
    let dir = tempfile::tempdir().unwrap();
    let rig = Rig::new(&first(FLAT), dir.path());
    let again = format!("{ON}{}{}", version('7'), says(FLAT));
    let recording = format!(
        "{ON}{}{}{}{}{again}",
        version('7'),
        says(FLAT),
        sends(LESS),
        says(FLAT)
    );
    rig.start(&recording).unwrap();
    assert_eq!(rig.stage(), TrialStage::Back(Because::NotTaken));
}

#[test]
fn nothing_goes_out_when_nothing_can_go_down_or_the_old_value_is_not_known() {
    let dir = tempfile::tempdir().unwrap();
    let mut low = FLAT;
    low[..3].fill(0);
    let rig = Rig::new(&first(low), dir.path());
    let refused = rig.start(&format!("{ON}{}{}", version('7'), says(low)));
    assert!(
        matches!(refused, Err(ApiError::Refused { reason }) if reason.contains("-10 dB already")),
        "{refused:?}"
    );
    // No answer about its firmware: nobody could tell later whether a yes still counts.
    let refused = rig.start(&format!("{ON}out 00 10\n"));
    assert!(
        matches!(refused, Err(ApiError::Refused { .. })),
        "{refused:?}"
    );
    assert!(rig.headsets.trial().is_none());
    assert!(!dir.path().join(FILE).exists());
}

#[test]
fn a_headset_that_goes_off_gets_its_old_value_at_the_next_start() {
    let dir = tempfile::tempdir().unwrap();
    let rig = Rig::new(&first(FLAT), dir.path());
    rig.start(&asked()).unwrap();
    rig.step(OFF, HeadsetTry::Answer(false)).unwrap();
    assert_eq!(rig.stage(), TrialStage::Stuck(StuckBy::Away));
    let refused = rig.start("");
    assert!(refused.is_err(), "one trial at a time: {refused:?}");
    drop(rig.headsets);

    let rig = Rig::new(&first(LESS), dir.path());
    assert_eq!(rig.stage(), TrialStage::Unfinished);
    rig.step(&put_back(), HeadsetTry::PutBack).unwrap();
    assert_eq!(rig.stage(), TrialStage::Back(Because::CutOff));
    assert_eq!(rig.shown(), FLAT);
}

#[test]
fn the_end_of_device_center_is_a_no() {
    let dir = tempfile::tempdir().unwrap();
    let rig = Rig::new(&first(FLAT), dir.path());
    rig.start(&asked()).unwrap();
    rig.then(&put_back());
    drop(rig.headsets);
    assert!(rig.recorded.finished(), "the old value went back");
    assert!(on_disk(dir.path()).contains("\"running\":null"));
}

#[test]
fn another_firmware_closes_it_again() {
    let dir = tempfile::tempdir().unwrap();
    let rig = Rig::new(&first(FLAT), dir.path());
    rig.start(&asked()).unwrap();
    rig.step("", HeadsetTry::Answer(true)).unwrap();
    drop(rig.headsets);
    for (last, open) in [('7', true), ('8', false)] {
        // Its firmware is asked for once more than before: only because something may be open.
        let started = format!("{}{ON}{}", first(LESS), version(last));
        let rig = Rig::new(&started, dir.path());
        assert!(rig.recorded.finished(), "{last}");
        let is = matches!(rig.one().trial, HeadsetTrial::Opened(_));
        assert_eq!(is, open, "{last}");
        rig.clock.advance(60_000);
    }
}
