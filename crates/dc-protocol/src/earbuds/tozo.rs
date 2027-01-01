//! TOZO models on the maker's own protocol, on Bluetooth LE.
//!
//! derived-upstream: PairFree 67877f47, `docs/tozo/PROTOCOL.md` sections 3 to 9 and `data/tozo/commands.json`, which read TOZO
//! 5.5.2 and 5.5.3 and name their classes; `data/tozo/research/vectors.json` has what an `AeroSound6` Pro said to the maker's
//! app, and `data/tozo/reports/` what an NC9 Pro said.

use dc_core::Part;

use super::frame::Frame;
use super::models::{Body, Model};
use super::tozo_eq;
use super::words::{Key, Press, Side, What};
use super::{Ask, Cell, Heard, level};

const FIRMWARE: u16 = 0x0001;
const BATTERY: u16 = 0x0002;
const TOUCH: u16 = 0x0003;
const GAME: u16 = 0x0006;
const WEAR: u16 = 0x0016;
const TWO_DEVICES: u16 = 0x0025;
const NOISE: u16 = 0x0030;

/// The number of the question whose answer a report repeats.
pub(super) const REPORTS: [(u16, u16); 3] = [(0x200E, BATTERY), (0x200F, GAME), (0x2030, NOISE)];

pub(super) fn opening() -> Vec<Ask> {
    vec![Ask::read(FIRMWARE), Ask::read(BATTERY)]
}

pub(super) fn heard(model: &Model, frame: &Frame) -> Vec<Heard> {
    let one = match (frame.command, frame.payload.as_slice()) {
        // The left earbud's, then the right one's.
        (FIRMWARE, [a, b, c, ..]) => Heard::Firmware {
            code: None,
            version: format!("{a}.{b}.{c}"),
        },
        (BATTERY, levels) => return batteries(model, levels),
        (command, bytes) if tozo_eq::kind(model).is_some_and(|k| k.question() == command) => {
            let Some(kind) = tozo_eq::kind(model) else {
                return Vec::new();
            };
            match tozo_eq::read(kind, bytes) {
                Some((curve, hz)) => Heard::Curve(curve, hz),
                None => return Vec::new(),
            }
        }
        (TOUCH, bytes) if bytes.len() == 10 => {
            return KEY_PLACES
                .iter()
                .filter_map(|(key, at)| Some(Heard::Setting(What::Key(*key), *bytes.get(*at)?)))
                .collect();
        }
        (GAME, [byte]) => Heard::Setting(What::GameMode, *byte),
        (WEAR, [byte]) => Heard::Setting(What::InEar, *byte),
        (TWO_DEVICES, [byte]) => Heard::Setting(What::TwoDevices, *byte),
        (NOISE, [byte]) => Heard::Setting(What::Noise, *byte),
        // The answer to a change: 0 took it.
        (0x1000..=0x10FF, [status, ..]) if *status != 0 => Heard::Refused,
        _ => return Vec::new(),
    };
    vec![one]
}

fn batteries(model: &Model, levels: &[u8]) -> Vec<Heard> {
    let cell = |part, raw| {
        Heard::Battery(Cell {
            part,
            level: level(raw),
            charging: None,
        })
    };
    match (model.body, levels) {
        (Body::Headphones | Body::OneLevel, [one, ..]) => vec![cell(Part::Single, *one)],
        (Body::Earbuds | Body::EarbudsOnly, [left, right]) => {
            vec![cell(Part::Left, *left), cell(Part::Right, *right)]
        }
        (Body::Headphones | Body::OneLevel | Body::Earbuds | Body::EarbudsOnly, _) => Vec::new(),
    }
}

const fn key(side: Side, press: Press) -> Key {
    Key { side, press }
}

/// Where each gesture is in the ten bytes; the fifth and the last mean nothing.
const KEY_PLACES: [(Key, usize); 8] = [
    (key(Side::Left, Press::Single), 0),
    (key(Side::Left, Press::Double), 1),
    (key(Side::Left, Press::Triple), 2),
    (key(Side::Left, Press::Hold), 3),
    (key(Side::Right, Press::Single), 5),
    (key(Side::Right, Press::Double), 6),
    (key(Side::Right, Press::Triple), 7),
    (key(Side::Right, Press::Hold), 8),
];

/// Every noise control mode is switched on by a command of its own; `command` is the setting's for all others.
pub(super) fn change(command: u16, what: What, byte: u8, last: Option<&[u8]>) -> Option<Ask> {
    let (command, payload) = match (what, byte) {
        (What::Noise, 0 | 1) => (0x1004, vec![byte]),
        (What::Noise, 2) => (0x1005, vec![1]),
        (What::Noise, 3) => (0x1007, vec![1]),
        (What::Noise, 6) => (0x1011, vec![1]),
        (What::Noise, _) => return None,
        // All gestures go together, the others as the earbuds last told them.
        (What::Key(key), byte) => {
            let mut all = last.filter(|l| l.len() == 10)?.to_vec();
            let (_, at) = KEY_PLACES.iter().find(|(k, _)| *k == key)?;
            *all.get_mut(*at)? = byte;
            (command, all)
        }
        (_, byte) => (command, vec![byte]),
    };
    Some(Ask { command, payload })
}
