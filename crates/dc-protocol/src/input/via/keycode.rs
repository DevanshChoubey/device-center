//! What the two bytes of a VIA key mean.
//!
//! The numbers of plain keys, held modifiers and media keys are the same in every version that is spoken here, as four
//! programs have them: `qmk/qmk_firmware` 8994cbeb, picoruby 3e161879 (`mrbgems/picoruby-prk-via/mrblib/via.rb` and
//! `picoruby-prk-consumer_key/mrblib/consumer_key.rb` L64-L101, for version 9), rmk a7f3bf40
//! (`rmk/src/config/via_keycode.rs`) and rumcake d73468f7 (`rumcake/src/via/protocol_12/keycodes.rs`, for version 12).
//! The keys for layers have other numbers before version 11, and Vial uses the new ones with version 9. So they are
//! only named from version 11: the maker's own source (`Keychron/qmk_firmware` 57e682ca, `quantum/keycodes.h` L41-L60 and L106), and the four tables of the
//! maker's web app, of which that for 11 has the same numbers as that for 12 (`OpenMouse-Project/keyboard-protocol` 518e27c7, `src/keychron/keycodes.ts` L6-L77).
//!
//! A layer or modifiers for the next key (`52 80` and `52 A0`): `Keychron/qmk_firmware` 57e682ca, `quantum/keycodes.h` L55-L58, L113 and L122.
//!
//! The keys for the screen, the browser, mail, the calculator and sleep: `Keychron/qmk_firmware` 57e682ca (the maker's own source),
//! `quantum/keycodes.h` L269-L293. OpenMouse-Project/keyboard-protocol 518e27c7, `src/via/index.ts` L105-L128, has the same for every version. They are offered from
//! version 11, the oldest that our sources name with them.

use dc_core::input_keys::{
    ComputerKey, KeyAction, KeyChange, KeyStroke, MediaKey, MouseFunction, OtherAction,
};
use dc_core::layers::{self, LayerKey, does};

/// The numbers of the media keys.
const MEDIA: [(u16, MediaKey); 7] = [
    (0xA8, MediaKey::Mute),
    (0xA9, MediaKey::VolumeUp),
    (0xAA, MediaKey::VolumeDown),
    (0xAB, MediaKey::Next),
    (0xAC, MediaKey::Previous),
    (0xAD, MediaKey::Stop),
    (0xAE, MediaKey::PlayPause),
];

/// The numbers of what a key asks the computer for.
const COMPUTER: [(u16, ComputerKey); 7] = [
    (0xA6, ComputerKey::Sleep),
    (0xA7, ComputerKey::Wake),
    (0xB1, ComputerKey::Mail),
    (0xB2, ComputerKey::Calculator),
    (0xB5, ComputerKey::Browser),
    (0xBD, ComputerKey::ScreenBrighter),
    (0xBE, ComputerKey::ScreenDarker),
];

/// The first version with which these are offered.
const COMPUTER_SINCE: u8 = 11;

/// What a key of a keyboard that speaks this version can do besides keys and media keys.
pub(super) fn functions(version: u8) -> Vec<MouseFunction> {
    let all = COMPUTER.iter().filter(|_| version >= COMPUTER_SINCE);
    all.map(|(_, key)| MouseFunction::Computer(*key)).collect()
}

/// Whether `code` is one of these.
pub(super) fn is_for_computer(code: u16) -> bool {
    COMPUTER.iter().any(|(c, _)| *c == code)
}

/// The first version whose numbers for layers are these.
pub(super) const LAYERS_SINCE: u8 = 11;
/// The layers that a number has room for.
const LAYERS: u8 = 32;

fn layer_of(code: u16) -> u8 {
    let [_, low] = code.to_be_bytes();
    low % LAYERS
}

/// A key with another job while it is held: `2000` and modifiers, or `4000` and one of 16 layers, each with a plain key for the tap.
fn by_press(code: u16) -> Option<LayerKey> {
    let [high, tap] = code.to_be_bytes();
    // A tap that types a plain key, without modifiers.
    KeyStroke::new(0, tap)?;
    if high & 0xF0 == 0x40 {
        let layer = high & 0x0F;
        return Some(LayerKey::TapOrLayer { tap, layer });
    }
    let held = sided(high & 0x1F).filter(|held| *held != 0)?;
    Some(LayerKey::TapOrHold { tap, held })
}

/// The modifiers of five bits: four, and which side.
fn sided(bits: u8) -> Option<u8> {
    let four = bits & 0x0F;
    match (bits & RIGHT != 0, four) {
        // The right side of nothing means nothing.
        (true, 0) => None,
        (true, _) => four.checked_shl(4),
        (false, _) => Some(four),
    }
}

/// The same back: `None` for modifiers of both sides.
fn five_bits(modifiers: u8) -> Option<u8> {
    match (modifiers & 0x0F, modifiers >> 4) {
        (left, 0) => Some(left),
        (0, right) => Some(RIGHT | right),
        _ => None,
    }
}

/// The code of what a key does with the layers, or while it is held.
fn of_layers(key: LayerKey) -> Option<u16> {
    let tapped = |high: u8, tap: u8| {
        KeyStroke::new(0, tap)?;
        Some(u16::from_be_bytes([high, tap]))
    };
    match key {
        LayerKey::Below => Some(1),
        LayerKey::Held(layer) => 0x5220_u16
            .checked_add(layer.into())
            .filter(|_| layer < LAYERS),
        LayerKey::OnOff(layer) => 0x5260_u16
            .checked_add(layer.into())
            .filter(|_| layer < LAYERS),
        LayerKey::ForNext(layer) => 0x5280_u16
            .checked_add(layer.into())
            .filter(|_| layer < LAYERS),
        LayerKey::HeldForNext(held) => {
            let bits = five_bits(held).filter(|bits| *bits != 0)?;
            0x52A0_u16.checked_add(bits.into())
        }
        LayerKey::TapOrHold { tap, held } => {
            let bits = five_bits(held).filter(|bits| *bits != 0)?;
            tapped(0x20 | bits, tap)
        }
        LayerKey::TapOrLayer { tap, layer } => tapped(0x40 | layer, tap).filter(|_| layer < 16),
    }
}

/// The bit that makes the modifiers beside it the right ones.
const RIGHT: u8 = 0x10;

/// What `code` does, on a keyboard that speaks this version.
pub(super) fn decode(code: u16, version: u8) -> KeyAction {
    let stroke = match code {
        0x0000 => return KeyAction::Off,
        0x0001 => return does(LayerKey::Below),
        0x0002..=0x1FFF => {
            if let Some((_, key)) = MEDIA.iter().find(|m| m.0 == code) {
                return KeyAction::Media(*key);
            }
            if let Some((_, key)) = COMPUTER.iter().find(|c| c.0 == code)
                && version >= COMPUTER_SINCE
            {
                return KeyAction::Function(MouseFunction::Computer(*key));
            }
            plain(code)
        }
        // Another key when held.
        0x2000..=0x4FFF if version >= LAYERS_SINCE => {
            return by_press(code).map_or(KeyAction::Other(OtherAction::ByPress), does);
        }
        0x4000..=0x4FFF => return KeyAction::Other(OtherAction::ByPress),
        0x5700..=0x57FF if version >= 12 => return KeyAction::Other(OtherAction::ByPress),
        0x5220..=0x523F if version >= LAYERS_SINCE => {
            return does(LayerKey::Held(layer_of(code)));
        }
        0x5260..=0x527F if version >= LAYERS_SINCE => {
            return does(LayerKey::OnOff(layer_of(code)));
        }
        0x5280..=0x529F if version >= LAYERS_SINCE => {
            return does(LayerKey::ForNext(layer_of(code)));
        }
        0x52A0..=0x52BF if version >= LAYERS_SINCE => {
            let [_, low] = code.to_be_bytes();
            let mods = sided(low & 0x1F).filter(|held| *held != 0);
            return mods.map_or(KeyAction::Other(OtherAction::Layer), |held| {
                does(LayerKey::HeldForNext(held))
            });
        }
        // To a layer for good, another first one, and one by the number of taps.
        0x5200..=0x529F | 0x52C0..=0x52DF if version >= LAYERS_SINCE => {
            return KeyAction::Other(OtherAction::Layer);
        }
        0x7700..=0x777F if version >= 12 => return KeyAction::Other(OtherAction::Macro),
        _ => None,
    };
    stroke.map_or(KeyAction::Other(OtherAction::Unknown), KeyAction::Key)
}

fn plain(code: u16) -> Option<KeyStroke> {
    let [held, usage] = code.to_be_bytes();
    if let 0xE0..=0xE7 = usage {
        let bit = 1_u8.checked_shl(u32::from(usage & 7))?;
        return KeyStroke::new(bit, 0).filter(|_| held == 0);
    }
    let four = held & 0x0F;
    let right = held & RIGHT != 0;
    // The right side of nothing means nothing.
    let sound = usage != 0 && !(right && four == 0);
    let modifiers = if right {
        four.checked_shl(4).unwrap_or(0)
    } else {
        four
    };
    KeyStroke::new(modifiers, usage).filter(|_| sound)
}

/// The code for `change`; `None` when a key cannot do it, or for the original, which is in the backup. The modifiers
/// of one key are all of the same side.
pub(super) fn encode(change: KeyChange) -> Option<u16> {
    match change {
        KeyChange::Off => Some(0),
        KeyChange::Media(key) => MEDIA.iter().find(|m| m.1 == key).map(|m| m.0),
        KeyChange::Key(key) => {
            let (all, usage) = (key.modifiers(), key.usage());
            let (left, right) = (all & 0x0F, all >> 4);
            match (left, right) {
                _ if usage == 0 && all.is_power_of_two() => {
                    0xE0_u16.checked_add(u16::try_from(all.trailing_zeros()).ok()?)
                }
                _ if usage == 0 => None,
                (left, 0) => Some(u16::from_be_bytes([left, usage])),
                (0, right) => Some(u16::from_be_bytes([RIGHT | right, usage])),
                _ => None,
            }
        }
        KeyChange::Function(MouseFunction::Computer(key)) => {
            COMPUTER.iter().find(|c| c.1 == key).map(|c| c.0)
        }
        KeyChange::Function(MouseFunction::Layers(key)) => of_layers(key),
        // The numbers of mouse buttons differ between versions.
        KeyChange::Mouse(_) | KeyChange::Function(_) | KeyChange::Original => None,
    }
}

/// Whether `code` may be written: all but the groups with the keys that start the firmware update or erase the memory.
/// They are 5C00 to 5FFF before version 12 and 7C00 to 7DFF since.
pub(super) fn can_write(code: u16) -> bool {
    !matches!(code, 0x5C00..=0x5FFF | 0x7C00..=0x7DFF)
}

/// What is printed on the key that types this, on a US keyboard.
pub(in crate::input) fn label(action: KeyAction) -> Option<String> {
    // One with another job while it is held types this when it is tapped.
    if let Some(tap) = layers::of(action).and_then(LayerKey::tap) {
        return label(KeyAction::Key(KeyStroke::new(0, tap)?));
    }
    let KeyAction::Key(key) = action else {
        return None;
    };
    if key.modifiers() != 0 {
        let (bit, named) = (key.modifiers().trailing_zeros(), MODIFIERS);
        let alone = key.usage() == 0 && key.modifiers().is_power_of_two();
        let name = named.get(usize::try_from(bit).ok()?).filter(|_| alone);
        return name.map(|n| (*n).to_owned());
    }
    let number = |first: u8, last: u8, from: u8| {
        let number = key.usage().checked_sub(first)?.checked_add(from)?;
        (key.usage() <= last).then_some(number)
    };
    match key.usage() {
        0x04..=0x1D => number(0x04, 0x1D, b'A').map(|c| char::from(c).to_string()),
        0x1E..=0x26 => number(0x1E, 0x26, 1).map(|n| n.to_string()),
        0x3A..=0x45 => number(0x3A, 0x45, 1).map(|n| format!("F{n}")),
        0x59..=0x61 => number(0x59, 0x61, 1).map(|n| format!("Keypad {n}")),
        0x68..=0x73 => number(0x68, 0x73, 13).map(|n| format!("F{n}")),
        usage => {
            let name = NAMES.iter().find(|n| n.0 == usage);
            name.map(|n| n.1.to_owned())
        }
    }
}

const MODIFIERS: [&str; 8] = [
    "Left Ctrl",
    "Left Shift",
    "Left Alt",
    "Left Win",
    "Right Ctrl",
    "Right Shift",
    "Right Alt",
    "Right Win",
];

/// Names by the number on the keyboard page (07) of the USB HID usage tables.
#[rustfmt::skip]
const NAMES: &[(u8, &str)] = &[
    (0x27, "0"), (0x28, "Enter"), (0x29, "Esc"), (0x2A, "Backspace"), (0x2B, "Tab"), (0x2C, "Space"), (0x2D, "-"),
    (0x2E, "="), (0x2F, "["), (0x30, "]"), (0x31, "\\"), (0x32, "#"), (0x33, ";"), (0x34, "'"), (0x35, "`"),
    (0x36, ","), (0x37, "."), (0x38, "/"), (0x39, "Caps Lock"), (0x46, "Print Screen"), (0x47, "Scroll Lock"),
    (0x48, "Pause"), (0x49, "Insert"), (0x4A, "Home"), (0x4B, "Page Up"), (0x4C, "Delete"), (0x4D, "End"),
    (0x4E, "Page Down"), (0x4F, "Right"), (0x50, "Left"), (0x51, "Down"), (0x52, "Up"), (0x53, "Num Lock"),
    (0x54, "Keypad /"), (0x55, "Keypad *"), (0x56, "Keypad -"), (0x57, "Keypad +"), (0x58, "Keypad Enter"),
    (0x62, "Keypad 0"), (0x63, "Keypad ."), (0x64, "ISO \\"), (0x65, "Menu"),
];

#[cfg(test)]
mod tests {
    use dc_core::input_keys::MouseButton;

    use super::*;

    #[test]
    fn a_choice_comes_back_as_it_was_made() {
        let mut keys = 0;
        for modifiers in 0..=u8::MAX {
            for usage in 0..=u8::MAX {
                let Some(key) = KeyStroke::new(modifiers, usage) else {
                    continue;
                };
                if let Some(code) = encode(KeyChange::Key(key)) {
                    keys += 1;
                    assert!(can_write(code));
                    for version in [9, 12, 13] {
                        assert_eq!(decode(code, version), KeyAction::Key(key), "{code:04X}");
                    }
                }
            }
        }
        // 31 sets of modifiers (15 for each side, and none) with 110 keys, and 8 modifiers alone.
        assert_eq!(keys, 31 * 110 + 8);
        for key in MediaKey::ALL {
            let code = encode(KeyChange::Media(key)).unwrap();
            assert_eq!(decode(code, 9), KeyAction::Media(key));
        }
        assert_eq!(encode(KeyChange::Mouse(MouseButton::Left)), None);
        for function in functions(11) {
            let code = encode(KeyChange::Function(function)).unwrap();
            assert!(can_write(code) && is_for_computer(code));
            assert_eq!(decode(code, 11), KeyAction::Function(function));
            assert_eq!(decode(code, 9), KeyAction::Other(OtherAction::Unknown));
        }
        assert_eq!((functions(11).len(), functions(10).len()), (7, 0));
        assert_eq!(encode(KeyChange::Function(MouseFunction::DpiUp)), None);
        for code in (1..=1)
            .chain(0x2000..=0x4FFF)
            .chain(0x5220..=0x523F)
            .chain(0x5260..=0x52BF)
        {
            if let KeyAction::Function(function) = decode(code, 12) {
                assert_eq!(
                    encode(KeyChange::Function(function)),
                    Some(code),
                    "{code:04X}"
                );
            }
        }
        let layers = |key| encode(KeyChange::Function(MouseFunction::Layers(key)));
        for wrong in [
            LayerKey::Held(32),
            LayerKey::OnOff(32),
            LayerKey::TapOrLayer { tap: 4, layer: 16 },
            LayerKey::TapOrLayer { tap: 0, layer: 1 },
            LayerKey::TapOrLayer {
                tap: 0xE0,
                layer: 1,
            },
            LayerKey::TapOrHold { tap: 4, held: 0 },
            LayerKey::TapOrHold { tap: 4, held: 0x11 },
        ] {
            assert_eq!(layers(wrong), None, "{wrong:?}");
        }
        let both_sides = KeyStroke::new(0x11, 0x04).unwrap();
        assert_eq!(encode(KeyChange::Key(both_sides)), None);
    }

    #[test]
    fn codes_mean_what_the_sources_say() {
        // derived-upstream: picoruby/prk_firmware 22ae3292, `test/tests/via_test.rb`: E4 is the right Ctrl, 1227 a
        // right Shift with 0. rmk a7f3bf40, `rmk/src/config/via_keycode.rs` L7-L63 and L80-L125, for the others.
        let key = |modifiers, usage| KeyAction::Key(KeyStroke::new(modifiers, usage).unwrap());
        let other = KeyAction::Other;
        for (code, action) in [
            (0x0000, KeyAction::Off),
            (0x0001, does(LayerKey::Below)),
            (0x0004, key(0, 0x04)),
            (0x00E4, key(0x10, 0)),
            (0x1227, key(0x20, 0x27)),
            (0x0104, key(0x01, 0x04)),
            (0x5221, does(LayerKey::Held(1))),
            (0x5263, does(LayerKey::OnOff(3))),
            (
                0x412C,
                does(LayerKey::TapOrLayer {
                    tap: 0x2C,
                    layer: 1,
                }),
            ),
            (0x2204, does(LayerKey::TapOrHold { tap: 4, held: 2 })),
            (0x3104, does(LayerKey::TapOrHold { tap: 4, held: 0x10 })),
            // No key, or no modifier, or the right side of none.
            (0x4100, other(OtherAction::ByPress)),
            (0x2004, other(OtherAction::ByPress)),
            (0x3004, other(OtherAction::ByPress)),
            // To a layer, the first one, for one key, by taps.
            (0x5201, other(OtherAction::Layer)),
            (0x5241, other(OtherAction::Layer)),
            // Since 2027-01-01 a key of its own: `quantum/keycodes.h` L55-L58 of the maker's firmware.
            (0x5281, does(LayerKey::ForNext(1))),
            (0x52A2, does(LayerKey::HeldForNext(0x02))),
            (0x52B1, does(LayerKey::HeldForNext(0x10))),
            (0x52A0, other(OtherAction::Layer)),
            (0x52C1, other(OtherAction::Layer)),
            (0x7700, other(OtherAction::Macro)),
            (0x7C00, other(OtherAction::Unknown)),
            (0x1004, other(OtherAction::Unknown)),
            (0x0002, other(OtherAction::Unknown)),
            (0x0100, other(OtherAction::Unknown)),
        ] {
            assert_eq!(decode(code, 12), action, "{code:04X}");
        }
        // derived-upstream: Keychron/qmk_firmware 57e682ca, quantum/keycodes.h L269-L293.
        for (code, key) in [
            (0xA6, ComputerKey::Sleep),
            (0xB1, ComputerKey::Mail),
            (0xB2, ComputerKey::Calculator),
            (0xB5, ComputerKey::Browser),
            (0xBD, ComputerKey::ScreenBrighter),
            (0xBE, ComputerKey::ScreenDarker),
        ] {
            let does = KeyAction::Function(MouseFunction::Computer(key));
            assert_eq!(decode(code, 12), does);
        }
        // derived-upstream: keyboard-protocol 518e27c7, src/keychron/keycodes.ts L68-L77: the same from 11 on.
        assert_eq!(decode(0x5221, 11), does(LayerKey::Held(1)));
        // Before, these numbers were other keys.
        for code in [0x5221, 0x2204, 0x7700] {
            assert_eq!(decode(code, 9), other(OtherAction::Unknown));
        }
    }

    #[test]
    fn keys_that_erase_or_update_are_never_written() {
        // 7C00 and 7C03: rmk a7f3bf40, `rmk/src/config/via_keycode.rs` L80-L83. 5C00: the reset key of QMK before 2022.
        for code in [0x5C00, 0x5CDF, 0x7C00, 0x7C01, 0x7C03] {
            assert!(!can_write(code));
        }
        for code in [0, 1, 0x5221, 0x412C, 0x7E00] {
            assert!(can_write(code));
        }
    }

    #[test]
    fn keys_have_the_names_on_them() {
        let name = |code| label(decode(code, 12));
        for (code, wanted) in [
            (0x04, "A"),
            (0x1D, "Z"),
            (0x1E, "1"),
            (0x27, "0"),
            (0x45, "F12"),
            (0x61, "Keypad 9"),
            (0x73, "F24"),
            (0xE1, "Left Shift"),
            (0x2C, "Space"),
        ] {
            assert_eq!(name(code).as_deref(), Some(wanted));
        }
        for usage in 0x04..=0x65 {
            assert!(name(usage).is_some(), "{usage:02X}");
        }
        for code in [0, 1, 0xA8, 0x0204, 0x5221] {
            assert_eq!(name(code), None);
        }
    }
}
