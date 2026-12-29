// Facts from the published reading of Sony's app that `SOURCE` names; no code taken.

//! Which functions a protocol v2 device lets each touch sensor have, from its own list.
//!
//! Sony's app keeps no table: it asks the device (`F0`, `SYSTEM_GET_CAPABILITY`) and offers what comes back for each key. So a
//! function in the device's answer can be chosen on that device, and one that is not in it is never sent.

use super::{SUB_TOUCH_FUNCTIONS, SUB_TOUCH_LIMITED};
use crate::model::TouchFunction;
use crate::sony::v1::{Message, MessageError};
use crate::wire::{Basis, Source};

/// The functions each earbud can have, as the device lists them.
///
/// Only functions this app has a name for are here, so a list can be empty.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TouchChoices {
    /// The left earbud's.
    pub left: Vec<TouchFunction>,
    /// The right earbud's.
    pub right: Vec<TouchFunction>,
}

/// The answer with the list (`SYSTEM_RET_CAPABILITY`).
pub(super) const OP_RET_CAPABILITY: u8 = 0xF1;
/// The question (`SYSTEM_GET_CAPABILITY`).
pub(super) const OP_GET_CAPABILITY: u8 = 0xF0;
/// `Key::LEFT_SIDE` and `Key::RIGHT_SIDE`.
const KEY_LEFT: u8 = 0x00;
const KEY_RIGHT: u8 = 0x01;

/// The published reading of Sony's app that has the message.
const SOURCE: &str = "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L11089";

/// The models whose touch functions somebody changed on a real one with a client that offers the device's list: mos9527's pages of
/// devices (04fedec, docs/device-support), "Touch Sensor Gesture".
const SEEN_ON: [&str; 5] = [
    "LinkBuds Clip",
    "WF-1000XM5",
    "WF-1000XM6",
    "WF-C510",
    "WF-C700N",
];

/// What the choice from the device's list rests on; `id` is the command that sets it.
#[must_use]
pub fn rests_on() -> (u16, Basis) {
    let id = 0xF803;
    let basis = Basis::Official {
        app: "Sony | Sound Connect for iOS (binary d615ff29..., tooling/ida/generated/inventory.json)",
        place: "functions F3 and FE, SystemRetCapabilityAssignableSettings, SystemSetParamAssignableSettings, Preset",
        read_in: Source::Command {
            name: "the app's message class",
            id,
            url: SOURCE,
            date: "2026-12-29",
        },
    };
    (id, basis)
}

/// Whether somebody is on record who changed the touch functions of a real `model`.
#[must_use]
pub fn seen_on(model: &str) -> bool {
    SEEN_ON.contains(&model)
}

/// Whether `payload` is the device's list of touch functions.
pub(super) fn is_choices(payload: &[u8]) -> bool {
    matches!(
        payload,
        [
            OP_RET_CAPABILITY,
            SUB_TOUCH_FUNCTIONS | SUB_TOUCH_LIMITED,
            ..
        ]
    )
}

/// `F1 type keys (key kind default presets (preset n m (action function)*n (action default k function*k)*m)*)*`.
///
/// # Errors
/// [`MessageError`] when the message is not exactly that, or is not about one left and one right sensor, in this order: the order
/// of the keys is the order of the values a change sends.
pub(super) fn decode(payload: &[u8]) -> Result<Message, MessageError> {
    let short = MessageError::TooShort {
        opcode: OP_RET_CAPABILITY,
        len: payload.len(),
    };
    let [_, _, keys, rest @ ..] = payload else {
        return Err(short);
    };
    let mut rest = Cursor(rest);
    let sides = (0..*keys).map(|_| rest.key()).collect::<Option<Vec<_>>>();
    let (Some(sides), []) = (sides, rest.0) else {
        return Err(short);
    };
    match <[_; 2]>::try_from(sides) {
        Ok([(KEY_LEFT, left), (KEY_RIGHT, right)]) => {
            Ok(Message::TouchChoices(TouchChoices { left, right }))
        }
        Ok(_) | Err(_) => Err(MessageError::OutOfRange {
            what: "touch sensor keys",
            raw: *keys,
        }),
    }
}

/// The bytes not read yet.
struct Cursor<'a>(&'a [u8]);

impl Cursor<'_> {
    fn byte(&mut self) -> Option<u8> {
        let (first, rest) = self.0.split_first()?;
        self.0 = rest;
        Some(*first)
    }

    fn skip(&mut self, bytes: usize) -> Option<()> {
        self.0 = self.0.get(bytes..)?;
        Some(())
    }

    /// One key: which it is, and the functions it can have that this app names.
    fn key(&mut self) -> Option<(u8, Vec<TouchFunction>)> {
        let key = self.byte()?;
        // what kind of sensor it is, and its first function
        self.skip(2)?;
        let mut functions = Vec::new();
        for _ in 0..self.byte()? {
            let function = TouchFunction::from_code(self.byte()?);
            let (actions, own) = (self.byte()?, self.byte()?);
            self.skip(usize::from(actions).saturating_mul(2))?;
            for _ in 0..own {
                self.skip(2)?;
                let choices = self.byte()?;
                self.skip(usize::from(choices))?;
            }
            if function.code().is_some() && !functions.contains(&function) {
                functions.push(function);
            }
        }
        Some((key, functions))
    }
}
