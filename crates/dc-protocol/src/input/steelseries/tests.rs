//! Every answer here is synthetic: built from the layout in `docs/input-id-audit.md`, not captured.

use proptest::prelude::*;

use super::*;
use crate::input::ReportKind;

/// An input report that starts with `bytes`.
fn input(bytes: &[u8]) -> Vec<u8> {
    let mut report = vec![0];
    report.extend_from_slice(bytes);
    report.resize(REPORT + 1, 0);
    report
}

/// The model with this product id.
fn known(product: u16) -> &'static Model {
    MODELS.iter().find(|m| m.product == product).unwrap()
}

/// Plays `answers` to the conversation with `product`; after them it is silent. Returns what was found and the
/// first bytes of what it sent.
fn play_with(product: u16, answers: &[Vec<u8>]) -> (Found, Vec<Vec<u8>>) {
    let mut talk = Battery::new(known(product));
    let mut answers = answers.iter();
    let (mut sent, mut exchanges) = (Vec::new(), 0_usize);
    while let Some(next) = talk.next() {
        exchanges = exchanges.saturating_add(1);
        assert!(exchanges < 40, "it never ends");
        if let Some(frame) = next.frame {
            assert_eq!(frame.bytes().len(), REPORT + 1);
            sent.push(frame.bytes()[1..3].to_vec());
        }
        assert!(next.read);
        talk.answer(answers.next().map_or(&[], Vec::as_slice));
    }
    let found = talk.found();
    assert_eq!(found.len(), 1);
    (found[0].clone(), sent)
}

/// The same with an Aerox 3 Wireless by its receiver, which is only ever asked `D2`.
fn play(answers: &[Vec<u8>]) -> (Found, usize) {
    let (found, sent) = play_with(0x1838, answers);
    assert!(sent.iter().all(|s| s == &[0xD2, 0]));
    (found, sent.len())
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

/// The question of a command, as a mouse or a keyboard is asked.
fn asked(command: u8) -> Vec<u8> {
    question(known(0x1838).channel, command)
}

#[test]
fn only_what_is_listed_passes_the_guard() {
    let passes = |bytes: Vec<u8>| Frame::new(Family::SteelSeries, bytes).is_ok();
    let general = SENT.iter().filter(|s| !analog::is_own(s.command));
    for sent in general.filter(|s| s.purpose == Purpose::Ask) {
        let command = u8::try_from(sent.command).unwrap();
        assert!(passes(asked(command)), "{}", sent.name);
        let mut argument = asked(command);
        argument[3] = 1;
        assert!(!passes(argument), "{}", sent.name);
        assert!(!passes(asked(command)[..3].to_vec()), "{}", sent.name);
    }
    for never in NEVER_SENT {
        let command = u8::try_from(never.command);
        let bytes = command.map_or_else(|_| never.command.to_be_bytes().to_vec(), |c| vec![c]);
        assert!(!passes(packet(&bytes)), "{}", never.name);
    }
    // A stored picture, in the length of an Apex Pro TKL.
    let mut picture = packet(&[0x38, 0x83, 0]);
    picture.resize(645, 0);
    assert!(!passes(picture));
    assert!(NEVER_SENT.iter().any(|n| n.command == 0x3883));
    for code in 0..=u8::MAX {
        assert_eq!(passes(packet(&[0x17, code])), code <= 3);
        // The codes of a Rival 3 Gen 2 and of an Aerox 9 Wireless by cable.
        assert_eq!(passes(packet(&[0x2B, code])), code <= 4);
        assert_eq!(passes(packet(&[0x23, code])), code <= 16);
        assert_eq!(passes(packet(&[0x1C, code])), code <= 20);
        for cable in 1..=u8::MAX {
            // The pairs of the maker's app, and no others.
            let pair = code <= 5 && cable == code.max(2);
            assert_eq!(passes(packet(&[0x6B, code, cable])), pair);
        }
        assert_eq!(passes(packet(&[0x6B, code])), code <= 3);
    }
    for wrong in [
        // 801 DPI, with a second stage: too long for the sensor values of an Aerox 9 Wireless.
        packet(&[0x2D, 2, 0, 0x21, 3, 0x20, 3, 0, 0x20, 3, 0x20, 3]),
        packet(&[0x34, 1]),
        // No such sensor value, and nothing in use.
        packet(&[0x20, 1, 1, 8]),
        packet(&[0x20, 1, 0, 9]),
        packet(&[0x6D, 1, 0, 8]),
        // A sensor that is faster than the radio.
        packet(&[0x2D, 2, 0, 0, 1, 1, 1]),
        // 59 seconds, 21 minutes, and a time that is no whole minute.
        packet(&[0x29, 0x78, 0xE6]),
        packet(&[0x29, 0xA0, 0x39, 0x13]),
        packet(&[0x2B, 0, 0, 0, 0, 61, 0]),
        packet(&[0x63, 16, 1, 1]),
        packet(&[0x63, 15, 1, 1, 1]),
        packet(&[0x63, 15, 1, 1, 0, 0, 0, 0x20]),
    ] {
        assert!(!passes(wrong.clone()), "{:X?}", &wrong[..10]);
    }
}

#[test]
fn only_real_stages_pass_the_guard() {
    let passes = |bytes: &[u8]| Frame::new(Family::SteelSeries, packet(bytes)).is_ok();
    let good = [0x6D, 2, 1, 0x90, 1, 0x90, 1, 0, 0x20, 3, 0x20, 3, 0];
    assert!(passes(&good));
    // No stage or six, one that is not there in use, 401 and 0 DPI, and one above the highest.
    for (at, value) in [(1, 0), (1, 6), (2, 2), (3, 0x91), (4, 0), (6, 0xFF)] {
        let mut wrong = good;
        wrong[at] = value;
        assert!(!passes(&wrong), "{at}");
    }
    let mut longer = good.to_vec();
    longer.resize(28, 0);
    assert!(passes(&longer));
    longer.push(1);
    assert!(!passes(&longer), "something after the five stages");
}

#[test]
fn each_command_is_one_kind_of_report() {
    let keyboard = known(0x1622).channel;
    let kind = |bytes: Vec<u8>| {
        let frame = Frame::new(Family::SteelSeries, bytes).ok()?;
        keyboard.kind_of(frame.bytes())
    };
    let feature = |bytes: &[u8]| {
        let mut report = bytes.to_vec();
        report.resize(FEATURE, 0);
        report
    };
    assert_eq!(kind(feature(&[BRIGHTNESS])), Some(ReportKind::Feature));
    assert_eq!(kind(packet(&[0x23, 4])), Some(ReportKind::Output));
    // An Aerox 9 Wireless is asked this way by cable.
    assert_eq!(kind(packet(&[BRIGHTNESS])), Some(ReportKind::Output));
    assert_eq!(kind(feature(&[0x23, 4])), None);
    // Those of an Apex Pro are only let through for that keyboard: `analog/tests.rs`.
    let general = SENT.iter().filter(|s| !analog::is_own(s.command));
    for sent in general.filter(|s| s.command != u16::from(BRIGHTNESS)) {
        let command = u8::try_from(sent.command).unwrap();
        assert_eq!(kind(feature(&[command])), None, "{}", sent.name);
        assert_eq!(kind(feature(&[0, command])), None, "{}", sent.name);
    }
}

#[test]
fn a_cable_says_whether_it_charges() {
    // derived-upstream: OpenMouse docs/steelseries-testing.md 87-88 and mouse-monitor battery_test.go 31, both read
    // `92 95` from a mouse that charged at 100 percent.
    for (byte, percent, charging) in [(0x95, 100, true), (0x15, 100, false), (0x8B, 50, true)] {
        let (found, sent) = play_with(0x1854, &[input(&[0x92, byte])]);
        assert_eq!(
            (found.percent, found.charging),
            (Some(percent), Some(charging))
        );
        assert_eq!(sent, [[0x92, 0]]);
    }
    let (found, _) = play_with(0x1854, &[input(&[0x92, 0xFF])]);
    assert_eq!((found.percent, found.charging), (None, None));
}

#[test]
fn the_second_aerox_3_says_percent() {
    // derived-upstream: an owner's log in rivalcfg issue 276 (ccoenen, 2026-08-28): `92 01 64 00` by cable,
    // `92 02 64 00` when full, `D2 00 61 00` by receiver.
    for (product, answer, percent) in [
        (0x1892, [0x92, 0x01, 0x64], Some(100)),
        (0x1892, [0x92, 0x02, 0x64], Some(100)),
        (0x1890, [0xD2, 0x00, 0x61], Some(97)),
        // Not measured yet, an unknown status, and nothing.
        (0x1892, [0x92, 0x01, 0xFF], None),
        (0x1892, [0x92, 0x03, 0x64], None),
        (0x1892, [0x92, 0x00, 0x00], None),
    ] {
        let (found, _) = play_with(product, &[input(&answer)]);
        assert_eq!(
            (found.presence, found.percent),
            (Presence::On, percent),
            "{answer:?}"
        );
        assert_eq!(found.charging, None);
    }
    let (found, _) = play_with(0x1890, &[input(&[0x40, 0xFF, 0, 0])]);
    assert_eq!(found.presence, Presence::Off);
}

#[test]
fn the_base_of_a_rival_pro_says_percent_with_status_zero() {
    let (found, sent) = play_with(0x1880, &[input(&[0x92, 0, 83, 0, 100])]);
    assert_eq!((found.presence, found.percent), (Presence::On, Some(83)));
    assert_eq!(sent, [[0x92, 0]]);
    let (found, _) = play_with(0x1880, &[input(&[0x92, 1, 83, 0, 100])]);
    assert_eq!(found.percent, None);
}

#[test]
fn a_level_without_an_echo_counts_only_twice_in_a_row() {
    // derived-upstream: ssmouse src/fake.rs 29, captured: `2F 00 00` is 47 percent.
    let level = input(&[0x2F, 0, 0]);
    let (found, sent) = play_with(0x1830, &[level.clone(), level.clone()]);
    assert_eq!((found.presence, found.percent), (Presence::On, Some(47)));
    assert_eq!(sent, [[0xAA, 1], [0xAA, 1]]);
    // One that another program asked for in between, answers that are no level, and a mouse that never repeats.
    let (found, _) = play_with(0x1830, &[input(&[2]), level.clone(), level.clone()]);
    assert_eq!(found.percent, Some(47));
    for other in [&[5_u8, 1, 4, 0, 9][..], &[0], &[101], &[0x40, 0xFF]] {
        let (found, _) = play_with(0x1830, &[input(other)]);
        assert_eq!(found.percent, None, "{other:?}");
    }
    let (found, _) = play_with(0x1872, &[input(&[1]), input(&[2]), input(&[3])]);
    assert_eq!((found.presence, found.percent), (Presence::On, None));
}

#[test]
fn a_keyboard_is_asked_for_its_level_only_when_its_receiver_reaches_it() {
    // derived-upstream: OpenGG docs/protocol.md 11 (`BC 01` is connected), APEX docs/RESEARCH.md 163 (`D2 14`).
    let there = input(&[0xBC, 1]);
    let (found, sent) = play_with(0x1624, &[there, input(&[0xD2, 0x14, 0, 0, 2])]);
    assert_eq!((found.presence, found.percent), (Presence::On, Some(95)));
    assert_eq!(sent, [[0xBC, 0], [0xD2, 0]]);
    // A level that the receiver may have kept is not taken for one.
    let (found, sent) = play_with(0x1644, &[input(&[0xBC, 0]), input(&[0xD2, 0x14])]);
    assert_eq!((found.presence, found.percent), (Presence::Off, None));
    assert_eq!(sent, [[0xBC, 0]]);
    let (found, sent) = play_with(0x1644, &[input(&[0xD2, 0x14])]);
    assert_eq!((found.presence, found.percent), (Presence::NoAnswer, None));
    assert!(sent.iter().all(|s| s == &[0xBC, 0]));
}

#[test]
fn a_mouse_without_a_battery_is_only_there() {
    let (found, _) = play_with(0x1870, &[input(&[0xAB, 1])]);
    assert_eq!((found.presence, found.percent), (Presence::On, None));
    assert!(!has_battery(known(0x1870)));
    // With the Prime Mini, the six older mice with a cable, the Apex 3 TKL, the two of `apex` and the three of `analog`.
    assert_eq!(MODELS.iter().filter(|m| !has_battery(m)).count(), 14);
}

#[test]
fn a_keyboard_with_a_cable_is_there_when_it_tells_its_brightness() {
    let feature = |bytes: &[u8]| {
        let mut report = bytes.to_vec();
        report.resize(FEATURE, 0);
        report
    };
    let played = |answers: &[Vec<u8>]| {
        let mut talk = Battery::new(known(0x1622));
        let mut answers = answers.iter();
        let mut sent = 0;
        while let Some(next) = talk.next() {
            assert_eq!(next.frame.unwrap().bytes(), feature(&[BRIGHTNESS]));
            sent += 1;
            talk.answer(answers.next().map_or(&[], Vec::as_slice));
        }
        (talk.found()[0].presence, sent)
    };
    assert_eq!(played(&[feature(&[BRIGHTNESS, 8])]), (Presence::On, 1));
    // What was in the report before is not an answer; it is asked again.
    let late = [feature(&[0x90, 0x33]), feature(&[BRIGHTNESS, 16])];
    assert_eq!(played(&late), (Presence::On, 2));
    assert_eq!(played(&[]), (Presence::NoAnswer, 3));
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
