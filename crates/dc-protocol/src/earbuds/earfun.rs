//! `EarFun`, whose Qualcomm models speak GAIA frames and whose others a frame of `EarFun`'s own.
//!
//! derived-upstream: PairFree 67877f47, `docs/earfun/PROTOCOL.md` sections 3 and 4 and `data/earfun/commands.json`, which read
//! `EarFun`'s app and name its classes.

use dc_core::Part;

use super::frame::Frame;
use super::models::{Body, Model};
use super::words::{Key, Press, Side, What};
use super::{Ask, Cell, Heard, level, text};

pub(super) fn gaia_opening(model: &Model) -> Vec<Ask> {
    let rest: &[u16] = match model.body {
        Body::Earbuds => &[0x0306, 0x0307, 0x0317],
        Body::EarbudsOnly => &[0x0306, 0x0307],
        Body::Headphones | Body::OneLevel => &[0x0306],
    };
    std::iter::once(&0x0309)
        .chain(rest)
        .map(|c| Ask::read(*c))
        .collect()
}

pub(super) fn own_opening(model: &Model) -> Vec<Ask> {
    let rest: &[u16] = match model.body {
        Body::Earbuds => &[0x1010, 0x1014, 0x1018],
        Body::EarbudsOnly | Body::Headphones | Body::OneLevel => &[0x1010, 0x1014],
    };
    rest.iter().map(|c| Ask::read(*c)).collect()
}

/// The first battery: of the left earbud, or of the headphones.
const fn first(model: &Model) -> Part {
    match model.body {
        Body::Earbuds | Body::EarbudsOnly => Part::Left,
        Body::Headphones | Body::OneLevel => Part::Single,
    }
}

const fn cell(part: Part, level: Option<u8>) -> Heard {
    Heard::Battery(Cell {
        part,
        level,
        charging: None,
    })
}

const GESTURES: [(u8, Press); 4] = [
    (0x01, Press::Single),
    (0x02, Press::Double),
    (0x03, Press::Triple),
    (0x11, Press::Hold),
];

pub(super) fn gaia_heard(model: &Model, frame: &Frame) -> Vec<Heard> {
    // A status byte comes first.
    let Some((_, body)) = frame.payload.split_first() else {
        return Vec::new();
    };
    let Some(first_byte) = body.first().copied() else {
        return Vec::new();
    };
    let setting = |what| vec![Heard::Setting(what, first_byte)];
    match frame.command {
        0x0309 => text(body)
            .map(|version| Heard::Firmware {
                code: None,
                version,
            })
            .into_iter()
            .collect(),
        0x0306 => vec![cell(first(model), level(first_byte))],
        0x0307 => vec![cell(Part::Right, level(first_byte))],
        // Bit 7 says on some models that the case charges. Which ones is known, but not what it says on the others, so
        // only the level is taken.
        0x0317 => vec![cell(Part::Case, level(first_byte & 0x7F))],
        0x0315 => setting(What::Noise),
        0x033B => setting(What::Cancelling),
        0x033D => setting(What::Ambient),
        0x0313 => setting(What::GameMode),
        0x0326 => setting(What::TwoDevices),
        0x034A => setting(What::InEar),
        0x0331 => setting(What::Microphone),
        0x0348 => setting(What::AutoOff),
        0x030B => gaia_keys(body),
        _ => Vec::new(),
    }
}

/// Pairs of a gesture and its action, the left earbud's and the right's in turn. The calls' gestures follow and are left out.
fn gaia_keys(body: &[u8]) -> Vec<Heard> {
    body.as_chunks::<4>()
        .0
        .iter()
        .filter_map(|[left, left_action, right, right_action]| {
            let (_, press) = *GESTURES.iter().find(|(g, _)| g == left)?;
            (left == right).then(|| {
                [(Side::Left, *left_action), (Side::Right, *right_action)]
                    .map(|(side, action)| Heard::Setting(What::Key(Key { side, press }), action))
            })
        })
        .flatten()
        .collect()
}

pub(super) fn gaia_change(what: What, byte: u8) -> Option<Vec<u8>> {
    let What::Key(key) = what else {
        return Some(vec![byte]);
    };
    let (gesture, _) = *GESTURES.iter().find(|(_, press)| *press == key.press)?;
    Some(match key.side {
        Side::Left => vec![gesture, byte, 0, 0],
        Side::Right => vec![0, 0, gesture, byte],
    })
}

/// The place of each gesture in the eight bytes of `EarFun`'s own frame.
const ORDER: [(Side, Press); 8] = [
    (Side::Left, Press::Single),
    (Side::Left, Press::Double),
    (Side::Left, Press::Triple),
    (Side::Left, Press::Hold),
    (Side::Right, Press::Single),
    (Side::Right, Press::Double),
    (Side::Right, Press::Triple),
    (Side::Right, Press::Hold),
];

pub(super) fn own_heard(model: &Model, frame: &Frame) -> Vec<Heard> {
    let body = frame.payload.as_slice();
    let Some(first_byte) = body.first().copied() else {
        return Vec::new();
    };
    let setting = |what| vec![Heard::Setting(what, first_byte)];
    match frame.command {
        // Text on some models, three numbers on the others.
        0x1010 => {
            let version = match body {
                [a, b, c] if !body.iter().all(u8::is_ascii_graphic) => Some(format!("{a}.{b}.{c}")),
                body => text(body),
            };
            version
                .map(|version| Heard::Firmware {
                    code: None,
                    version,
                })
                .into_iter()
                .collect()
        }
        0x1014 => {
            let mut out = vec![cell(first(model), level(first_byte))];
            if let (Body::Earbuds | Body::EarbudsOnly, Some(right)) = (model.body, body.get(1)) {
                out.push(cell(Part::Right, level(*right)));
            }
            out
        }
        0x1018 => vec![cell(Part::Case, level(first_byte))],
        0x2080 => setting(What::Noise),
        0x2310 => setting(What::Cancelling),
        0x2300 => setting(What::Ambient),
        0x2030 => setting(What::GameMode),
        0x2140 => setting(What::TwoDevices),
        0x2190 => setting(What::SpatialAudio),
        0x2340 => setting(What::Bass),
        0x2130 => setting(What::AutoOff),
        0x2070 if body.len() >= ORDER.len() => ORDER
            .iter()
            .zip(body)
            .map(|((side, press), action)| {
                let key = Key {
                    side: *side,
                    press: *press,
                };
                Heard::Setting(What::Key(key), *action)
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// A gesture is written with all eight, so the other seven go back as the earbuds told them.
pub(super) fn own_change(what: What, byte: u8, last: Option<&[u8]>) -> Option<Vec<u8>> {
    let What::Key(key) = what else {
        return Some(vec![byte]);
    };
    // The Clip 2 has four more, for calls. It is not changed here: its list says so.
    let mut all = last.filter(|l| l.len() == ORDER.len())?.to_vec();
    let at = ORDER.iter().position(|k| *k == (key.side, key.press))?;
    *all.get_mut(at)? = byte;
    Some(all)
}
