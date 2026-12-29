//! What the seven bytes of a button or key mean, and which of them may be written.

use dc_core::input_keys::{
    ComputerKey, KeyAction, KeyChange, KeyStroke, MediaKey, MouseButton, MouseFunction, OtherAction,
};

use super::Block;
use crate::input::keys::HELD_DPI;

/// The other buttons do what they have in the second layer while this one is held.
pub(super) const HOLD: Block = [0x0C, 1, 1, 0, 0, 0, 0];

/// What a button of any of these mice can do to the mouse itself (`docs/popular-mice.md`, "Sources").
pub(super) const FUNCTIONS: [MouseFunction; 10] = [
    MouseFunction::DpiUp,
    MouseFunction::DpiDown,
    MouseFunction::DpiNext,
    MouseFunction::DpiHeld(400),
    MouseFunction::DpiHeld(800),
    MouseFunction::DpiHeld(1600),
    MouseFunction::DpiHeld(3200),
    MouseFunction::DpiHeld(6400),
    MouseFunction::ScrollLeft,
    MouseFunction::ScrollRight,
];
/// The same of a mouse or keyboard that can store several profiles.
///
/// Its numbers, 4 and 5 of function 7, are in three places that do not come from each other: geezmolycos/razerqdhid 4363a883
/// `docs/cmd_button-en.md` L221-L236 (a Basilisk V3), janeblower/easyrazer 695830eb `docs/en/devices/huntsman-v2-analog/protocol.md` L103 (the firmware of
/// a Huntsman V2 Analog, whose own Fn+Menu is 4) and Couiz/rztray 6518c4db `docs/protocol.md` L370.
pub(super) const PROFILE_FUNCTIONS: [MouseFunction; 2] =
    [MouseFunction::ProfileNext, MouseFunction::ProfilePrevious];
/// What only the keys of a keyboard can do to the computer, with their numbers. The firmware of a Huntsman V2 Analog has both
/// (easyrazer, the same, L105; its own Fn+Pause sleeps; its author did not press them), justinthevoid/uncoil 46055f5e `docs/PROTOCOL.md` L310
/// the one for sleep from the log of the maker's app, and rztray, L371, both for keyboards. For mice the sources disagree: razerqdhid
/// has 1, 2 and 4, freenapse 29577169 `FEATURES.md` L283 the same as for keyboards. The power button, 81, is not offered: one press can
/// end all work.
pub(super) const SYSTEM: [(ComputerKey, u8); 2] =
    [(ComputerKey::Sleep, 0x82), (ComputerKey::Wake, 0x83)];

fn computer(key: ComputerKey) -> Option<Block> {
    let system = SYSTEM.iter().find(|s| s.0 == key).map(|s| s.1);
    let of_media = || {
        let [high, low] = key.usage()?.to_be_bytes();
        Some([0x0A, 2, high, low, 0, 0, 0])
    };
    system
        .map(|number| [9, 1, number, 0, 0, 0, 0])
        .or_else(of_media)
}

/// The bytes that ask for `function`; `None` for one these mice do not have, or that no two sources describe.
fn function(function: MouseFunction) -> Option<Block> {
    Some(match function {
        MouseFunction::DpiUp => [6, 1, 1, 0, 0, 0, 0],
        MouseFunction::DpiDown => [6, 1, 2, 0, 0, 0, 0],
        MouseFunction::DpiNext => [6, 1, 6, 0, 0, 0, 0],
        MouseFunction::DpiHeld(dpi) if HELD_DPI.contains(&dpi) => {
            let [high, low] = dpi.to_be_bytes();
            [6, 5, 5, high, low, high, low]
        }
        // The wheel's tilt, again every 20 ms while held.
        MouseFunction::ScrollLeft => [0x0E, 1, 0x68, 0, 0x14, 0, 0],
        MouseFunction::ScrollRight => [0x0E, 1, 0x69, 0, 0x14, 0, 0],
        MouseFunction::LayerHeld => HOLD,
        MouseFunction::ProfileNext => [7, 1, 4, 0, 0, 0, 0],
        MouseFunction::ProfilePrevious => [7, 1, 5, 0, 0, 0, 0],
        MouseFunction::Computer(key) => return computer(key),
        MouseFunction::DpiHeld(_) | MouseFunction::DpiShift | MouseFunction::Layers(_) => {
            return None;
        }
    })
}

/// The function of these bytes, when it has a name here.
fn function_of(block: Block) -> Option<MouseFunction> {
    Some(match block {
        [6, 1, 1, 0, 0, 0, 0] => MouseFunction::DpiUp,
        [6, 1, 2, 0, 0, 0, 0] => MouseFunction::DpiDown,
        [6, 1, 6, 0, 0, 0, 0] => MouseFunction::DpiNext,
        [6, 5, 5, xh, xl, yh, yl] if (xh, xl) == (yh, yl) => {
            MouseFunction::DpiHeld(u16::from_be_bytes([xh, xl]))
        }
        [1, 1, 0x68, 0, 0, 0, 0] | [0x0E, 1 | 3, 0x68, 0, 0x14, 0, 0] => MouseFunction::ScrollLeft,
        [1, 1, 0x69, 0, 0, 0, 0] | [0x0E, 1 | 3, 0x69, 0, 0x14, 0, 0] => MouseFunction::ScrollRight,
        HOLD => MouseFunction::LayerHeld,
        [7, 1, 4, 0, 0, 0, 0] => MouseFunction::ProfileNext,
        [7, 1, 5, 0, 0, 0, 0] => MouseFunction::ProfilePrevious,
        [0x0A, 2, high, low, 0, 0, 0] => {
            let key = ComputerKey::from_usage(u16::from_be_bytes([high, low]))?;
            MouseFunction::Computer(key)
        }
        _ => return None,
    })
}

fn mouse_number(button: MouseButton) -> u8 {
    match button {
        MouseButton::Left => 1,
        MouseButton::Right => 2,
        MouseButton::Middle => 3,
        MouseButton::Back => 4,
        MouseButton::Forward => 5,
        MouseButton::WheelUp => 9,
        MouseButton::WheelDown => 10,
    }
}

fn mouse_button(number: u8) -> Option<MouseButton> {
    Some(match number {
        1 => MouseButton::Left,
        2 => MouseButton::Right,
        3 => MouseButton::Middle,
        4 => MouseButton::Back,
        5 => MouseButton::Forward,
        9 => MouseButton::WheelUp,
        10 => MouseButton::WheelDown,
        _ => return None,
    })
}

/// The bytes that ask for `change`; `None` for the original, which is in the backup.
pub(super) fn encode(change: KeyChange) -> Option<Block> {
    Some(match change {
        KeyChange::Off => [0; 7],
        KeyChange::Mouse(button) => [1, 1, mouse_number(button), 0, 0, 0, 0],
        KeyChange::Key(key) => [2, 2, key.modifiers(), key.usage(), 0, 0, 0],
        KeyChange::Media(key) => {
            let [high, low] = key.usage().to_be_bytes();
            [0x0A, 2, high, low, 0, 0, 0]
        }
        KeyChange::Function(asked) => return function(asked),
        KeyChange::Original => return None,
    })
}

/// What the bytes mean.
pub(in crate::input) fn decode(block: Block) -> KeyAction {
    let unknown = KeyAction::Other(OtherAction::Unknown);
    if let Some(function) = function_of(block) {
        return KeyAction::Function(function);
    }
    match block {
        [0, 0, 0, 0, 0, 0, 0] => KeyAction::Off,
        [1, 1, n, 0, 0, 0, 0] => mouse_button(n).map_or(unknown, KeyAction::Mouse),
        // The makers' own form of a plain key says one byte, and has two.
        [2, 1, 0, usage, 0, 0, 0] => KeyStroke::new(0, usage).map_or(unknown, KeyAction::Key),
        [2, 2, modifiers, usage, 0, 0, 0] => {
            KeyStroke::new(modifiers, usage).map_or(unknown, KeyAction::Key)
        }
        [0x0A, 2, high, low, 0, 0, 0] => {
            let usage = u16::from_be_bytes([high, low]);
            MediaKey::from_usage(usage).map_or(unknown, KeyAction::Media)
        }
        [3..=5 | 0x0F, ..] => KeyAction::Other(OtherAction::Macro),
        [6, ..] => KeyAction::Other(OtherAction::Dpi),
        [7, ..] => KeyAction::Other(OtherAction::Profile),
        [0x0C, ..] => KeyAction::Other(OtherAction::Layer),
        [0x0D | 0x0E, ..] => KeyAction::Other(OtherAction::Repeat),
        [0x12, ..] => KeyAction::Other(OtherAction::WheelMode),
        _ => unknown,
    }
}

/// Whether these bytes may be written: what a person can choose, and the maker's own functions that two sources wrote
/// to a real mouse, or saw the maker's app write. Never a macro.
pub(super) fn can_write(block: Block) -> bool {
    match decode(block) {
        KeyAction::Off | KeyAction::Mouse(_) | KeyAction::Key(_) | KeyAction::Media(_) => true,
        KeyAction::Function(_) | KeyAction::Other(_) => match block {
            // The next resolution, one up, one down; the profiles; the held layer; the wheel's tilt in its three forms.
            [6, 1, 1 | 2 | 6, 0, 0, 0, 0]
            | [7, 1, 4 | 5, 0, 0, 0, 0]
            | [1, 1, 0x68 | 0x69, 0, 0, 0, 0]
            | [0x0C, 1, 1, 0, 0, 0, 0]
            | [0x0E, 1 | 3, 0x68 | 0x69, 0, 0x14, 0, 0] => true,
            // Another DPI while the thumb button is held.
            [6, 5, 5, xh, xl, yh, yl] => {
                let dpi = 100..=30_000;
                let (x, y) = (u16::from_be_bytes([xh, xl]), u16::from_be_bytes([yh, yl]));
                dpi.contains(&x) && dpi.contains(&y)
            }
            // A number of the consumer page that has a name here.
            [0x0A, ..] => function_of(block).is_some(),
            _ => false,
        },
    }
}

/// What the bytes mean on a keyboard, where a modifier can also be written as a key.
pub(super) fn decode_key(block: Block) -> KeyAction {
    match block {
        [2, 2, 0, modifier @ 0xE0..=0xE7, 0, 0, 0] => {
            let bit = 1_u8.checked_shl(u32::from(modifier & 7)).unwrap_or(0);
            let unknown = KeyAction::Other(OtherAction::Unknown);
            KeyStroke::new(bit, 0).map_or(unknown, KeyAction::Key)
        }
        [0x11, 1, 1, 0, 0, 0, 0] | HOLD => KeyAction::Other(OtherAction::Layer),
        [9, ..] => {
            let key = SYSTEM.iter().find(|s| computer(s.0) == Some(block));
            key.map_or(KeyAction::Other(OtherAction::Unknown), |(k, _)| {
                KeyAction::Function(MouseFunction::Computer(*k))
            })
        }
        // A key code of nothing, which the maker's app leaves where Fn and a key do nothing.
        [2, 2, 0, 0, 0, 0, 0] => KeyAction::Off,
        // A keyboard has no resolution and no wheel of its own to choose them for.
        [6, ..] => KeyAction::Other(OtherAction::Dpi),
        [0x0E, ..] => KeyAction::Other(OtherAction::Repeat),
        _ => decode(block),
    }
}

/// Whether these bytes may be written to a keyboard: what a person can choose there.
pub(in crate::input::razer) fn can_write_key(block: Block) -> bool {
    match decode_key(block) {
        KeyAction::Off
        | KeyAction::Key(_)
        | KeyAction::Media(_)
        | KeyAction::Function(
            MouseFunction::ProfileNext
            | MouseFunction::ProfilePrevious
            | MouseFunction::Computer(_),
        ) => true,
        KeyAction::Mouse(_) | KeyAction::Function(_) | KeyAction::Other(_) => false,
    }
}
