//! The Ironclaw RGB Wireless on its cable. Every answer is synthetic; the reports are those of `OpenMouse` mouse-protocol ef29e64,
//! `captures/corsair-ironclaw-rgb-wireless/README.md` L22-L45 (derived-upstream).

use dc_core::ReadError;
use dc_core::input::{Dpi, InputField, InputSetting, LightZone, Limits, Offer};
use dc_core::more::More;

use super::super::cable::{VISITED, is};
use super::*;
use crate::corsair_visit::{self, Change, Device, Property, Step, Visit};
use crate::input::guard::never_sent;
use crate::input::settings::{Settings, change, read};
use crate::input::{ask, find, keys_not_known, no_battery, sends_keys_too, through_helper};

const STAGE: InputField = InputField::More(More::StageInUse);

/// An answer of the mouse itself.
fn says(value: u16) -> Vec<u8> {
    let [low, high] = value.to_le_bytes();
    input(&[0, 2, 0, low, high])
}

fn mouse() -> &'static Model {
    find(0x1B1C, 0x1B4C).unwrap()
}

/// Plays `answers` to a reading of its settings. Returns the numbers asked for.
fn play(answers: &[Vec<u8>]) -> (Settings, Vec<u8>) {
    let mut dialog = read(mouse(), 0).unwrap();
    let mut answers = answers.iter();
    let mut asked = Vec::new();
    for _ in 0..200 {
        let Some(next) = dialog.next() else {
            return (dialog.settings(), asked);
        };
        if let Some(frame) = next.frame {
            assert_eq!(
                frame.bytes()[..3],
                [0, 8, 2],
                "only questions, to the cable"
            );
            assert_eq!(frame.command().purpose, Purpose::Ask);
            asked.push(frame.bytes()[3]);
        }
        if next.read {
            dialog.answer(answers.next().map_or(&[], Vec::as_slice));
        }
    }
    panic!("it never ends")
}

fn twice(values: &[u16]) -> Vec<Vec<u8>> {
    values.iter().flat_map(|v| [says(*v), says(*v)]).collect()
}

fn offer(settings: &Settings, field: InputField) -> &Offer {
    settings.offers.iter().find(|o| o.field == field).unwrap()
}

#[test]
fn it_is_listed_by_its_cable_and_nothing_is_said_of_what_else_its_interface_sends() {
    let model = mouse();
    assert_eq!((model.plug, model.interface), (Plug::Cable, 1));
    assert!(is(model) && sends_keys_too(model) && keys_not_known(model) && !through_helper(model));
    assert!(no_battery(model).is_some());
    for other in MODELS.iter().filter(|m| m.product != 0x1B4C) {
        assert!(!is(other) && !sends_keys_too(other) && no_battery(other).is_none());
    }
}

#[test]
fn it_is_there_when_it_says_its_own_number_and_its_battery_is_never_asked_for() {
    let play = |answers: &[Vec<u8>]| {
        let mut talk = ask(mouse());
        let (mut answers, mut asked) = (answers.iter(), Vec::new());
        while let Some(next) = talk.next() {
            asked.extend(next.frame.map(|f| f.bytes()[1..4].to_vec()));
            assert!(asked.len() < 5, "it never ends");
            if next.read {
                talk.answer(answers.next().map_or(&[], Vec::as_slice));
            }
        }
        let found = talk.found();
        assert_eq!((found.len(), found[0].percent), (1, None));
        (found[0].presence, asked)
    };
    let question = vec![8, 2, 0x12];
    assert_eq!(
        play(&[says(0x1B4C)]),
        (Presence::On, vec![question.clone()])
    );
    // The answer to a question of another program comes first.
    let late = play(&[says(1000), says(0x1B4C)]);
    assert_eq!(late, (Presence::On, vec![question.clone(); 2]));
    let other = play(&vec![says(0x1B5D); 9]);
    assert_eq!(other, (Presence::NoAnswer, vec![question.clone(); 3]));
    assert_eq!(play(&[]), (Presence::NoAnswer, vec![question]));
}

#[test]
fn two_of_its_settings_can_be_changed_and_the_others_say_why_not() {
    // 1000 Hz, 100 percent, 1600 DPI, the second stage, and three of them on. The highest bit is the button held to aim.
    let (said, asked) = play(&twice(&[4, 1000, 1600, 1600, 1, 0b111]));
    let mut numbers = asked.clone();
    numbers.dedup();
    assert_eq!(numbers, [0x01, 0x02, 0x21, 0x22, 0x4F, 0x1F]);
    assert_eq!(asked.len(), 12);
    let values: Vec<_> = said.values.iter().map(|(_, v)| v.clone()).collect();
    assert_eq!(
        values,
        [
            Ok(InputSetting::PollingRate(1000)),
            Ok(InputSetting::Brightness(LightZone::Whole, 100)),
            Ok(InputSetting::Dpi(Dpi { x: 1600, y: 1600 })),
            Ok(InputSetting::More(More::StageInUse, 1)),
        ]
    );
    let brightness = offer(&said, InputField::Brightness(LightZone::Whole));
    assert!(brightness.takes(&InputSetting::Brightness(LightZone::Whole, 60)));
    let stage = offer(&said, STAGE);
    assert_eq!(stage.limits, Limits::Choices(vec![0, 1, 2]));
    assert!(stage.takes(&InputSetting::More(More::StageInUse, 2)));
    assert!(!stage.takes(&InputSetting::More(More::StageInUse, 3)));
    for field in [InputField::PollingRate, InputField::Dpi] {
        assert!(offer(&said, field).read_only.is_some(), "{field:?}");
    }
    // Outside a visit there is no change at all.
    for (_, value) in &said.values {
        assert!(change(mouse(), 0, &said, value.as_ref().unwrap()).is_none());
    }
}

#[test]
fn the_stage_is_only_shown_when_the_mouse_does_not_say_which_are_on() {
    let first = twice(&[4, 1000, 1600, 1600, 1]);
    let refused = vec![input(&[0, 2, 5])];
    // It refuses, is silent, or says a list without the one in use.
    for end in [refused, Vec::new(), twice(&[0b101]), twice(&[0])] {
        let (said, _) = play(&[first.clone(), end].concat());
        let stage = offer(&said, STAGE);
        assert_eq!(stage.limits, Limits::Choices(Vec::new()));
        assert!(stage.read_only.is_some());
        let value = said.values.last().unwrap();
        assert_eq!(value.1, Ok(InputSetting::More(More::StageInUse, 1)));
    }
    // A stage that cannot be is an error, and one that is not said is not there.
    let (said, _) = play(&[twice(&[4, 1000, 1600, 1600, 9]), twice(&[0b111])].concat());
    let last = &said.values.last().unwrap().1;
    assert!(
        matches!(last, Err(ReadError::InvalidValue { .. })),
        "{last:?}"
    );
    let without = [twice(&[4, 1000, 1600, 1600]), vec![input(&[0, 2, 5])]].concat();
    let (said, asked) = play(&without);
    assert!(said.offers.iter().all(|o| o.field != STAGE));
    assert_eq!(asked.last(), Some(&0x4F), "the list is then not asked for");
}

#[test]
fn only_a_visit_makes_its_reports_and_only_for_this_mouse() {
    let mut visit = Visit::new(Device::Ironclaw, Change::Stage(2)).unwrap();
    let mut sent = Vec::new();
    let mut value = 1;
    loop {
        match visit.step() {
            Step::Send(frame) => {
                let bytes = frame.bytes().to_vec();
                let ours = Frame::of_corsair_visit(&frame).unwrap();
                assert_eq!(ours.bytes(), bytes);
                let changes = bytes[2] == 1;
                assert_eq!(
                    ours.command().purpose != Purpose::Ask,
                    changes,
                    "{}",
                    ours.command().name
                );
                // The guard for everybody refuses each of them.
                assert!(Frame::new(Family::Corsair, bytes.clone()).is_err());
                sent.push(bytes[2..4].to_vec());
                if changes && bytes[3] == 0x4F {
                    value = 2;
                }
                let answer = if changes {
                    input(&[0, 1, 0])
                } else {
                    says(if bytes[3] == 3 { 1 } else { value })
                };
                assert!(visit.heard(&answer));
            }
            Step::Note => visit.noted(true),
            Step::Forget => visit.forgotten(),
            Step::End(end) => {
                assert_eq!(end, corsair_visit::End::Confirmed);
                break;
            }
        }
    }
    sent.dedup();
    let whole = [
        [2, 3],
        [2, 0x4F],
        [1, 3],
        [1, 0x4F],
        [1, 3],
        [2, 3],
        [2, 0x4F],
    ];
    assert_eq!(sent, whole);
    let headset = corsair_visit::way_back(Device::VirtuosoXt);
    assert!(Frame::of_corsair_visit(&headset).is_err());
}

#[test]
fn every_report_of_the_visit_rests_on_a_real_mouse_and_the_mode_stays_on_the_never_sent_list() {
    // Exactly those that the visit itself lists for this mouse.
    for sent in corsair_visit::SENT
        .iter()
        .filter(|s| s.device == Device::Ironclaw)
    {
        let number = match sent.property {
            None => 3,
            Some(Property::Brightness) => 2,
            Some(Property::Stage) => 0x4F,
            Some(Property::Stages) => 0x1F,
            Some(other) => panic!("{other:?} is of the headset"),
        };
        let has = |set: u8| {
            VISITED
                .iter()
                .any(|v| v.command == u16::from_be_bytes([set, number]))
        };
        assert_eq!((has(2), has(1)), (true, sent.changes));
    }
    assert_eq!(VISITED.len(), 7);
    assert!(
        VISITED
            .iter()
            .all(|v| v.proofs[0].real && v.proofs[0].url.contains("ironclaw-rgb-wireless"))
    );
    assert!(
        never_sent(Family::Corsair)
            .iter()
            .any(|n| n.command == 0x0103)
    );
}

#[test]
fn by_the_address_of_the_cable_only_four_numbers_are_asked() {
    for property in [0x01, 0x12, 0x21, 0x22] {
        assert!(Frame::new(Family::Corsair, packet_to(8, property)).is_ok());
    }
    // The battery, what only a visit asks, and a question with something behind it.
    let mut longer = packet_to(8, 0x12);
    longer[5] = 1;
    let others = [LEVEL, 0x02, 0x03, 0x4F, 0x1F].map(|p| packet_to(8, p));
    for bytes in others.into_iter().chain([longer]) {
        assert!(Frame::new(Family::Corsair, bytes).is_err());
    }
    // No receiver is asked by it for anything but its places.
    for model in MODELS.iter().filter(|m| m.plug == Plug::Receiver) {
        let mut talk = ask(model);
        while let Some(next) = talk.next() {
            if let Some(frame) = next.frame {
                assert!(frame.bytes()[1] == FIRST || frame.bytes()[3] == LINKS);
            }
            if next.read {
                talk.answer(&[]);
            }
        }
    }
}
