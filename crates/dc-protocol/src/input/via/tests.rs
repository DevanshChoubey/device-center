//! Every answer here is synthetic, written after the layout in `docs/input-id-audit.md`. No keyboard was read.

use dc_core::ReadError;
use dc_core::input::{Colour, InputField, InputSetting, Light, LightEffect, LightZone};
use proptest::prelude::*;

use super::*;
use crate::headsets::descriptor::parse;
use crate::input::settings::{self, Dialog, Settings};
use crate::input::{ask, guard, recognise as model_of};

/// The descriptor the firmware has (derived-doc: qmk/qmk_firmware 8994cbeb,
/// `tmk_core/protocol/usb_descriptor.c` L458-L478).
const RAW_HID: &[u8] = &[
    0x06, 0x60, 0xFF, 0x09, 0x61, 0xA1, 0x01, 0x09, 0x62, 0x15, 0x00, 0x26, 0xFF, 0x00, 0x95, 0x20,
    0x75, 0x08, 0x81, 0x02, 0x09, 0x63, 0x15, 0x00, 0x26, 0xFF, 0x00, 0x95, 0x20, 0x75, 0x08, 0x91,
    0x02, 0xC0,
];

fn message(bytes: &[u8]) -> Vec<u8> {
    let mut report = vec![0];
    report.extend_from_slice(bytes);
    report.resize(33, 0);
    report
}

/// Holds the dialog with a keyboard that answers as `firmware` says (`None`: not at all); the settings, and the
/// messages that were sent, without the zeros at their end.
fn talk(mut firmware: impl FnMut(&[u8]) -> Option<Vec<u8>>) -> (Settings, Vec<Vec<u8>>) {
    let mut dialog = settings::read(&MODEL, 0).unwrap();
    let mut asked = Vec::new();
    let mut answer = None;
    while let Some(next) = dialog.next() {
        assert!(asked.len() < 50, "it never ends");
        if let Some(frame) = next.frame {
            let sent = frame.bytes().to_vec();
            assert!(guard::allowed(Family::Via, &sent));
            answer = firmware(&sent[1..]);
            let end = sent.iter().rposition(|b| *b != 0).unwrap();
            asked.push(sent[1..=end].to_vec());
        }
        dialog.answer(&answer.take().unwrap_or_default());
    }
    (dialog.settings(), asked)
}

fn refused(sent: &[u8]) -> Vec<u8> {
    let mut answer = message(sent);
    answer[1] = 0xFF;
    answer
}

fn value(settings: &Settings, field: InputField) -> Option<Result<InputSetting, ReadError>> {
    let found = settings.values.iter().find(|v| v.0 == field)?;
    Some(found.1.clone())
}

#[test]
fn only_the_one_collection_is_recognised() {
    assert_eq!(model_of(&parse(RAW_HID).unwrap()), Some(&MODEL));
    let changed = |at: usize, to: u8| {
        let mut bytes = RAW_HID.to_vec();
        bytes[at] = to;
        parse(&bytes).unwrap()
    };
    // Another page, another usage, and reports of 64 bytes.
    for (at, to) in [(1, 0x61), (4, 0x62), (28, 0x40)] {
        assert_eq!(model_of(&changed(at, to)), None, "{at}");
    }
    // The keys on the same interface.
    let keys = [0x05, 0x01, 0x09, 0x06, 0xA1, 0x01, 0xC0];
    let both = parse(&[RAW_HID, &keys].concat()).unwrap();
    assert_eq!(model_of(&both), None);
}

#[test]
fn only_the_listed_questions_become_a_frame() {
    let mut allowed = Vec::new();
    for command in 0..=u8::MAX {
        for argument in 0..=u8::MAX {
            for value in 0..6 {
                let bytes = message(&[command, argument, value]);
                if guard::allowed(Family::Via, &bytes) {
                    allowed.push([command, argument, value]);
                }
            }
        }
    }
    assert_eq!(
        allowed,
        [
            [0x01, 0, 0],
            [0x02, 0x02, 0],
            [0x08, 0x03, 1],
            [0x08, 0x03, 2],
            [0x08, 0x03, 3],
            [0x08, 0x03, 4],
            [0x08, 0x80, 0],
            [0x08, 0x81, 0],
            [0x08, 0x82, 0],
            [0x08, 0x83, 0],
            [0x11, 0, 0],
        ]
    );
    let mut longer = message(&[1]);
    longer[32] = 1;
    assert!(!guard::allowed(Family::Via, &longer));
    assert!(!guard::allowed(Family::Via, &message(&[1])[1..]));
}

#[test]
fn nothing_but_the_version_is_asked_until_it_is_right() {
    // The question sent back, a version nobody knows, one with more behind it, an unknown command, other bytes.
    for wrong in [
        message(&[1]),
        message(&[1, 0, 8]),
        message(&[1, 0, 14]),
        message(&[1, 1, 12]),
        message(&[1, 0, 12, 1]),
        message(&[0xFF]),
        message(&[9, 9, 9]),
        vec![0, 1, 0, 12],
    ] {
        let (settings, asked) = talk(|_| Some(wrong.clone()));
        assert_eq!(settings, Settings::default(), "{wrong:?}");
        assert!(asked.iter().all(|a| a == &[1]), "{asked:?}");
        let mut battery = ask(&MODEL);
        while let Some(next) = battery.next() {
            assert!(next.read);
            battery.answer(&wrong);
        }
        assert_eq!(battery.found()[0].presence, Presence::NoAnswer);
    }
    let (settings, asked) = talk(|_| None);
    assert_eq!((settings, asked.len()), (Settings::default(), 2));
}

#[test]
fn a_keyboard_that_speaks_via_is_on_and_has_no_battery() {
    let mut battery = ask(&MODEL);
    let first = battery.next().unwrap();
    assert_eq!(first.frame.unwrap().bytes(), message(&[1]));
    // The answer to a question of another program comes first.
    battery.answer(&message(&[0x11, 4]));
    assert_eq!(battery.next().unwrap().frame, None);
    battery.answer(&message(&[1, 0, 12]));
    assert_eq!(battery.next(), None);
    let found = battery.found().remove(0);
    assert_eq!((found.presence, found.percent), (Presence::On, None));
}

#[test]
fn a_new_keyboard_tells_its_light_layers_and_layout() {
    let (settings, asked) = talk(|sent| {
        Some(message(match sent {
            [1, ..] => &[1, 0, 13],
            [0x11, ..] => &[0x11, 5],
            [2, ..] => &[2, 2, 0, 0, 1, 2],
            [8, 3, 1, ..] => &[8, 3, 1, 128],
            [8, 3, 2, ..] => &[8, 3, 2, 7],
            [8, 3, 3, ..] => &[8, 3, 3, 90],
            [8, 3, 4, ..] => &[8, 3, 4, 0, 255],
            _ => &[0xFF],
        }))
    });
    assert_eq!(asked.len(), 7);
    let zone = LightZone::Keys;
    let light = Light {
        effect: LightEffect::Unknown(7),
        colour: Some(Colour { r: 255, g: 0, b: 0 }),
        speed: Some(90),
    };
    let expected = [
        InputSetting::Brightness(zone, 51),
        InputSetting::Light(zone, light),
        InputSetting::Layers(5),
        InputSetting::LayoutOptions(0x0102),
    ];
    assert_eq!(settings.offers.len(), expected.len());
    for (offer, setting) in settings.offers.iter().zip(expected) {
        assert_eq!(offer.field, setting.field());
        assert!(offer.read_only.is_some());
        assert!(settings::change(&MODEL, 0, &settings, &setting).is_none());
        assert_eq!(value(&settings, offer.field), Some(Ok(setting)));
    }
}

#[test]
fn an_older_one_is_asked_in_its_own_form_and_may_have_its_light_off() {
    let (settings, asked) = talk(|sent| {
        Some(message(match sent {
            [1, ..] => &[1, 0, 9],
            [0x11, ..] => &[0x11, 4],
            [2, ..] => &[2, 2],
            [8, 0x80, ..] => &[8, 0x80, 1],
            // Off, and the rest 0.
            [8, 0x81, ..] => &[8, 0x81],
            [8, 0x82, ..] => &[8, 0x82],
            [8, 0x83, ..] => &[8, 0x83],
            _ => &[0xFF],
        }))
    });
    assert_eq!(asked[3..], [[8, 0x80], [8, 0x81], [8, 0x82], [8, 0x83]]);
    let zone = LightZone::Whole;
    let brightness = value(&settings, InputField::Brightness(zone));
    assert_eq!(brightness, Some(Ok(InputSetting::Brightness(zone, 1))));
    let Some(Ok(InputSetting::Light(_, light))) = value(&settings, InputField::Light(zone)) else {
        panic!("no light");
    };
    assert_eq!((light.effect, light.colour), (LightEffect::Off, None));
    let layout = value(&settings, InputField::LayoutOptions);
    assert_eq!(layout, Some(Ok(InputSetting::LayoutOptions(0))));
}

#[test]
fn a_question_sent_back_is_not_a_light_and_not_a_count() {
    let (settings, asked) = talk(|sent| {
        Some(if sent[0] == 1 {
            message(&[1, 0, 9])
        } else {
            message(sent)
        })
    });
    assert_eq!(asked.len(), 7);
    let fields: Vec<_> = settings.offers.iter().map(|o| o.field).collect();
    assert_eq!(fields, [InputField::Layers, InputField::LayoutOptions]);
    let layers = value(&settings, InputField::Layers);
    assert_eq!(layers, Some(Err(ReadError::NotReported)));
}

#[test]
fn what_is_refused_or_not_answered_has_no_value() {
    let (settings, asked) = talk(|sent| match sent[0] {
        1 => Some(message(&[1, 0, 13])),
        2 => None,
        _ => Some(refused(sent)),
    });
    // The version, the layers, the layout twice, and the light once.
    assert_eq!(asked.len(), 5);
    let layers = value(&settings, InputField::Layers);
    assert_eq!(layers, Some(Err(ReadError::NotReported)));
    let layout = value(&settings, InputField::LayoutOptions);
    assert_eq!(layout, Some(Err(ReadError::NoReply)));
    assert_eq!(settings.offers.len(), 2);
}

#[test]
fn a_light_that_stops_answering_has_only_what_it_said() {
    let (settings, _) = talk(|sent| match sent {
        [1, ..] => Some(message(&[1, 0, 13])),
        [8, 3, 1, ..] => Some(message(&[8, 3, 1, 255])),
        _ => None,
    });
    let zone = LightZone::Keys;
    let brightness = value(&settings, InputField::Brightness(zone));
    assert_eq!(brightness, Some(Ok(InputSetting::Brightness(zone, 100))));
    let light = value(&settings, InputField::Light(zone));
    assert_eq!(light, Some(Err(ReadError::NoReply)));
}

proptest! {
    #[test]
    fn any_answers_end_and_never_panic(
        answers in proptest::collection::vec(proptest::collection::vec(any::<u8>(), 0..40), 64)
    ) {
        let mut dialog = Read::new();
        let mut answers = answers.iter().cycle();
        let mut exchanges = 0;
        while dialog.next().is_some() {
            exchanges += 1;
            prop_assert!(exchanges < 100);
            dialog.answer(answers.next().unwrap());
        }
        let _ = dialog.settings();
    }

    #[test]
    fn values_of_any_size_are_read(raw in any::<[u8; 8]>()) {
        let (settings, _) = talk(|sent| Some(match sent {
            [1, ..] => message(&[1, 0, 13]),
            [8, 3, id, ..] => message(&[8, 3, *id, raw[usize::from(*id)], raw[0]]),
            [2, ..] => message(&[2, 2, raw[0], raw[1], raw[2], raw[3]]),
            _ => message(&[sent[0], raw[5]]),
        }));
        for (field, value) in &settings.values {
            if let Ok(InputSetting::Brightness(_, percent)) = value {
                prop_assert!(*percent <= 100, "{field:?}");
                prop_assert_eq!(*percent == 0, raw[1] == 0);
            }
        }
    }
}
