//! SOUNDPEATS and its second brand TRUEFREE.
//!
//! derived-upstream: PairFree 67877f47, `docs/soundpeats/PROTOCOL.md` sections 2, 3 and 11, which read the makers' apps and
//! compare them with real earbuds. An answer has a status byte first on some models and not on others (section 11, "C30"),
//! so each value is found from the end or by its form.

use dc_core::Part;

use super::frame::Frame;
use super::models::{Body, Model};
use super::words::{Key, Press, Side, What};
use super::{Ask, Cell, Heard, level, text};

pub(super) fn opening(model: &Model) -> Vec<Ask> {
    let batteries: &[u16] = match model.body {
        Body::Earbuds => &[0x0306, 0x0307, 0x0323],
        Body::EarbudsOnly => &[0x0306, 0x0307],
        Body::Headphones | Body::OneLevel => &[0x0306],
    };
    std::iter::once(&0x0309)
        .chain(batteries)
        .map(|c| Ask::read(*c))
        .collect()
}

/// The value of `[status, value]`; status 0 is fine.
fn value(payload: &[u8]) -> Option<Result<u8, ()>> {
    match payload {
        [0, value, ..] => Some(Ok(*value)),
        [_, _, ..] => Some(Err(())),
        _ => None,
    }
}

/// Pairs, after the status byte that some models put in front.
fn pairs(payload: &[u8]) -> &[[u8; 2]] {
    let body = match payload {
        [0, rest @ ..] if rest.len().is_multiple_of(2) => rest,
        body => body,
    };
    body.as_chunks::<2>().0
}

const KEYS: [(u8, Side, Press); 8] = [
    (1, Side::Left, Press::Single),
    (2, Side::Right, Press::Single),
    (3, Side::Left, Press::Double),
    (4, Side::Right, Press::Double),
    (5, Side::Left, Press::Triple),
    (6, Side::Right, Press::Triple),
    (7, Side::Left, Press::Hold),
    (8, Side::Right, Press::Hold),
];

pub(super) fn heard(model: &Model, frame: &Frame) -> Vec<Heard> {
    let payload = frame.payload.as_slice();
    let battery = |part| {
        let level = match value(payload) {
            Some(Ok(raw)) => level(raw),
            Some(Err(())) | None => None,
        };
        vec![Heard::Battery(Cell {
            part,
            level,
            charging: None,
        })]
    };
    let setting = |what| match value(payload) {
        Some(Ok(raw)) => vec![Heard::Setting(what, raw)],
        Some(Err(())) => vec![Heard::Refused],
        None => Vec::new(),
    };
    // The level that is marked as the one in use.
    let active = |what| {
        let used = pairs(payload).iter().find(|[_, active]| *active == 1);
        used.map(|[level, _]| Heard::Setting(what, *level))
            .into_iter()
            .collect()
    };
    match frame.command {
        0x0309 => firmware(payload).into_iter().collect(),
        0x0306 => battery(match model.body {
            Body::Earbuds | Body::EarbudsOnly => Part::Left,
            Body::Headphones | Body::OneLevel => Part::Single,
        }),
        0x0307 => battery(Part::Right),
        0x0323 => battery(Part::Case),
        0x0310 => setting(What::Noise),
        0x0324 => active(What::Cancelling),
        0x034C => active(What::Ambient),
        0x030E => setting(What::GameMode),
        0x0327 => setting(What::MovieMode),
        0x0357 => setting(What::SpatialAudio),
        0x0331 => setting(What::DynamicEq),
        0x033C => setting(What::Bass),
        0x0314 => setting(What::TwoDevices),
        0x030C => setting(What::InEar),
        0x0312 => setting(What::Touch),
        0x03AA => pairs(payload)
            .iter()
            .filter_map(|[gesture, action]| {
                let (_, side, press) = *KEYS.iter().find(|(g, ..)| g == gesture)?;
                Some(Heard::Setting(What::Key(Key { side, press }), *action))
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// `CODE_date_Vversion`, with or without a status byte.
fn firmware(payload: &[u8]) -> Option<Heard> {
    let text = text(payload.strip_prefix(&[0]).unwrap_or(payload))?;
    let mut parts = text.splitn(3, '_');
    let (code, _date, version) = (parts.next()?, parts.next()?, parts.next()?);
    let version = version.trim_start_matches(['v', 'V']);
    (!code.is_empty() && !version.is_empty()).then(|| Heard::Firmware {
        code: Some(code.to_owned()),
        version: version.to_owned(),
    })
}

pub(super) fn change(what: What, byte: u8) -> Option<Vec<u8>> {
    let What::Key(key) = what else {
        return Some(vec![byte]);
    };
    let (gesture, ..) = KEYS
        .iter()
        .find(|(_, side, press)| (*side, *press) == (key.side, key.press))?;
    Some(vec![*gesture, byte])
}
