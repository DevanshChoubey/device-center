use super::super::report::{command_of, report};
use super::super::{FIELD, NEVER_SENT, PAIRS, POWER, RECEIVERS, SAVE, SET_POWER, is_answer};
use super::*;
use crate::input::guard::{Frame, allowed};
use crate::input::{Family, is_left_unread, keys_not_known, sends_keys_too, through_helper};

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
        // The left and the right button are never changed, whatever they would get.
        "03 51 21 00 00 f0 01 f2 01",
        "03 51 21 00 00 f1 01 04 00",
        "03 51 21 00 00 f0 01 ff 01",
        // A button that none of these mice has, codes that no source has, and rapid fire.
        "03 51 21 00 00 ea 01 04 00",
        "03 51 21 00 00 f2 01 c0 01",
        "03 51 21 00 00 f2 01 04 02",
        "03 51 21 00 00 f2 00 04 00",
        "01 51 21 00 00 f2 01 04 00",
        "01 a2 00 00 00 01",
        "01 b0 00 00 00 72 65 73 65 74",
        "03 12 02",
        "03 12 05 01",
        "03 12 08",
        "03 12 13",
        "03 12 3f",
        // The height, a calibration of the surface, and one that was done: one command. The question for it has no other use.
        "03 51 35 00 00 01 01 00 1c 34 16",
        "03 51 35 ff 00 ff 00",
        "00 51 35 ff 00 ff 01",
        "03 12 06",
        "00 12 06",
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
    for command in [PAIRS, POWER, SAVE, SET_POWER, FIELD + 4] {
        assert!(NEVER_SENT.iter().all(|n| n.command != command));
    }
}

#[test]
fn only_the_receiver_that_can_carry_a_keyboard_needs_the_helper_program() {
    for m in crate::input::models().filter(|m| m.family == Family::Asus) {
        let omni = m.product == 0x1ACE;
        let needs = [sends_keys_too(m), through_helper(m), keys_not_known(m)];
        assert_eq!(needs, [omni; 3], "{}", m.name);
        let named = RECEIVERS
            .iter()
            .any(|r| (r.0, r.1) == (m.vendor, m.product));
        assert_eq!(named, omni);
    }
}

#[test]
fn only_the_numbers_that_answer_are_looked_at() {
    let looked = |product| {
        let numbers = (0..=u8::MAX).filter(move |n| !is_left_unread(model(product), *n));
        numbers.collect::<Vec<u8>>()
    };
    assert_eq!(looked(0x1ACE), [1, 3]);
    assert_eq!(looked(0x1AD0), [3]);
    // Without numbers there is one report, and any first byte is its own.
    assert_eq!(looked(0x1C0C).len(), 256);
}

#[test]
fn what_answers_a_question_is_told_from_the_rest() {
    let asked = long("03 12 07");
    for answer in ["03 12 07 00 00 50 02 14", "03 ff aa"] {
        assert!(is_answer(&asked, &long(answer)), "{answer}");
    }
    for other in [
        "02 12 07 00 00 50",
        "03 12 00 09",
        "01 12 07",
        "03 12 01 01",
    ] {
        assert!(!is_answer(&asked, &long(other)), "{other}");
    }
    assert!(!is_answer(&asked, &bytes("03 12 07 00")));
    assert!(is_answer(&long("01 a0"), &long("01 a0 00 02")));
}
