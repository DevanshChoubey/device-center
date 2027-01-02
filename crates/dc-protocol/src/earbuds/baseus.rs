//! Baseus: `BA` asks and `AA` answers, as they stand on most models, or wrapped with a length and a CRC.
//!
//! derived-upstream: PairFree 67877f47, `docs/baseus/PROTOCOL.md` (which read Baseus 2.18.0 and compared it with recordings of
//! that app and a real Bowie MH1, firmware 1.0.18), `COMMANDS.md`, `TRANSPORT.md` and `BaseusTalk.kt`.

use dc_core::Part;

use super::frame::Frame;
use super::models::{Body, Model};
use super::words::What;
use super::{Ask, Cell, Heard, level};

const BATTERY: u16 = 0x02;
const VERSION: u16 = 0x19;
const GAME: u16 = 0x23;
/// The battery of the case (`COMMANDS.md`, "Connection and identity"; `BaseusTalk.read`).
const CASE: u16 = 0x27;
const NOISE: u16 = 0x33;
const BASS: u16 = 0x53;

/// How many bytes follow the number of each answer that is read here. Nothing in an unwrapped message says it.
pub(super) const SIZES: [(u16, usize); 6] = [
    (BATTERY, 4),
    (VERSION, 5),
    (GAME, 1),
    (CASE, 1),
    (NOISE, 2),
    (BASS, 1),
];

const OFF: u8 = 0;
const CANCELLING: u8 = 1;
const TRANSPARENCY: u8 = 2;
/// The scene or strength that says "none": what the app sends where nothing is chosen.
const NO_SCENE: u8 = 0xFF;
/// The values of [`What::Noise`] from here on are strengths, see the model table. By itself, with no strength, it is what noise
/// cancelling with nothing chosen is read as: no offer has it, so it is shown as unrecognised and never as off.
const LEVELS: u8 = 0xF0;

pub(super) fn opening(model: &Model) -> Vec<Ask> {
    let mut asks = vec![Ask::read(VERSION), Ask::read(BATTERY)];
    if model.body == Body::Earbuds {
        asks.push(Ask::read(CASE));
    }
    asks
}

fn battery(model: &Model, payload: &[u8]) -> Vec<Heard> {
    let cell = |part, raw| {
        Heard::Battery(Cell {
            part,
            level: level(raw),
            charging: None,
        })
    };
    match (model.body, payload) {
        // Two levels, each with its number. Which ear each number is depends on the product (`COMMANDS.md`, `02`), and no
        // source says it for a model, so neither is named left or right.
        (Body::Earbuds, [first, 0, second, 1]) => vec![
            cell(Part::FirstEarbud, *first),
            cell(Part::SecondEarbud, *second),
        ],
        // The first one is the headphones'.
        (Body::Headphones, [raw, 0, ..] | [raw]) => vec![cell(Part::Single, *raw)],
        _ => Vec::new(),
    }
}

/// The value of the noise control of `model` that an answer names. Only what the model offers is a value; anything else is
/// shown as unrecognised, so that it is never replaced.
fn noise(model: &Model, mode: u8, scene: u8) -> Option<u8> {
    match mode {
        OFF => Some(OFF),
        TRANSPARENCY => Some(TRANSPARENCY),
        CANCELLING => {
            let offered = |byte| {
                model
                    .offer(What::Noise)
                    .is_some_and(|o| o.values.iter().any(|(_, b)| *b == byte))
            };
            Some(if offered(NO_SCENE) {
                NO_SCENE
            } else if (1..=10).contains(&scene) {
                LEVELS | scene
            } else if scene >= LEVELS {
                NO_SCENE
            } else if scene == 0 {
                LEVELS
            } else {
                scene
            })
        }
        _ => None,
    }
}

pub(super) fn heard(model: &Model, frame: &Frame) -> Vec<Heard> {
    let one = match (frame.command, frame.payload.as_slice()) {
        (BATTERY, payload) => return battery(model, payload),
        (CASE, [raw]) if model.body == Body::Earbuds => Heard::Battery(Cell {
            part: Part::Case,
            level: level(*raw),
            charging: None,
        }),
        (VERSION, [0, high, patch, ..]) => Heard::Firmware {
            code: None,
            version: format!("{}.{}.{patch}", high >> 4, high & 0x0F),
        },
        (NOISE, [mode, scene, ..]) => match noise(model, *mode, *scene) {
            Some(byte) => Heard::Setting(What::Noise, byte),
            None => return Vec::new(),
        },
        (GAME, [byte]) => Heard::Setting(What::GameMode, *byte),
        (BASS, [byte]) => Heard::Setting(What::Bass, *byte),
        _ => return Vec::new(),
    };
    vec![one]
}

/// `last` is the last answer about the noise control: a third byte of it is the kind of transparency, which the app sends back.
pub(super) fn change(what: What, byte: u8, last: Option<&[u8]>) -> Vec<u8> {
    match (what, byte) {
        (What::Noise, OFF) => vec![OFF, NO_SCENE],
        (What::Noise, TRANSPARENCY) => {
            let kind = last
                .and_then(|l| l.get(2))
                .copied()
                .filter(|k| (1..=254).contains(k));
            vec![TRANSPARENCY, kind.unwrap_or(NO_SCENE)]
        }
        (What::Noise, NO_SCENE) => vec![CANCELLING, NO_SCENE],
        (What::Noise, strength) if strength >= LEVELS => vec![CANCELLING, strength & 0x0F],
        (What::Noise, scene) => vec![CANCELLING, scene],
        (_, byte) => vec![byte],
    }
}

/// The messages inside a wrapped one, as the app takes them apart (`BaseusWire.records`): the bytes between the length and the
/// CRC. `02`, a category and then each message as its length and its bytes; with category `1b` or `4d` there is one message from
/// the category on. One whose lengths do not add up gives nothing.
pub(super) fn records(body: &[u8]) -> Vec<Frame> {
    let frame = |message: &[u8]| {
        let (command, payload) = message.split_first()?;
        Some(Frame {
            command: u16::from(*command),
            payload: payload.to_vec(),
        })
    };
    let [_, category, rest @ ..] = body else {
        return Vec::new();
    };
    if matches!(*category, 0x1B | 0x4D) {
        return body.get(1..).and_then(frame).into_iter().collect();
    }
    let mut rest = rest;
    let mut out = Vec::new();
    while let [length, tail @ ..] = rest {
        let length = usize::from(*length);
        let Some((message, next)) = tail.split_at_checked(length) else {
            return Vec::new();
        };
        let Some(one) = frame(message) else {
            return Vec::new();
        };
        out.push(one);
        rest = next;
    }
    out
}
