use super::*;
use crate::input::find;

fn v3_pro() -> &'static Model {
    find(0x1532, 0x00AB).unwrap()
}

/// An answer, built from the report's layout.
fn answer(status: u8, command: u16, value: u8) -> Vec<u8> {
    let mut report = report(0x1F, &question(command));
    report[STATUS] = status;
    report[VALUE] = value;
    report[CHECKSUM] = checksum(&report);
    report
}

/// Answers every exchange with the next of `answers`, and counts the questions.
fn talk(answers: &[Vec<u8>]) -> (Found, usize) {
    let mut battery = Battery::new(v3_pro());
    let mut answers = answers.iter();
    let mut questions = Vec::new();
    while let Some(next) = battery.next() {
        questions.extend(next.frame);
        battery.answer(answers.next().unwrap());
    }
    assert_eq!(answers.next(), None, "an answer nobody read");
    (battery.found().remove(0), questions.len())
}

// derived-doc: whisperers26/BatteryInfo, a79bf2d, docs/protocols/razer.md, section 4, read 2026-12-23: the two
// requests of a Basilisk V3 Pro 35K, checked there against 706 frames of the maker's app.
#[test]
fn the_questions_are_the_ones_of_the_makers_app() {
    for (command, id, sum) in [(BATTERY, 0x80, 0x85), (CHARGING, 0x84, 0x81)] {
        let mut expected = vec![0x00, 0x1F, 0, 0, 0, 0x02, 0x07, id];
        expected.resize(88, 0);
        expected.extend([sum, 0]);
        assert_eq!(report(0x1F, &question(command)), expected);
        assert_eq!(command_of(&expected), Some(command));
    }
}

// derived-doc: the same file: pairs of the raw level and the percentage the maker's app logged.
#[test]
fn levels_are_the_percentages_of_the_makers_app() {
    for (raw, shown) in [
        (217, 85),
        (220, 86),
        (222, 87),
        (225, 88),
        (227, 89),
        (230, 90),
        (233, 91),
        (240, 94),
        (253, 99),
        (255, 100),
    ] {
        assert_eq!(percent(raw), Some(shown), "{raw}");
    }
    assert_eq!(percent(0), None, "0 is not a level");
}

#[test]
fn a_level_and_whether_it_charges() {
    let (found, questions) = talk(&[
        answer(1, BATTERY, 0),
        answer(2, BATTERY, 217),
        answer(2, CHARGING, 1),
    ]);
    assert_eq!(questions, 2, "nothing is sent again while it is busy");
    assert_eq!(found.presence, Presence::On);
    assert_eq!((found.percent, found.charging), (Some(85), Some(true)));
}

#[test]
fn a_mouse_that_sleeps_is_off_and_has_no_level() {
    let (found, questions) = talk(&[answer(4, BATTERY, 0), answer(4, BATTERY, 0)]);
    assert_eq!(questions, 2);
    assert_eq!((found.presence, found.percent), (Presence::Off, None));
}

#[test]
fn a_level_stays_when_it_falls_asleep_before_the_second_question() {
    let (found, _) = talk(&[
        answer(2, BATTERY, 255),
        answer(4, CHARGING, 0),
        answer(4, CHARGING, 0),
    ]);
    assert_eq!((found.percent, found.charging), (Some(100), None));
    assert_eq!(found.presence, Presence::On);
}

#[test]
fn an_answer_to_another_question_or_with_a_wrong_checksum_is_not_taken() {
    let mut torn = answer(2, BATTERY, 217);
    torn[CHECKSUM] ^= 1;
    let mut other = answer(2, BATTERY, 217);
    other[TRANSACTION] = 0x3F;
    let (found, _) = talk(&[
        torn,
        other,
        answer(2, CHARGING, 1),
        answer(2, BATTERY, 230),
        answer(2, CHARGING, 7),
    ]);
    assert_eq!((found.percent, found.charging), (Some(90), None));
}

#[test]
fn a_command_that_changes_the_mouse_is_refused() {
    for command in [0x0700_u16, 0x0704, 0x0701, 0x0405, 0x0004] {
        assert!(Frame::new(Family::Razer, report(0x1F, &question(command))).is_err());
    }
    let mut argument = report(0x1F, &question(BATTERY));
    argument[20] = 1;
    argument[CHECKSUM] = checksum(&argument);
    assert!(Frame::new(Family::Razer, argument).is_err());
}

#[test]
fn a_mouse_that_cannot_say_whether_it_charges_is_not_asked() {
    let mut battery = Battery::new(find(0x1532, 0x00B9).unwrap());
    assert!(battery.next().is_some());
    battery.answer(&answer(2, BATTERY, 255));
    assert_eq!(battery.next(), None);
    let found = battery.found().remove(0);
    assert_eq!((found.percent, found.charging), (Some(100), None));
}
