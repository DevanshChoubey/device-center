// derived-upstream (facts only, no code): OpenSCQ30, lib/src/devices/soundcore/common/structures/button_configuration.rs
// and common/modules/button_configuration.rs (the byte formats and the action ids), and the BUTTON_CONFIGURATION_SETTINGS
// of each model, commit b9d2bab0ce94dfd4cfe24ecded80b8c50150f817, GPL-3.0.

//! The touch gestures in a state: where each one is, and what its bytes mean.
//!
//! A gesture's byte holds two actions: the low four bits are for both earbuds in use, the high four
//! for one alone. Some models put an "on" byte before it, with the same two halves.

use super::values::{Gesture, GestureAction};

/// The byte before the action, on a model that has one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnByte {
    /// There is none.
    Absent,
    /// There is one, which the sources do not use: the action says itself that it is off.
    Ignored,
    /// 0 is off, whatever the action is, and 1 is on.
    Used,
}

/// Which actions a byte can name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionIds {
    /// The seven common ones and none, in four bits.
    Common,
    /// The same with gaming mode.
    WithGamingMode,
    /// Volume, track and voice assistant only, in the whole byte. It has one action for both cases.
    Whole,
}

/// How a model's state holds its gestures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ButtonFormat {
    /// The byte before each action.
    pub on: OnByte,
    /// The actions.
    pub ids: ActionIds,
    /// The half that applies is picked by the link bytes. `false`: always the one for both earbuds.
    pub by_link: bool,
    /// Bytes that belong to no gesture: how many gestures come first, and how many bytes follow them.
    pub gap: Option<(usize, usize)>,
}

impl ButtonFormat {
    /// The Liberty 4 NC (`_emitTouchControls`, `soundcoreSocket.js:276-289`).
    pub const LIBERTY_4_NC: Self = Self {
        on: OnByte::Ignored,
        ids: ActionIds::Common,
        by_link: false,
        gap: None,
    };
    /// The Space A40.
    pub const SPACE_A40: Self = Self {
        on: OnByte::Used,
        ids: ActionIds::WithGamingMode,
        by_link: true,
        gap: None,
    };
    /// The Liberty 3 Pro.
    pub const LIBERTY_3_PRO: Self = Self {
        ids: ActionIds::Common,
        ..Self::SPACE_A40
    };
    /// The Liberty 4. Between the double and the triple press is a long press, which its app hides and
    /// which does nothing.
    pub const LIBERTY_4: Self = Self {
        on: OnByte::Ignored,
        ids: ActionIds::Common,
        by_link: true,
        gap: Some((4, 4)),
    };
    /// The A20i and the P20i.
    pub const A20I: Self = Self {
        on: OnByte::Ignored,
        ids: ActionIds::Common,
        by_link: true,
        gap: None,
    };
    /// The Life P3. The "on" byte is for both cases together, so the action for one earbud alone is not read.
    pub const LIFE_P3: Self = Self {
        on: OnByte::Used,
        ids: ActionIds::Common,
        by_link: false,
        gap: None,
    };
    /// One byte a gesture: the newer models.
    pub const ONE_BYTE: Self = Self {
        on: OnByte::Absent,
        ids: ActionIds::Common,
        by_link: true,
        gap: None,
    };
    /// The Liberty 2 Pro.
    pub const LIBERTY_2_PRO: Self = Self {
        on: OnByte::Absent,
        ids: ActionIds::Whole,
        by_link: false,
        gap: None,
    };

    /// How many bytes each gesture has.
    const fn step(&self) -> usize {
        match self.on {
            OnByte::Absent => 1,
            OnByte::Ignored | OnByte::Used => 2,
        }
    }

    /// Where the bytes of gesture `index` start, from the start of the block, and how many there are.
    #[must_use]
    pub fn at(&self, index: usize) -> (usize, usize) {
        let skipped = match self.gap {
            Some((first, bytes)) if index >= first => bytes,
            Some(_) | None => 0,
        };
        let step = self.step();
        (index.saturating_mul(step).saturating_add(skipped), step)
    }

    /// Reads one gesture. `alone` says that one earbud is in use without the other.
    #[must_use]
    pub fn decode(&self, bytes: &[u8], alone: bool) -> Option<Gesture> {
        let (on, raw) = match self.on {
            OnByte::Absent => (None, *bytes.first()?),
            OnByte::Ignored => (None, *bytes.get(1)?),
            OnByte::Used => (Some(*bytes.first()?), *bytes.get(1)?),
        };
        let alone = alone && self.by_link;
        let half = |byte: u8| if alone { byte >> 4 } else { byte & 0x0F };
        let action = match on.map(half) {
            Some(0) => GestureAction::NoAction,
            None | Some(1) => self.action(raw, half(raw)),
            // neither on nor off: what the gesture does is not known
            Some(other) => GestureAction::Unknown(other),
        };
        Some(Gesture { action, raw, alone })
    }

    fn action(&self, raw: u8, half: u8) -> GestureAction {
        match self.ids {
            ActionIds::WithGamingMode if half == GAMING_MODE => GestureAction::GamingMode,
            ActionIds::Common | ActionIds::WithGamingMode => GestureAction::from_byte(half),
            ActionIds::Whole => match raw {
                0..=3 | 5 | 0x0F => GestureAction::from_byte(raw),
                other => GestureAction::Unknown(other),
            },
        }
    }
}

/// The id of gaming mode, on the models that have it as an action.
const GAMING_MODE: u8 = 9;
