//! QCY models on Bluetooth LE.
//!
//! derived-upstream: PairFree 67877f47, `docs/qcy/PROTOCOL.md` sections 2 to 6, which read QCY 4.0.7 and QCY Audio 1.2.2 and
//! name their classes, and its reports of real devices (`data/qcy/reports/`: H3 Pro, T13 ANC2, `MeloBuds` N30 and N65).
//!
//! The older models tell the battery and game mode as attributes of the chip maker's; everything else, and everything on the
//! newer models, is one of QCY's own items inside a custom command.
//!
//! The models with other chips have the items by themselves, and the batteries, the firmware and the gestures on
//! characteristics of their own ([`ASIDES`]). The same in `GiorgioRafael/OpenQCY-Desktop` ee7e849 and `hamidriaz1998/qcy`
//! bf2ffa8 (each a real `MeloBuds` N70) and `Samakz777/qcy-pc` 90c67ed (a real HT05).

use dc_core::Part;

use super::frame::Frame;
use super::models::{Body, Model};
use super::words::{Key, Press, Side, What};
use super::{Ask, Cell, Heard, Protocol, level, text};
use crate::address::Aside;
use crate::model::Uuid128;

/// Several items, or none, in one message.
pub(super) const ITEMS: u16 = 0x00FF;
/// Several attributes, or none, in one message.
pub(super) const ATTRIBUTES: u16 = 0x00C1;
/// The high byte of a question for an item, and of a change of one.
pub(super) const ITEM: u8 = 0xFE;
pub(super) const SET_ITEM: u8 = 0xFF;
/// The same for an attribute.
pub(super) const ATTRIBUTE: u8 = 0xC1;
pub(super) const SET_ATTRIBUTE: u8 = 0xC0;
/// The firmware of the chip: attribute 5 of the target.
pub(super) const TARGET_FIRMWARE: u16 = 0x0305;

/// The firmware, the batteries and the gestures of the other chips. The tag is the characteristic's number.
pub(super) static ASIDES: [Aside; 3] = [aside(VERSION_TAG), aside(BATTERY_TAG), aside(KEYS_TAG)];
const VERSION_TAG: u8 = 0x07;
const BATTERY_TAG: u8 = 0x08;
const KEYS_TAG: u8 = 0x0D;
/// The gestures' table, as a command.
pub(super) const KEY_TABLE: u16 = KEYS_TAG as u16;

const fn aside(tag: u8) -> Aside {
    Aside {
        uuid: Uuid128::from_short(tag as u16),
        tag,
    }
}

const GAME_ATTRIBUTE: u8 = 0x05;
const IN_EAR: u8 = 0x06;
const OLD_NOISE: u8 = 0x0C;
const SPATIAL: u8 = 0x2D;
const GAME: u8 = 0x09;
const NOISE: u8 = 0x17;
const TWO_DEVICES: u8 = 0x24;
const DYNAMIC: u8 = 0x27;
const WIND: u8 = 0x2A;
const KEYS: u8 = 0x2B;
const BATTERY: u8 = 0x2F;
const FIRMWARE: u8 = 0x30;

pub(super) fn opening(protocol: Protocol) -> Vec<Ask> {
    match protocol {
        Protocol::QcyNew => vec![Ask::read(0xFE30), Ask::read(0xFE2F)],
        Protocol::QcyItems | Protocol::QcyItemsOld => vec![
            Ask::read(u16::from(VERSION_TAG)),
            Ask::read(u16::from(BATTERY_TAG)),
        ],
        Protocol::Qcy
        | Protocol::Soundpeats
        | Protocol::EarfunGaia
        | Protocol::Earfun
        | Protocol::OneMore
        | Protocol::Moondrop
        | Protocol::Motorola
        | Protocol::Baseus
        | Protocol::BaseusWrapped
        | Protocol::Technics
        | Protocol::Haylou
        | Protocol::Shokz
        | Protocol::ShokzMeet2
        | Protocol::Tozo
        | Protocol::Pixel2020
        | Protocol::PixelA
        | Protocol::Beats
        | Protocol::JblChip
        | Protocol::JblAb155
        | Protocol::JblAb1562
        | Protocol::JblAb158
        | Protocol::TozoAiroha
        | Protocol::SkullcandyRail => vec![Ask::read(TARGET_FIRMWARE), Ask::read(0xC100)],
    }
}

/// Noise control has three bytes: mode, scene and value. Here each that a panel starts a mode with has a number of ours.
const STATES: [[u8; 3]; 8] = [
    [2, 0, 0],
    [1, 1, 2],
    [1, 5, 0],
    [1, 4, 0],
    [3, 1, 4],
    [1, 0, 0],
    [3, 0, 0],
    [4, 1, 0],
];
pub(super) const OFF: u8 = 0;
pub(super) const CANCELLING: u8 = 1;
pub(super) const ADAPTIVE: u8 = 2;
pub(super) const AGAINST_WIND: u8 = 3;
pub(super) const TRANSPARENCY: u8 = 4;
pub(super) const PLAIN_CANCELLING: u8 = 5;
pub(super) const PLAIN_TRANSPARENCY: u8 = 6;
/// The H4's, whose panel counts it as mode 4.
pub(super) const OTHER_TRANSPARENCY: u8 = 7;

/// The scene and strength to go with a change to `byte`: those of `last`, which the earbuds told, where a panel has them for
/// that mode, else those that the panel begins with.
fn state_bytes(byte: u8, last: Option<&[u8]>) -> Option<[u8; 3]> {
    let kept = match (byte, last) {
        (CANCELLING, Some([1, scene @ 1..=3, strength @ 0..=2])) => Some([1, *scene, *strength]),
        (TRANSPARENCY, Some([3, 1, level @ 0..=7])) => Some([3, 1, *level]),
        (OTHER_TRANSPARENCY, Some([4, 1, level @ 0..=7])) => Some([4, 1, *level]),
        _ => None,
    };
    kept.or_else(|| STATES.get(usize::from(byte)).copied())
}

/// The one byte of the oldest models, by the first half: 4, 5 and 6 are the scenes with a strength of 1 to 3, `A` is
/// transparency with a level of 0 to 6.
fn old_state(byte: u8) -> Option<u8> {
    match byte {
        0x02 => Some(OFF),
        0x41..=0x43 | 0x51..=0x53 | 0x61..=0x63 => Some(CANCELLING),
        0x71 => Some(AGAINST_WIND),
        0xA0..=0xA6 => Some(TRANSPARENCY),
        _ => None,
    }
}

/// The byte that goes with a change to `byte`, one of our numbers: the one the earbuds last told of that mode, else the one the
/// panel begins with.
pub(super) fn old_change(byte: u8, last: Option<&[u8]>) -> Option<Vec<u8>> {
    let told = match last {
        Some([told]) if old_state(*told) == Some(byte) => Some(*told),
        _ => None,
    };
    let begins = match byte {
        OFF => Some(0x02),
        CANCELLING => Some(0x63),
        AGAINST_WIND => Some(0x71),
        TRANSPARENCY => Some(0xA4),
        _ => None,
    };
    told.or(begins).map(|byte| vec![byte])
}

/// Whether two states are of one mode, so that the newer takes the place of the older as the one to go back to.
pub(super) fn same_mode(one: &[u8], other: &[u8]) -> bool {
    if let ([one], [other]) = (one, other) {
        return old_state(*one) == old_state(*other);
    }
    // Adaptive and against wind have no strength; they do not take the place of one that has.
    let mode = |state: &[u8]| match *state {
        [] | [1, 4 | 5, _] => 0,
        [mode, ..] => mode,
    };
    mode(one) == mode(other)
}

/// The items of one message, each as if it had come alone.
pub(super) fn split(frame: Frame) -> Vec<Frame> {
    if frame.command != ITEMS {
        return vec![frame];
    }
    let each: Vec<_> = items(&frame.payload)
        .into_iter()
        .map(|(id, value)| Frame {
            command: u16::from_be_bytes([ITEM, id]),
            payload: value.to_vec(),
        })
        .collect();
    if each.is_empty() { vec![frame] } else { each }
}

/// The number of a state on `model`. The scenes for indoors, for the way to work and for noise are all noise cancelling, with
/// any strength, and transparency has any level.
fn state(model: &Model, bytes: [u8; 3]) -> Option<u8> {
    let has = |byte: u8| {
        let mut offers = model.offers().filter(|o| o.what == What::Noise);
        offers.any(|o| o.values.iter().any(|(_, b)| *b == byte))
    };
    let candidates: &[u8] = match bytes {
        [2, ..] => &[OFF],
        [1, 5, _] => &[ADAPTIVE],
        [1, 4, _] => &[AGAINST_WIND],
        [1, 0..=3, _] => &[CANCELLING, PLAIN_CANCELLING],
        [3 | 4, ..] => &[TRANSPARENCY, PLAIN_TRANSPARENCY, OTHER_TRANSPARENCY],
        _ => &[],
    };
    candidates.iter().copied().find(|b| has(*b))
}

pub(super) fn heard(model: &Model, frame: &Frame) -> Vec<Heard> {
    let body = frame.payload.as_slice();
    let [high, low] = frame.command.to_be_bytes();
    match (high, frame.command) {
        (_, ITEMS) => items(body)
            .into_iter()
            .flat_map(|(id, value)| item(model, id, value))
            .collect(),
        (_, ATTRIBUTES) => attributes(body)
            .into_iter()
            .flat_map(|(id, value)| attribute(model, id, value))
            .collect(),
        (ITEM, _) => item(model, low, body),
        (ATTRIBUTE, _) => attribute(model, low, body),
        (_, TARGET_FIRMWARE) => match *body {
            [a, b] => vec![firmware(&[a >> 4, a & 0x0F, b >> 4, b & 0x0F])],
            _ => Vec::new(),
        },
        (0, _) if low == VERSION_TAG => version(body),
        (0, _) if low == BATTERY_TAG => batteries(model, body),
        (0, _) if low == KEYS_TAG => item(model, KEYS, body),
        _ => Vec::new(),
    }
}

/// Text on some models; on the others three numbers for the left earbud, then for the right one, and more that nobody explains.
fn version(body: &[u8]) -> Vec<Heard> {
    if let Some(version) = text(body).filter(|t| t.contains('.')) {
        return vec![Heard::Firmware {
            code: None,
            version,
        }];
    }
    match body {
        [0, 0, 0, ..] => Vec::new(),
        [a, b, c, ..] => vec![firmware(&[*a, *b, *c])],
        _ => Vec::new(),
    }
}

fn firmware(numbers: &[u8]) -> Heard {
    let numbers: Vec<_> = numbers.iter().map(u8::to_string).collect();
    Heard::Firmware {
        code: None,
        version: numbers.join("."),
    }
}

fn attribute(model: &Model, id: u8, value: &[u8]) -> Vec<Heard> {
    match (id, value) {
        (0, value) => batteries(model, value),
        (GAME_ATTRIBUTE, [byte]) => vec![Heard::Setting(What::GameMode, *byte)],
        _ => Vec::new(),
    }
}

fn item(model: &Model, id: u8, value: &[u8]) -> Vec<Heard> {
    let switch = |what| vec![Heard::Setting(what, on_or_off(model, what, value))];
    match (id, value) {
        (NOISE, [mode, scene, strength]) => {
            // One this app has no word for keeps its first two bytes apart from ours.
            let unknown = 0x80 | (mode << 4) | (scene & 0x0F);
            let byte = state(model, [*mode, *scene, *strength]).unwrap_or(unknown);
            vec![Heard::Setting(What::Noise, byte)]
        }
        (OLD_NOISE, [byte]) if model.protocol == Protocol::QcyItemsOld => {
            let known = old_state(*byte).filter(|ours| {
                let mut offers = model.offers().filter(|o| o.what == What::Noise);
                offers.any(|o| o.values.iter().any(|(_, b)| b == ours))
            });
            vec![Heard::Setting(What::Noise, known.unwrap_or(byte | 0x80))]
        }
        // The older models' game mode is the attribute's.
        (GAME, [_]) if model.protocol != Protocol::Qcy => switch(What::GameMode),
        (IN_EAR, [_]) => switch(What::InEar),
        (SPATIAL, [_]) => switch(What::SpatialAudio),
        (TWO_DEVICES, [_]) => switch(What::TwoDevices),
        (DYNAMIC, [_]) => switch(What::DynamicEq),
        (WIND, [_]) => switch(What::WindNoise),
        (KEYS, pairs) => pairs
            .as_chunks::<2>()
            .0
            .iter()
            .filter_map(|[number, action]| {
                let (key, _) = KEY_NUMBERS.iter().find(|(_, n)| n == number)?;
                Some(Heard::Setting(What::Key(*key), *action))
            })
            .collect(),
        (BATTERY, value) => batteries(model, value),
        (FIRMWARE, [a, b, c, ..]) => vec![firmware(&[*a, *b, *c])],
        _ => Vec::new(),
    }
}

/// 1 is on. Off is 2 or 0, by the model's panel; the earbuds may tell the other one.
fn on_or_off(model: &Model, what: What, value: &[u8]) -> u8 {
    let byte = value.first().copied().unwrap_or(0xFF);
    let off = model
        .offer(what)
        .and_then(|o| o.byte(super::Choice::Off))
        .unwrap_or(byte);
    if matches!(byte, 0 | 2) { off } else { byte }
}

fn batteries(model: &Model, value: &[u8]) -> Vec<Heard> {
    let cell = |part, raw: u8| {
        let level = level(raw & 0x7F);
        Heard::Battery(Cell {
            part,
            level,
            charging: level.map(|_| raw & 0x80 != 0),
        })
    };
    match (model.body, value) {
        (Body::Headphones | Body::OneLevel, [one, ..]) => vec![cell(Part::Single, *one)],
        (Body::Earbuds | Body::EarbudsOnly, [left, right, case]) => vec![
            cell(Part::Left, *left),
            cell(Part::Right, *right),
            cell(Part::Case, *case),
        ],
        (Body::Headphones | Body::OneLevel | Body::Earbuds | Body::EarbudsOnly, _) => Vec::new(),
    }
}

/// Number, length, value, and so on. Empty when that does not come out even.
pub(super) fn items(mut body: &[u8]) -> Vec<(u8, &[u8])> {
    let mut out = Vec::new();
    while let [id, len, rest @ ..] = body {
        let Some((value, left)) = rest.split_at_checked(usize::from(*len)) else {
            return Vec::new();
        };
        out.push((*id, value));
        body = left;
    }
    if body.is_empty() { out } else { Vec::new() }
}

/// Length, which counts the number, then number and value, and so on. Empty when that does not come out even.
pub(super) fn attributes(mut body: &[u8]) -> Vec<(u8, &[u8])> {
    let mut out = Vec::new();
    while let [len, rest @ ..] = body {
        let Some(([id, value @ ..], left)) = rest.split_at_checked(usize::from(*len)) else {
            return Vec::new();
        };
        out.push((*id, value));
        body = left;
    }
    out
}

const fn key(side: Side, press: Press) -> Key {
    Key { side, press }
}

/// The numbers of the gestures.
const KEY_NUMBERS: [(Key, u8); 8] = [
    (key(Side::Left, Press::Single), 1),
    (key(Side::Right, Press::Single), 2),
    (key(Side::Left, Press::Double), 3),
    (key(Side::Right, Press::Double), 4),
    (key(Side::Left, Press::Triple), 5),
    (key(Side::Right, Press::Triple), 6),
    (key(Side::Left, Press::Hold), 9),
    (key(Side::Right, Press::Hold), 10),
];

pub(super) fn change(what: What, byte: u8, last: Option<&[u8]>) -> Option<Vec<u8>> {
    match what {
        What::Noise => state_bytes(byte, last).map(|s| s.to_vec()),
        What::Key(key) => {
            let (_, number) = KEY_NUMBERS.iter().find(|(k, _)| *k == key)?;
            Some(vec![*number, byte])
        }
        What::GameMode
        | What::TwoDevices
        | What::DynamicEq
        | What::WindNoise
        | What::AdaptiveSound
        | What::Loudness
        | What::BassLevel
        | What::Sharing
        | What::Alerts
        | What::AlertBaby
        | What::AlertDog
        | What::AlertSiren
        | What::OneEarbud
        | What::CaseTones
        | What::VoiceAware
        | What::Prompts
        | What::CallNoise
        | What::Mistouch
        | What::HoldVolume
        | What::SwapSides
        | What::DropAlert
        | What::OneEarStereo
        | What::ButtonSounds
        | What::BusyLight
        | What::RefuseCalls
        | What::MuteReminder
        | What::LiftToMute
        | What::SpatialAudio
        | What::Equalizer
        | What::Curve
        | What::Cancelling
        | What::Ambient
        | What::MovieMode
        | What::Bass
        | What::InEar
        | What::Touch
        | What::Microphone
        | What::AutoOff
        | What::Connection
        | What::TakenOut
        | What::AdaptiveCancelling
        | What::Delay => Some(vec![byte]),
    }
}
