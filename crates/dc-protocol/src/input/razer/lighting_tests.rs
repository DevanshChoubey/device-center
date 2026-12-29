//! The effects of keyboards beyond the first ones: which bytes, and on which keyboards.

use dc_core::input::LightEffect::{
    self, BreathingRandom, BreathingTwo, Ripple, Starlight, Static, Wave, WaveBack,
};
use dc_core::input::{Colour, InputField, InputSetting, Light, LightZone, Limits};

use super::settings::{self as wire, Command, command_of};
use super::settings_tests::{Mood, Mouse, known, model, read_from, talk};
use super::*;
use crate::input::settings::change;

const HUNTSMAN_V2: u16 = 0x026C;
const V2_ANALOG: u16 = 0x0266;
const BLACKWIDOW_V3_PRO: u16 = 0x025A;
const V3_PRO_MINI: u16 = 0x02B0;
/// One of those with two sources and no real one.
const BLACKWIDOW_V4: u16 = 0x0287;

const RED: Colour = Colour { r: 255, g: 0, b: 0 };
const BLUE: Colour = Colour { r: 0, g: 0, b: 255 };

const fn plain(effect: LightEffect) -> Light {
    Light {
        effect,
        colour: None,
        second: None,
        speed: None,
    }
}

const fn at(effect: LightEffect, speed: u8) -> Light {
    Light {
        speed: Some(speed),
        ..plain(effect)
    }
}

const RED_AND_BLUE: Light = Light {
    colour: Some(RED),
    second: Some(BLUE),
    ..plain(BreathingTwo)
};

fn sent(product: u16, light: Light) -> Option<Vec<u8>> {
    let has = has::of(product).unwrap();
    let setting = InputSetting::Light(LightZone::Keys, light);
    let mut all = has.set(&setting, 1, 1)?;
    assert_eq!(all.len(), 1);
    let command = all.remove(0);
    assert_eq!(usize::from(command.length), 6.max(command.arguments.len()));
    Some(command.arguments)
}

fn effects(product: u16) -> (Vec<LightEffect>, u8) {
    let offers = known(product).offers;
    let field = InputField::Light(LightZone::Keys);
    let light = offers.into_iter().find(|o| o.field == field).unwrap();
    let Limits::Light {
        effects, speeds, ..
    } = light.limits
    else {
        panic!("not a light");
    };
    (effects, speeds)
}

// derived-upstream: xp3z41x/OpenRazerProfiler d7ac6710, docs/PROTOCOLO.md L88-L101 (each written to a real Huntsman V2, read back and seen);
// janeblower/easyrazer 695830eb, huntsman-v2-analog/protocol.md L157-L170; Couiz/rztray 6518c4db, docs/protocol.md L431-L440 (a real BlackWidow V3 Pro).
#[test]
fn the_bytes_are_those_that_were_seen_on_each_keyboard() {
    for product in [HUNTSMAN_V2, V2_ANALOG, BLACKWIDOW_V3_PRO, BLACKWIDOW_V4] {
        let two = [1, 5, 2, 2, 0, 2, 255, 0, 0, 0, 0, 255];
        assert_eq!(sent(product, RED_AND_BLUE).unwrap(), two);
        let back = sent(product, plain(WaveBack)).unwrap();
        assert_eq!(back, [1, 5, 4, 2, 0x28]);
    }
    let own = |product, effect| sent(product, plain(effect)).unwrap();
    assert_eq!(own(HUNTSMAN_V2, BreathingRandom), [1, 5, 2, 3]);
    assert_eq!(own(HUNTSMAN_V2, Starlight), [1, 5, 7, 0, 2]);
    assert_eq!(own(V2_ANALOG, BreathingRandom), [1, 5, 2, 0]);
    assert_eq!(own(V2_ANALOG, Starlight), [1, 5, 7, 0, 2]);
    assert_eq!(own(BLACKWIDOW_V3_PRO, BreathingRandom), [1, 5, 2, 3]);
    assert_eq!(own(BLACKWIDOW_V3_PRO, Starlight), [1, 5, 7, 3, 2]);
    let ring = Light {
        colour: Some(RED),
        ..plain(Ripple)
    };
    let red = [1, 5, 6, 0, 0x28, 1, 255, 0, 0];
    assert_eq!(sent(V3_PRO_MINI, ring).unwrap(), red);
    // Slowly, and fast. A lower number is faster.
    let speeds = [0, 1, 2].map(|s| sent(HUNTSMAN_V2, at(Wave, s)).unwrap()[4]);
    assert_eq!(speeds, [0x4B, 0x28, 0x0F]);
    let stars = [0, 1, 2].map(|s| sent(HUNTSMAN_V2, at(Starlight, s)).unwrap()[4]);
    assert_eq!(stars, [3, 2, 1]);
    assert_eq!(sent(HUNTSMAN_V2, at(Wave, 3)), None);
}

#[test]
fn what_the_sources_disagree_on_is_offered_only_where_one_was_seen() {
    let (has, speeds) = effects(BLACKWIDOW_V4);
    assert!(has.contains(&BreathingTwo) && has.contains(&WaveBack));
    assert!(!has.contains(&BreathingRandom) && !has.contains(&Starlight));
    assert!(!has.contains(&Ripple) && speeds == 0);
    for light in [plain(BreathingRandom), plain(Starlight), at(Wave, 0)] {
        assert_eq!(sent(BLACKWIDOW_V4, light), None, "{light:?}");
    }
    // It lists no ring among its own effects.
    let (has, speeds) = effects(HUNTSMAN_V2);
    assert!(has.contains(&Starlight) && !has.contains(&Ripple) && speeds == 2);
    for product in [V2_ANALOG, BLACKWIDOW_V3_PRO, V3_PRO_MINI, 0x02E6] {
        assert!(effects(product).0.contains(&Ripple), "{product:04X}");
    }
}

#[test]
fn each_is_set_and_read_back() {
    for (product, light) in [
        (HUNTSMAN_V2, RED_AND_BLUE),
        (HUNTSMAN_V2, at(WaveBack, 2)),
        (HUNTSMAN_V2, at(Starlight, 0)),
        (HUNTSMAN_V2, plain(BreathingRandom)),
        (V2_ANALOG, plain(BreathingRandom)),
        (BLACKWIDOW_V4, RED_AND_BLUE),
        (BLACKWIDOW_V4, plain(WaveBack)),
    ] {
        let mut keyboard = Mouse::new(Mood::Well, 1);
        let before = read_from(product, &mut keyboard);
        let wanted = InputSetting::Light(LightZone::Keys, light);
        let dialog = change(model(product), 0, &before, &wanted).unwrap();
        let after = talk(dialog, &mut keyboard);
        let field = wanted.field();
        let value = after.values.iter().find(|v| v.0 == field).unwrap();
        assert_eq!(value.1, Ok(wanted), "{product:04X}");
    }
}

#[test]
fn a_second_colour_belongs_to_one_effect() {
    let before = known(HUNTSMAN_V2);
    let asks = |light| {
        let wanted = InputSetting::Light(LightZone::Keys, light);
        change(model(HUNTSMAN_V2), 0, &before, &wanted).is_some()
    };
    assert!(asks(RED_AND_BLUE));
    let one = Light {
        second: None,
        ..RED_AND_BLUE
    };
    assert!(!asks(one));
    let steady = Light {
        effect: Static,
        ..RED_AND_BLUE
    };
    assert!(!asks(steady));
}

#[test]
fn nothing_else_of_the_effects_passes_the_guard() {
    let passes = |length: u8, arguments: &[u8]| {
        let command = Command::new(wire::SET_LIGHT, length, arguments.to_vec());
        command_of(&report(0x1F, &command)).is_some()
    };
    assert!(passes(12, &[1, 5, 2, 2, 0, 2, 1, 2, 3, 4, 5, 6]));
    // Not what the keyboard does now, no other count, no other mode.
    assert!(!passes(12, &[0, 5, 2, 2, 0, 2, 1, 2, 3, 4, 5, 6]));
    assert!(!passes(12, &[1, 5, 2, 2, 0, 1, 1, 2, 3, 4, 5, 6]));
    assert!(!passes(12, &[1, 5, 2, 1, 0, 2, 1, 2, 3, 4, 5, 6]));
    assert!(!passes(6, &[1, 5, 2, 1]) && !passes(6, &[1, 5, 2, 2]));
    // Stars and rings are for keys, in the speeds that were seen; stars in one colour are not sent.
    assert!(!passes(6, &[1, 4, 7, 0, 2]) && !passes(6, &[1, 5, 7, 0, 4]));
    assert!(!passes(9, &[1, 5, 7, 0, 2, 1, 1, 2, 3]));
    assert!(!passes(9, &[1, 4, 6, 0, 0x28, 1, 1, 2, 3]));
    assert!(!passes(9, &[1, 5, 6, 0, 0x10, 1, 1, 2, 3]));
    // The picture that a program sends, the fire, and the wheel.
    for effect in [8, 9, 12] {
        assert!(!passes(6, &[1, 5, effect]));
    }
}
