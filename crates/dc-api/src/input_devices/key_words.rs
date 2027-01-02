//! The words for what a key or button does, the same in `dcx` and in its JSON, and back.
//!
//! A key is named after what a US keyboard has there: the device sends its place, and the computer's own keyboard
//! layout decides what is typed. The numbers are those of the keyboard page (07) of the USB HID usage tables, checked
//! one by one against `hid_keyboard` in the Linux kernel, `drivers/hid/hid-input.c`, v6.12 (facts only).

use super::{
    ComputerKey, KeyAction, KeyChange, KeyStroke, LayerKey, MacroPress, MacroStep, MediaKey,
    MouseButton, MouseFunction, OtherAction,
};

/// The modifiers, from the lowest bit.
const MODIFIERS: [&str; 8] = [
    "ctrl",
    "shift",
    "alt",
    "win",
    "right-ctrl",
    "right-shift",
    "right-alt",
    "right-win",
];

/// The keys from [`FIRST`] on, without a gap.
#[rustfmt::skip]
const KEYS: &[&str] = &[
    "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r", "s", "t", "u", "v",
    "w", "x", "y", "z", "1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "enter", "esc", "backspace", "tab",
    "space", "minus", "equals", "left-bracket", "right-bracket", "backslash", "non-us-hash", "semicolon", "quote",
    "backquote", "comma", "period", "slash", "caps-lock", "f1", "f2", "f3", "f4", "f5", "f6", "f7", "f8", "f9",
    "f10", "f11", "f12", "print-screen", "scroll-lock", "pause", "insert", "home", "page-up", "delete", "end",
    "page-down", "arrow-right", "arrow-left", "arrow-down", "arrow-up", "num-lock", "keypad-slash", "keypad-star",
    "keypad-minus", "keypad-plus", "keypad-enter", "keypad-1", "keypad-2", "keypad-3", "keypad-4", "keypad-5",
    "keypad-6", "keypad-7", "keypad-8", "keypad-9", "keypad-0", "keypad-period", "non-us-backslash", "menu",
];
const FIRST: u8 = 0x04;
/// F13 to F24 are apart from the others.
#[rustfmt::skip]
const MORE: &[&str] = &[
    "f13", "f14", "f15", "f16", "f17", "f18", "f19", "f20", "f21", "f22", "f23", "f24",
];
const F13: u8 = 0x68;

const BUTTONS: [MouseButton; 7] = [
    MouseButton::Left,
    MouseButton::Right,
    MouseButton::Middle,
    MouseButton::Back,
    MouseButton::Forward,
    MouseButton::WheelUp,
    MouseButton::WheelDown,
];

const fn button_word(button: MouseButton) -> &'static str {
    match button {
        MouseButton::Left => "mouse-left",
        MouseButton::Right => "mouse-right",
        MouseButton::Middle => "mouse-middle",
        MouseButton::Back => "mouse-back",
        MouseButton::Forward => "mouse-forward",
        MouseButton::WheelUp => "wheel-up",
        MouseButton::WheelDown => "wheel-down",
    }
}

const fn media_word(key: MediaKey) -> &'static str {
    match key {
        MediaKey::VolumeUp => "volume-up",
        MediaKey::VolumeDown => "volume-down",
        MediaKey::Mute => "mute",
        MediaKey::PlayPause => "play-pause",
        MediaKey::Next => "next-track",
        MediaKey::Previous => "previous-track",
        MediaKey::Stop => "stop",
    }
}

/// The functions but those with a number.
const FUNCTIONS: [(MouseFunction, &str); 16] = [
    (MouseFunction::DpiUp, "dpi-up"),
    (MouseFunction::DpiDown, "dpi-down"),
    (MouseFunction::DpiNext, "dpi-next"),
    (MouseFunction::DpiShift, "dpi-shift"),
    (MouseFunction::ProfileNext, "next-profile"),
    (MouseFunction::ProfilePrevious, "previous-profile"),
    (MouseFunction::ScrollLeft, "scroll-left"),
    (MouseFunction::ScrollRight, "scroll-right"),
    (MouseFunction::LayerHeld, "layer-2"),
    (
        MouseFunction::Computer(ComputerKey::ScreenBrighter),
        "screen-brighter",
    ),
    (
        MouseFunction::Computer(ComputerKey::ScreenDarker),
        "screen-darker",
    ),
    (MouseFunction::Computer(ComputerKey::Browser), "browser"),
    (MouseFunction::Computer(ComputerKey::Mail), "mail"),
    (
        MouseFunction::Computer(ComputerKey::Calculator),
        "calculator",
    ),
    (
        MouseFunction::Computer(ComputerKey::Sleep),
        "computer-sleep",
    ),
    (MouseFunction::Computer(ComputerKey::Wake), "computer-wake"),
];
const HELD_DPI: &str = "dpi-";

/// The word for something a button does to the mouse itself. [`key_change`] reads it back.
#[must_use]
pub fn function_word(function: MouseFunction) -> String {
    if let MouseFunction::DpiHeld(dpi) = function {
        return format!("{HELD_DPI}{dpi}");
    }
    if let MouseFunction::Layers(key) = function {
        return layer_word(key);
    }
    let known = FUNCTIONS.iter().find(|f| f.0 == function);
    known.map_or_else(String::new, |f| f.1.to_owned())
}

/// What stands before the number of a layer, which is counted from 1, and between what is tapped and what is held.
const HOLD_LAYER: &str = "hold-layer-";
const TOGGLE_LAYER: &str = "toggle-layer-";
const LAYER_BELOW: &str = "layer-below";
const NEXT_LAYER: &str = "next-key-layer-";
const NEXT_HELD: &str = "next-key-";
const HELD: &str = "/hold-";

/// The word for something a key does with the layers, or while it is held: "hold-layer-2", "a/hold-ctrl".
fn layer_word(key: LayerKey) -> String {
    let one = |layer: u8| u16::from(layer).saturating_add(1);
    let tapped = |tap| KeyStroke::new(0, tap).map_or_else(String::new, stroke_word);
    match key {
        LayerKey::Below => LAYER_BELOW.to_owned(),
        LayerKey::Held(layer) => format!("{HOLD_LAYER}{}", one(layer)),
        LayerKey::OnOff(layer) => format!("{TOGGLE_LAYER}{}", one(layer)),
        LayerKey::ForNext(layer) => format!("{NEXT_LAYER}{}", one(layer)),
        LayerKey::HeldForNext(held) => {
            let held = KeyStroke::new(held, 0).map_or_else(String::new, stroke_word);
            format!("{NEXT_HELD}{held}")
        }
        LayerKey::TapOrHold { tap, held } => {
            let held = KeyStroke::new(held, 0).map_or_else(String::new, stroke_word);
            format!("{}{HELD}{held}", tapped(tap))
        }
        LayerKey::TapOrLayer { tap, layer } => {
            format!("{}{HELD}layer-{}", tapped(tap), one(layer))
        }
    }
}

fn layer_of(word: &str) -> Option<LayerKey> {
    let number = |digits: &str| {
        let plain = digits.bytes().all(|b| b.is_ascii_digit()) && !digits.starts_with('0');
        digits.parse::<u8>().ok().filter(|_| plain)?.checked_sub(1)
    };
    if word == LAYER_BELOW {
        return Some(LayerKey::Below);
    }
    if let Some(digits) = word.strip_prefix(HOLD_LAYER) {
        return number(digits).map(LayerKey::Held);
    }
    if let Some(digits) = word.strip_prefix(TOGGLE_LAYER) {
        return number(digits).map(LayerKey::OnOff);
    }
    if let Some(digits) = word.strip_prefix(NEXT_LAYER) {
        return number(digits).map(LayerKey::ForNext);
    }
    if let Some(held) = word.strip_prefix(NEXT_HELD) {
        let held = stroke_of(held).filter(|key| key.usage() == 0)?.modifiers();
        return Some(LayerKey::HeldForNext(held));
    }
    let (tap, held) = word.split_once(HELD)?;
    let tap = stroke_of(tap).filter(|key| key.modifiers() == 0)?.usage();
    if let Some(digits) = held.strip_prefix("layer-") {
        let layer = number(digits)?;
        return Some(LayerKey::TapOrLayer { tap, layer });
    }
    let held = stroke_of(held).filter(|key| key.usage() == 0)?.modifiers();
    Some(LayerKey::TapOrHold { tap, held })
}

fn function_of(word: &str) -> Option<MouseFunction> {
    if let Some(key) = layer_of(word) {
        return Some(MouseFunction::Layers(key));
    }
    let known = FUNCTIONS.iter().find(|f| f.1 == word).map(|f| f.0);
    known.or_else(|| {
        let digits = word.strip_prefix(HELD_DPI)?;
        let plain = digits.bytes().all(|b| b.is_ascii_digit()) && !digits.starts_with('0');
        let dpi = digits.parse().ok().filter(|_| plain)?;
        Some(MouseFunction::DpiHeld(dpi))
    })
}

const fn other_word(other: OtherAction) -> &'static str {
    match other {
        OtherAction::Dpi => "dpi",
        OtherAction::Profile => "profile",
        OtherAction::WheelMode => "wheel-mode",
        OtherAction::Tilt => "wheel-tilt",
        OtherAction::Layer => "layer",
        OtherAction::Repeat => "repeat",
        OtherAction::Macro => "macro",
        OtherAction::ByPress => "by-press",
        OtherAction::Unknown => "unknown",
    }
}

fn key_word(usage: u8) -> Option<&'static str> {
    let at = |first: u8, words: &'static [&'static str]| {
        let index = usage.checked_sub(first)?;
        words.get(usize::from(index)).copied()
    };
    at(F13, MORE).or_else(|| at(FIRST, KEYS))
}

fn usage_of(word: &str) -> Option<u8> {
    let at = |first: u8, words: &[&str]| {
        let index = words.iter().position(|w| *w == word)?;
        first.checked_add(u8::try_from(index).ok()?)
    };
    at(FIRST, KEYS).or_else(|| at(F13, MORE))
}

fn stroke_word(key: KeyStroke) -> String {
    let held = MODIFIERS
        .iter()
        .enumerate()
        .filter(|(bit, _)| {
            key.modifiers()
                .checked_shr(u32::try_from(*bit).unwrap_or(8))
                .unwrap_or(0)
                & 1
                == 1
        })
        .map(|(_, word)| (*word).to_owned());
    // A stroke has no usage without a word but 0, for modifiers alone.
    let pressed = (key.usage() != 0).then(|| {
        key_word(key.usage()).map_or_else(|| format!("key-{}", key.usage()), str::to_owned)
    });
    held.chain(pressed).collect::<Vec<_>>().join("+")
}

fn stroke_of(text: &str) -> Option<KeyStroke> {
    let (mut modifiers, mut usage) = (0_u8, 0_u8);
    for part in text.split('+') {
        if let Some(bit) = MODIFIERS.iter().position(|m| *m == part) {
            let bit = 1_u8.checked_shl(u32::try_from(bit).ok()?)?;
            // Twice the same is a slip.
            if modifiers & bit != 0 {
                return None;
            }
            modifiers |= bit;
        } else if usage == 0 {
            usage = usage_of(part)?;
        } else {
            return None;
        }
    }
    KeyStroke::new(modifiers, usage)
}

/// The word for what a key does. [`key_change`] reads it back, but for [`KeyAction::Other`], which cannot be chosen.
#[must_use]
pub fn key_action_word(action: KeyAction) -> String {
    match action {
        KeyAction::Key(key) => stroke_word(key),
        KeyAction::Mouse(button) => button_word(button).to_owned(),
        KeyAction::Media(key) => media_word(key).to_owned(),
        KeyAction::Function(function) => function_word(function),
        KeyAction::Off => "off".to_owned(),
        KeyAction::Other(other) => other_word(other).to_owned(),
    }
}

/// What `text` asks a key to do: `off`, `original`, a mouse button, a media key, something the mouse does to itself, or a
/// key with the modifiers held with it, such as `ctrl+shift+c`. `None` when it is none of these.
#[must_use]
pub fn key_change(text: &str) -> Option<KeyChange> {
    let text = text.to_ascii_lowercase();
    match text.as_str() {
        "off" => return Some(KeyChange::Off),
        "original" => return Some(KeyChange::Original),
        _ => {}
    }
    let button = BUTTONS.into_iter().find(|b| button_word(*b) == text);
    let media = MediaKey::ALL.into_iter().find(|k| media_word(*k) == text);
    button
        .map(KeyChange::Mouse)
        .or(media.map(KeyChange::Media))
        .or_else(|| function_of(&text).map(KeyChange::Function))
        .or_else(|| stroke_of(&text).map(KeyChange::Key))
}

/// The step of a macro that `text` names: what is pressed, and after a colon the wait in milliseconds, which is
/// 0 when it is left out.
#[must_use]
pub fn macro_step(text: &str) -> Option<MacroStep> {
    let (press, wait) = text.split_once(':').unwrap_or((text, "0"));
    let digits = !wait.is_empty() && wait.bytes().all(|b| b.is_ascii_digit());
    let wait_ms = digits.then(|| wait.parse().ok()).flatten()?;
    let press = match key_change(press)? {
        KeyChange::Key(key) => MacroPress::Key(key),
        KeyChange::Mouse(button) => MacroPress::Mouse(button),
        KeyChange::Media(key) => MacroPress::Media(key),
        KeyChange::Function(_) | KeyChange::Off | KeyChange::Original => return None,
    };
    Some(MacroStep { press, wait_ms })
}

/// The same back.
#[must_use]
pub fn macro_step_word(step: MacroStep) -> String {
    let press = key_action_word(match step.press {
        MacroPress::Key(key) => KeyAction::Key(key),
        MacroPress::Mouse(button) => KeyAction::Mouse(button),
        MacroPress::Media(key) => KeyAction::Media(key),
    });
    if step.wait_ms == 0 {
        press
    } else {
        format!("{press}:{}", step.wait_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_of_a_macro_is_read_back() {
        for text in ["a", "ctrl+c:50", "mouse-left:5000", "volume-up", "ctrl"] {
            let step = macro_step(text).unwrap();
            assert_eq!(macro_step_word(step), text);
        }
        assert_eq!(macro_step("a:0"), macro_step("a"));
        let wrong = [
            "", ":", "a:", "a:x", "a:-1", "a:70000", "a:1:2", "off", "original", "dpi-up",
        ];
        for text in wrong {
            assert_eq!(macro_step(text), None, "{text}");
        }
    }

    #[test]
    fn every_word_is_read_back() {
        for modifiers in 0..=u8::MAX {
            for usage in 0..=u8::MAX {
                let Some(key) = KeyStroke::new(modifiers, usage) else {
                    continue;
                };
                let word = key_action_word(KeyAction::Key(key));
                assert_eq!(key_change(&word), Some(KeyChange::Key(key)), "{word}");
            }
        }
        for button in BUTTONS {
            let word = key_action_word(KeyAction::Mouse(button));
            assert_eq!(key_change(&word), Some(KeyChange::Mouse(button)));
        }
        for key in MediaKey::ALL {
            let word = key_action_word(KeyAction::Media(key));
            assert_eq!(key_change(&word), Some(KeyChange::Media(key)));
        }
        let held = MouseFunction::DpiHeld(400);
        let layered = [
            (LayerKey::Below, "layer-below"),
            (LayerKey::Held(1), "hold-layer-2"),
            (LayerKey::OnOff(3), "toggle-layer-4"),
            (LayerKey::TapOrHold { tap: 4, held: 1 }, "a/hold-ctrl"),
            (
                LayerKey::TapOrHold { tap: 0x2C, held: 6 },
                "space/hold-shift+alt",
            ),
            (
                LayerKey::TapOrLayer {
                    tap: 0x39,
                    layer: 1,
                },
                "caps-lock/hold-layer-2",
            ),
        ];
        for (key, word) in layered {
            assert_eq!(layer_word(key), word);
        }
        for wrong in [
            "hold-layer-0",
            "hold-layer-",
            "hold-layer-+2",
            "toggle-layer-300",
            "ctrl/hold-ctrl",
            "ctrl+a/hold-ctrl",
            "a/hold-b",
            "a/hold-",
        ] {
            assert_eq!(key_change(wrong), None, "{wrong}");
        }
        let layered = layered.map(|(key, _)| MouseFunction::Layers(key));
        let all = FUNCTIONS.map(|f| f.0).into_iter().chain([held]);
        for function in all.chain(layered) {
            let word = key_action_word(KeyAction::Function(function));
            assert_eq!(
                key_change(&word),
                Some(KeyChange::Function(function)),
                "{word}"
            );
        }
        assert_eq!(key_change("off"), Some(KeyChange::Off));
    }

    // derived-upstream: torvalds/linux v6.12, drivers/hid/hid-input.c lines 27 to 44 (`hid_keyboard`), with the key codes
    // of include/uapi/linux/input-event-codes.h.
    #[test]
    fn keys_have_their_numbers_of_the_usage_tables() {
        for (word, usage) in [
            ("a", 0x04),
            ("z", 0x1D),
            ("1", 0x1E),
            ("0", 0x27),
            ("enter", 0x28),
            ("backquote", 0x35),
            ("caps-lock", 0x39),
            ("f12", 0x45),
            ("delete", 0x4C),
            ("arrow-up", 0x52),
            ("keypad-1", 0x59),
            ("menu", 0x65),
            ("f13", 0x68),
            ("f24", 0x73),
        ] {
            assert_eq!(usage_of(word), Some(usage), "{word}");
        }
        let copy = KeyStroke::new(0b0001, 0x06).unwrap();
        assert_eq!(key_change("Ctrl+C"), Some(KeyChange::Key(copy)));
    }

    #[test]
    fn what_is_no_key_is_refused() {
        for wrong in [
            "",
            "+",
            "ctrl+",
            "a+b",
            "ctrl+ctrl+a",
            "power",
            "macro",
            "dpi",
            "key-5",
            "dpi-",
            "dpi-0400",
            "dpi-+400",
            "dpi-70000",
            "layer",
        ] {
            assert_eq!(key_change(wrong), None, "{wrong}");
        }
    }
}
