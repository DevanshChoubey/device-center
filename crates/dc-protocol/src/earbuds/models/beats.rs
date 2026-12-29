//! Beats that the maker's app talks to over the serial port.
//!
//! derived-doc: PairFree 67877f47, `data/apple/devices.json` (names, product ids and features, from the app's
//! `products_offline.json` and `products_descriptor.json`).
//!
//! Left out on purpose: noise control, because the two numbers that the headphones answer are read only by a guess; the
//! microphone, whose three values nobody names; the buttons and the end of a call, whose layouts are not known; and the older
//! ones with another frame (Powerbeats 3, Solo 3, Studio 3, Beats X, Flex). In-ear detection is shown: 2 is on, and the
//! readings disagree on the number for off.

use super::super::words::{Choice, What};
use super::super::{Offer, Protocol};
use super::{Body, Maker, Model, ONE_ZERO, plain};

static EAR: &[Offer] = &[Offer {
    what: What::InEar,
    // Off is 0 in the one reading and 1 in the other, so neither is ever shown as off.
    values: &[(Choice::On, 2)],
    only_shown: Some("it is not certain how these earbuds take this change"),
}];
static ONE_EARBUD: &[Offer] = &[plain(What::OneEarbud, ONE_ZERO)];
static TONES: &[Offer] = &[plain(What::CaseTones, ONE_ZERO)];

const fn beats(
    names: &'static [&'static str],
    codes: &'static [&'static str],
    body: Body,
    groups: &'static [&'static [Offer]],
) -> Model {
    Model {
        name: super::first(names),
        maker: Maker::Beats,
        names,
        protocol: Protocol::Beats,
        body,
        codes,
        tried: &[],
        groups,
    }
}

pub(super) static BEATS: &[Model] = &[
    beats(
        &["Beats Fit Pro"],
        &["2012"],
        Body::OneLevel,
        &[ONE_EARBUD, EAR],
    ),
    beats(&["Beats Solo 4"], &["2025"], Body::Headphones, &[]),
    beats(&["Beats Solo Buds"], &["2026"], Body::OneLevel, &[TONES]),
    beats(&["Beats Solo Pro"], &["200C"], Body::Headphones, &[]),
    beats(&["Beats Studio Buds"], &["2011"], Body::OneLevel, &[]),
    beats(
        &["Beats Studio Buds Plus", "Beats Studio Buds +"],
        &["2016"],
        Body::OneLevel,
        &[],
    ),
    beats(&["Beats Studio Pro"], &["2017"], Body::Headphones, &[]),
    beats(
        &["Powerbeats 4", "Powerbeats4"],
        &["200D"],
        Body::OneLevel,
        &[],
    ),
    beats(
        &["Powerbeats Fit"],
        &["202F"],
        Body::OneLevel,
        &[ONE_EARBUD, EAR],
    ),
    beats(&["Powerbeats Pro"], &["200B"], Body::OneLevel, &[EAR]),
    beats(
        &["Powerbeats Pro 2"],
        &["201D"],
        Body::OneLevel,
        &[ONE_EARBUD, EAR, TONES],
    ),
];
