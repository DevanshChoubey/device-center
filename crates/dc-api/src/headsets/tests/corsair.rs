//! The Virtuoso XT, which takes a change only in a short visit in Corsair's special mode.
//!
//! derived-upstream: the frames of Sapd/HeadsetControl 17fc34f, `corsair_virtuoso_xt.hpp` L24-L58 and L142-L265. The values are made up.

use super::super::SpecialMode;
use super::*;

const XT: &str = "dongle 1b1c 0a64\n";
const ON: &str = "out 02 09 02 0f\nin 01 01 02 00 8f 02\nout 02 09 02 10\nin 01 01 02 00 02 00\n";

/// Asked for one number until it is said twice.
fn says(number: u8, value: u32) -> String {
    let [a, b, c, d] = value.to_le_bytes();
    format!("out 02 09 02 {number:02x}\nin 01 01 02 00 {a:02x} {b:02x} {c:02x} {d:02x}\n").repeat(2)
}

/// Sets a number; `status` 9 is a refusal.
fn sets(number: u8, value: u32, status: u8) -> String {
    // Without the zeros at the end, as a recording has it.
    let bytes = value.to_le_bytes().map(|b| format!(" {b:02x}")).concat();
    let bytes = format!(" 00{bytes}");
    let bytes = bytes.trim_end_matches(" 00");
    format!("out 02 09 01 {number:02x}{bytes}\nin 01 01 01 {status:02x}\n")
}

/// Its settings: sidetone 30, 15 minutes, all the light.
fn settings() -> String {
    [
        says(0x46, 1),
        says(0x47, 300),
        says(0x0D, 1),
        says(0x0E, 900_000),
        says(0x02, 1000),
    ]
    .concat()
}

fn dim(after: &str) -> String {
    let before = [says(3, 1), says(2, 1000), sets(3, 2, 0)].concat();
    format!("{XT}{before}{after}")
}

const DIM: HeadsetSetting = HeadsetSetting::Extra(Extra::LightLevel, 60);

/// A headset that was read, with a folder for the note.
fn rig(dir: &std::path::Path, more: &str) -> Rig {
    let rig = Rig::new(&format!("{XT}{ON}{}", settings()));
    rig.recorded.then(&format!("{XT}{more}{ON}")).unwrap();
    rig.headsets.keep_trials_in(dir);
    rig.headsets.listed().wait().unwrap();
    rig
}

fn light(s: &HeadsetSnapshot) -> Option<u8> {
    let all = s.extras.iter();
    let light = all.clone().find(|e| e.offer.what == Extra::LightLevel);
    light.and_then(|e| e.reading.value().map(|v| *v.shown()))
}

#[test]
fn it_is_read_in_its_own_mode_once_and_changed_in_a_visit() {
    let dir = tempfile::tempdir().unwrap();
    let rig = rig(dir.path(), "");
    let s = rig.one();
    assert_eq!(s.sidetone, read(WriteState::Confirmed(30), 0));
    assert_eq!(s.power_off, read(WriteState::Confirmed(15), 0));
    assert_eq!((light(&s), s.special), (Some(100), SpecialMode::Before));
    assert_eq!(s.asked, Asked::SettingsOnce);
    // Mode 2, the change, mode 1, the mode, and the value again.
    let after = [sets(2, 600, 0), sets(3, 1, 0), says(3, 1), says(2, 600)].concat();
    assert_eq!(rig.set(&dim(&after), DIM), Ok(WriteOutcome::Confirmed));
    assert_eq!(light(&rig.one()), Some(60));
    let visit = [
        says(3, 1),
        says(0x46, 1),
        sets(3, 2, 0),
        sets(0x46, 0, 0),
        sets(3, 1, 0),
        says(3, 1),
        says(0x46, 0),
    ];
    let off = rig.set(
        &format!("{XT}{}", visit.concat()),
        HeadsetSetting::Sidetone(0),
    );
    assert_eq!(off, Ok(WriteOutcome::Confirmed));
    assert!(rig.recorded.finished(), "nothing else was asked or sent");
}

#[test]
fn a_change_that_is_refused_or_lost_on_the_way_back_does_not_count() {
    let dir = tempfile::tempdir().unwrap();
    let rig = rig(dir.path(), "");
    for change in [sets(2, 600, 9), sets(2, 600, 0)] {
        let after = [change, sets(3, 1, 0), says(3, 1), says(2, 1000)].concat();
        assert_eq!(rig.set(&dim(&after), DIM), Ok(WriteOutcome::NotConfirmed));
        assert_eq!(light(&rig.one()), Some(100));
        assert_eq!(rig.one().special, SpecialMode::Before);
        assert!(rig.recorded.finished());
    }
}

#[test]
fn nothing_is_sent_while_another_program_has_it_or_without_a_note() {
    let dir = tempfile::tempdir().unwrap();
    let there = rig(dir.path(), "");
    let taken = there.set(&format!("{XT}{}", says(3, 2)), DIM);
    assert!(matches!(taken, Err(ApiError::Refused { .. })), "{taken:?}");
    assert_eq!(there.one().special, SpecialMode::AnotherProgram);
    assert!(there.recorded.finished());
    // Without a folder.
    let without = Rig::new(&format!("{XT}{ON}{}", settings()));
    let end = without.set(XT, DIM);
    assert!(matches!(end, Err(ApiError::Refused { .. })), "{end:?}");
    assert_eq!(without.one().special, SpecialMode::NoNote);
    assert!(without.recorded.finished());
}

#[test]
fn a_headset_that_stays_there_is_said_so_and_brought_back_before_anything_else() {
    let dir = tempfile::tempdir().unwrap();
    let stuck = {
        let rig = rig(dir.path(), "");
        // It says nothing to the way back, three times, and says 2 when it is asked.
        let back = format!("{}{}", sets(3, 1, 9), says(3, 2)).repeat(3);
        let end = rig.set(&dim(&format!("{}{back}", sets(2, 600, 0))), DIM);
        assert_eq!(end, Ok(WriteOutcome::NotConfirmed));
        let s = rig.one();
        assert_eq!(s.special, SpecialMode::Owed);
        assert!(!s.special.takes_a_change());
        assert!(rig.recorded.finished());
        // Another change first tries the way back; nothing else is sent.
        let tried = format!("{XT}{}{back}", says(3, 2));
        let end = rig.set(&tried, HeadsetSetting::Sidetone(5));
        assert!(matches!(end, Err(ApiError::Refused { .. })), "{end:?}");
        assert!(rig.recorded.finished());
        // While Device Center ends it is tried once more.
        rig.recorded.then(&tried).unwrap();
        rig.recorded.clone()
    };
    assert!(stuck.finished());
    // The next start: the way back goes out before the battery is asked for.
    let owed = [says(3, 2), sets(3, 1, 0), says(3, 1)].concat();
    let rig = rig(dir.path(), &owed);
    assert_eq!(rig.one().special, SpecialMode::Back);
    assert!(rig.one().special.takes_a_change());
    assert!(rig.recorded.finished());
    // The note is gone: only the battery is asked for.
    rig.again(&format!("{XT}{ON}"));
    assert!(rig.recorded.finished());
}

#[test]
fn a_computer_that_just_woke_up_makes_no_visit_and_the_page_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let rig = rig(dir.path(), "");
    // An hour of the day went by, and no time for this program.
    rig.clock.advance(3_600_000);
    let end = rig.set(XT, DIM);
    assert!(
        matches!(end, Err(ApiError::Refused { reason }) if reason.contains("woken up")),
        "{end:?}"
    );
    assert_eq!(rig.one().special, SpecialMode::JustWoke);
    assert!(rig.recorded.finished(), "nothing was sent");
}
