//! Settings that a keyboard keeps and that have no place among those every device can have: the knobs, the layout options and the times
//! for tapping and holding of a Vial keyboard. The owner took them off the lists of what is never sent on 2026-12-26 ("Build all three"),
//! only this far: the old value is read and saved first, the new one is confirmed by the keyboard, and the old one can be put back.
//!
//! Every value is a number here. What it means is in [`Takes`], and for a knob in [`action`].

use dc_core::ReadError;
use dc_core::input_keys::{KeyAction, KeyChange};
use serde::{Deserialize, Serialize};

use super::{Exchange, Family, Model, via};

/// One of them. It is also its name in the file with the old values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Extra {
    /// What a knob does when it is turned one way. Its value is the number of a key.
    Knob {
        /// The layer, from 0.
        layer: u8,
        /// The knob, from 0.
        knob: u8,
        /// Turned right, and left otherwise.
        right: bool,
    },
    /// A part of the keyboard that can be built in more than one way, by its place in the keyboard's own list.
    Layout(u8),
    /// A time or a rule for tapping and holding.
    Tap(Tap),
}

/// A time or a rule for tapping and holding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Tap {
    /// A key held longer than this counts as held.
    Term,
    /// Tapped and pressed again within this time, a key repeats its tap.
    QuickTerm,
    /// Held as soon as another key was pressed and let go meanwhile.
    PermissiveHold,
    /// Held as soon as another key is pressed.
    HoldOnOther,
    /// Held and let go alone, it still counts as a tap.
    Retro,
    /// Held only together with a key of the other hand.
    Chordal,
    /// A tap when the key before it was pressed less than this ago.
    Flow,
    /// How long a tap is kept down.
    CodeDelay,
    /// The same for Caps Lock.
    CapsDelay,
    /// How many taps switch a layer on for good.
    Toggle,
    /// Within which time the keys of a combo must be pressed.
    Combo,
    /// How many taps lock a one shot key.
    OneShotTaps,
    /// How long a one shot key waits.
    OneShotTime,
    /// How long a key is held until Auto Shift writes it large.
    AutoShift,
}

impl Tap {
    /// All of them, in the order they are shown.
    pub const ALL: [Self; 14] = [
        Self::Term,
        Self::PermissiveHold,
        Self::HoldOnOther,
        Self::Retro,
        Self::QuickTerm,
        Self::Chordal,
        Self::Flow,
        Self::Toggle,
        Self::CodeDelay,
        Self::CapsDelay,
        Self::Combo,
        Self::OneShotTaps,
        Self::OneShotTime,
        Self::AutoShift,
    ];
}

/// What values one takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Takes {
    /// 1 is on, 0 is off.
    Switch,
    /// From `min` to `max`, in steps.
    Range {
        /// The lowest.
        min: u32,
        /// The highest.
        max: u32,
        /// The distance between two.
        step: u32,
        /// "ms", or empty.
        unit: &'static str,
    },
    /// One of these numbers, each with the name the maker gives it.
    Choices(Vec<(u32, String)>),
    /// What a key can do: see [`code_of`].
    Keys,
}

impl Takes {
    /// Whether `value` can be chosen. The old value goes back whatever it is.
    #[must_use]
    pub fn takes(&self, value: u32) -> bool {
        match self {
            Self::Switch => value <= 1,
            Self::Range { min, max, step, .. } => {
                let steps = value.checked_sub(*min).and_then(|v| v.checked_rem(*step));
                steps == Some(0) && value <= *max
            }
            Self::Choices(all) => all.iter().any(|(number, _)| *number == value),
            Self::Keys => via::extras::is_action(value),
        }
    }
}

/// One of them on a device, and what it is set to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// Which one.
    pub which: Extra,
    /// What the keyboard's own definition calls it; empty for one that has a name here.
    pub label: String,
    /// What it takes.
    pub takes: Takes,
    /// What the device said.
    pub value: Result<u32, ReadError>,
    /// Why it cannot be changed; `None` when it can.
    pub read_only: Option<&'static str>,
}

/// How a conversation ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    /// Everything the device has.
    Read(Vec<Item>),
    /// The device says that it has the new value.
    Confirmed(Item),
    /// It was asked again and says something else.
    Differs(Item),
    /// Nothing was sent, and this is why.
    Refused(&'static str),
    /// Nothing was sent: the device could not be read.
    NotRead(ReadError),
    /// The change was sent, and the device could not be read afterwards.
    NotConfirmed(ReadError),
}

/// Talks with one device about them.
pub trait Talk: std::fmt::Debug + Send {
    /// What to do next; `None` when it is over. It ends by itself after a bounded number of exchanges.
    fn next(&mut self) -> Option<Exchange>;

    /// The answer of the last exchange; empty when none came.
    fn answer(&mut self, report: &[u8]);

    /// How it ended.
    fn end(&self) -> End;
}

/// Asks `model` for all it has. `None` for a family without any.
#[must_use]
pub fn read(model: &Model) -> Option<Box<dyn Talk>> {
    is_of(model).then(|| Box::new(via::extras::Extras::read()) as Box<dyn Talk>)
}

/// Changes one of them from `old`, which the device still has to have, to `new`, and asks for it again. Sent once.
#[must_use]
pub fn set(model: &Model, which: Extra, old: u32, new: u32) -> Option<Box<dyn Talk>> {
    is_of(model).then(|| Box::new(via::extras::Extras::set(which, old, new)) as Box<dyn Talk>)
}

fn is_of(model: &Model) -> bool {
    match model.family {
        Family::Via => true,
        Family::Razer
        | Family::RongYuan
        | Family::Logitech
        | Family::SteelSeries
        | Family::Corsair
        | Family::CorsairNxp => false,
    }
}

/// What the value of a knob does.
#[must_use]
pub fn action(value: u32) -> KeyAction {
    via::extras::action(value)
}

/// The value for a knob that is to do this; `None` for what it cannot do.
#[must_use]
pub fn code_of(change: KeyChange) -> Option<u32> {
    via::extras::code_of(change)
}
