//! Answers are synthetic unless a comment says where they were captured.

use proptest::prelude::*;

use super::*;

/// An input report that starts with `bytes`.
fn input(bytes: &[u8]) -> Vec<u8> {
    let mut report = vec![0];
    report.extend_from_slice(bytes);
    report.resize(REPORT + 1, 0);
    report
}

/// The answer of the first device with `value`.
fn value(value: u16) -> Vec<u8> {
    let [low, high] = value.to_le_bytes();
    input(&[1, 2, 0, low, high])
}

/// Plays `answers` to the receiver at `product`; after them it is silent. Returns what was found and the
/// properties asked for.
fn play(product: u16, answers: &[Vec<u8>]) -> (Found, Vec<u8>) {
    let model = MODELS.iter().find(|m| m.product == product).unwrap();
    let mut talk = Battery::new(model);
    let mut answers = answers.iter();
    let (mut asked, mut exchanges) = (Vec::new(), 0_usize);
    while let Some(next) = talk.next() {
        exchanges = exchanges.saturating_add(1);
        assert!(exchanges < 80, "it never ends");
        if let Some(frame) = next.frame {
            assert_eq!(command_of(frame.bytes()), Some(number(frame.bytes()[3])));
            asked.push(frame.bytes()[3]);
        }
        if next.read {
            talk.answer(answers.next().map_or(&[], Vec::as_slice));
        }
    }
    let found = talk.found();
    assert_eq!(found.len(), 1);
    (found[0].clone(), asked)
}

mod settings;

#[test]
fn the_device_is_named_by_what_it_says_and_not_by_its_receiver() {
    // An M65 behind the receiver that was sold with the Dark Core.
    let (found, asked) = play(0x1B7F, &[value(0x1BB5), value(550), value(550)]);
    assert_eq!(
        found.name.as_deref(),
        Some("Corsair M65 RGB Ultra Wireless")
    );
    assert_eq!((found.presence, found.percent), (Presence::On, Some(55)));
    assert_eq!(found.charging, None);
    assert_eq!(asked, [PRODUCT, LEVEL, LEVEL]);
    // A keyboard behind a receiver a mouse came with.
    let (found, _) = play(0x1BA6, &[value(0x1B6E), value(550), value(550)]);
    assert_eq!(found.kind, Kind::Keyboard);
    // HeyOkay/HaloBattery ee15d11b, `docs/protocols.md` L612 (derived-upstream).
    let (found, _) = play(0x2B00, &[value(0x2B22), value(650), value(650)]);
    assert_eq!(
        found.name.as_deref(),
        Some("Corsair Scimitar Elite Wireless SE")
    );
    let (found, _) = play(0x1BA6, &[value(0x9999), value(550), value(550)]);
    assert_eq!(found.name.as_deref(), Some("Corsair wireless device"));
}

#[test]
fn captured_answers_are_read() {
    // Level of a K57 RGB Wireless behind 1B62, captured: BatteryWatch 6defd151,
    // contents/bin/tests/test_read_hid_devices.py#L379. The product id is synthetic.
    let level = input(&[0x01, 0x02, 0x00, 0xE8, 0x03]);
    let (found, _) = play(0x1B62, &[value(0x1B6E), level.clone(), level]);
    assert_eq!(found.name.as_deref(), Some("Corsair K57 RGB Wireless"));
    assert_eq!(found.percent, Some(100));
}

#[test]
fn a_receiver_without_a_device_is_off() {
    // The receiver's own answer: no place in use.
    let (found, asked) = play(0x1BA6, &[vec![], input(&[0, 2, 0, 0, 0])]);
    assert_eq!((found.presence, found.percent), (Presence::Off, None));
    assert_eq!(found.name, None);
    assert_eq!(asked, [PRODUCT, LINKS]);
    let (found, _) = play(0x1BA6, &[input(&[1, 2, 5]), input(&[0, 2, 0, 0, 0])]);
    assert_eq!(found.presence, Presence::Off);
}

#[test]
fn a_device_that_is_linked_and_silent_gave_no_answer() {
    let (found, _) = play(0x1BA6, &[vec![], input(&[0, 2, 0, 2, 0])]);
    assert_eq!((found.presence, found.percent), (Presence::NoAnswer, None));
    let (found, _) = play(0x1BA6, &[]);
    assert_eq!(found.presence, Presence::NoAnswer);
    let (found, _) = play(0x1BA6, &[value(0x1BB5), vec![]]);
    assert_eq!((found.presence, found.percent), (Presence::NoAnswer, None));
}

#[test]
fn impossible_levels_are_no_level_and_never_zero() {
    for level in [0, 1, 3, 9, 1001, 0x1BB5, u16::MAX] {
        let (found, _) = play(0x1B7F, &[value(0x1B7E), value(level), value(level)]);
        assert_eq!(found.percent, None, "{level}");
    }
    // A status that says there is no value.
    let (found, _) = play(0x1B7F, &[value(0x1B7E), input(&[1, 2, 5, 0x26, 0x02])]);
    assert_eq!((found.presence, found.percent), (Presence::On, None));
}

#[test]
fn the_level_must_be_read_twice_alike() {
    // Somebody else's answer (a charge state) between two readings.
    let (found, asked) = play(0x1B7F, &[value(0x1B7E), value(2), value(550), value(548)]);
    assert_eq!(found.percent, Some(55));
    assert_eq!(asked, [PRODUCT, LEVEL, LEVEL, LEVEL]);
    let (found, _) = play(0x1B7F, &[value(0x1B7E), value(550), value(2), value(550)]);
    assert_eq!(found.percent, None);
}

#[test]
fn answers_of_others_are_passed_over() {
    let mut short = value(0x1B7E);
    short.truncate(6);
    // The receiver, another place, a write's answer, a notice and a cut report.
    let others = [
        input(&[0, 2, 0, 0x26, 0x02]),
        input(&[2, 2, 0, 0x26, 0x02]),
        input(&[1, 1, 0]),
        input(&[0, 1, 0x36, 2]),
        short,
    ];
    let mut answers = others.to_vec();
    answers.extend([value(0x1B7E), value(550), value(550)]);
    let (found, asked) = play(0x1B7F, &answers);
    assert_eq!(found.percent, Some(55));
    assert_eq!(asked, [PRODUCT, LEVEL, LEVEL]);
    let (found, _) = play(0x1B7F, &vec![input(&[1, 1, 0]); 60]);
    assert_eq!(found.presence, Presence::NoAnswer);
}

#[test]
fn an_address_in_place_of_the_place_is_taken_too() {
    assert_eq!(
        reply(&input(&[9, 2, 0, 0x26, 0x02]), FIRST),
        Some(Reply::Value(550))
    );
    assert_eq!(
        reply(&input(&[8, 2, 0, 2]), RECEIVER),
        Some(Reply::Value(2))
    );
    assert_eq!(reply(&input(&[8, 2, 0, 2]), FIRST), None);
}

#[test]
fn a_pause_comes_before_every_further_question() {
    let mut talk = Battery::new(&MODELS[0]);
    assert!(talk.next().unwrap().frame.is_some());
    talk.answer(&value(0x1B7E));
    let pause = talk.next().unwrap();
    assert_eq!((pause.frame, pause.read), (None, false));
    assert!(pause.wait >= PAUSE);
    assert!(talk.next().unwrap().frame.is_some());
}

#[test]
fn only_reads_pass_the_guard() {
    for property in [LEVEL, PRODUCT, LINKS, 0x01, 0x02, 0x21, 0x22] {
        assert!(Frame::new(Family::Corsair, packet(property)).is_ok());
    }
    let report = |bytes: &[u8]| {
        let mut report = vec![0];
        report.extend_from_slice(bytes);
        report.resize(REPORT + 1, 0);
        report
    };
    let wrong: [&[u8]; 7] = [
        &[9, 1, 3, 0, 2],  // software mode
        &[8, 1, 3, 0, 1],  // hardware mode
        &[9, 0x0D, 0, 5],  // open the pairing id
        &[9, 2, 0x13],     // firmware version
        &[8, 2, LEVEL],    // the level of the receiver
        &[10, 2, LEVEL],   // another place
        &[9, 2, LEVEL, 1], // an argument
    ];
    for bytes in wrong {
        assert!(
            Frame::new(Family::Corsair, report(bytes)).is_err(),
            "{bytes:?}"
        );
    }
}

proptest! {
    #[test]
    fn any_bytes_end_and_give_no_more_than_100_percent(
        answers in proptest::collection::vec(proptest::collection::vec(any::<u8>(), 0..80), 0..40),
    ) {
        for model in MODELS {
            let (found, _) = play(model.product, &answers);
            prop_assert!(found.percent.is_none_or(|p| (1..=100).contains(&p)));
        }
    }

    #[test]
    fn any_answer_shaped_reports_keep_to_the_rules(
        answers in proptest::collection::vec(
            (0u8..3, prop_oneof![Just(0u8), Just(5)], any::<u16>())
                .prop_map(|(from, status, v)| {
                    let [low, high] = v.to_le_bytes();
                    input(&[from, 2, status, low, high])
                }),
            0..12,
        ),
    ) {
        let (found, asked) = play(0x1BA6, &answers);
        prop_assert!(asked.len() <= 5);
        if found.percent.is_some() {
            prop_assert_eq!(found.presence, Presence::On);
        }
    }
}

// The ids: ckb-next e22eaf2f, `src/daemon/usb.h` L170 and L176; OpenLinkHub 4bf0a06, `src/devices/devices.go`
// L912, L918 and L922.
#[test]
fn the_receivers_of_two_sources_are_read_like_the_others() {
    for (receiver, device) in [(0x1B65, 0x1B5E), (0x1B81, 0x1B80), (0x1BDC, 0x1B4C)] {
        let (found, asked) = play(receiver, &[value(device), value(550), value(550)]);
        assert_eq!(found.percent, Some(55), "{receiver:04X}");
        assert_eq!(found.presence, Presence::On);
        assert_eq!(asked, [PRODUCT, LEVEL, LEVEL]);
    }
}
