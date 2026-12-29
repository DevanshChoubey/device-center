//! 1MORE.
//!
//! derived-upstream: PairFree 67877f47, `docs/1more/PROTOCOL.md` sections 2 to 4, which read 1MORE's apps and name their
//! classes, with what a real `PistonBuds` PRO Q30 answered in its issues 58 and 63.

use dc_core::Part;

use super::frame::Frame;
use super::models::{Body, Model};
use super::words::{Key, Press, Side, What};
use super::{Ask, Cell, Heard, level};

/// The greeting 1MORE's app sends first, and the one question for batteries and firmware.
pub(super) fn opening() -> Vec<Ask> {
    let greeting = Ask {
        command: 0x004D,
        payload: vec![1],
    };
    vec![greeting, Ask::read(0x004E)]
}

/// The place of each gesture in the answer; a change names it by its number from 1.
const KEYS: [(Side, Press); 4] = [
    (Side::Left, Press::Double),
    (Side::Right, Press::Double),
    (Side::Left, Press::Triple),
    (Side::Right, Press::Triple),
];

pub(super) fn heard(model: &Model, frame: &Frame) -> Vec<Heard> {
    let body = frame.payload.as_slice();
    if frame.command == 0x004E {
        return both(model, body);
    }
    if frame.command == 0x0087 {
        return KEYS
            .iter()
            .zip(body)
            .map(|((side, press), action)| {
                let key = Key {
                    side: *side,
                    press: *press,
                };
                Heard::Setting(What::Key(key), *action)
            })
            .collect();
    }
    let what = match frame.command {
        0x005F => What::Noise,
        0x006A => What::Equalizer,
        // One byte for both names; a model has one of them.
        0x006C if model.offer(What::Connection).is_some() => What::Connection,
        0x006C => What::GameMode,
        0x0083 => What::SpatialAudio,
        0x0077 => What::TwoDevices,
        0x0063 => What::TakenOut,
        _ => return Vec::new(),
    };
    let byte = body.first().copied();
    byte.map(|b| Heard::Setting(what, b)).into_iter().collect()
}

/// Which one leads, then version (3) and battery of the left earbud, the same of the right one, and the case.
fn both(model: &Model, body: &[u8]) -> Vec<Heard> {
    let [_, a, b, c, left, _, _, _, right, case, ..] = body else {
        return Vec::new();
    };
    let cell = |part, raw: u8| {
        Heard::Battery(Cell {
            part,
            level: level(raw),
            charging: None,
        })
    };
    let mut out = vec![Heard::Firmware {
        code: None,
        // As 1MORE's app shows it: each byte in hex.
        version: format!("{a:x}.{b:x}.{c:x}"),
    }];
    match model.body {
        Body::Earbuds => out.extend([
            cell(Part::Left, *left),
            cell(Part::Right, *right),
            cell(Part::Case, *case),
        ]),
        Body::EarbudsOnly => out.extend([cell(Part::Left, *left), cell(Part::Right, *right)]),
        Body::Headphones | Body::OneLevel => out.push(cell(Part::Single, *left)),
    }
    out
}

pub(super) fn change(what: What, byte: u8) -> Option<Vec<u8>> {
    let What::Key(key) = what else {
        return Some(vec![byte]);
    };
    let at = KEYS.iter().position(|k| *k == (key.side, key.press))?;
    let gesture = u8::try_from(at).ok()?.checked_add(1)?;
    Some(vec![gesture, byte])
}
