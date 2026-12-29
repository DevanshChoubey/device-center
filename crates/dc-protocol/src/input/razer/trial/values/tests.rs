//! Against a mouse made up here, laid out as the sources of each command say. No real device was asked.

use super::super::tests::{changes, has as offers, look_at, send_to, settings};
use super::*;
use crate::input::guard::{Frame, never_sent, sent};
use crate::input::razer::settings_tests::{Mood, Mouse, model, talk};
use crate::input::razer::{lists, report};
use crate::input::settings::change;
use crate::input::trial::TRIED;

/// Each with a model, the bytes of the change, and what the old value is in words of the program.
fn cases() -> Vec<(Value, u16, Vec<u8>, InputSetting)> {
    let more = |more, value| InputSetting::More(more, value);
    vec![
        (
            Value::WheelModes,
            0x00E2,
            vec![1, 2],
            InputSetting::Wheel(WheelMode::Steps),
        ),
        (
            Value::ReceiverLamp,
            0x00C1,
            vec![2],
            InputSetting::ReceiverLamp(LampShows::Connection),
        ),
        (
            Value::DimOnBattery,
            0x025C,
            vec![0, 1, 0, 60, 20],
            more(More::DimOnBattery, 300),
        ),
        (
            Value::TunedPresses,
            0x026C,
            vec![0, 0x14, 0, 0x28],
            more(More::TunedPresses, 0),
        ),
        (Value::Dial, 0x02B3, vec![1, 1, 2, 9], more(More::Dial, 0)),
    ]
}

#[test]
fn each_value_is_tried_once_and_goes_back_byte_for_byte() {
    for (value, product, bytes, old) in cases() {
        let trial = Trial::Value(value);
        let mut mouse = Mouse::new(Mood::Well, 1);
        let before = look_at(product, trial, &mut mouse).before.unwrap();
        assert_eq!(changes(&mouse), [] as [u16; 0], "{value:?}");
        assert_eq!(before.setting(), Some(old), "{value:?}");
        let sent = send_to(product, &before, Send::Try(1), &mut mouse);
        assert!(sent.has_it, "{value:?}");
        let end = 8 + bytes.len();
        assert_eq!(sent.sent.unwrap()[8..end], bytes, "{value:?}");
        assert_eq!(changes(&mouse), [tried(value).command]);
        let back = send_to(product, &before, Send::Back, &mut mouse);
        assert!(back.has_it, "{value:?}");
        let now = look_at(product, trial, &mut mouse).before.unwrap();
        assert_eq!(now.old(), before.old(), "{value:?}");
    }
}

#[test]
fn only_after_a_yes_it_is_a_setting_of_this_firmware() {
    for (value, product, _, old) in cases() {
        let trial = Trial::Value(value);
        let mut mouse = Mouse::new(Mood::Well, 1);
        let (plain, trials) = settings(product, &[], &mut mouse);
        assert!(!offers(&plain, field(value)), "{value:?}");
        assert!(trials.contains(&trial), "{value:?}");
        let asked = tried(value).question.unwrap();
        assert!(!mouse.got.contains(&asked), "{value:?}");
        let yes = look_at(product, trial, &mut mouse)
            .before
            .unwrap()
            .opened(1);
        let (open, _) = settings(product, std::slice::from_ref(&yes), &mut mouse);
        assert!(offers(&open, field(value)), "{value:?}");
        let mut now = open.values.iter().filter(|(f, _)| *f == field(value));
        assert_eq!(now.next().unwrap().1, Ok(old.clone()), "{value:?}");
        // Another one can then be chosen, and it is read back.
        let to = other(&old).unwrap();
        let mut dialog = change(model(product), 0, &open, &to).unwrap();
        dialog.open(std::slice::from_ref(&yes));
        let after = talk(dialog, &mut mouse);
        assert_eq!(after.values.last().unwrap().1, Ok(to.clone()), "{value:?}");
        // With another firmware it is closed again.
        mouse.says.insert((wire::FIRMWARE, 0, 0), vec![3, 0]);
        let (closed, trials) = settings(product, std::slice::from_ref(&yes), &mut mouse);
        assert!(
            !offers(&closed, field(value)) && trials.contains(&trial),
            "{value:?}"
        );
        mouse.got.clear();
        let mut dialog = change(model(product), 0, &open, &old).unwrap();
        dialog.open(&[yes]);
        talk(dialog, &mut mouse);
        assert_eq!(changes(&mouse), [] as [u16; 0], "{value:?}");
    }
}

#[test]
fn a_value_that_nobody_knows_is_not_touched() {
    // A light that gets as dark as nobody named; numbers for no way of pressing.
    for (value, product, id, says) in [
        (
            Value::DimOnBattery,
            0x025A,
            plain::DIM,
            vec![0, 1, 0, 60, 50],
        ),
        (
            Value::TunedPresses,
            0x026B,
            plain::PRESSES,
            vec![0, 1, 0, 2],
        ),
        (Value::ReceiverLamp, 0x00C1, plain::LAMP, vec![9]),
    ] {
        let mut mouse = Mouse::new(Mood::Well, 1);
        mouse.says.insert((id, 0, 0), says);
        let heard = look_at(product, Trial::Value(value), &mut mouse);
        assert_eq!((heard.before, heard.sent), (None, None), "{value:?}");
    }
    let mut mouse = Mouse::new(Mood::Well, 1);
    mouse.says.insert((plain::DIAL, 1, 0), vec![1, 12, 0, 0]);
    let heard = look_at(0x02B3, Trial::Value(Value::Dial), &mut mouse);
    assert_eq!(heard.before, None);
}

#[test]
fn what_is_not_read_back_did_not_work() {
    for (value, product, ..) in cases() {
        let trial = Trial::Value(value);
        let before = look_at(product, trial, &mut Mouse::new(Mood::Well, 1))
            .before
            .unwrap();
        for mood in [Mood::Forgetful, Mood::Stubborn] {
            let mut mouse = Mouse::new(mood, 1);
            let heard = send_to(product, &before, Send::Try(1), &mut mouse);
            assert!(!heard.has_it && heard.sent.is_some(), "{value:?} {mood:?}");
            assert_eq!(changes(&mouse).len(), 1, "a change is sent once");
        }
        let mut mouse = Mouse::new(Mood::Slow, 1);
        assert!(send_to(product, &before, Send::Try(1), &mut mouse).has_it);
        let mut asleep = Mouse::new(Mood::Asleep, 1);
        assert_eq!(look_at(product, trial, &mut asleep).before, None);
        // Changed by another program since: nothing is sent.
        let mut mouse = Mouse::new(Mood::Well, 1);
        send_to(product, &before, Send::Try(1), &mut mouse);
        let heard = send_to(product, &before, Send::Try(1), &mut mouse);
        assert_eq!((heard.refused, heard.sent), (Some(NotSent::Changed), None));
    }
}

#[test]
fn a_wheel_is_only_changed_in_the_first_profile() {
    let mut mouse = Mouse::new(Mood::Well, 3);
    let heard = look_at(0x00E3, Trial::Value(Value::WheelModes), &mut mouse);
    assert_eq!(heard.refused, Some(NotSent::NotInThisProfile));
    assert_eq!(heard.before, None);
}

// A command that is on the list of trials alone never goes out as an ordinary one.
#[test]
fn the_commands_of_this_list_are_on_no_other() {
    for only in ONLY_HERE {
        assert!(
            sent(Family::Razer)
                .iter()
                .all(|s| s.command != only.command)
        );
        assert!(
            never_sent(Family::Razer)
                .iter()
                .all(|n| n.command != only.command)
        );
        assert!(only.proofs.iter().all(|p| p.url.contains("/blob/")));
    }
    let _ = lists::SENT;
    for (value, product, ..) in cases() {
        let entry = tried(value);
        assert!(TRIED.contains(&entry), "{value:?}");
        let has = has::of(product).unwrap();
        let open = has.opened(field(value));
        let ask = wire::ask(open.ways(), field(value), FIRST).unwrap();
        if ONLY_HERE.iter().any(|s| s.command == ask.id) {
            assert!(Turn::new(has, ask.clone(), 1).is_none(), "{value:?}");
            let bytes = report(open.id_for(&ask), &ask);
            assert!(Frame::new(Family::Razer, bytes).is_err(), "{value:?}");
        }
        assert!(Turn::new(&open, ask, 1).is_some(), "{value:?}");
    }
}

#[test]
fn every_model_of_the_list_is_known_and_has_it_not_yet() {
    for (trial, products) in MODELS {
        for product in *products {
            let has = has::of(*product).unwrap_or_else(|| panic!("{product:04X}"));
            if let Trial::Value(value) = trial {
                assert!(
                    !has.fields().contains(&field(*value)),
                    "{product:04X} {value:?}"
                );
            } else {
                assert!(has.choose.is_none(), "{product:04X}");
            }
            let all = with(*product, |_| true).unwrap();
            assert_eq!(
                all.fields().len(),
                has.fields().len() + of_product(*product).len()
            );
            assert!(
                super::super::WITH
                    .iter()
                    .all(|(_, h)| !h.products.contains(product))
            );
        }
    }
}

#[test]
fn a_keyboard_changes_its_profile_only_when_it_has_a_second_one() {
    let trial = Trial::KeyboardProfile;
    let mut keyboard = Mouse::new(Mood::Well, 2);
    let before = look_at(0x02B0, trial, &mut keyboard).before.unwrap();
    assert_eq!(before.setting(), Some(InputSetting::Profile(1)));
    let heard = send_to(0x02B0, &before, Send::Try(1), &mut keyboard);
    assert!(heard.has_it && keyboard.used == 3);
    assert!(send_to(0x02B0, &before, Send::Back, &mut keyboard).has_it);
    assert_eq!(keyboard.used, 2);
    let mut keyboard = Mouse::new(Mood::Well, 1);
    keyboard.has = vec![1];
    let heard = look_at(0x02B0, trial, &mut keyboard);
    assert_eq!(heard.refused, Some(NotSent::OnlyOne));
}

// It waits for the owner: a trial or a setting of a mouse must not let it through by any way.
#[test]
fn the_lift_off_distance_is_never_sent() {
    let sets = Command::new(0x0B0B, 4, vec![0, 4, 1, 2]);
    let asks = Command::new(0x0B8B, 4, vec![0, 4]);
    for command in [sets, asks] {
        assert!(!wire::within(&command));
        let bytes = report(0x1F, &command);
        assert!(listed(&bytes).is_none());
        assert!(Frame::new(Family::Razer, bytes).is_err());
    }
    let never = lists::NEVER_SENT;
    assert!(never.iter().any(|n| n.command == 0x0B0B));
    for product in [0x00C0, 0x00C1, 0x00E5, 0x00E6] {
        let has = has::of(product).unwrap();
        assert!(!has.fields().contains(&InputField::LiftOff));
    }
}
