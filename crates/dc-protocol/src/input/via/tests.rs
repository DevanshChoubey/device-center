//! Every answer here is synthetic, written after the layout in `docs/input-id-audit.md`. No keyboard was read.

use dc_core::ReadError;
use dc_core::input::{Colour, InputField, InputSetting, Light, LightEffect, LightZone};
use proptest::prelude::*;

use super::*;
use crate::headsets::descriptor::parse;
use crate::input::settings::{self, Dialog, Settings};
use crate::input::{ask, guard, recognise as model_of};

/// The descriptor the firmware has (derived-upstream: `qmk/qmk_firmware` 8994cbeb,
/// `tmk_core/protocol/usb_descriptor.c` L458-L478).
const RAW_HID: &[u8] = &[
    0x06, 0x60, 0xFF, 0x09, 0x61, 0xA1, 0x01, 0x09, 0x62, 0x15, 0x00, 0x26, 0xFF, 0x00, 0x95, 0x20,
    0x75, 0x08, 0x81, 0x02, 0x09, 0x63, 0x15, 0x00, 0x26, 0xFF, 0x00, 0x95, 0x20, 0x75, 0x08, 0x91,
    0x02, 0xC0,
];

/// Ids that no list has.
const HOBBY: (u16, u16) = (0xFEED, 1);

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
    assert_eq!(model_of(HOBBY, &parse(RAW_HID).unwrap()), Some(&MODEL));
    let changed = |at: usize, to: u8| {
        let mut bytes = RAW_HID.to_vec();
        bytes[at] = to;
        parse(&bytes).unwrap()
    };
    // Another page, another usage, and reports of 64 bytes.
    for (at, to) in [(1, 0x61), (4, 0x62), (28, 0x40)] {
        assert_eq!(model_of(HOBBY, &changed(at, to)), None, "{at}");
    }
    // The keys on the same interface.
    let keys = [0x05, 0x01, 0x09, 0x06, 0xA1, 0x01, 0xC0];
    let both = parse(&[RAW_HID, &keys].concat()).unwrap();
    assert_eq!(model_of(HOBBY, &both), None);
}

// Read from a real MADLIONS MAD68 HE: `OpenMouse-Project/keyboard-protocol` `dc94eed9`, `docs/atk-support.md`.
#[test]
fn a_keyboard_that_only_looks_like_it_is_not_recognised() {
    let raw = parse(RAW_HID).unwrap();
    for ids in [
        (0x373B, 0x105C),
        (0x373B, 0x1044),
        (0x373B, 0xFFFF),
        (0x3794, 0xB010),
        (0x3794, 0xB011),
        (0x0C45, 0xFDFD),
        (0x05AC, 0x024F),
    ] {
        assert_eq!(model_of(ids, &raw), None, "{ids:04x?}");
    }
    // Another board of a maker that is in the list, and one that is.
    assert_eq!(model_of((0x3434, 0xFFFF), &raw), Some(&MODEL));
    assert_eq!(model_of((0x3434, 0x0230), &raw), Some(&MODEL));
}

fn allowed(bytes: &[u8]) -> bool {
    guard::allowed(Family::Via, &message(bytes))
}

/// Command, argument and one more byte of every message that is one, but for those with a test of their own.
const ALLOWED: [[u8; 3]; 118] = [
    [0x01, 0, 0],
    [0x02, 0x02, 0],
    // The layout options, the knobs and the times for tapping of a Vial keyboard: opened by the owner on 2026-12-26.
    [0x03, 0x02, 0],
    [0x03, 0x02, 1],
    [0x03, 0x02, 2],
    [0x03, 0x02, 3],
    [0x03, 0x02, 4],
    [0x03, 0x02, 5],
    [0x07, 0x01, 1],
    [0x07, 0x01, 2],
    [0x07, 0x02, 1],
    [0x07, 0x02, 2],
    [0x07, 0x02, 3],
    [0x07, 0x02, 4],
    [0x07, 0x03, 1],
    [0x07, 0x03, 2],
    [0x07, 0x03, 3],
    [0x07, 0x03, 4],
    [0x07, 0x05, 1],
    [0x07, 0x05, 2],
    [0x07, 0x05, 3],
    [0x08, 0x01, 1],
    [0x08, 0x01, 2],
    [0x08, 0x02, 1],
    [0x08, 0x02, 2],
    [0x08, 0x02, 3],
    [0x08, 0x02, 4],
    [0x08, 0x03, 1],
    [0x08, 0x03, 2],
    [0x08, 0x03, 3],
    [0x08, 0x03, 4],
    [0x08, 0x05, 1],
    [0x08, 0x05, 2],
    [0x08, 0x05, 3],
    [0x08, 0x80, 0],
    [0x08, 0x81, 0],
    [0x08, 0x82, 0],
    [0x08, 0x83, 0],
    [0x09, 0, 0],
    [0x09, 0x01, 0],
    [0x09, 0x02, 0],
    [0x09, 0x03, 0],
    [0x09, 0x05, 0],
    [0x11, 0, 0],
    // What Keychron and Lemokey keyboards have beside VIA, from the same firmware (`keychron/tests.rs`).
    [0xA7, 0x01, 0],
    [0xA7, 0x05, 0],
    [0xA7, 0x06, 0],
    [0xA7, 0x06, 1],
    [0xA7, 0x06, 2],
    [0xA7, 0x06, 3],
    [0xA7, 0x06, 4],
    [0xA7, 0x06, 5],
    // Of the pairs of keys, one empties a place only with a 1 behind it, and has a test of its own (`keychron/tests.rs`).
    [0xA7, 0x07, 0],
    [0xA7, 0x0A, 0],
    [0xA7, 0x0B, 0],
    [0xA7, 0x0D, 0],
    [0xA7, 0x0E, 0],
    [0xA7, 0x0E, 1],
    [0xA7, 0x0E, 2],
    [0xA7, 0x0E, 3],
    [0xA7, 0x0E, 4],
    [0xA7, 0x0E, 5],
    // The colours of the keys: the version, storing, and how many there are. The others need a number (`colours/tests.rs`).
    [0xA8, 0x01, 0],
    [0xA8, 0x02, 0],
    [0xA8, 0x05, 0],
    [0xA8, 0x0B, 0],
    // Magnetic keys of Keychron and Lemokey, from the firmware the maker published. The rest of them have tests of their own (`he/tests.rs`).
    [0xA9, 0x01, 0],
    [0xA9, 0x10, 0],
    [0xA9, 0x15, 0],
    [0xA9, 0x15, 1],
    [0xA9, 0x15, 2],
    [0xA9, 0x15, 3],
    [0xA9, 0x15, 4],
    [0xA9, 0x15, 5],
    [0xA9, 0x16, 0],
    [0xA9, 0x16, 1],
    [0xA9, 0x16, 2],
    [0xA9, 0x16, 3],
    [0xA9, 0x16, 4],
    [0xA9, 0x16, 5],
    [0xA9, 0x1F, 0],
    [0xA9, 0x1F, 1],
    [0xA9, 0x1F, 2],
    [0xA9, 0x1F, 3],
    [0xA9, 0x1F, 4],
    [0xA9, 0x1F, 5],
    [0xFE, 0, 0],
    [0xFE, 1, 0],
    [0xFE, 2, 0],
    [0xFE, 2, 1],
    [0xFE, 2, 2],
    [0xFE, 2, 3],
    [0xFE, 2, 4],
    [0xFE, 2, 5],
    [0xFE, 3, 0],
    [0xFE, 3, 1],
    [0xFE, 3, 2],
    [0xFE, 3, 3],
    [0xFE, 3, 4],
    [0xFE, 3, 5],
    [0xFE, 4, 0],
    [0xFE, 4, 1],
    [0xFE, 4, 2],
    [0xFE, 4, 3],
    [0xFE, 4, 4],
    [0xFE, 4, 5],
    [0xFE, 9, 0],
    [0xFE, 9, 1],
    [0xFE, 9, 2],
    [0xFE, 9, 3],
    [0xFE, 9, 4],
    [0xFE, 9, 5],
    [0xFE, 10, 2],
    [0xFE, 10, 4],
    [0xFE, 10, 5],
    [0xFE, 11, 2],
    [0xFE, 11, 4],
    [0xFE, 11, 5],
];

#[test]
fn only_the_listed_messages_become_a_frame() {
    let mut allowed_ones = Vec::new();
    for command in 0..=u8::MAX {
        for argument in 0..=u8::MAX {
            for value in 0..6 {
                // Keys and the map have tests of their own, and so has the light before version 11, whose third byte is a value.
                let own =
                    matches!(command, 4 | 5 | 0x12) || (command, argument & 0xF0) == (7, 0x80);
                if !own && allowed(&[command, argument, value]) {
                    allowed_ones.push([command, argument, value]);
                }
            }
        }
    }
    assert_eq!(allowed_ones, ALLOWED);
    let mut longer = message(&[1]);
    longer[32] = 1;
    assert!(!guard::allowed(Family::Via, &longer));
    assert!(!guard::allowed(Family::Via, &message(&[1])[1..]));
}

#[test]
fn a_change_has_only_its_own_bytes() {
    assert!(allowed(&[7, 3, 1, 200]) && allowed(&[7, 3, 4, 10, 20]));
    for more in [
        [7, 3, 1, 200, 1, 0],
        [7, 3, 4, 10, 20, 1],
        [9, 3, 0, 1, 0, 0],
        [7, 5, 1, 200, 1, 0],
        [7, 0x80, 200, 1, 0, 0],
        [7, 0x83, 10, 20, 1, 0],
        [9, 0, 1, 0, 0, 0],
        [9, 5, 1, 0, 0, 0],
    ] {
        assert!(!allowed(&more), "{more:?}");
    }
    // Before version 11 the value comes right after the name.
    assert!(allowed(&[7, 0x80, 200]) && allowed(&[7, 0x83, 10, 20]));
    for id in (0x84..=0xFF).chain(6..0x80) {
        assert!((0..=u8::MAX).all(|v| !allowed(&[7, id, v]) && !allowed(&[9, id, v])));
    }
    assert!(allowed(&[5, 31, 31, 31, 0, 4]) && allowed(&[4, 31, 31, 31]));
    for wrong in [
        [5, 32, 0, 0, 0, 4, 0],
        [5, 0, 32, 0, 0, 4, 0],
        [5, 0, 0, 0, 0, 4, 1],
    ] {
        assert!(!allowed(&wrong), "{wrong:?}");
    }
    assert!(allowed(&[0x12, 0, 28, 28]) && allowed(&[0x12, 0xFF, 0xFE, 2]));
    for wrong in [
        [0x12, 0, 0, 0],
        [0x12, 0, 0, 30],
        [0x12, 0, 1, 28],
        [0x12, 0, 0, 3],
    ] {
        assert!(!allowed(&wrong), "{wrong:?}");
    }
}

#[test]
fn what_erases_or_unlocks_is_never_a_frame() {
    // Which keys are held, indication, the resets of the map, the memory and the macros, the
    // bootloader, the macros, the whole map, the knobs, the firmware update of one maker. Those of Vial are below.
    let never: [&[u8]; 12] = [
        &[2, 3],
        &[3, 5],
        &[6],
        &[0x0A],
        &[0x0B],
        &[0x0E],
        &[0x0F],
        &[0x10],
        &[0x13],
        &[0x15],
        &[0xAA],
        &[0xAB],
    ];
    for start in never {
        for next in 0..=u8::MAX {
            assert!(!allowed(start) && !allowed(&[start, &[next]].concat()));
            assert!(!allowed(&[start, &[0, next, 4, 0]].concat()));
        }
    }
    // Vial: its lock, the reset of its settings, and more functions of its keys. The owner opened the knobs (3, 4) and the times for
    // tapping (9 to 11) on 2026-12-26; of the settings only those that are known (`extras.rs`).
    let opened = [3, 4, 9, 0x0A, 0x0B];
    for command in (3..=u8::MAX).filter(|c| !opened.contains(c)) {
        for next in 0..=u8::MAX {
            assert!(!allowed(&[0xFE, command, next]));
        }
    }
    let known = [2, 4, 5, 6, 7, 18, 19, 20, 22, 23, 24, 25, 26, 27];
    for id in (0..=u8::MAX).filter(|id| !known.contains(id)) {
        assert!(!allowed(&[0xFE, 0x0A, id]) && !allowed(&[0xFE, 0x0B, id, 0, 1]));
    }
    // A key that starts the firmware update or erases the memory when it is pressed.
    for code in [[0x7C, 0], [0x7C, 3], [0x5C, 0], [0x5C, 0xDF]] {
        assert!(!allowed(&[5, 0, 0, 0, code[0], code[1]]));
        assert!(!allowed(&[0xFE, 4, 0, 0, 0, code[0], code[1]]));
    }
    // What a maker made of its own, and the sound. The light below, the LED matrix and the light before version 11 left
    // this list on 2026-12-24, when the coordinator opened them on the owner's general request, where two sources agree.
    for start in [[7, 0], [7, 4], [9, 4]] {
        assert!((0..=u8::MAX).all(|v| !allowed(&[start[0], start[1], v, 1])));
        assert!(!allowed(&start));
    }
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
    // The last one is whether it has a light below the keys, too.
    assert_eq!(asked.len(), 9);
    let zone = LightZone::Keys;
    let light = Light {
        effect: LightEffect::Unknown(7),
        colour: Some(Colour { r: 255, g: 0, b: 0 }),
        second: None,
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
        // The light can be changed since 2026-12-23; the others are only read.
        let changes = matches!(
            offer.field,
            InputField::Light(_) | InputField::Brightness(_)
        );
        assert_eq!(offer.read_only.is_none(), changes);
        if !changes {
            assert!(settings::change(&MODEL, 0, &settings, &setting).is_none());
        }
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
    let off = InputSetting::Brightness(zone, 0);
    // It can be changed since 2026-12-24, and nobody was seen to keep a change.
    assert!(settings::change(&MODEL, 0, &settings, &off).is_some());
    let light = [InputField::Brightness(zone), InputField::Light(zone)];
    assert_eq!(settings.not_tried, light);
    // And nobody showed that a change survives unplugging the keyboard.
    let of_light = settings.offers.iter().filter(|o| light.contains(&o.field));
    assert_eq!(of_light.map(|o| o.kept).collect::<Vec<_>>(), [false, false]);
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
    // The version, the layers, the layout twice, and each of the four lights once.
    assert_eq!(asked.len(), 8);
    let layers = value(&settings, InputField::Layers);
    assert_eq!(layers, Some(Err(ReadError::NotReported)));
    let layout = value(&settings, InputField::LayoutOptions);
    assert_eq!(layout, Some(Err(ReadError::NoReply)));
    assert_eq!(settings.offers.len(), 2);
}

#[test]
fn a_keyboard_with_a_backlight_only_tells_that_one() {
    let (settings, asked) = talk(|sent| {
        Some(match sent {
            [1, ..] => message(&[1, 0, 12]),
            [8, 1, 1, ..] => message(&[8, 1, 1, 255]),
            [8, 1, 2, ..] => message(&[8, 1, 2, 1]),
            _ => refused(sent),
        })
    });
    assert_eq!(
        asked[3..],
        [vec![8, 3, 1], vec![8, 1, 1], vec![8, 1, 2], vec![8, 2, 1]]
    );
    let zone = LightZone::Keys;
    let light = Light {
        effect: LightEffect::Breathing,
        colour: None,
        second: None,
        speed: None,
    };
    let light =
        value(&settings, InputField::Light(zone)) == Some(Ok(InputSetting::Light(zone, light)));
    assert!(light);
    let brightness = value(&settings, InputField::Brightness(zone));
    assert_eq!(brightness, Some(Ok(InputSetting::Brightness(zone, 100))));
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
        for _ in 0..100 {
            if dialog.next().is_some() {
                dialog.answer(answers.next().unwrap());
            }
        }
        prop_assert_eq!(dialog.next(), None);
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
