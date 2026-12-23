//! Every answer here is synthetic: built from the layout in `docs/input-id-audit.md`, not captured.

use proptest::prelude::*;

use super::*;

/// An input report that starts with `bytes`.
fn input(bytes: &[u8]) -> Vec<u8> {
    let mut report = vec![0];
    report.extend_from_slice(bytes);
    report.resize(REPORT + 1, 0);
    report
}

/// Plays `answers` to the conversation; after them it is silent. Returns what was found and how often it sent.
fn play(answers: &[Vec<u8>]) -> (Found, usize) {
    let mut talk = Battery::new(&MODELS[0]);
    let mut answers = answers.iter();
    let (mut sends, mut exchanges) = (0_usize, 0_usize);
    while let Some(next) = talk.next() {
        exchanges = exchanges.saturating_add(1);
        assert!(exchanges < 40, "it never ends");
        if let Some(frame) = next.frame {
            assert_eq!(frame.bytes(), input(&[0xD2]));
            sends = sends.saturating_add(1);
        }
        assert!(next.read);
        talk.answer(answers.next().map_or(&[], Vec::as_slice));
    }
    let found = talk.found();
    assert_eq!(found.len(), 1);
    (found[0].clone(), sends)
}

#[test]
fn a_step_is_five_percent_and_the_charging_bit_is_not_part_of_it() {
    for (byte, percent) in [(1, 0), (0x04, 15), (0x15, 100), (0x80 | 0x09, 40)] {
        let (found, sends) = play(&[input(&[0xD2, byte])]);
        assert_eq!(
            (found.presence, found.percent),
            (Presence::On, Some(percent))
        );
        assert_eq!(found.charging, None, "not seen through a receiver");
        assert_eq!(sends, 1);
    }
}

#[test]
fn an_impossible_level_is_no_level_and_never_zero() {
    for byte in [0x16, 0x7F, 0x96, 0xFF] {
        let (found, _) = play(&[input(&[0xD2, byte])]);
        assert_eq!(
            (found.presence, found.percent),
            (Presence::On, None),
            "{byte}"
        );
    }
    for byte in [0x00, 0x80] {
        let (found, _) = play(&[input(&[0xD2, byte])]);
        assert_eq!(
            (found.presence, found.percent),
            (Presence::NoAnswer, None),
            "{byte}"
        );
    }
}

#[test]
fn a_mouse_that_sleeps_is_off_and_is_asked_three_times() {
    let asleep = input(&[0x40, 0xFF, 0x31]);
    let (found, sends) = play(&[
        asleep.clone(),
        vec![],
        asleep.clone(),
        vec![],
        asleep,
        vec![],
    ]);
    assert_eq!((found.presence, found.percent), (Presence::Off, None));
    assert_eq!(sends, 3);
}

#[test]
fn the_asleep_report_can_come_before_the_answer() {
    let (found, sends) = play(&[input(&[0x40, 0xFF]), input(&[0xD2, 0x15])]);
    assert_eq!(found.percent, Some(100));
    assert_eq!(sends, 1);
}

#[test]
fn silence_is_no_answer() {
    let (found, sends) = play(&[]);
    assert_eq!((found.presence, found.percent), (Presence::NoAnswer, None));
    assert_eq!(sends, 3);
}

#[test]
fn answers_of_other_commands_are_not_taken() {
    // The echo of the cable's command, of a write, a pushed report, and a cut answer.
    let mut short = input(&[0xD2, 0x15]);
    short.truncate(3);
    for other in [
        input(&[0x92, 0x15]),
        input(&[0x69, 0x00, 0x01]),
        input(&[0x80, 0x57]),
        short,
    ] {
        let (found, _) = play(&[other.clone(), input(&[0xD2, 0x0B])]);
        assert_eq!(found.percent, Some(50), "{other:?}");
        let (found, _) = play(&[other]);
        assert_eq!(found.percent, None);
    }
}

#[test]
fn reports_that_never_stop_end_it_after_one_question() {
    let (found, sends) = play(&vec![input(&[0x61]); 40]);
    assert_eq!(found.presence, Presence::NoAnswer);
    assert_eq!(sends, 1);
}

#[test]
fn only_the_battery_question_passes_the_guard() {
    assert!(Frame::new(Family::SteelSeries, packet(BATTERY)).is_ok());
    for never in NEVER_SENT {
        let command = u8::try_from(never.command).unwrap();
        assert!(
            Frame::new(Family::SteelSeries, packet(command)).is_err(),
            "{}",
            never.name
        );
    }
    let mut argument = packet(BATTERY);
    argument[2] = 1;
    for wrong in [argument, packet(0x92), packet(BATTERY)[..3].to_vec()] {
        assert!(Frame::new(Family::SteelSeries, wrong).is_err());
    }
}

proptest! {
    #[test]
    fn any_bytes_give_no_more_than_100_percent_and_only_from_an_answer(
        answers in proptest::collection::vec(proptest::collection::vec(any::<u8>(), 0..80), 0..30),
    ) {
        let (found, sends) = play(&answers);
        prop_assert!(sends <= 3);
        prop_assert!(found.percent.is_none_or(|p| p <= 100));
        if found.percent.is_some() {
            prop_assert!(answers.iter().any(|a| a.starts_with(&[0, 0xD2])));
        }
    }

    #[test]
    fn a_level_byte_gives_a_step_or_nothing(byte in any::<u8>()) {
        let (found, _) = play(&[input(&[0xD2, byte])]);
        let step = byte & 0x7F;
        let expected = (1..=21).contains(&step).then(|| step.saturating_sub(1).saturating_mul(5));
        prop_assert_eq!(found.percent, expected);
    }
}
