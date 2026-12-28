use super::super::report::{command_of, report};
use super::super::{FIELD, LIFT, NEVER_SENT, PAIRS, POWER, SAVE, SET_LIFT, SET_POWER};
use super::*;
use crate::input::guard::{Frame, allowed};
use crate::input::{Family, sends_keys_too, through_helper};

fn long(text: &str) -> Vec<u8> {
    let mut report = bytes(text);
    let whole = if report[0] == 0 { 65 } else { 64 };
    report.resize(whole, 0);
    report
}

fn passes(text: &str) -> bool {
    Frame::new(Family::Asus, long(text)).is_ok()
}

#[test]
fn what_armoury_crate_was_seen_to_send_passes() {
    for sent in [
        "03 51 31 06 00 00",
        "03 51 31 04 00 03",
        "03 51 31 0a 00 04",
        "03 51 31 09 00 03",
        "03 51 31 02 00 0d 00 00 3d ff",
        "03 51 31 03 00 3f 00 31 ff 00",
        "03 50 03",
        "03 51 35 00 00 01 01 00 1c 34 16",
        "03 51 35 ff 00 ff 00",
        "03 51 37 00 00 03 00 1e",
        "03 51 28 00 00 01 64 35 84 e4 00 00 05",
        "01 a0",
        "03 7d 20 02",
    ] {
        assert!(passes(sent), "{sent}");
    }
}

#[test]
fn everything_else_is_refused_for_every_mouse() {
    for never in [
        // What must never be sent, and its neighbours.
        "03 12 12 02",
        "03 12 01",
        "03 50 04",
        "03 51 36 00 00 01",
        "03 51 42 00 00 01",
        "03 51 21 00 00 f2 01 04 00",
        "01 a2 00 00 00 01",
        "01 b0 00 00 00 72 65 73 65 74",
        "03 12 02",
        "03 12 05",
        "03 12 08",
        "03 12 13",
        "03 12 3f",
        // The start of a calibration, and one that was done.
        "03 51 35 01 00 ff",
        "03 51 35 01 00 05 01 00 1c 34 16",
        "03 51 35 00 00 ff 01",
        // To the keyboard, and the wrong way round.
        "02 12 07",
        "02 50 03",
        "01 12 07",
        "03 a0",
        "00 7d 20 02",
        "00 a0",
        // Values that no source has.
        "03 51 31 04 00 07",
        "03 51 31 05 00 08",
        "03 51 31 06 00 02",
        "03 51 31 07 00 01",
        "03 51 31 08 00 01",
        "03 51 31 09 00 05",
        "03 51 31 0a 00 01",
        "03 51 31 0b 00 01",
        "03 51 31 12 00 01",
        "03 51 31 00 00 48 03",
        "03 51 31 00 01 07 00",
        "03 50 02 05",
        "03 50 03 01",
        "03 51 28 04 00 00 64",
        "03 51 28 00 00 05 64",
        "03 51 28 00 00 00 65",
        "03 51 37 00 00 05 00 14",
        "03 51 37 00 00 02 01 14",
        // The numbers of the fields are ours.
        "03 31 09 00 02",
        "03 31 00 00 02",
    ] {
        assert!(!passes(never), "{never}");
    }
}

#[test]
fn a_report_of_another_length_or_with_something_behind_it_is_refused() {
    let mut right = long("03 50 03");
    assert!(allowed(Family::Asus, &right));
    right[63] = 1;
    assert!(!allowed(Family::Asus, &right));
    assert!(!allowed(Family::Asus, &bytes("03 50 03")));
    let mut longer = long("03 50 03");
    longer.push(0);
    assert!(!allowed(Family::Asus, &longer));
}

#[test]
fn no_number_is_on_both_lists() {
    for never in NEVER_SENT {
        for number in [0, 3] {
            let bytes = report(number, never.command, &[]);
            assert_eq!(command_of(&bytes), None, "{}", never.name);
        }
    }
    for command in [PAIRS, POWER, LIFT, SAVE, SET_POWER, SET_LIFT, FIELD + 4] {
        assert!(NEVER_SENT.iter().all(|n| n.command != command));
    }
}

#[test]
fn no_mouse_needs_the_helper_program() {
    for m in crate::input::models().filter(|m| m.family == Family::Asus) {
        assert!(!sends_keys_too(m) && !through_helper(m), "{}", m.name);
    }
}
