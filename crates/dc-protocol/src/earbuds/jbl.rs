//! JBL's models with Airoha's chips.
//!
//! derived-doc: PairFree 67877f47, `docs/jbl/PROTOCOL.md` section 10: JBL Headphones 5.37.10, its adapter for Airoha's SDK
//! (`com.airoha.adapter.harman`) and the SDK's stages, by their class names; `data/jbl/devices.json`: what each model has. Observed by
//! others, in `data/jbl/reports`: a real Live Buds 3 (AB1577S), Tour Pro 3 (AB1585) and Wave Beam 2 (AB1562E) answered these questions, and
//! the Wave Beam 2 took noise control in the form of its chip and dropped the link on that of the others.
//!
//! The question for the chip is the first of `AirohaConnector` and `AirohaDeviceConnector`, for every model whose class is one of `u3.airoha` or
//! `LeaAhBaseControl`: the document names all eleven of ours (L771-L778, L833-L837). So the chip comes before anything else, and the model id before any setting. Two kinds of commands say only in their payload what they
//! are about, the chip's list of settings and its stored keys; here each of those has a number of its own above [`OURS`].

use dc_core::Part;

use super::frame::Frame;
use super::models::{Body, Model};
use super::words::{Side, What};
use super::{Ask, Cell, Heard, Protocol, level, text};

/// No command of the chip is this high.
pub(super) const OURS: u16 = 0xC000;
const LIST_READ: u8 = 0xC0;
const LIST_WRITE: u8 = 0xC1;
/// The stored key with the name of the chip.
pub(super) const CHIP: u16 = 0xC201;
/// The stored key with the model id. Which key that is, the payload says.
pub(super) const MODEL: u16 = 0xC202;
const OTHER_KEY: u16 = 0xC2FF;
/// Where the AB1562 and AB1563 have the model id: behind their address.
pub(super) const MODEL_1562: u16 = 0x1C09;
pub(super) const FIRMWARE: u16 = 0x1C07;
const LEADER: u16 = 0x0CD4;
const BATTERY: u16 = 0x0CD6;
const CASE: u16 = 0x000B;
pub(super) const NOISE: u16 = 0x0901;
const PROMPTS: u16 = 0xC009;
const VOICE_AWARE: u16 = 0xC007;
const AUTO_OFF: u16 = 0xC001;
pub(super) const SPATIAL: u16 = 0x0013;

const KEY_CHIP: [u8; 2] = [0x02, 0x10];
const KEY_MODEL: [u8; 2] = [0x03, 0x10];
const KEY_MODEL_OLD: [u8; 2] = [0x00, 0xF5];
/// How much of each key the maker's app asks for.
const CHIP_LENGTH: [u8; 2] = [0xE8, 0x03];
const MODEL_LENGTH: [u8; 2] = [0x64, 0x00];

const LIST_READ_ID: u16 = 0x2C83;
const LIST_WRITE_ID: u16 = 0x2C82;
const KEY_READ_ID: u16 = 0x0A00;

/// The chip's command, and what of the payload it begins with.
pub(super) fn on_the_wire(command: u16, payload: &[u8]) -> Option<(u16, Vec<u8>)> {
    let [kind, number] = command.to_be_bytes();
    Some(match (command, kind) {
        (CHIP, _) => (KEY_READ_ID, [KEY_CHIP, CHIP_LENGTH].concat()),
        (MODEL, _) => {
            let key = <[u8; 2]>::try_from(payload).ok()?;
            (KEY_READ_ID, [key, MODEL_LENGTH].concat())
        }
        (_, LIST_READ) if payload.is_empty() => (LIST_READ_ID, vec![number, 0]),
        (_, LIST_WRITE) => (LIST_WRITE_ID, [&[number, 0], payload].concat()),
        _ if command < OURS => (command, payload.to_vec()),
        _ => return None,
    })
}

/// Our number and payload for what arrived; `None` for a command that looks like one of ours.
pub(super) fn off_the_wire(command: u16, payload: &[u8]) -> Option<Frame> {
    let frame = |command, payload| Some(Frame { command, payload });
    let of_list = |kind| match payload {
        [status, number, 0, rest @ ..] => frame(
            u16::from_be_bytes([kind, *number]),
            [&[*status], rest].concat(),
        ),
        _ => frame(u16::from_be_bytes([kind, 0xFF]), payload.to_vec()),
    };
    match command {
        LIST_READ_ID => of_list(LIST_READ),
        LIST_WRITE_ID => of_list(LIST_WRITE),
        KEY_READ_ID => {
            // A key's answer does not say which key it is.
            let data = payload.get(2..).unwrap_or(&[]);
            let command = if chip_name(data).is_some() {
                CHIP
            } else if data.is_empty() || model_id(data, 20).is_some() {
                MODEL
            } else {
                OTHER_KEY
            };
            frame(command, data.to_vec())
        }
        _ if command < OURS => frame(command, payload.to_vec()),
        _ => None,
    }
}

/// `AB1577S_Earbuds` and the like.
pub(super) fn chip_name(data: &[u8]) -> Option<String> {
    let name = text(data)?;
    let fits = name.len() <= 40 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    (fits && (name.starts_with("AB") || name.starts_with("MT"))).then_some(name)
}

/// The four digits of a product id at `at`.
fn model_id(data: &[u8], at: usize) -> Option<String> {
    let id = data.get(at..at.checked_add(4)?)?;
    let digits = id.iter().all(u8::is_ascii_hexdigit);
    digits.then(|| String::from_utf8_lossy(id).to_ascii_uppercase())
}

/// How a chip is talked to, as the maker's app sorts them. One that it takes for the oldest without knowing its name is left alone.
pub(super) fn form(chip: &str) -> Option<Protocol> {
    if chip.starts_with("AB1562") || chip.starts_with("AB1563") {
        Some(Protocol::JblAb1562)
    } else if chip.starts_with("AB155") {
        Some(Protocol::JblAb155)
    } else if ["AB1565", "AB1568", "AB157", "AB158", "MT28"]
        .iter()
        .any(|c| chip.starts_with(c))
    {
        Some(Protocol::JblAb158)
    } else {
        None
    }
}

pub(super) fn opening(protocol: Protocol) -> Vec<Ask> {
    let key = |key: [u8; 2]| Ask {
        command: MODEL,
        payload: key.to_vec(),
    };
    if protocol == Protocol::JblAb1562 {
        vec![Ask {
            command: MODEL_1562,
            payload: vec![1, 0xFF],
        }]
    } else if protocol == Protocol::JblAb155 {
        vec![key(KEY_MODEL_OLD)]
    } else if protocol == Protocol::JblAb158 {
        // The first ones of these chips have it where the oldest have it.
        vec![key(KEY_MODEL), key(KEY_MODEL_OLD)]
    } else {
        vec![Ask::read(CHIP)]
    }
}

pub(super) fn batteries(model: &Model) -> Vec<Ask> {
    let ask = |command, payload: &[u8]| Ask {
        command,
        payload: payload.to_vec(),
    };
    let old = model.protocol == Protocol::JblAb1562;
    let firmware = if old {
        ask(FIRMWARE, &[1, 0xFF])
    } else {
        ask(FIRMWARE, &[0])
    };
    let mut out = vec![firmware];
    if model.body != Body::Headphones {
        out.push(Ask::read(LEADER));
    }
    out.push(ask(BATTERY, &[0]));
    if model.body != Body::Headphones {
        // The AB1562 has the other earbud's only through a command that passes others on, which is never sent.
        if !old {
            out.push(ask(BATTERY, &[1]));
        }
        out.push(Ask::read(CASE));
    }
    out
}

/// The question for `what`, where it has a payload.
pub(super) fn question(what: What, command: u16) -> Ask {
    let payload = if what == What::Noise {
        vec![5, 0]
    } else {
        Vec::new()
    };
    Ask { command, payload }
}

pub(super) fn heard(model: &Model, frame: &Frame) -> Vec<Heard> {
    let body = frame.payload.as_slice();
    match frame.command {
        CHIP => {
            let name = chip_name(body);
            return name.map(|n| Heard::Form(form(&n))).into_iter().collect();
        }
        MODEL => return model_id(body, 20).map(Heard::Model).into_iter().collect(),
        // A status, two bytes and a length before it.
        MODEL_1562 => return model_id(body, 33).map(Heard::Model).into_iter().collect(),
        NOISE => {
            return match body {
                [5, 0, 0, filter, ..] => vec![Heard::Setting(
                    What::Noise,
                    from_chip(model.protocol, *filter),
                )],
                [5, 0, _, ..] => vec![Heard::Refused],
                _ => Vec::new(),
            };
        }
        _ => {}
    }
    let body = match body {
        [0, body @ ..] => body,
        [_, ..] => return vec![Heard::Refused],
        [] => return Vec::new(),
    };
    let single = model.body == Body::Headphones;
    let one = match (frame.command, body) {
        (LEADER, [0, ..]) => Heard::Leader(Side::Left),
        (LEADER, [1, ..]) => Heard::Leader(Side::Right),
        (BATTERY, [_, raw, ..]) if single => cell(Part::Single, *raw),
        (BATTERY, [role @ (0 | 1), raw, ..]) => Heard::Role {
            leads: *role == 0,
            level: level(*raw),
        },
        (CASE, [raw, ..]) => cell(Part::Case, *raw),
        (FIRMWARE, body) => return version(body).map(Heard::Version).into_iter().collect(),
        (PROMPTS, [language, ..]) => Heard::Setting(What::Prompts, *language),
        (VOICE_AWARE, [on, ..]) => Heard::Setting(What::VoiceAware, *on),
        (SPATIAL, [on, _]) => Heard::Setting(What::SpatialAudio, *on),
        (AUTO_OFF, [0, 0, _, _, ..]) => Heard::Setting(What::AutoOff, 0),
        (AUTO_OFF, [1, 0, low, high, ..]) => {
            let minutes = u16::from_le_bytes([*low, *high]) / 60;
            Heard::Setting(What::AutoOff, u8::try_from(minutes).unwrap_or(u8::MAX))
        }
        _ => return Vec::new(),
    };
    vec![one]
}

const fn cell(part: Part, raw: u8) -> Heard {
    Heard::Battery(Cell {
        part,
        level: level(raw),
        charging: None,
    })
}

/// The version behind the role and the length; the AB1562 says first how many there are.
pub(super) fn version(body: &[u8]) -> Option<String> {
    let of = |body: &[u8]| {
        let [_, length, rest @ ..] = body else {
            return None;
        };
        let whole = rest.get(..usize::from(*length))?;
        let words = text(whole)?;
        let numbers = words.strip_prefix('v').unwrap_or(&words);
        let is_one =
            numbers.contains('.') && numbers.chars().all(|c| c.is_ascii_digit() || c == '.');
        is_one.then_some(words)
    };
    of(body).or_else(|| of(body.strip_prefix(&[1])?))
}

/// The filters of the outside sound: 5 and 6 on the oldest chip, 9 and 10 on the others, which is what the models' lists have.
const FILTERS: [(u8, u8); 2] = [(5, 9), (6, 10)];

fn from_chip(protocol: Protocol, filter: u8) -> u8 {
    if protocol != Protocol::JblAb155 {
        return filter;
    }
    match filter {
        // Not theirs: never shown as one of the two.
        9 | 10 => u8::MAX,
        _ => (FILTERS.iter().find(|(old, _)| *old == filter)).map_or(filter, |(_, new)| *new),
    }
}

fn noise(protocol: Protocol, filter: u8) -> Vec<u8> {
    let one_more = protocol == Protocol::JblAb1562;
    let mut out = if filter == 0 {
        vec![0, 0x0B]
    } else if protocol == Protocol::JblAb155 {
        let old = FILTERS.iter().find(|(_, new)| *new == filter);
        vec![0, 0x0A, old.map_or(filter, |(old, _)| *old)]
    } else {
        // Noise cancelling is mode 1 on the AB1562 and 0 on the later ones; the outside sound is 4 on both.
        let mode = if filter > 1 { 4 } else { u8::from(one_more) };
        vec![0, 0x0A, filter, mode]
    };
    if one_more {
        out.push(1);
    }
    out
}

pub(super) fn change(
    protocol: Protocol,
    what: What,
    byte: u8,
    last: Option<&[u8]>,
) -> Option<Vec<u8>> {
    if what == What::Noise {
        return Some(noise(protocol, byte));
    }
    if what == What::SpatialAudio {
        // The kind of sound goes back as it was told.
        return match last? {
            [0, _, kind, ..] => Some(vec![byte, *kind]),
            _ => None,
        };
    }
    if what == What::AutoOff {
        return match (byte, last?) {
            // Off keeps the time that was set.
            (0, [0, _, 0, low, high, ..]) => Some(vec![0, 0, *low, *high]),
            (0, _) => None,
            (minutes, _) => {
                let [low, high] = u16::from(minutes).checked_mul(60)?.to_le_bytes();
                Some(vec![1, 0, low, high])
            }
        };
    }
    Some(vec![byte])
}

/// Whether a change has a length that the maker's app sends: off is shorter than a mode, and each chip has its own.
pub(super) fn fits(protocol: Protocol, what: What, payload: &[u8]) -> bool {
    match (what, protocol, payload) {
        (What::Noise, Protocol::JblAb158, [0, 0x0B] | [0, 0x0A, _, _])
        | (What::Noise, Protocol::JblAb155, [0, 0x0B] | [0, 0x0A, _])
        | (What::Noise, Protocol::JblAb1562, [0, 0x0B, 1] | [0, 0x0A, _, _, 1])
        | (What::AutoOff, _, [_, _, _, _])
        | (What::SpatialAudio, _, [_, _])
        | (What::Prompts | What::VoiceAware, _, [_]) => true,
        (_, _, _) => false,
    }
}

/// Every form of these models. A recording does not know the chip.
pub(super) const FORMS: [Protocol; 4] = [
    Protocol::JblChip,
    Protocol::JblAb155,
    Protocol::JblAb1562,
    Protocol::JblAb158,
];

/// Whether a recording may keep the payload: small numbers, the name of the chip, a version. The model id is behind an address or bytes that
/// nobody has explained, so it does not pass.
pub(super) fn only_numbers(frame: &Frame) -> bool {
    let body = frame.payload.as_slice();
    match frame.command {
        CHIP => body.is_empty() || chip_name(body).is_some(),
        MODEL => body.len() <= 2,
        MODEL_1562 => matches!(body, [] | [1, 0xFF]),
        FIRMWARE => {
            body.len() <= 2
                || body
                    .strip_prefix(&[0])
                    .is_some_and(|b| version(b).is_some() && b.len() <= 20)
        }
        _ => body.len() <= 5,
    }
}
