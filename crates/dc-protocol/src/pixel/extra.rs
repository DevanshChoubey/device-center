//! The Pixel Buds settings `BudsLink` does not have: switches, press-and-hold actions and balance.
//!
//! derived-doc (facts only, no code): `PROTOCOL.md` of tedsluis/opencontrolpixelbudspro2 at
//! `29ca74d` (its own captures of Google's app with a Pixel Buds Pro 2) and `maestro_pw.proto` of
//! qzed/pbpctrl at `4a59c34`. See `docs/pixel-id-audit.md`, "Settings beyond `BudsLink`".

use super::messages::MessageError;
use super::proto::{WireValue, fields, find_bytes, find_varint, put_bytes, put_varint};

/// A Pixel Buds setting that is on or off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PixelSwitch {
    /// 2: pause when a bud is taken out of the ear.
    InEarDetection,
    /// 4: touch controls.
    TouchControls,
    /// 11: connected to two devices at a time.
    Multipoint,
    /// 19: the same sound in both buds.
    Mono,
    /// 21: a notice when the sound has been loud for long.
    VolumeNotifications,
    /// 22: pause and let sound in when the wearer speaks.
    ConversationDetection,
    /// 27: the sounds of the case, except the one below.
    CaseAlerts,
    /// 28: a sound when a bud is put back in the case.
    CaseReturnSound,
    /// 29: nod or shake the head to answer.
    HeadGestures,
}

impl PixelSwitch {
    /// Every switch, in the order of the ids.
    pub const ALL: [Self; 9] = [
        Self::InEarDetection,
        Self::TouchControls,
        Self::Multipoint,
        Self::Mono,
        Self::VolumeNotifications,
        Self::ConversationDetection,
        Self::CaseAlerts,
        Self::CaseReturnSound,
        Self::HeadGestures,
    ];

    /// The id on the wire.
    #[must_use]
    pub const fn id(self) -> u32 {
        match self {
            Self::InEarDetection => 2,
            Self::TouchControls => 4,
            Self::Multipoint => 11,
            Self::Mono => 19,
            Self::VolumeNotifications => 21,
            Self::ConversationDetection => 22,
            Self::CaseAlerts => 27,
            Self::CaseReturnSound => 28,
            Self::HeadGestures => 29,
        }
    }

    /// The wire value: 0 or 1, and for head gestures 1 (off) or 2 (on).
    pub(super) fn wire(self, on: bool) -> u32 {
        let flag = u32::from(on);
        if self == Self::HeadGestures {
            flag.saturating_add(1)
        } else {
            flag
        }
    }

    /// Whether the switch is on by its wire value.
    pub(super) fn read_wire(self, value: u64) -> Result<bool, MessageError> {
        if value == u64::from(self.wire(false)) {
            Ok(false)
        } else if value == u64::from(self.wire(true)) {
            Ok(true)
        } else {
            Err(MessageError::BoolOutOfRange(value))
        }
    }
}

/// One of the two buds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PixelSide {
    /// Left.
    Left,
    /// Right.
    Right,
}

/// What pressing and holding a bud does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum HoldAction {
    /// 5: next noise mode.
    NoiseControl,
    /// 6: the voice assistant.
    VoiceAssistant,
    /// Any other value; 0 also when the buds name no action.
    Unknown(u64),
}

impl HoldAction {
    fn from_wire(value: u64) -> Self {
        match value {
            5 => Self::NoiseControl,
            6 => Self::VoiceAssistant,
            other => Self::Unknown(other),
        }
    }

    /// The wire value of an action this app can set.
    fn wire(self) -> Option<u32> {
        match self {
            Self::NoiseControl => Some(5),
            Self::VoiceAssistant => Some(6),
            Self::Unknown(_) => None,
        }
    }
}

/// What pressing and holding each bud does (setting 7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HoldActions {
    /// The left bud (field 1).
    pub left: HoldAction,
    /// The right bud (field 2).
    pub right: HoldAction,
}

/// Reads setting 7: `1: { 4: { 1: action } }` for the left bud and `2: ...` for the right one.
pub(super) fn hold_actions(bytes: &[u8]) -> Result<HoldActions, MessageError> {
    let both = fields(bytes)?;
    let side = |number| -> Result<HoldAction, MessageError> {
        let Some(slot) = find_bytes(&both, number) else {
            return Ok(HoldAction::Unknown(0));
        };
        let slot = fields(slot)?;
        let Some(target) = find_bytes(&slot, 4) else {
            return Ok(HoldAction::Unknown(0));
        };
        let action = find_varint(&fields(target)?, 1).unwrap_or(0);
        Ok(HoldAction::from_wire(action))
    };
    Ok(HoldActions {
        left: side(1)?,
        right: side(2)?,
    })
}

/// The value of setting 7 with the sides given. An action this app cannot set leaves an empty
/// slot, which the wire guard refuses.
pub(super) fn hold_payload(left: Option<HoldAction>, right: Option<HoldAction>) -> Vec<u8> {
    let mut out = Vec::new();
    for (number, action) in [(1, left), (2, right)] {
        let Some(action) = action else {
            continue;
        };
        let (mut target, mut slot) = (Vec::new(), Vec::new());
        if let Some(wire) = action.wire() {
            put_varint(&mut target, 1, wire);
        }
        put_bytes(&mut slot, 4, &target);
        put_bytes(&mut out, number, &slot);
    }
    out
}

/// Whether `bytes` is a value of setting 7 this app sends: one or both buds, in order, each with
/// action 5 or 6 and nothing else.
pub(super) fn hold_is_sendable(bytes: &[u8]) -> bool {
    let single = |message: &[u8], number: u32| match fields(message).ok()?.as_slice() {
        [field] if field.number == number => match field.value {
            WireValue::Bytes(inner) => Some(inner.to_vec()),
            WireValue::Varint(_) | WireValue::Fixed32(_) => None,
        },
        _ => None,
    };
    let Ok(sides) = fields(bytes) else {
        return false;
    };
    let numbers: Vec<u32> = sides.iter().map(|side| side.number).collect();
    matches!(numbers.as_slice(), [1 | 2] | [1, 2])
        && sides.iter().all(|side| {
            let WireValue::Bytes(slot) = side.value else {
                return false;
            };
            let Some(target) = single(slot, 4) else {
                return false;
            };
            fields(&target).is_ok_and(|action| {
                matches!(action.as_slice(), [a] if a.number == 1
                    && matches!(a.value, WireValue::Varint(5 | 6)))
            })
        })
}

/// The most setting 17 holds: fully to the left.
pub(super) const BALANCE_WIRE_MAX: u64 = 200;

/// Setting 17: a zigzag number. On the wire +100 is left; here -100 is only the left bud, 0 the
/// middle and 100 only the right one.
pub(super) fn balance_from_wire(value: u64) -> Result<i8, MessageError> {
    let wrong = MessageError::BalanceOutOfRange(value);
    if value > BALANCE_WIRE_MAX {
        return Err(wrong);
    }
    let size = i8::try_from(value.div_ceil(2)).map_err(|_| wrong)?;
    Ok(if value.is_multiple_of(2) {
        size.saturating_neg()
    } else {
        size
    })
}

/// The wire value of a balance. One outside -100 to 100 gives a number the wire guard refuses.
pub(super) fn balance_wire(balance: i8) -> u32 {
    let twice = u32::from(balance.unsigned_abs()).saturating_mul(2);
    if balance > 0 {
        twice.saturating_sub(1)
    } else {
        twice
    }
}
