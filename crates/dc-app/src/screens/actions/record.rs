//! The keys a person presses in this window while "Recording" is shown (mock `ac-record`). Nothing outside the window is
//! heard: these are the window's own events. The recorder of the macros that a mouse stores has its key numbers from here.

use dc_api::input_devices::KeyStroke;
use egui::{Event, Key, Modifiers};

pub(crate) const CTRL: u8 = 0x01;
pub(crate) const SHIFT: u8 = 0x02;
const ALT: u8 = 0x04;
const COMMAND: u8 = 0x08;

/// Takes the key presses out of the window's events, so that no field and no button of the page gets them.
pub(super) fn take(events: &mut Vec<Event>) -> Vec<KeyStroke> {
    let mut keys = Vec::new();
    events.retain(|event| match stroke(event) {
        Heard::Key(key) => {
            keys.push(key);
            false
        }
        Heard::Dropped => false,
        Heard::NotAKey => true,
    });
    keys
}

enum Heard {
    Key(KeyStroke),
    /// Of the keyboard, but not a press that counts.
    Dropped,
    NotAKey,
}

/// The window makes one event of its own of Ctrl C, X and V (Command on a Mac).
fn edit(usage: u8) -> Heard {
    let held = if cfg!(target_os = "macos") {
        COMMAND
    } else {
        CTRL
    };
    KeyStroke::new(held, usage).map_or(Heard::Dropped, Heard::Key)
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "an enum of egui's: every other event is not of the keyboard"
)]
fn stroke(event: &Event) -> Heard {
    match event {
        Event::Copy => edit(0x06),
        Event::Cut => edit(0x1B),
        Event::Paste(_) => edit(0x19),
        Event::Key {
            key,
            physical_key,
            pressed: true,
            repeat: false,
            modifiers,
        } => usage(physical_key.unwrap_or(*key))
            .and_then(|usage| KeyStroke::new(held(*modifiers), usage))
            .map_or(Heard::Dropped, Heard::Key),
        Event::Text(_) | Event::Key { .. } => Heard::Dropped,
        _ => Heard::NotAKey,
    }
}

/// What is held, as `KeyStroke` counts it.
pub(crate) fn held(modifiers: Modifiers) -> u8 {
    [
        (modifiers.ctrl, CTRL),
        (modifiers.shift, SHIFT),
        (modifiers.alt, ALT),
        (modifiers.mac_cmd, COMMAND),
    ]
    .into_iter()
    .filter(|(on, _)| *on)
    .fold(0, |all, (_, bit)| all | bit)
}

/// Keys whose numbers follow one another, with the number of the first.
// derived-doc: USB HID Usage Tables 1.5, section 10 "Keyboard/Keypad Page (0x07)",
// <https://usb.org/sites/default/files/hut1_5.pdf>, read 2026-12-25.
const RUNS: [(u8, &[Key]); 6] = [
    (
        0x04,
        &[
            Key::A,
            Key::B,
            Key::C,
            Key::D,
            Key::E,
            Key::F,
            Key::G,
            Key::H,
            Key::I,
            Key::J,
            Key::K,
            Key::L,
            Key::M,
            Key::N,
            Key::O,
            Key::P,
            Key::Q,
            Key::R,
            Key::S,
            Key::T,
            Key::U,
            Key::V,
            Key::W,
            Key::X,
            Key::Y,
            Key::Z,
        ],
    ),
    (
        0x1E,
        &[
            Key::Num1,
            Key::Num2,
            Key::Num3,
            Key::Num4,
            Key::Num5,
            Key::Num6,
            Key::Num7,
            Key::Num8,
            Key::Num9,
            Key::Num0,
        ],
    ),
    (
        0x28,
        &[
            Key::Enter,
            Key::Escape,
            Key::Backspace,
            Key::Tab,
            Key::Space,
            Key::Minus,
            Key::Equals,
            Key::OpenBracket,
            Key::CloseBracket,
            Key::Backslash,
        ],
    ),
    (
        0x33,
        &[
            Key::Semicolon,
            Key::Quote,
            Key::Backtick,
            Key::Comma,
            Key::Period,
            Key::Slash,
        ],
    ),
    (
        0x3A,
        &[
            Key::F1,
            Key::F2,
            Key::F3,
            Key::F4,
            Key::F5,
            Key::F6,
            Key::F7,
            Key::F8,
            Key::F9,
            Key::F10,
            Key::F11,
            Key::F12,
        ],
    ),
    (
        0x49,
        &[
            Key::Insert,
            Key::Home,
            Key::PageUp,
            Key::Delete,
            Key::End,
            Key::PageDown,
            Key::ArrowRight,
            Key::ArrowLeft,
            Key::ArrowDown,
            Key::ArrowUp,
        ],
    ),
];
/// F13 to F24.
const MORE: (u8, &[Key]) = (
    0x68,
    &[
        Key::F13,
        Key::F14,
        Key::F15,
        Key::F16,
        Key::F17,
        Key::F18,
        Key::F19,
        Key::F20,
        Key::F21,
        Key::F22,
        Key::F23,
        Key::F24,
    ],
);
/// What some systems call a key when they do not say its place.
const PRINTED: [(Key, u8); 4] = [
    (Key::Plus, 0x2E),
    (Key::Pipe, 0x31),
    (Key::Colon, 0x33),
    (Key::Questionmark, 0x38),
];

/// The key's number on the keyboard page (07); `None` for one that cannot be played.
pub(crate) fn usage(key: Key) -> Option<u8> {
    let printed = PRINTED.into_iter().find(|(k, _)| *k == key);
    place(key).or(printed.map(|(_, usage)| usage))
}

/// The number of a key that the system names by its place.
pub(crate) fn place(key: Key) -> Option<u8> {
    let runs = RUNS.into_iter().chain([MORE]);
    let mut found = runs.filter_map(|(first, keys)| {
        let at = keys.iter().position(|k| *k == key)?;
        first.checked_add(u8::try_from(at).ok()?)
    });
    found.next()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(key: Key, physical: Option<Key>, modifiers: Modifiers) -> Event {
        Event::Key {
            key,
            physical_key: physical,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    fn heard(event: Event) -> Vec<(u8, u8)> {
        let keys = take(&mut vec![event]);
        keys.iter().map(|k| (k.modifiers(), k.usage())).collect()
    }

    // derived-doc: USB HID Usage Tables 1.5, section 10: A is 04, 1 is 1E, 0 is 27, Enter 28, F1 3A, F12 45, F13 68, F24 73.
    #[test]
    fn a_press_is_its_place_on_the_keyboard() {
        for (key, usage) in [
            (Key::A, 0x04),
            (Key::Z, 0x1D),
            (Key::Num1, 0x1E),
            (Key::Num0, 0x27),
            (Key::Enter, 0x28),
            (Key::F1, 0x3A),
            (Key::F12, 0x45),
            (Key::F13, 0x68),
            (Key::F24, 0x73),
            (Key::ArrowUp, 0x52),
            (Key::Delete, 0x4C),
            (Key::Slash, 0x38),
            (Key::Backslash, 0x31),
        ] {
            assert_eq!(
                heard(press(key, None, Modifiers::NONE)),
                [(0, usage)],
                "{key:?}"
            );
        }
        // The place counts, not what the layout prints there: Y on a German keyboard is where Z is on a US one.
        let y = press(Key::Y, Some(Key::Z), Modifiers::SHIFT);
        assert_eq!(heard(y), [(SHIFT, 0x1D)]);
        let both = Modifiers {
            ctrl: true,
            alt: true,
            ..Modifiers::NONE
        };
        assert_eq!(heard(press(Key::Tab, None, both)), [(CTRL | ALT, 0x2B)]);
    }

    #[test]
    fn copy_cut_and_paste_are_keys_too_and_what_is_pasted_is_not_kept() {
        let held = if cfg!(target_os = "macos") {
            COMMAND
        } else {
            CTRL
        };
        assert_eq!(heard(Event::Copy), [(held, 0x06)]);
        assert_eq!(heard(Event::Cut), [(held, 0x1B)]);
        assert_eq!(heard(Event::Paste("secret".to_owned())), [(held, 0x19)]);
    }

    #[test]
    fn the_page_gets_none_of_the_keys_and_all_of_the_mouse() {
        let up = Event::Key {
            key: Key::Tab,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        let repeated = Event::Key {
            key: Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: true,
            modifiers: Modifiers::NONE,
        };
        let mut events = vec![
            up,
            repeated,
            Event::Text("a".to_owned()),
            Event::PointerGone,
        ];
        let none: [KeyStroke; 0] = [];
        assert_eq!(take(&mut events), none);
        assert_eq!(events, [Event::PointerGone]);
    }
}
