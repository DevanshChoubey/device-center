//! The models, by their Bluetooth name.
//!
//! A name is never enough. A SOUNDPEATS model must also tell a firmware code of its own list before anything but its
//! batteries is read, a Technics model its id before anything at all, and every setting must answer its question before it is shown. `EarFun`'s earbuds tell no code; there
//! the frame, the name and the form of each answer must fit.

mod baseus;
mod beats;
mod earfun;
mod groups;
mod haylou;
mod jbl;
mod moondrop;
mod motorola;
mod onemore;
mod pixel;
mod qcy;
mod qcy_items;
mod shokz;
mod skullcandy;
mod soundpeats;
mod technics;
mod tozo;

use super::words::{Choice, Key, Press, Side, What};
use super::{Offer, Protocol};
use crate::address::{AddressClaim, Aside};
use crate::model::{DeviceFacts, SPP_UUID, Uuid128};

/// Whose name is on the box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Maker {
    /// SOUNDPEATS.
    Soundpeats,
    /// TRUEFREE, SOUNDPEATS' second brand.
    Truefree,
    /// `EarFun`.
    Earfun,
    /// 1MORE.
    OneMore,
    /// Technics.
    Technics,
    /// Moondrop.
    Moondrop,
    /// Motorola.
    Motorola,
    /// Baseus.
    Baseus,
    /// Haylou.
    Haylou,
    /// QCY.
    Qcy,
    /// TOZO.
    Tozo,
    /// Google.
    Google,
    /// Beats, by Apple.
    Beats,
    /// Shokz.
    Shokz,
    /// Skullcandy.
    Skullcandy,
    /// JBL.
    Jbl,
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
    /// Earbuds that tell one battery for all.
    OneLevel,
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
    soundpeats::SOUNDPEATS
        .iter()
        .chain(earfun::EARFUN)
        .chain(onemore::ONEMORE)
        .chain(technics::TECHNICS)
        .chain(moondrop::MOONDROP)
        .chain(motorola::MOTOROLA)
        .chain(baseus::BASEUS)
        .chain(haylou::HAYLOU)
        .chain(qcy::QCY)
        .chain(qcy_items::QCY_ITEMS)
        .chain(tozo::TOZO)
        .chain(pixel::PIXEL)
        .chain(beats::BEATS)
        .chain(jbl::JBL)
        .chain(shokz::SHOKZ)
        .chain(skullcandy::SKULLCANDY)
}

/// The model of a Bluetooth name. It must match whole. Upper and lower case count only where two models differ by nothing
/// else ("1MORE `PistonBuds` Pro" and "PRO").
#[must_use]
pub fn model_by_name(name: &str) -> Option<&'static Model> {
    let name = name.trim();
    let exact = all().find(|m| m.names.contains(&name));
    exact.or_else(|| {
        let mut close = all().filter(|m| m.names.iter().any(|n| n.eq_ignore_ascii_case(name)));
        let first = close.next();
        first.filter(|_| close.next().is_none())
    })
}

/// The form of `model` that a new link begins with: JBL's models with Airoha's chips do not know their chip yet.
#[must_use]
pub fn at_first(model: &'static Model) -> &'static Model {
    if model.maker == Maker::Jbl {
        jbl::in_form(model, Protocol::JblChip).unwrap_or(model)
    } else {
        model
    }
}

/// `model` with the commands of `protocol`, which its chip told. `None` when the maker's app, or a real one, does not have this model with such a chip:
/// the two decide together.
#[must_use]
pub fn in_form(model: &'static Model, protocol: Protocol) -> Option<&'static Model> {
    (model.maker == Maker::Jbl)
        .then(|| jbl::in_form(model, protocol))
        .flatten()
}

/// How a maker's earbuds are reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// A serial link to this service of the paired device: the serial port, the maker's own, or the chip maker's.
    Serial(Uuid128),
    /// Bluetooth LE, on an address of its own.
    LowEnergy(LowEnergy),
}

/// A pair of characteristics on Bluetooth LE.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LowEnergy {
    /// How the advert names the paired device.
    pub claim: AddressClaim,
    /// The service that must hold both, where another service has characteristics of the same number.
    pub service: Option<Uuid128>,
    /// What the earbuds tell on.
    pub notify: Uuid128,
    /// What is written to.
    pub write: Uuid128,
    /// Characteristics with a value of their own, in the same service.
    pub asides: &'static [Aside],
}

const QCY: Reach = Reach::LowEnergy(LowEnergy {
    claim: AddressClaim::Qcy,
    service: Some(Uuid128::from_short(0xA002)),
    notify: Uuid128::from_short(0x0002),
    write: Uuid128::from_short(0x0001),
    asides: &[],
});
/// The other chips. The maker of one of them has the same two numbers in its own service for updates, so the service counts.
const QCY_ITEMS: Reach = Reach::LowEnergy(LowEnergy {
    claim: AddressClaim::Qcy,
    service: Some(Uuid128::from_short(0xA001)),
    notify: Uuid128::from_short(0x1002),
    write: Uuid128::from_short(0x1001),
    asides: &super::qcy::ASIDES,
});
/// The service differs from model to model; the numbers of the two do not.
const TOZO: Reach = Reach::LowEnergy(LowEnergy {
    claim: AddressClaim::Tozo,
    service: None,
    notify: Uuid128::from_short(0xB612),
    write: Uuid128::from_short(0xB611),
    asides: &[],
});

/// How the earbuds of `protocol` are reached.
#[must_use]
pub const fn reach(protocol: Protocol) -> Reach {
    match protocol {
        Protocol::Soundpeats
        | Protocol::EarfunGaia
        | Protocol::Earfun
        | Protocol::OneMore
        | Protocol::Moondrop
        | Protocol::Baseus
        | Protocol::BaseusWrapped
        | Protocol::Beats
        // Each Shokz model has its own service: see [`reach_of`].
        | Protocol::Shokz
        | Protocol::ShokzMeet2 => Reach::Serial(SPP_UUID),
        Protocol::Pixel2020 | Protocol::PixelA => Reach::Serial(PIXEL_UUID),
        Protocol::Motorola => Reach::Serial(MOTOROLA_UUID),
        Protocol::Technics
        | Protocol::JblChip
        | Protocol::JblAb155
        | Protocol::JblAb1562
        | Protocol::JblAb158
        | Protocol::TozoAiroha => Reach::Serial(AIROHA_UUID),
        Protocol::SkullcandyRail => Reach::Serial(SKULLCANDY_UUID),
        Protocol::Haylou => Reach::Serial(HAYLOU_UUID),
        Protocol::Qcy | Protocol::QcyNew => QCY,
        Protocol::QcyItems | Protocol::QcyItemsOld => QCY_ITEMS,
        Protocol::Tozo => TOZO,
    }
}

/// How the earbuds of `model` are reached: as [`reach`] says, but for a maker whose models have services of their own.
#[must_use]
pub fn reach_of(model: &Model) -> Reach {
    if model.maker == Maker::Shokz {
        return Reach::Serial(shokz::service(model.name));
    }
    reach(model.protocol)
}

/// Whether the earbuds of `protocol` are talked to over the serial service `service`.
#[must_use]
pub fn serves(protocol: Protocol, service: Uuid128) -> bool {
    match protocol {
        Protocol::Shokz | Protocol::ShokzMeet2 => shokz::SERVICES.contains(&service),
        Protocol::Soundpeats
        | Protocol::EarfunGaia
        | Protocol::Earfun
        | Protocol::OneMore
        | Protocol::Moondrop
        | Protocol::Motorola
        | Protocol::Baseus
        | Protocol::BaseusWrapped
        | Protocol::Technics
        | Protocol::Haylou
        | Protocol::Qcy
        | Protocol::QcyNew
        | Protocol::QcyItems
        | Protocol::QcyItemsOld
        | Protocol::Tozo
        | Protocol::Pixel2020
        | Protocol::PixelA
        | Protocol::Beats
        | Protocol::JblChip
        | Protocol::JblAb155
        | Protocol::JblAb1562
        | Protocol::JblAb158
        | Protocol::TozoAiroha
        | Protocol::SkullcandyRail => Reach::Serial(service) == reach(protocol),
    }
}

/// Airoha's serial service as the Skullcandy SDK has it for the Rail.
pub const SKULLCANDY_UUID: Uuid128 = Uuid128([
    0xFF, 0xEE, 0xDD, 0xCC, 0xBB, 0xAA, 0x99, 0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11, 0x00,
]);

/// The serial service of Haylou's maker, as HL Control names it.
pub const HAYLOU_UUID: Uuid128 = Uuid128::from_short(0xFD3D);

/// The service of the older Pixel Buds.
pub const PIXEL_UUID: Uuid128 = Uuid128([
    0x3A, 0x04, 0x6F, 0x6D, 0x24, 0xD2, 0x76, 0x55, 0x65, 0x34, 0x0D, 0x7E, 0xCB, 0x75, 0x97, 0x09,
]);

/// Motorola's own service.
pub const MOTOROLA_UUID: Uuid128 = Uuid128([
    0xFC, 0x9D, 0x9F, 0xE0, 0x48, 0x99, 0x11, 0xEE, 0xBE, 0x56, 0x02, 0x42, 0xAC, 0x12, 0x00, 0x02,
]);

/// The serial service of Airoha's chips, which many makers use.
pub const AIROHA_UUID: Uuid128 = Uuid128([
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x99, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF,
]);

/// The model of a paired device: the name fits, and it has the service that these earbuds are talked to over. Those on
/// Bluetooth LE list no such service when they are paired; there the link is opened only to an address whose advert names the
/// paired one in the maker's own way.
#[must_use]
pub fn detect(facts: &DeviceFacts<'_>) -> Option<&'static Model> {
    let model = beats_by_id(facts).or_else(|| facts.name.and_then(model_by_name))?;
    let there = match reach_of(model) {
        Reach::Serial(service) => facts.uuids.contains(&service),
        Reach::LowEnergy(_) => true,
    };
    there.then_some(model)
}

/// Beats by the product id under Apple's vendor id: their owners often give them another name.
fn beats_by_id(facts: &DeviceFacts<'_>) -> Option<&'static Model> {
    let id = crate::airpods::models::product_id(facts.modalias?)?;
    let id = format!("{id:04X}");
    beats::BEATS.iter().find(|m| m.codes.contains(&id.as_str()))
}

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
    three_lists(short, short, long, None)
}

/// The eight gestures: one tap, two taps, and three taps or holding, each with a list of its own.
const fn three_lists(
    one: Values,
    two: Values,
    long: Values,
    only_shown: Option<&'static str>,
) -> [Offer; 8] {
    const fn key(side: Side, by: Press, values: Values, only_shown: Option<&'static str>) -> Offer {
        Offer {
            what: What::Key(press(side, by)),
            values,
            only_shown,
        }
    }
    [
        key(Side::Left, Press::Single, one, only_shown),
        key(Side::Right, Press::Single, one, only_shown),
        key(Side::Left, Press::Double, two, only_shown),
        key(Side::Right, Press::Double, two, only_shown),
        key(Side::Left, Press::Triple, long, only_shown),
        key(Side::Right, Press::Triple, long, only_shown),
        key(Side::Left, Press::Hold, long, only_shown),
        key(Side::Right, Press::Hold, long, only_shown),
    ]
}

/// The name that a model is shown with: the first of its list, which is never empty (a test reads them all).
const fn first(names: &'static [&'static str]) -> &'static str {
    match names {
        [name, ..] => name,
        [] => "",
    }
}

const fn peats(
    names: &'static [&'static str],
    codes: &'static [&'static str],
    body: Body,
    groups: &'static [&'static [Offer]],
) -> Model {
    Model {
        name: first(names),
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
