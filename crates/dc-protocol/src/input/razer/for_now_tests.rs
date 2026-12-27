//! Changes that only last until the mouse loses power, with the made-up mouse of `settings_tests.rs`.

use dc_core::ReadError;
use dc_core::input::{
    Colour, Dpi, InputField, InputSetting, LightEffect, LightZone, Offer, Unstored,
};

use super::settings::{self as wire};
use super::settings_tests::{Mood, Mouse, V3_PRO, known, light, model};
use super::{ARGUMENTS, CLASS, ID, LENGTH, STATUS, TRANSACTION, report};
use crate::input::settings::Settings;
use crate::input::unstored::MOVED;
use crate::input::{Frame, unstored};

const BLUE: Colour = Colour { r: 0, g: 0, b: 255 };

fn dpi(value: u16) -> InputSetting {
    InputSetting::Dpi(Dpi { x: value, y: value })
}

/// Every kind of change that such a mouse does not store.
fn changes() -> [InputSetting; 3] {
    [
        dpi(1200),
        InputSetting::Brightness(LightZone::Logo, 50),
        InputSetting::Light(LightZone::Logo, light(LightEffect::Static, Some(BLUE))),
    ]
}

/// The profile that each change went to, by what was sent.
struct Heard {
    mouse: Mouse,
    changes: Vec<(u16, u8)>,
}

fn set(product: u16, setting: &InputSetting, mouse: Mouse) -> (Settings, Heard) {
    let mut heard = Heard {
        mouse,
        changes: Vec::new(),
    };
    let model = model(product);
    let mut dialog = unstored::change(model, 0, &known(product), setting).unwrap();
    let mut last = Vec::new();
    for _ in 0..100 {
        let Some(next) = dialog.next() else {
            return (dialog.settings(), heard);
        };
        if let Some(frame) = next.frame {
            let bytes = frame.bytes();
            assert!(frame.keeps_nothing());
            if bytes[ID] & 0x80 == 0 {
                let id = u16::from_be_bytes([bytes[CLASS], bytes[ID]]);
                heard.changes.push((id, bytes[ARGUMENTS.start]));
            }
            last = heard.mouse.reply(bytes);
        }
        dialog.answer(&last);
    }
    panic!("the dialog does not end");
}

fn result(mut said: Settings) -> (Result<InputSetting, ReadError>, Offer) {
    (said.values.remove(0).1, said.offers.remove(0))
}

#[test]
fn only_what_the_mouse_does_now_is_changed_and_no_profile() {
    for product in [0x0099, 0x00AA, V3_PRO, 0x00CC, 0x00CD] {
        for setting in changes() {
            let before = Mouse::new(Mood::Well, 2).says;
            let (said, heard) = set(product, &setting, Mouse::new(Mood::Well, 2));
            let (value, offer) = result(said);
            assert_eq!((value, offer.read_only), (Ok(setting.clone()), None));
            // One change, with the profile 0.
            assert_eq!(heard.changes.len(), 1, "{setting:?}");
            assert_eq!(heard.changes[0].1, 0, "{setting:?}");
            // What is stored in the five profiles is as it was.
            let stored = |m: &std::collections::BTreeMap<(u16, u8, u8), Vec<u8>>| -> Vec<_> {
                m.clone()
                    .into_iter()
                    .filter(|((_, p, _), _)| *p != 0)
                    .collect()
            };
            assert_eq!(stored(&heard.mouse.says), stored(&before));
        }
    }
}

#[test]
fn a_mouse_that_stores_it_all_the_same_gets_its_old_value_and_the_setting_closes() {
    let setting = dpi(1200);
    let mouse = Mouse::new(Mood::Stores, 2);
    let (value, offer) = result(set(V3_PRO, &setting, mouse).0);
    assert_eq!(value, Ok(dpi(1600)));
    assert_eq!(offer.read_only.as_deref(), Some(MOVED));
}

#[test]
fn a_value_that_is_there_already_is_not_sent() {
    let (said, heard) = set(V3_PRO, &dpi(1600), Mouse::new(Mood::Well, 1));
    assert_eq!(result(said).0, Ok(dpi(1600)));
    assert_eq!(heard.changes, []);
}

#[test]
fn a_change_is_not_done_until_the_mouse_says_so() {
    let setting = dpi(1200);
    let told = |mood| result(set(V3_PRO, &setting, Mouse::new(mood, 1)).0).0;
    assert_eq!(told(Mood::Forgetful), Ok(dpi(1600)));
    assert_eq!(told(Mood::Stubborn), Ok(dpi(1600)));
    assert_eq!(told(Mood::Slow), Ok(setting.clone()));
    assert!(told(Mood::Asleep).is_err());
    let mut dialog = unstored::change(model(V3_PRO), 0, &known(V3_PRO), &setting).unwrap();
    while dialog.next().is_some() {
        dialog.answer(&[]);
    }
    assert!(dialog.settings().values[0].1.is_err());
}

#[test]
fn a_mouse_of_which_it_is_not_known_has_no_such_change() {
    // The light of the 35K was only read, and of the Viper V2 Pro nobody looked at what is stored.
    let open = |product: u16| unstored::of(model(product), &known(product));
    assert_eq!(open(0x00CB), [(InputField::Dpi, Unstored::Any)]);
    assert_eq!(open(0x00A6), []);
    let known = known(0x00CB);
    let light = &changes()[2];
    assert!(unstored::change(model(0x00CB), 0, &known, light).is_none());
}

#[test]
fn a_change_of_a_profile_is_refused_when_it_is_to_be_gone_with_the_power() {
    let setting = dpi(1200);
    // The usual change goes to the profile in use: the guard takes it, and says that it is stored.
    let known = known(V3_PRO);
    let mut mouse = Mouse::new(Mood::Well, 1);
    let mut usual = crate::input::settings::change(model(V3_PRO), 0, &known, &setting).unwrap();
    let mut stored = Vec::new();
    let mut last = Vec::new();
    while let Some(next) = usual.next() {
        if let Some(frame) = next.frame {
            if frame.bytes()[ID] & 0x80 == 0 {
                assert!(!frame.keeps_nothing());
                stored.push(frame.bytes().to_vec());
            }
            last = mouse.reply(frame.bytes());
        }
        usual.answer(&last);
    }
    assert_eq!(stored.len(), 1);
    for bytes in stored {
        assert_ne!(bytes[ARGUMENTS.start], 0);
        assert!(Frame::razer_for_now(V3_PRO, bytes).is_err());
    }
}

#[test]
fn the_guard_takes_only_whole_reports_with_the_profile_0() {
    let ours = {
        let command = wire::Command::new(wire::SET_DPI, 7, vec![0, 4, 0xB0, 4, 0xB0, 0, 0]);
        report(0x1F, &command)
    };
    assert!(Frame::razer_for_now(V3_PRO, ours.clone()).is_ok());
    // The general way does not take it, and neither does another mouse.
    assert!(Frame::new(crate::input::Family::Razer, ours.clone()).is_err());
    assert!(Frame::razer_for_now(0x00A6, ours.clone()).is_err());
    for at in [STATUS, TRANSACTION, LENGTH, CLASS, ID, ARGUMENTS.start] {
        let mut other = ours.clone();
        other[at] = other[at].wrapping_add(1);
        // Any transaction id would do; the sum at the end is not of it.
        if at != TRANSACTION {
            assert!(Frame::razer_for_now(V3_PRO, other).is_err(), "{at}");
        }
    }
    let polling = wire::Command::new(wire::SET_POLLING, 1, vec![1]);
    assert!(Frame::razer_for_now(V3_PRO, report(0x1F, &polling)).is_err());
}
