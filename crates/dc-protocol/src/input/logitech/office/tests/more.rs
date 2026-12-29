//! The keys that are switched off, the system the keys are for, how long the light stays on, and how strongly a mouse shakes. Synthetic,
//! laid out as Logitech's papers on 4521 (version 0), 4531 (version 1), 4600 (version 0) and 1982 (version 3) say (derived-doc: mevdschee/logirgb 210216ec,
//! `research/drive-download.zip`, read 2026-12-28), and for 19B0 as `OpenMouse` recorded it from Options+ and a real MX Master 4
//! (derived-upstream: `mouse-protocol` ef29e64d, `src/logitech/haptics.ts` L1-L48).

use dc_core::input::{KeySystems, LitWhile, LockKey};

use super::*;
use crate::input::logitech::wire::{CROWN, DISABLE_KEYS, HAPTICS, MULTI_PLATFORM};

fn number(settings: &Settings, field: InputField) -> Option<&Limits> {
    let offer = settings.offers.iter().find(|o| o.field == field);
    offer.filter(|o| o.read_only.is_none()).map(|o| &o.limits)
}

fn off(key: LockKey, on: bool) -> InputSetting {
    InputSetting::KeyOff(key, on)
}

#[test]
fn only_the_keys_that_the_keyboard_names_can_be_switched_off() {
    // An MX Keys Mini has Caps Lock, Insert and the Windows key; Insert is off.
    let mut mini = fake(&[(DISABLE_KEYS, &[0x19, 0x08])]);
    let settings = read_of(KEYS, &mut mini);
    let now: Vec<_> = settings
        .values
        .iter()
        .map(|(_, v)| v.clone().unwrap())
        .collect();
    assert_eq!(
        now,
        [
            off(LockKey::CapsLock, false),
            off(LockKey::Insert, true),
            off(LockKey::Windows, false)
        ]
    );
    // It can be lost when the keyboard is switched off, and nobody is known to have tried it here.
    assert!(settings.offers.iter().all(|o| !o.kept));
    assert_eq!(settings.not_tried.len(), 3);
    assert_eq!(set(KEYS, &mut mini, &off(LockKey::NumLock, true)), None);
    assert_eq!(mini.written, []);
}

#[test]
fn a_key_is_switched_off_and_the_others_stay_as_they_are() {
    for product in [KEYS, BOLT] {
        let mut keys = fake(&[(DISABLE_KEYS, &[0x1F, 0x08])]);
        let windows = off(LockKey::Windows, true);
        let after = set(product, &mut keys, &windows).unwrap();
        assert_eq!(value(&after, windows.field()), Some(windows));
        let insert = off(LockKey::Insert, false);
        let after = set(product, &mut keys, &insert).unwrap();
        assert_eq!(value(&after, insert.field()), Some(insert));
        let sent = |keys| (DISABLE_KEYS, vec![keys, 0, 0]);
        assert_eq!(keys.written, [sent(0x18), sent(0x10)]);
    }
}

#[test]
fn a_keyboard_that_does_not_switch_a_key_off_says_so() {
    let mut keys = fake(&[(DISABLE_KEYS, &[0x1F, 0])]);
    keys.obeys = false;
    let caps = off(LockKey::CapsLock, true);
    let after = set(KEYS, &mut keys, &caps).unwrap();
    assert_eq!(
        value(&after, caps.field()),
        Some(off(LockKey::CapsLock, false))
    );
    assert_eq!(keys.written.len(), 1);
}

#[test]
fn keys_that_the_paper_does_not_name_leave_all_of_them_alone() {
    // One that is off has no name, or the keyboard does not say that it can be.
    for held in [[0x3F, 0x20], [0x0F, 0x10], [0, 0]] {
        let settings = read_of(KEYS, &mut fake(&[(DISABLE_KEYS, &held)]));
        assert_eq!(settings.offers, [], "{held:?}");
    }
}

/// What the paper gives as its example: three ways of the keys, in four parts; this is the second computer, with the second way.
fn systems() -> Fake {
    let mut fake = fake(&[(MULTI_PLATFORM, &[3, 0, 3, 4, 4, 1, 1])]);
    fake.ways = vec![
        [0, 0, 0x15, 0, 0, 0, 0, 0],
        [1, 1, 0x20, 0, 0, 0, 0, 0],
        [1, 2, 0x40, 0, 0, 0, 2, 4],
        [2, 3, 0x40, 0, 2, 5, 0, 0],
    ];
    fake
}

#[test]
fn the_system_is_chosen_for_the_computer_the_keyboard_is_with() {
    for product in [KEYS, BOLT] {
        let mut keys = systems();
        let settings = read_of(product, &mut keys);
        let all = Limits::Choices(vec![0x1500, 0x6000, 0x4000]);
        assert_eq!(number(&settings, InputField::KeySystem), Some(&all));
        let now = InputSetting::KeySystem(KeySystems(0x6000));
        assert_eq!(value(&settings, InputField::KeySystem), Some(now));
        let windows = InputSetting::KeySystem(KeySystems(0x1500));
        let after = set(product, &mut keys, &windows).unwrap();
        assert_eq!(value(&after, InputField::KeySystem), Some(windows));
        // The number of the computer, and of the way.
        assert_eq!(keys.written, [(MULTI_PLATFORM, vec![1, 0, 0])]);
    }
}

#[test]
fn a_keyboard_whose_systems_are_not_clear_offers_none() {
    let changed = |change: fn(&mut Fake)| {
        let mut keys = systems();
        change(&mut keys);
        read_of(KEYS, &mut keys).offers.len()
    };
    assert_eq!(changed(|_| {}), 1);
    // A program cannot set it.
    assert_eq!(changed(|k| k.held(MULTI_PLATFORM)[0] = 1), 0);
    // The computer or the way it is with now is none of its own.
    assert_eq!(changed(|k| k.held(MULTI_PLATFORM)[5] = 4), 0);
    assert_eq!(changed(|k| k.held(MULTI_PLATFORM)[6] = 3), 0);
    // Two ways are for the same systems, a way has no part, a part is of no way or of another number, a system without a name.
    assert_eq!(changed(|k| k.ways[3][2] = 0x15), 0);
    assert_eq!(changed(|k| k.ways[0][0] = 1), 0);
    assert_eq!(changed(|k| k.ways[3][0] = 3), 0);
    assert_eq!(changed(|k| k.ways[2][1] = 7), 0);
    assert_eq!(changed(|k| k.ways[3][3] = 2), 0);
}

fn lit_for(state: LitWhile, seconds: u16) -> InputSetting {
    InputSetting::LitFor(state, seconds)
}

#[test]
fn a_time_of_the_light_is_changed_and_all_else_of_it_goes_back() {
    for product in [KEYS, BOLT] {
        let mut keys = fake(&[(BACKLIGHT, &lit(0x1D, 4))]);
        let settings = read_of(product, &mut keys);
        // Fifteen and thirty seconds, and five minutes.
        for (state, seconds) in LitWhile::ALL.into_iter().zip([15, 30, 300]) {
            let field = InputField::LitFor(state);
            assert_eq!(value(&settings, field), Some(lit_for(state, seconds)));
            // The usual one of the keyboard and the one it has can be chosen, too.
            let Some(Limits::Choices(all)) = number(&settings, field) else {
                panic!("no choices")
            };
            assert!(all.contains(&seconds) && all.contains(&20) && all.is_sorted());
        }
        let wanted = lit_for(LitWhile::HandsNear, 600);
        let after = set(product, &mut keys, &wanted).unwrap();
        assert_eq!(value(&after, wanted.field()), Some(wanted));
        let sent = [1, 0x1D, 0xFF, 4, 3, 0, 120, 0, 0x3C, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(keys.written, [(BACKLIGHT, sent.to_vec())]);
    }
}

#[test]
fn a_time_is_not_changed_while_the_light_could_not_go_back_with_it() {
    let mut dark = lit(0x1D, 4);
    dark[0] = 0;
    // Switched off by a program; set with the keyboard's own keys, which no program can ask for.
    for (held, why) in [(dark, SWITCHED_OFF), (lit(0x15, 0), BY_HAND)] {
        let mut keys = fake(&[(BACKLIGHT, &held)]);
        let settings = read_of(KEYS, &mut keys);
        for state in LitWhile::ALL {
            let mut offers = settings.offers.iter();
            let offer = offers.find(|o| o.field == InputField::LitFor(state));
            assert_eq!(offer.unwrap().read_only.as_deref(), Some(why));
            assert_eq!(set(KEYS, &mut keys, &lit_for(state, 600)), None);
        }
        assert_eq!(keys.written, []);
    }
}

fn shakes(percent: u8) -> InputSetting {
    InputSetting::Haptics(percent)
}

#[test]
fn a_mouse_shakes_as_strongly_as_the_makers_app_would_have_it() {
    for (flags, strength, now) in [(3, 60, 60), (2, 60, 0), (1, 47, 47)] {
        let mut mouse = fake(&[(HAPTICS, &[flags, strength, 0])]);
        let settings = read_of(MOUSE, &mut mouse);
        assert_eq!(value(&settings, InputField::Haptics), Some(shakes(now)));
        let all = Limits::Choices(vec![0, 25, 45, 60, 100]);
        assert_eq!(number(&settings, InputField::Haptics), Some(&all));
    }
    for product in [MOUSE, BOLT] {
        let mut mouse = fake(&[(HAPTICS, &[3, 60, 0])]);
        for (percent, bytes) in [(100, [3, 100, 0]), (0, [2, 100, 0]), (25, [3, 25, 0])] {
            mouse.written.clear();
            let after = set(product, &mut mouse, &shakes(percent)).unwrap();
            assert_eq!(value(&after, InputField::Haptics), Some(shakes(percent)));
            // Its saving of the battery stays on, also while it does not shake.
            assert_eq!(mouse.written, [(HAPTICS, bytes.to_vec())]);
        }
        assert_eq!(set(product, &mut mouse, &shakes(50)), None);
    }
    // On a real one somebody did it, through its receiver.
    let untried = |product| read_of(product, &mut fake(&[(HAPTICS, &[3, 60, 0])])).not_tried;
    assert_eq!(untried(BOLT), []);
    assert_eq!(untried(MOUSE), [InputField::Haptics]);
}

#[test]
fn a_mouse_with_bits_nobody_names_does_not_shake_otherwise() {
    for held in [[7, 60, 0], [3, 101, 0]] {
        let settings = read_of(MOUSE, &mut fake(&[(HAPTICS, &held)]));
        assert_eq!(settings.offers, [], "{held:?}");
    }
}

#[test]
fn only_these_bytes_of_the_new_ones_are_reports_of_ours() {
    use crate::input::Frame;
    use crate::input::logitech::wire::short;
    let brief = |feature, function, p| Frame::logitech(feature, short(1, 9, function, p)).is_ok();
    assert!(brief(DISABLE_KEYS, 2, [0x1F, 0, 0]));
    for p in [[0x20, 0, 0], [1, 1, 0], [1, 0, 1]] {
        assert!(!brief(DISABLE_KEYS, 2, p), "{p:?}");
    }
    assert!(brief(MULTI_PLATFORM, 3, [2, 1, 0]));
    // The number for "this computer" is not sent: a keyboard was seen to take no notice of it in another feature.
    for p in [[0xFF, 1, 0], [4, 1, 0], [1, 16, 0], [1, 1, 1]] {
        assert!(!brief(MULTI_PLATFORM, 3, p), "{p:?}");
    }
    assert!(brief(HAPTICS, 2, [3, 100, 0]) && brief(HAPTICS, 2, [0, 0, 0]));
    // A bit without a name, too much, a byte behind them; and playing one of its waves.
    for p in [[4, 60, 0], [1, 101, 0], [1, 60, 1]] {
        assert!(!brief(HAPTICS, 2, p), "{p:?}");
    }
    assert!(!brief(HAPTICS, 4, [0; 3]));
}

#[test]
fn the_crown_turns_smoothly_or_in_steps_and_never_for_a_program() {
    for product in [KEYS, BOLT] {
        // To the system, in steps; then three times.
        let mut craft = fake(&[(CROWN, &[1, 2, 25, 30, 20])]);
        let settings = read_of(product, &mut craft);
        let steps = InputSetting::CrownSmooth(false);
        assert_eq!(value(&settings, InputField::CrownSmooth), Some(steps));
        assert_eq!(settings.not_tried, [InputField::CrownSmooth]);
        let smooth = InputSetting::CrownSmooth(true);
        let after = set(product, &mut craft, &smooth).unwrap();
        assert_eq!(value(&after, InputField::CrownSmooth), Some(smooth));
        // 0 leaves the rest as it is.
        assert_eq!(craft.written, [(CROWN, vec![0, 1, 0])]);
        assert_eq!(*craft.held(CROWN), [1, 1, 25, 30, 20]);
    }
}

#[test]
fn a_crown_whose_mode_has_no_name_is_not_changed() {
    let mut craft = fake(&[(CROWN, &[1, 3, 0, 0, 0])]);
    let smooth = InputSetting::CrownSmooth(true);
    let _ = set(KEYS, &mut craft, &smooth);
    assert_eq!(craft.written, []);
}
