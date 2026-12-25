//! The keys of a new macro, as they are pressed in the page while a recording runs (design/mock/macros.js `mc-record`).
//!
//! Only this window hears them, and only between "Record" and "Stop recording" or until another window is used. They are
//! read from the frame's own events and nothing of them is logged.

use dc_api::input_devices::{KeyStroke, MacroPress};
use egui::{Event, EventFilter, Key, Modifiers, Sense, Ui, vec2};

use crate::input_macros::MacroIntent;

const CTRL: u8 = 0x01;
const SHIFT: u8 = 0x02;
const ALT: u8 = 0x04;
/// The Windows key, or Command.
const WIN: u8 = 0x08;
const C: u8 = 0x06;
const V: u8 = 0x19;
const X: u8 = 0x1B;

/// Takes the keyboard for the page and says what was pressed since the last frame, or that the recording is over.
pub(super) fn listen(ui: &mut Ui) -> Option<MacroIntent> {
    let (_, response) = ui.allocate_exact_size(vec2(0.0, 0.0), Sense::focusable_noninteractive());
    // Tab, Escape and the arrows are keys like any other now.
    let filter = EventFilter {
        tab: true,
        horizontal_arrows: true,
        vertical_arrows: true,
        escape: true,
    };
    ui.memory_mut(|m| {
        m.request_focus(response.id);
        m.set_focus_lock_filter(response.id, filter);
    });
    if !ui.input(|i| i.focused) {
        return Some(MacroIntent::Record(false));
    }
    let key = response.id.with("pasted");
    let mut pasted = ui.data(|d| d.get_temp(key)).unwrap_or(false);
    let pressed = ui.input(|i| heard(&i.events, i.modifiers, &mut pasted));
    ui.data_mut(|d| d.insert_temp(key, pasted));
    (!pressed.is_empty()).then_some(MacroIntent::Heard(pressed))
}

fn held(modifiers: Modifiers) -> u8 {
    [
        (modifiers.ctrl, CTRL),
        (modifiers.shift, SHIFT),
        (modifiers.alt, ALT),
        (modifiers.mac_cmd, WIN),
    ]
    .into_iter()
    .filter(|(held, _)| *held)
    .fold(0, |all, (_, bit)| all | bit)
}

/// What was pressed. The window gets "copy", "cut" and "paste" in place of their keys, and nothing at all when there is
/// nothing to paste: then only the key going up tells (`pasted` says whether one was told of already).
fn heard(events: &[Event], modifiers: Modifiers, pasted: &mut bool) -> Vec<MacroPress> {
    let stroke = |modifiers, usage| KeyStroke::new(held(modifiers), usage).map(MacroPress::Key);
    let command = |usage| {
        if modifiers.command {
            stroke(modifiers, usage)
        } else {
            None
        }
    };
    let mut all = Vec::new();
    for event in events {
        let press = if matches!(event, Event::Copy) {
            command(C)
        } else if matches!(event, Event::Cut) {
            command(X)
        } else if matches!(event, Event::Paste(_)) {
            *pasted = true;
            command(V)
        } else if let Event::Key {
            key,
            physical_key,
            pressed,
            repeat: false,
            modifiers,
        } = event
        {
            let is_paste = *key == Key::V && modifiers.command;
            // Told of when it went down.
            *pasted |= *pressed && is_paste;
            match (*pressed, is_paste) {
                (true, _) => usage_of(physical_key.unwrap_or(*key))
                    .and_then(|usage| stroke(*modifiers, usage)),
                (false, true) if !std::mem::take(pasted) => stroke(*modifiers, V),
                (false, _) => None,
            }
        } else {
            None
        };
        all.extend(press);
    }
    all
}

/// Those without a letter, a digit or a number in their name; 0 comes after 9 in the table.
const OTHERS: [(Key, u8); 27] = [
    (Key::Num0, 0x27),
    (Key::Enter, 0x28),
    (Key::Escape, 0x29),
    (Key::Backspace, 0x2A),
    (Key::Tab, 0x2B),
    (Key::Space, 0x2C),
    (Key::Minus, 0x2D),
    (Key::Equals, 0x2E),
    (Key::OpenBracket, 0x2F),
    (Key::CloseBracket, 0x30),
    (Key::Backslash, 0x31),
    (Key::Semicolon, 0x33),
    (Key::Quote, 0x34),
    (Key::Backtick, 0x35),
    (Key::Comma, 0x36),
    (Key::Period, 0x37),
    (Key::Slash, 0x38),
    (Key::Insert, 0x49),
    (Key::Home, 0x4A),
    (Key::PageUp, 0x4B),
    (Key::Delete, 0x4C),
    (Key::End, 0x4D),
    (Key::PageDown, 0x4E),
    (Key::ArrowRight, 0x4F),
    (Key::ArrowLeft, 0x50),
    (Key::ArrowDown, 0x51),
    (Key::ArrowUp, 0x52),
];

/// The number of a key on a US keyboard; `None` for one that a mouse is not given.
///
/// derived-doc: the keyboard page (07) of the USB HID usage tables, as the crate `hut` 0.6.0 generates it from them,
/// <https://crates.io/crates/hut/0.6.0>, 2026-12-23.
fn usage_of(key: Key) -> Option<u8> {
    let of = |first: u8, from: u8, at: u8| at.checked_sub(from)?.checked_add(first);
    let name = key.name().as_bytes();
    match name {
        [letter @ b'A'..=b'Z'] => return of(0x04, b'A', *letter),
        [digit @ b'1'..=b'9'] => return of(0x1E, b'1', *digit),
        [b'F', digits @ ..] => {
            let number: Option<u8> = std::str::from_utf8(digits).ok()?.parse().ok();
            match number {
                Some(n @ 1..=12) => return of(0x3A, 1, n),
                Some(n @ 13..=24) => return of(0x68, 13, n),
                Some(_) | None => {}
            }
        }
        _ => {}
    }
    OTHERS
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, usage)| *usage)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(key: Key, pressed: bool, modifiers: Modifiers) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        }
    }

    fn stroke(modifiers: u8, usage: u8) -> MacroPress {
        MacroPress::Key(KeyStroke::new(modifiers, usage).unwrap())
    }

    fn all(events: &[Event], modifiers: Modifiers) -> Vec<MacroPress> {
        heard(events, modifiers, &mut false)
    }

    #[test]
    fn every_key_has_its_number_of_the_usage_tables() {
        for (key, usage) in [
            (Key::A, 0x04),
            (Key::Z, 0x1D),
            (Key::Num1, 0x1E),
            (Key::Num9, 0x26),
            (Key::Num0, 0x27),
            (Key::F, 0x09),
            (Key::F1, 0x3A),
            (Key::F12, 0x45),
            (Key::F13, 0x68),
            (Key::F24, 0x73),
            (Key::Escape, 0x29),
            (Key::ArrowUp, 0x52),
        ] {
            assert_eq!(usage_of(key), Some(usage), "{key:?}");
        }
        assert_eq!(usage_of(Key::F25), None);
        assert_eq!(usage_of(Key::Copy), None);
        // No two keys are one.
        let mut seen = std::collections::BTreeSet::new();
        let known: Vec<u8> = Key::ALL.iter().filter_map(|k| usage_of(*k)).collect();
        assert!(known.len() > 70);
        assert!(known.into_iter().all(|usage| seen.insert(usage)));
    }

    #[test]
    fn a_key_counts_when_it_goes_down_and_once() {
        let shift = Modifiers::SHIFT;
        let mut again = key(Key::A, true, Modifiers::NONE);
        if let Event::Key { repeat, .. } = &mut again {
            *repeat = true;
        }
        let events = [
            key(Key::A, true, Modifiers::NONE),
            again,
            Event::Text("a".to_owned()),
            key(Key::A, false, Modifiers::NONE),
            key(Key::Tab, true, shift),
            key(Key::Escape, true, Modifiers::NONE),
        ];
        assert_eq!(
            all(&events, Modifiers::NONE),
            [stroke(0, 4), stroke(SHIFT, 0x2B), stroke(0, 0x29)]
        );
    }

    // The place on the keyboard counts, not what the person's layout has there.
    #[test]
    fn a_key_is_its_place_on_a_us_keyboard() {
        let mut azerty = key(Key::A, true, Modifiers::NONE);
        if let Event::Key { physical_key, .. } = &mut azerty {
            *physical_key = Some(Key::Q);
        }
        assert_eq!(all(&[azerty], Modifiers::NONE), [stroke(0, 0x14)]);
    }

    #[test]
    fn copy_cut_and_paste_are_their_keys() {
        let command = Modifiers {
            ctrl: true,
            command: true,
            ..Modifiers::NONE
        };
        let events = [
            Event::Copy,
            key(Key::C, false, command),
            Event::Cut,
            Event::Paste("a secret".to_owned()),
            key(Key::V, false, command),
            // With nothing to paste only this is told.
            key(Key::V, false, command),
        ];
        let expected = [C, X, V, V].map(|usage| stroke(CTRL, usage));
        assert_eq!(all(&events, command), expected);
    }
}
