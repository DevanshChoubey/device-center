//! The colour of each key, on keyboards that keep one for every light: which key has which, a change of several at once, and whether the keyboard shows them.
//!
//! Only Keychron and Lemokey keyboards have it here (`via/colours.rs`). The caller writes a [`LightCopy`] of what the keyboard had to the disk before the first
//! change.

use dc_core::ReadError;
use dc_core::input::Colour;
use dc_core::input_keys::KeyPosition;
use serde::{Deserialize, Serialize};

use super::{Exchange, Family, Model, via};

/// What the keyboard says of its colours.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyColours {
    /// The light of each key that has one.
    pub(super) places: Vec<(u8, u8)>,
    pub(super) had: LightCopy,
}

/// The same as it goes to the disk: the bytes of every light, and the number of the effect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LightCopy {
    pub(super) lights: Vec<[u8; 3]>,
    pub(super) effect: u8,
}

impl KeyColours {
    /// The keys, each with its colour at full brightness: how bright they are is the brightness of the whole light.
    #[must_use]
    pub fn keys(&self) -> Vec<(KeyPosition, Colour)> {
        self.colours_in(&self.had)
    }

    /// The colours that the same keys have in `copy`; empty for one of another keyboard.
    #[must_use]
    pub fn colours_in(&self, copy: &LightCopy) -> Vec<(KeyPosition, Colour)> {
        if copy.lights.len() != self.had.lights.len() {
            return Vec::new();
        }
        let of = |(place, light): &(u8, u8)| {
            let [hue, saturation, _] = *copy.lights.get(usize::from(*light))?;
            Some((KeyPosition::from(*place), via::colour_of(hue, saturation)))
        };
        self.places.iter().filter_map(of).collect()
    }

    /// Whether the keyboard shows them: its effect is the one for it.
    #[must_use]
    pub fn are_shown(&self) -> bool {
        self.had.effect == via::colours::EFFECT
    }

    /// Whether its effect is the one in `copy`.
    #[must_use]
    pub fn has_the_effect_of(&self, copy: &LightCopy) -> bool {
        self.had.effect == copy.effect
    }

    /// What goes to the disk before the first change.
    #[must_use]
    pub fn copy(&self) -> &LightCopy {
        &self.had
    }
}

/// What is wanted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wish {
    /// These colours for these keys. The effect stays. A key that gets the colour it has in the copy gets the bytes of then.
    Paint(Vec<(KeyPosition, Colour)>, Option<LightCopy>),
    /// What these keys had in the copy, byte for byte. The effect stays.
    Back(Vec<KeyPosition>, LightCopy),
    /// The effect that shows the colours.
    Show,
    /// The effect that is in the copy.
    EffectBack(LightCopy),
}

/// How a conversation ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    /// What the keyboard has.
    Read(KeyColours),
    /// It says that it has what was wanted, and it stored it.
    Confirmed(KeyColours),
    /// It says something else for these keys, or for the effect when there is none among them. Nothing was stored.
    Differs(KeyColours, Vec<KeyPosition>),
    /// Nothing was sent, and this is why.
    Refused(&'static str),
    /// Nothing was sent: it could not be read.
    NotRead(ReadError),
    /// Something was sent, and it could not be read afterwards, or did not say that it stored it.
    NotConfirmed(ReadError),
}

/// Talks with one keyboard about them.
pub trait Talk: std::fmt::Debug + Send {
    /// What to do next; `None` when it is over. It ends by itself after a bounded number of exchanges.
    fn next(&mut self) -> Option<Exchange>;

    /// The answer of the last exchange; empty when none came.
    fn answer(&mut self, report: &[u8]);

    /// How it ended.
    fn end(&self) -> End;
}

/// How a light shows `colour`: at full brightness, and in the steps that the keyboard has. `None` for black.
#[must_use]
pub fn shown(colour: Colour) -> Option<Colour> {
    via::nearest_colour(colour)
}

/// Whether the keyboard with these USB ids has a colour for each key.
#[must_use]
pub fn is_listed(ids: (u16, u16)) -> bool {
    via::colours::lights_of(ids).is_some()
}

/// The same for one that speaks VIA.
#[must_use]
pub fn has(model: &Model, ids: (u16, u16)) -> bool {
    model.family == Family::Via && is_listed(ids)
}

/// Asks it for all of them. `None` for one without any.
#[must_use]
pub fn read(model: &Model, ids: (u16, u16)) -> Option<Box<dyn Talk>> {
    has(model, ids).then(|| via::colours::Dialog::begin(ids, None))
}

/// Reads them, changes what is wanted, reads them again, and has the keyboard store them once, when every light is as it should be.
#[must_use]
pub fn change(model: &Model, ids: (u16, u16), wish: Wish) -> Option<Box<dyn Talk>> {
    has(model, ids).then(|| via::colours::Dialog::begin(ids, Some(wish)))
}
