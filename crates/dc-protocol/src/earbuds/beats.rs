//! Beats, over the serial port, as the maker's app for Android talks to them.
//!
//! derived-doc: PairFree 67877f47, `docs/apple/B2P.md`: the frame, the commands and the values from the Beats app 2.12
//! (`libB2pAdapter.so`, whose functions keep their names), and `data/apple/devices.json`: what each model has, from the app's
//! `products_descriptor.json`. Nobody is known to have tried it on a real one.
//!
//! A command is even, and its answer has the next odd number; here both have the even one. The product id comes first.

use dc_core::Part;

use super::models::Model;
use super::{Ask, Cell, Heard, What, level};

pub(super) const PRODUCT: u16 = 0x013A;
pub(super) const BATTERY: u16 = 0x0152;

pub(super) fn opening() -> Vec<Ask> {
    vec![Ask::read(PRODUCT)]
}

pub(super) fn batteries() -> Vec<Ask> {
    vec![Ask::read(BATTERY)]
}

pub(super) fn heard(model: &Model, command: u16, payload: &[u8]) -> Vec<Heard> {
    let what = match (command, payload) {
        (PRODUCT, [low, high]) => {
            let id = u16::from_le_bytes([*low, *high]);
            return vec![Heard::Model(format!("{id:04X}"))];
        }
        // One level for the whole; what the other bytes say is not known.
        (BATTERY, [_, _, raw, charging, _]) => {
            return vec![Heard::Battery(Cell {
                part: Part::Single,
                level: level(*raw),
                charging: match charging {
                    0 => Some(false),
                    1 => Some(true),
                    _ => None,
                },
            })];
        }
        // 2 is on. The one reading has 0 for off, the other 1; both say that it is not on.
        (0x014C, [0]) => return vec![Heard::Setting(What::InEar, 1)],
        (0x014C, [_]) => What::InEar,
        (0x047C, [_]) => What::OneEarbud,
        (0x050C, [_]) => What::CaseTones,
        _ => return Vec::new(),
    };
    let byte = payload.first().filter(|_| model.offer(what).is_some());
    byte.map(|b| Heard::Setting(what, *b)).into_iter().collect()
}
