//! Baseus: the Bowie MH1 alone.
//!
//! derived-upstream: PairFree 67877f47, `docs/baseus/PROTOCOL.md`, which read Baseus 2.18.0 and compared it with recordings of
//! that app and a real Bowie MH1, firmware 1.0.18.

use dc_core::Part;

use super::frame::Frame;
use super::words::What;
use super::{Ask, Cell, Heard, level};

const BATTERY: u16 = 0x02;
const VERSION: u16 = 0x19;
const GAME: u16 = 0x23;
const NOISE: u16 = 0x33;
const BASS: u16 = 0x53;

/// How many bytes follow the number of each answer that is read here. Nothing in a message says it.
pub(super) const SIZES: [(u16, usize); 5] =
    [(BATTERY, 4), (VERSION, 5), (GAME, 1), (NOISE, 2), (BASS, 1)];

/// Off and transparency have no scene.
const OFF: u8 = 0;
const TRANSPARENCY: u8 = 2;
const NO_SCENE: u8 = 0xFF;

pub(super) fn opening() -> Vec<Ask> {
    vec![Ask::read(VERSION), Ask::read(BATTERY)]
}

pub(super) fn heard(frame: &Frame) -> Vec<Heard> {
    let one = match (frame.command, frame.payload.as_slice()) {
        // Two levels, each with its number; the first one is the headphones'.
        (BATTERY, [raw, 0, ..]) => Heard::Battery(Cell {
            part: Part::Single,
            level: level(*raw),
            charging: None,
        }),
        (VERSION, [0, high, patch, ..]) => Heard::Firmware {
            code: None,
            version: format!("{}.{}.{patch}", high >> 4, high & 0x0F),
        },
        (NOISE, [OFF, _]) => Heard::Setting(What::Noise, OFF),
        (NOISE, [TRANSPARENCY, _]) => Heard::Setting(What::Noise, TRANSPARENCY),
        // The scenes are above 60; a strength of one's own, 1 to 5, is told apart from the modes.
        (NOISE, [1, scene]) => {
            Heard::Setting(What::Noise, if *scene <= 5 { 0xF0 | scene } else { *scene })
        }
        (GAME, [byte]) => Heard::Setting(What::GameMode, *byte),
        (BASS, [byte]) => Heard::Setting(What::Bass, *byte),
        _ => return Vec::new(),
    };
    vec![one]
}

pub(super) fn change(what: What, byte: u8) -> Option<Vec<u8>> {
    if what != What::Noise {
        return Some(vec![byte]);
    }
    Some(match byte {
        OFF | TRANSPARENCY => vec![byte, NO_SCENE],
        scene => vec![1, scene],
    })
}
