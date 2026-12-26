//! Against a Vial keyboard made up here, which answers as vial-qmk dd43959a, `quantum/vial.c` L92-L225 and `quantum/qmk_settings.c`
//! L240-L300, says. No real keyboard was asked.

use std::collections::BTreeMap;

use dc_core::input_keys::MediaKey;

use super::*;
use crate::input::guard::{self, Frame};
use crate::input::{Family, extras as shared};

/// Two keys, two knobs, "Split Backspace" (on or off) and "Bottom Row" (6U, 7U, Blocker), packed with the xz of Python 3.
#[rustfmt::skip]
const PACKED: &[u8] = &[0xFD, 0x37, 0x7A, 0x58, 0x5A, 0x00, 0x00, 0x04, 0xE6, 0xD6, 0xB4, 0x46, 0x02, 0x00, 0x21, 0x01, 0x16, 0x00, 0x00, 0x00, 0x74, 0x2F, 0xE5, 0xA3, 0xE0, 0x00, 0xE8, 0x00, 0x89, 0x5D, 0x00, 0x3D, 0x88, 0x89, 0xA6, 0x54, 0x75, 0x0A, 0x36, 0xE1, 0x82, 0xAE, 0xFA, 0x7A, 0x1A, 0xA6, 0xFC, 0xA2, 0xED, 0x49, 0x46, 0xC6, 0xC6, 0x5E, 0x71, 0x77, 0xBB, 0xD0, 0x57, 0x35, 0x30, 0x6F, 0xB1, 0x01, 0x1E, 0xC6, 0xA2, 0x57, 0x43, 0xCE, 0xC0, 0xC5, 0x3D, 0xEE, 0x53, 0xEF, 0xBE, 0xEF, 0x46, 0x79, 0x22, 0x5F, 0xA2, 0x3B, 0x7A, 0x9E, 0x5F, 0x08, 0x15, 0x2E, 0x6D, 0x8F, 0x33, 0x57, 0x7E, 0x8A, 0x38, 0x3B, 0x26, 0xC2, 0x25, 0xBB, 0xA2, 0x56, 0x5D, 0xBE, 0x99, 0x6E, 0x84, 0x85, 0xBD, 0x5B, 0xFD, 0x2E, 0x34, 0x08, 0xB1, 0x40, 0xFE, 0x30, 0xD4, 0x76, 0x9E, 0xA0, 0x83, 0x11, 0x72, 0xA1, 0x86, 0x30, 0xF4, 0x30, 0x7B, 0x2A, 0xBA, 0x7E, 0xD3, 0x22, 0x7F, 0x42, 0x08, 0xCB, 0x91, 0xE8, 0x73, 0xE5, 0xE9, 0xCD, 0x75, 0x5B, 0x65, 0xC1, 0xDF, 0x2E, 0x5F, 0x96, 0xAA, 0x98, 0x09, 0xDC, 0xEF, 0x44, 0x9A, 0x39, 0x0A, 0xE1, 0xD3, 0x00, 0x00, 0x00, 0x00, 0x00, 0x69, 0x49, 0x73, 0xC8, 0x4A, 0x80, 0xA2, 0x67, 0x00, 0x01, 0xA5, 0x01, 0xE9, 0x01, 0x00, 0x00, 0xB5, 0x19, 0x51, 0x1D, 0xB1, 0xC4, 0x67, 0xFB, 0x02, 0x00, 0x00, 0x00, 0x00, 0x04, 0x59, 0x5A];

const LAYERS: u8 = 2;
const VOLUME_DOWN: u16 = 0x00AA;
const VOLUME_UP: u16 = 0x00A9;

struct Keyboard {
    version: u8,
    is_vial: bool,
    knobs: BTreeMap<(u8, u8, u8), u16>,
    layout: u32,
    settings: BTreeMap<u16, u16>,
    /// Takes no change, though it answers as if it had.
    deaf: bool,
    /// Has no settings of that kind.
    plain: bool,
    changes: Vec<Vec<u8>>,
}

impl Keyboard {
    fn new() -> Self {
        let mut knobs = BTreeMap::new();
        for layer in 0..LAYERS {
            for knob in 0..2 {
                knobs.insert((layer, knob, 0), VOLUME_DOWN);
                knobs.insert((layer, knob, 1), VOLUME_UP);
            }
        }
        // It has more settings than are known here, and more than one answer holds.
        let mut settings: BTreeMap<u16, u16> = (1..=27).map(|id| (id, 0)).collect();
        settings.remove(&8);
        settings.extend([(7, 200), (25, 175), (20, 5), (6, 5000), (22, 1)]);
        Self {
            version: 9,
            is_vial: true,
            knobs,
            layout: 0b101,
            settings,
            deaf: false,
            plain: false,
            changes: Vec::new(),
        }
    }

    fn take(&mut self, asked: &[u8]) -> Vec<u8> {
        let change = matches!(asked, [0x03 | 0x05 | 0x07, ..] | [0xFE, 0x04 | 0x0B, ..]);
        if change {
            self.changes.push(asked.to_vec());
        }
        let keep = change && !self.deaf;
        let mut said = asked.to_vec();
        let mut put = |bytes: &[u8]| said[..bytes.len()].copy_from_slice(bytes);
        let id = || u16::from_le_bytes([asked[2], asked[3]]);
        match asked {
            [0x01, ..] => put(&[1, 0, self.version]),
            [0x11, ..] => put(&[0x11, LAYERS]),
            [0x02, 0x02, ..] => {
                let options = self.layout.to_be_bytes();
                put(&[&[2, 2], &options[..]].concat());
            }
            [0x03, 0x02, options @ ..] if keep => {
                self.layout = u32::from_be_bytes(*options.first_chunk().unwrap());
            }
            [0xFE, ..] if !self.is_vial => {}
            [0xFE, 0x00, ..] => {
                said.fill(0);
                said[0] = 6;
            }
            [0xFE, 0x01, ..] => {
                let size = u32::try_from(PACKED.len()).unwrap().to_le_bytes();
                put(&size);
            }
            [0xFE, 0x02, part, ..] => {
                let from = usize::from(*part) * 32;
                let end = PACKED.len().min(from.saturating_add(32));
                put(&PACKED[from..end]);
            }
            [0xFE, 0x03, layer, knob, ..] => {
                let of = |way| self.knobs.get(&(*layer, *knob, way)).copied().unwrap_or(0);
                let both = [of(0).to_be_bytes(), of(1).to_be_bytes()].concat();
                put(&both);
            }
            [0xFE, 0x04, layer, knob, way, high, low, ..] if keep => {
                let code = u16::from_be_bytes([*high, *low]);
                self.knobs.insert((*layer, *knob, *way), code);
            }
            [0xFE, 0x09, ..] => {
                said.fill(0xFF);
                let all = self.settings.keys().filter(|k| **k > id() && !self.plain);
                for (place, id) in said.chunks_mut(2).zip(all) {
                    place.copy_from_slice(&id.to_le_bytes());
                }
            }
            [0xFE, 0x0A, ..] => match self.settings.get(&id()) {
                Some(value) => {
                    let [low, high] = value.to_le_bytes();
                    let two = kind_of(id()).is_none_or(|k| k.bytes == 2);
                    let value: &[u8] = if two { &[0, low, high] } else { &[0, low] };
                    put(value);
                }
                None => put(&[0xFF]),
            },
            [0xFE, 0x0B, _, _, low, high, ..] => {
                if keep {
                    self.settings
                        .insert(id(), u16::from_le_bytes([*low, *high]));
                }
                put(&[0]);
            }
            _ => {}
        }
        said
    }

    fn run(&mut self, mut talk: Box<dyn Talk>) -> End {
        let mut answer = Vec::new();
        for _ in 0..500 {
            let Some(next) = talk.next() else {
                return talk.end();
            };
            if let Some(frame) = next.frame {
                answer = [&[0], &self.take(&frame.bytes()[1..])[..]].concat();
            }
            talk.answer(&std::mem::take(&mut answer));
        }
        panic!("it never ends");
    }

    fn read(&mut self) -> Vec<Item> {
        let end = self.run(shared::read(&super::super::MODEL, 0).unwrap());
        let End::Read(items) = end else {
            panic!("not read: {end:?}");
        };
        items
    }

    fn set(&mut self, which: Extra, old: u32, new: u32) -> End {
        self.run(shared::set(&super::super::MODEL, 0, which, old, new).unwrap())
    }

    fn value(&mut self, which: Extra) -> u32 {
        let items = self.read();
        let item = items.into_iter().find(|i| i.which == which).unwrap();
        item.value.unwrap()
    }
}

const LEFT: Extra = Extra::Knob {
    layer: 1,
    knob: 0,
    right: false,
};

#[test]
fn everything_it_has_is_read_and_nothing_is_changed() {
    let mut keyboard = Keyboard::new();
    let items = keyboard.read();
    assert_eq!(keyboard.changes, Vec::<Vec<u8>>::new());
    // Two layers of two knobs that turn two ways, two parts of the layout, and the known settings.
    assert_eq!(items.len(), 8 + 2 + KINDS.len());
    let knob = items.iter().find(|i| i.which == LEFT).unwrap();
    assert_eq!(knob.value, Ok(VOLUME_DOWN.into()));
    assert_eq!(
        shared::action(&Takes::Keys, VOLUME_DOWN.into()),
        KeyAction::Media(MediaKey::VolumeDown)
    );
    let layout: Vec<_> = items
        .iter()
        .filter(|i| matches!(i.which, Extra::Layout(_)))
        .map(|i| (i.label.as_str(), i.takes.clone(), i.value.clone()))
        .collect();
    let names = ["6U", "7U", "Blocker"].map(str::to_owned);
    let row = Takes::Choices((0..).zip(names).collect());
    // The last one has the lowest bits: 1 01.
    assert_eq!(
        layout,
        [
            ("Split Backspace", Takes::Switch, Ok(1)),
            ("Bottom Row", row, Ok(1))
        ]
    );
    assert_eq!(keyboard.value(Extra::Tap(Tap::Term)), 200);
    assert_eq!(keyboard.value(Extra::Tap(Tap::PermissiveHold)), 1);
    // They come in the order they are shown.
    let taps: Vec<_> = items
        .iter()
        .filter_map(|i| match i.which {
            Extra::Tap(tap) => Some(tap),
            Extra::Knob { .. } | Extra::Layout(_) | Extra::Key(_) | Extra::Place(_) => None,
        })
        .collect();
    let shown: Vec<_> = Tap::ALL.into_iter().filter(|t| taps.contains(t)).collect();
    assert_eq!(taps.len(), shown.len());
}

#[test]
fn a_change_is_confirmed_and_goes_back() {
    let mute = shared::code_of(&Takes::Keys, KeyChange::Media(MediaKey::Mute)).unwrap();
    for (which, old, new) in [
        (LEFT, VOLUME_DOWN.into(), mute),
        (Extra::Layout(0), 1, 0),
        (Extra::Layout(1), 1, 2),
        (Extra::Tap(Tap::Term), 200, 250),
        (Extra::Tap(Tap::PermissiveHold), 1, 0),
        (Extra::Tap(Tap::Toggle), 5, 3),
    ] {
        let mut keyboard = Keyboard::new();
        let before = keyboard.read();
        let End::Confirmed(item) = keyboard.set(which, old, new) else {
            panic!("{which:?}");
        };
        assert_eq!((item.which, item.value), (which, Ok(new)));
        assert_eq!(keyboard.changes.len(), 1);
        // Nothing else moved.
        let after = keyboard.read();
        let other: Vec<_> = before.iter().zip(&after).filter(|(a, b)| a != b).collect();
        assert_eq!(other.len(), 1, "{which:?}: {other:?}");
        assert!(matches!(keyboard.set(which, new, old), End::Confirmed(_)));
        assert_eq!(keyboard.read(), before);
    }
}

#[test]
fn the_messages_are_as_the_sources_say() {
    let sent = |which, old, new| {
        let mut keyboard = Keyboard::new();
        keyboard.set(which, old, new);
        keyboard.changes.remove(0)[..8].to_vec()
    };
    let mute = shared::code_of(&Takes::Keys, KeyChange::Media(MediaKey::Mute)).unwrap();
    let [high, low] = u16::try_from(mute).unwrap().to_be_bytes();
    assert_eq!(
        sent(LEFT, VOLUME_DOWN.into(), mute),
        [0xFE, 4, 1, 0, 0, high, low, 0]
    );
    assert_eq!(sent(Extra::Layout(1), 1, 2), [3, 2, 0, 0, 0, 0b110, 0, 0]);
    // vitaly e851da22, `src/protocol/qmk_settings.rs`: the value low byte first.
    assert_eq!(
        sent(Extra::Tap(Tap::Term), 200, 300),
        [0xFE, 0x0B, 7, 0, 0x2C, 1, 0, 0]
    );
}

#[test]
fn only_what_the_keyboard_says_afterwards_counts() {
    let mut deaf = Keyboard::new();
    deaf.deaf = true;
    let end = deaf.set(Extra::Tap(Tap::Term), 200, 250);
    assert!(matches!(end, End::Differs(item) if item.value == Ok(200)));
    // Another value than the one that was read: somebody changed it meanwhile.
    let mut keyboard = Keyboard::new();
    let end = keyboard.set(Extra::Tap(Tap::Term), 180, 250);
    assert_eq!(end, End::Refused(CHANGED));
    // It has it already.
    let end = keyboard.set(Extra::Tap(Tap::Term), 180, 200);
    assert!(matches!(end, End::Confirmed(_)));
    // A knob that does something that could not be sent back.
    keyboard.knobs.insert((1, 0, 0), 0x7C00);
    let end = keyboard.set(LEFT, 0x7C00, VOLUME_UP.into());
    assert_eq!(end, End::Refused(NO_WAY_BACK));
    // What it does not have.
    let third = Extra::Knob {
        layer: 0,
        knob: 2,
        right: false,
    };
    assert_eq!(keyboard.set(third, 0, 4), End::Refused(NOT_THERE));
    assert_eq!(
        keyboard.set(Extra::Layout(2), 0, 1),
        End::Refused(NOT_THERE)
    );
    assert_eq!(
        keyboard.set(Extra::Layout(1), 1, 3),
        End::Refused(NOT_THERE)
    );
    assert_eq!(keyboard.changes, Vec::<Vec<u8>>::new());
}

#[test]
fn a_keyboard_with_via_alone_and_one_without_such_settings_say_nothing() {
    let mut via = Keyboard::new();
    via.version = 12;
    assert_eq!(via.read(), []);
    let mut old = Keyboard::new();
    old.is_vial = false;
    assert_eq!(old.read(), []);
    let mut plain = Keyboard::new();
    plain.plain = true;
    let items = plain.read();
    assert!(items.iter().all(|i| !matches!(i.which, Extra::Tap(_))));
    assert_eq!(items.len(), 10);
    let mut silent = shared::read(&super::super::MODEL, 0).unwrap();
    while silent.next().is_some() {
        silent.answer(&[]);
    }
    assert_eq!(silent.end(), End::NotRead(ReadError::NoReply));
}

#[test]
fn the_guard_takes_these_and_nothing_near_them() {
    let allowed = |start: &[u8]| {
        let mut bytes = vec![0];
        bytes.extend_from_slice(start);
        bytes.resize(33, 0);
        Frame::new(Family::Via, bytes).is_ok()
    };
    assert!(allowed(&[0xFE, 3, 1, 1]) && allowed(&[0xFE, 0x0A, 7, 0]));
    assert!(allowed(&[0xFE, 0x0B, 7, 0, 0x10, 0x27]));
    for wrong in [
        // Above the highest value; a switch that is 2; the setting that can turn keys off, and unknown ones.
        &[0xFE, 0x0B, 7, 0, 0x11, 0x27][..],
        &[0xFE, 0x0B, 22, 0, 2],
        &[0xFE, 0x0B, 21, 0, 1],
        &[0xFE, 0x0A, 21, 0],
        &[0xFE, 0x0B, 3, 0, 1],
        &[0xFE, 0x0B, 28, 0, 1],
        // Reset, unlock, lock, tap dances.
        &[0xFE, 0x0C],
        &[0xFE, 5],
        &[0xFE, 6],
        &[0xFE, 7],
        &[0xFE, 8],
        &[0xFE, 0x0D],
        // A knob that restarts the keyboard for new firmware, a third way to turn it, and a plain VIA one.
        &[0xFE, 4, 0, 0, 0, 0x7C, 0],
        &[0xFE, 4, 0, 0, 2, 0, 4],
        &[0x15, 0, 0, 0, 0, 4],
        &[3, 3, 0, 0, 0, 1],
    ] {
        assert!(!allowed(wrong), "{wrong:02X?}");
    }
    for never in guard::never_sent(Family::Via) {
        let sent = guard::sent(Family::Via);
        assert!(sent.iter().all(|s| s.command != never.command));
    }
}
