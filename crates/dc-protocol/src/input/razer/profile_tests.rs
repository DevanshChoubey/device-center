//! Which stored profile a mouse uses: showing it, choosing it, and changing the settings of the one in use. The mouse
//! is the made-up one of `settings_tests`.

use dc_core::ReadError;
use dc_core::input::{Colour, Dpi, DpiStages, InputField, InputSetting, LightEffect};
use dc_core::input::{LightZone, Limits, Offer, WheelMode};

use super::offers::Polling;
use super::settings::{self as wire, Command};
use super::settings_tests::{Mood, Mouse, V3_PRO, light, model, read_from, refused, talk};
use super::*;
use crate::input::settings::{Settings, change};

/// The mice whose profile can be chosen.
const CHOSEN: [u16; 5] = [0x0099, 0x00AA, 0x00AB, 0x00CC, 0x00CD];

fn offer(said: &Settings, field: InputField) -> &Offer {
    said.offers.iter().find(|o| o.field == field).unwrap()
}

fn value(said: &Settings, field: InputField) -> Result<InputSetting, ReadError> {
    said.values.iter().find(|v| v.0 == field).unwrap().1.clone()
}

/// Reads the mouse, then changes a setting: its value and offer afterwards, and the commands it got for the change.
fn set_on(
    product: u16,
    mouse: &mut Mouse,
    setting: &InputSetting,
) -> (Result<InputSetting, ReadError>, Option<String>, Vec<u16>) {
    let seen = read_from(product, mouse);
    mouse.got.clear();
    let dialog = change(model(product), 0, &seen, setting).unwrap();
    let said = talk(dialog, mouse);
    let read_only = said.offers[0].read_only.clone();
    let value = said.values[0].1.clone();
    (value, read_only, std::mem::take(&mut mouse.got))
}

fn stages(values: &[u16]) -> InputSetting {
    let stages = values.iter().map(|v| Dpi { x: *v, y: *v }).collect();
    InputSetting::DpiStages(DpiStages { stages, active: 1 })
}

fn of_the_wheel() -> [InputSetting; 3] {
    [
        InputSetting::Wheel(WheelMode::Free),
        InputSetting::WheelAcceleration(true),
        InputSetting::SmartReel(false),
    ]
}

fn dpi_and_lights() -> [InputSetting; 4] {
    let red = Some(Colour { r: 255, g: 0, b: 0 });
    [
        InputSetting::Dpi(Dpi { x: 1200, y: 800 }),
        stages(&[400, 900, 1600, 3200, 6400]),
        InputSetting::Brightness(LightZone::Logo, 50),
        InputSetting::Light(LightZone::Wheel, light(LightEffect::Static, red)),
    ]
}

// derived-doc: gh123man/OpenSnek 9fc182bc, docs/protocol/USB_PROTOCOL.md L643-L675, and freddirty/basilisk-profiler
// 3257c3ef, docs/basilisk-v3-pro-protocol.md L131-L133, read 2026-12-23: what a real Basilisk V3 Pro took and said.
#[test]
fn the_reports_and_lists_are_the_ones_of_a_real_mouse() {
    let set = |n| wire::set(Polling::Classic, &InputSetting::Profile(n), 1, 1).unwrap();
    assert_eq!(set(2), [Command::new(0x0504, 1, vec![3])]);
    assert_eq!(set(0), [Command::new(0x0504, 1, vec![1])]);
    assert_eq!(
        wire::set(Polling::Classic, &InputSetting::Profile(5), 1, 1),
        None
    );
    assert_eq!(wire::profiles(&[5, 1, 3, 0, 0, 0]), Ok(vec![1, 3]));
    assert_eq!(wire::profiles(&[5, 1, 2, 3, 4, 5]), Ok(vec![1, 2, 3, 4, 5]));
    assert_eq!(wire::profiles(&[5, 1, 0, 0, 0, 0]), Ok(vec![1]));
}

// derived-doc: freddirty/basilisk-profiler 3257c3ef, docs/basilisk-v3-pro-protocol.md L129, and geezmolycos/razerqdhid
// 4363a883, docs/cmd_profile-en.md, read 2026-12-23.
#[test]
fn each_profile_has_its_light() {
    let of = |product, n| profile_light(model(product), n);
    let all: Vec<_> = (0..=6).map(|n| of(V3_PRO, n)).collect();
    let named = ["white", "red", "green", "blue", "cyan"].map(Some);
    assert_eq!((all[0], all[6]), (None, None));
    assert_eq!(all[1..6], named);
    assert_eq!(of(0x00CC, 1), None);
}

#[test]
fn a_list_that_cannot_be_is_an_error() {
    for list in [
        &[][..],
        &[0, 1],
        &[6, 1, 2],
        &[5, 0, 0, 0, 0, 0],
        &[5, 1, 1, 0],
        &[5, 1, 6, 0],
        &[3, 1, 4, 0],
    ] {
        assert!(wire::profiles(list).is_err(), "{list:?}");
    }
}

#[test]
fn only_whole_reports_about_stored_profiles_pass_the_guard() {
    let passes = |id, length, a: &[u8]| {
        let bytes = report(0x1F, &Command::new(id, length, a.to_vec()));
        Frame::new(Family::Razer, bytes).is_ok()
    };
    for profile in 1..=5 {
        assert!(passes(0x0504, 1, &[profile]));
    }
    assert!(passes(0x0581, 6, &[]) && passes(0x0581, 0x10, &[]));
    refused(0x0504, 1, &[0]);
    refused(0x0504, 1, &[6]);
    refused(0x0504, 1, &[1, 1]);
    refused(0x0504, 2, &[1, 0]);
    refused(0x0504, 0, &[]);
    refused(0x0581, 6, &[1]);
    refused(0x0581, 1, &[]);
    // New, delete, name, reset.
    for id in [0x0502, 0x0503, 0x0508, 0x050B] {
        assert!(NEVER_SENT.iter().any(|n| n.command == id));
        refused(id, 1, &[2]);
    }
    // The other profiles keep exactly five stages.
    let row = |n| [n, 3, 32, 3, 32, 0, 0];
    let table = |profile, count: u8| {
        let rows = (1..=count).flat_map(row);
        [profile, 1, count]
            .into_iter()
            .chain(rows)
            .collect::<Vec<u8>>()
    };
    assert!(passes(0x0406, 0x26, &table(1, 3)) && passes(0x0406, 0x26, &table(2, 5)));
    refused(0x0406, 0x26, &table(2, 3));
    // Its polling rate is kept per profile only on one mouse, and was changed only in the first.
    refused(0x000E, 2, &[2, 1]);
}

#[test]
fn the_profile_in_use_and_the_ones_to_choose_from_are_shown() {
    for product in CHOSEN {
        let mut mouse = Mouse::new(Mood::Well, 3);
        mouse.has = vec![1, 3];
        let said = read_from(product, &mut mouse);
        let offer = offer(&said, InputField::Profile);
        assert_eq!(offer.limits, Limits::Choices(vec![0, 2]), "{product:04X}");
        assert_eq!(offer.read_only, None);
        assert_eq!(
            value(&said, InputField::Profile),
            Ok(InputSetting::Profile(2))
        );
        // Not one that is not set up.
        assert!(change(model(product), 0, &said, &InputSetting::Profile(1)).is_none());
    }
    // One of which nobody showed that it can be told.
    let said = read_from(0x00E8, &mut Mouse::new(Mood::Well, 1));
    assert!(said.offers.iter().all(|o| o.field != InputField::Profile));
}

#[test]
fn without_a_choice_the_profile_is_only_shown() {
    let mut mouse = Mouse::new(Mood::Well, 1);
    mouse.has = vec![1];
    let said = read_from(V3_PRO, &mut mouse);
    let why = offer(&said, InputField::Profile).read_only.clone().unwrap();
    assert!(why.contains("only this profile"), "{why}");
    // A list without the one in use is not understood, nor is an empty one.
    for has in [vec![2, 3], vec![]] {
        mouse.has = has;
        let said = read_from(V3_PRO, &mut mouse);
        let offer = offer(&said, InputField::Profile);
        assert_eq!(offer.limits, Limits::Choices(vec![]));
        assert!(offer.read_only.is_some());
        assert_eq!(
            value(&said, InputField::Profile),
            Ok(InputSetting::Profile(0))
        );
    }
}

#[test]
fn another_profile_is_chosen_and_asked_for_again() {
    for product in CHOSEN {
        let mut mouse = Mouse::new(Mood::Well, 1);
        let to = InputSetting::Profile(3);
        let (value, why, got) = set_on(product, &mut mouse, &to);
        assert_eq!((value, why), (Ok(to), None));
        assert_eq!(got, [wire::PROFILES, wire::SET_PROFILE, wire::PROFILE]);
    }
}

#[test]
fn a_profile_that_is_gone_is_not_chosen_and_a_refusal_is_told() {
    let to = InputSetting::Profile(3);
    let mut mouse = Mouse::new(Mood::Well, 1);
    let seen = read_from(V3_PRO, &mut mouse);
    mouse.has = vec![1, 2];
    mouse.got.clear();
    let said = talk(change(model(V3_PRO), 0, &seen, &to).unwrap(), &mut mouse);
    assert_eq!(mouse.got, [wire::PROFILES, wire::PROFILE]);
    assert_eq!(said.values[0].1, Ok(InputSetting::Profile(0)));
    assert!(said.offers[0].read_only.is_some());

    let (value, why, got) = set_on(V3_PRO, &mut Mouse::new(Mood::Stubborn, 1), &to);
    assert_eq!(value, Ok(InputSetting::Profile(0)));
    assert!(why.unwrap().contains("refused"));
    assert_eq!(got.iter().filter(|id| **id == wire::SET_PROFILE).count(), 1);
    // One that takes it and stays where it is.
    let (value, why, _) = set_on(V3_PRO, &mut Mouse::new(Mood::Forgetful, 1), &to);
    assert_eq!((value, why), (Ok(InputSetting::Profile(0)), None));
}

#[test]
fn a_setting_is_changed_in_the_profile_in_use_and_nowhere_else() {
    for product in CHOSEN {
        for setting in dpi_and_lights() {
            let mut mouse = Mouse::new(Mood::Well, 3);
            let before = mouse.says.clone();
            let (value, why, got) = set_on(product, &mut mouse, &setting);
            assert_eq!((value, why), (Ok(setting.clone()), None), "{product:04X}");
            assert_eq!(got.first(), Some(&wire::PROFILE));
            assert_eq!(got.iter().filter(|id| **id & 0x80 == 0).count(), 1);
            let changed = mouse.says.iter().filter(|s| before[s.0] != *s.1);
            let mut profiles: Vec<u8> = changed.map(|s| s.0.1).collect();
            profiles.sort_unstable();
            assert_eq!(profiles, [0, 3], "{setting:?}");
            // After the change: the stored value, the profile, and what the mouse does now.
            let write = got.iter().position(|id| id & 0x80 == 0).unwrap();
            let asked = got[write] | 0x80;
            assert_eq!(got[write + 1..], [asked, wire::PROFILE, asked]);
        }
    }
}

#[test]
fn the_wheel_is_changed_in_another_profile_only_where_that_was_seen() {
    for setting in of_the_wheel() {
        for product in [0x0099, 0x00AA, V3_PRO] {
            let mut mouse = Mouse::new(Mood::Well, 2);
            let (value, why, _) = set_on(product, &mut mouse, &setting);
            assert_eq!((value, why), (Ok(setting.clone()), None));
        }
        // Of the 35K one source says that the wheel is not kept per profile.
        let mut mouse = Mouse::new(Mood::Well, 2);
        let seen = read_from(0x00CC, &mut mouse);
        assert!(change(model(0x00CC), 0, &seen, &setting).is_none());
        let why = offer(&seen, setting.field()).read_only.clone().unwrap();
        assert!(
            why.contains("profile 2") && why.contains("profile 1"),
            "{why}"
        );
    }
}

#[test]
fn a_change_that_is_only_live_or_only_stored_is_not_confirmed() {
    let setting = InputSetting::Brightness(LightZone::Logo, 50);
    let asked = (wire::BRIGHTNESS, 3, 4);
    for keeps in [asked, (wire::BRIGHTNESS, 0, 4)] {
        let mut mouse = Mouse::new(Mood::Well, 3);
        let seen = read_from(V3_PRO, &mut mouse);
        let mut dialog = change(model(V3_PRO), 0, &seen, &setting).unwrap();
        let old = mouse.says[&keeps].clone();
        while let Some(next) = dialog.next() {
            let said = mouse.reply(next.frame.unwrap().bytes());
            mouse.says.insert(keeps, old.clone());
            dialog.answer(&said);
        }
        let old = Ok(InputSetting::Brightness(LightZone::Logo, 33));
        assert_eq!(dialog.settings().values[0].1, old);
    }
}

#[test]
fn a_profile_that_changes_meanwhile_stops_or_unsettles_the_change() {
    for setting in dpi_and_lights().into_iter().chain(of_the_wheel()) {
        // Before the change: nothing is written.
        let mut mouse = Mouse::new(Mood::Well, 3);
        let seen = read_from(V3_PRO, &mut mouse);
        let mut mouse = Mouse::new(Mood::Well, 2);
        let said = talk(
            change(model(V3_PRO), 0, &seen, &setting).unwrap(),
            &mut mouse,
        );
        assert!(mouse.got.iter().all(|id| id & 0x80 != 0), "{setting:?}");
        let why = said.offers[0].read_only.clone().unwrap();
        assert!(why.contains("profile 2"), "{why}");
        // Right after it: nobody can say what the mouse does with it.
        let (value, _, _) = set_on(V3_PRO, &mut Mouse::new(Mood::Pressed, 3), &setting);
        assert_eq!(value, Err(ReadError::NotReadYet), "{setting:?}");
    }
}

#[test]
fn another_profile_keeps_five_stages() {
    let mut mouse = Mouse::new(Mood::Well, 2);
    let (value, why, got) = set_on(V3_PRO, &mut mouse, &stages(&[400, 800]));
    assert!(got.iter().all(|id| id & 0x80 != 0));
    assert_ne!(value, Ok(stages(&[400, 800])));
    assert!(why.unwrap().contains("always has 5"));
    let (value, _, _) = set_on(V3_PRO, &mut Mouse::new(Mood::Well, 1), &stages(&[400, 800]));
    assert_eq!(value, Ok(stages(&[400, 800])));
}
