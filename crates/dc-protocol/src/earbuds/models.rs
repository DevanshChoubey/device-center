//! The models, by their Bluetooth name.
//!
//! A name is never enough. A SOUNDPEATS model must also tell a firmware code of its own list before anything but its
//! batteries is read, and every setting must answer its question before it is shown. `EarFun`'s earbuds tell no code; there
//! the frame, the name and the form of each answer must fit.

mod earfun;
mod groups;
mod soundpeats;

use super::words::{Choice, Key, Press, Side, What};
use super::{Offer, Protocol};
use crate::model::DeviceFacts;

/// Whose name is on the box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Maker {
    /// SOUNDPEATS.
    Soundpeats,
    /// TRUEFREE, SOUNDPEATS' second brand.
    Truefree,
    /// `EarFun`.
    Earfun,
}

/// The shape of the device, which decides the batteries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Body {
    /// Earbuds: left, right and the case.
    Earbuds,
    /// Earbuds whose case tells no battery.
    EarbudsOnly,
    /// Headphones or a neckband: one battery.
    Headphones,
}

/// A model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Model {
    /// Its name for people.
    pub name: &'static str,
    /// Whose it is.
    pub maker: Maker,
    /// The names it has over Bluetooth. One must match whole.
    pub names: &'static [&'static str],
    /// How it is talked to.
    pub protocol: Protocol,
    /// Its shape.
    pub body: Body,
    /// The firmware codes it can tell; empty where the maker has none.
    pub codes: &'static [&'static str],
    /// The settings that somebody is known to have changed on this model, with whom.
    pub tried: &'static [What],
    /// Its settings.
    groups: &'static [&'static [Offer]],
}

impl Model {
    /// Its settings, in the order of the page.
    pub fn offers(&self) -> impl Iterator<Item = &'static Offer> + use<> {
        self.groups.iter().flat_map(|g| g.iter())
    }

    /// The setting `what`, if the model has it.
    #[must_use]
    pub fn offer(&self, what: What) -> Option<&'static Offer> {
        self.offers().find(|o| o.what == what)
    }

    /// Whether `code`, which the earbuds told, is one of this model. A maker without codes has nothing to compare.
    #[must_use]
    pub fn is_code(&self, code: Option<&str>) -> bool {
        self.codes.is_empty() || code.is_some_and(|c| self.codes.contains(&c))
    }

    /// Whether nobody is known to have changed `what` on this model.
    #[must_use]
    pub fn untried(&self, what: What) -> bool {
        !self
            .tried
            .iter()
            .any(|t| *t == what || matches!((t, what), (What::Key(_), What::Key(_))))
    }
}

/// Every model.
pub fn all() -> impl Iterator<Item = &'static Model> {
    soundpeats::SOUNDPEATS.iter().chain(earfun::EARFUN)
}

/// The model of a Bluetooth name. It must match whole, but for upper and lower case.
#[must_use]
pub fn model_by_name(name: &str) -> Option<&'static Model> {
    let name = name.trim();
    all().find(|m| m.names.iter().any(|n| n.eq_ignore_ascii_case(name)))
}

/// The model of a paired device: the name fits and it has the serial port that these earbuds are talked to over.
#[must_use]
pub fn detect(facts: &DeviceFacts<'_>) -> Option<&'static Model> {
    facts
        .uuids
        .contains(&crate::model::SPP_UUID)
        .then(|| facts.name.as_deref().and_then(model_by_name))
        .flatten()
}

const ALL_KEYS: [Key; 8] = [
    press(Side::Left, Press::Single),
    press(Side::Right, Press::Single),
    press(Side::Left, Press::Double),
    press(Side::Right, Press::Double),
    press(Side::Left, Press::Triple),
    press(Side::Right, Press::Triple),
    press(Side::Left, Press::Hold),
    press(Side::Right, Press::Hold),
];

const fn press(side: Side, press: Press) -> Key {
    Key { side, press }
}

type Values = &'static [(Choice, u8)];

const ONE_ZERO: Values = &[(Choice::On, 1), (Choice::Off, 0)];
const ZERO_ONE: Values = &[(Choice::On, 0), (Choice::Off, 1)];
const TWO_ONE: Values = &[(Choice::On, 2), (Choice::Off, 1)];

const fn plain(what: What, values: Values) -> Offer {
    Offer {
        what,
        values,
        only_shown: None,
    }
}

/// The eight gestures of a pair of earbuds. The first list is for one and two taps, the second for three and for holding.
const fn keys(short: Values, long: Values) -> [Offer; 8] {
    let [a, b, c, d, e, f, g, h] = ALL_KEYS;
    [
        plain(What::Key(a), short),
        plain(What::Key(b), short),
        plain(What::Key(c), short),
        plain(What::Key(d), short),
        plain(What::Key(e), long),
        plain(What::Key(f), long),
        plain(What::Key(g), long),
        plain(What::Key(h), long),
    ]
}

const fn peats(
    names: &'static [&'static str],
    codes: &'static [&'static str],
    body: Body,
    groups: &'static [&'static [Offer]],
) -> Model {
    Model {
        name: names[0],
        maker: Maker::Soundpeats,
        names,
        protocol: Protocol::Soundpeats,
        body,
        codes,
        tried: &[],
        groups,
    }
}

/// A model whose settings the owner of `PairFree` changed on real earbuds
/// (`docs/devices/soundpeats.md`, "Tested earbuds").
const fn tried(
    names: &'static [&'static str],
    codes: &'static [&'static str],
    body: Body,
    groups: &'static [&'static [Offer]],
) -> Model {
    Model {
        tried: &[
            What::Noise,
            What::Cancelling,
            What::Ambient,
            What::GameMode,
            What::Touch,
            super::commands::KEY,
        ],
        ..peats(names, codes, body, groups)
    }
}

const fn truefree(
    names: &'static [&'static str],
    codes: &'static [&'static str],
    body: Body,
    groups: &'static [&'static [Offer]],
) -> Model {
    Model {
        maker: Maker::Truefree,
        ..peats(names, codes, body, groups)
    }
}
