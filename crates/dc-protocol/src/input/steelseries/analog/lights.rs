//! The lights of these keyboards: one colour for all keys, and their own lights again.
//!
//! - `3A n` and `n` times a key with its red, green and blue: at most 15 keys in a report.
//! - `3B`: the lights it had.
//!
//! Both only change the memory of the chip that lights the keys: without power it shows its own lights again. No question tells which colours it has, so
//! nothing here is ever confirmed. `milescoviello/steelmc` c3555bcf read both in the firmware 4.16.8 (`commands.rs` L31-L32) and sent them to a real Apex Pro
//! Gen 3; an Apex Pro and an Apex Pro TKL took `3A`, too (`steelseriesgg-rs`, `experimental-protocol.md` L21, L26). On these two nobody is known to have tried
//! `3B`.
//!
//! The way back of other models of this maker is `41`, which is never sent, and `09` would store something: neither has the shape of a report here.

use std::time::Duration;

use super::super::packet;
use super::{FIRMWARE, OTHER_FIRMWARE, listed};
use crate::input::Model;
use dc_core::input::Colour;

const COLOURS: u8 = 0x3A;
const OWN: u8 = 0x3B;
pub(in crate::input::steelseries) const LIGHTS: [u16; 2] = [listed(COLOURS), listed(OWN)];
/// How many keys one report is about.
const MANY: usize = 15;
/// How long the keyboard gets after a report, as after every other change ([`super::TAKES`]).
pub(in crate::input) const TAKES: Duration = super::TAKES;

/// Every key that has a light, by its number: the table of the chip, `keys.rs` L173-L180.
const LIT: [(u8, u8); 6] = [
    (0x04, 0x64),
    (0x85, 0x85),
    (0x87, 0x8B),
    (0xE0, 0xE7),
    (0xF0, 0xF0),
    (0xFB, 0xFB),
];

/// The reports that light every key in `colour`, which is black for dark; `None` tells it to show its own lights again.
pub(in crate::input) fn reports(colour: Option<Colour>) -> Vec<Vec<u8>> {
    let Some(Colour { r, g, b }) = colour else {
        return vec![packet(&[OWN])];
    };
    let keys: Vec<[u8; 4]> = LIT
        .iter()
        .flat_map(|(first, last)| *first..=*last)
        .map(|key| [key, r, g, b])
        .collect();
    keys.chunks(MANY)
        .map(|part| super::report(&[COLOURS], part))
        .collect()
}

/// The number in the lists of `bytes`, when it is exactly one of [`reports`].
pub(in crate::input::steelseries) fn command_of(bytes: &[u8]) -> Option<u16> {
    let (command, colour) = match bytes {
        [0, COLOURS, _, _, r, g, b, ..] => (
            COLOURS,
            Some(Colour {
                r: *r,
                g: *g,
                b: *b,
            }),
        ),
        [0, OWN, ..] => (OWN, None),
        _ => return None,
    };
    let ours = reports(colour).iter().any(|r| r == bytes);
    ours.then(|| listed(command))
}

/// Whether a keyboard with this firmware can be told, or why not.
pub(in crate::input) fn can(firmware: Option<u16>) -> Result<(), &'static str> {
    if firmware == Some(FIRMWARE) {
        Ok(())
    } else {
        Err(OTHER_FIRMWARE)
    }
}

/// Whether somebody is known to have told this model to show its own lights again.
pub(in crate::input) fn own_tried(model: &Model) -> bool {
    model.product == 0x1640
}
