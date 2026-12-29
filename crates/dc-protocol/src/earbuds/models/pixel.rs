//! The Pixel Buds with the older frames. The later ones are in `crate::pixel`.
//!
//! derived-doc: PairFree 67877f47, `docs/pixel/PROTOCOL.md` sections 5.2, 5.3 and 7 and `data/pixel/devices.json` (the names and the
//! device types).
//!
//! Left out on purpose: the touch actions of the 2020 model, which Google's app writes only as they are; "setup finished" and
//! the diagnostics; three switches that the app reads and never writes. The Pixel Buds of 2017 have the name of the 2020 model
//! and none of its services.

use super::super::words::{Choice, What};
use super::super::{Offer, Protocol};
use super::{Body, Maker, Model, ONE_ZERO, first, plain};

static BOTH: &[Offer] = &[
    plain(What::AdaptiveSound, ONE_ZERO),
    plain(What::Bass, ONE_ZERO),
];
static WEAR: &[Offer] = &[plain(What::InEar, ONE_ZERO), plain(What::Touch, ONE_ZERO)];
static OF_2020: &[Offer] = &[
    plain(What::Sharing, ONE_ZERO),
    plain(What::Alerts, ONE_ZERO),
    plain(What::AlertBaby, ONE_ZERO),
    plain(What::AlertDog, ONE_ZERO),
    plain(What::AlertSiren, ONE_ZERO),
];
static OF_A_SERIES: &[Offer] = &[
    // The app's slider goes from -1 to 4 and sends one more.
    plain(
        What::BassLevel,
        &[
            (Choice::Step(-1), 0),
            (Choice::Step(0), 1),
            (Choice::Step(1), 2),
            (Choice::Step(2), 3),
            (Choice::Step(3), 4),
            (Choice::Step(4), 5),
        ],
    ),
    plain(What::Loudness, ONE_ZERO),
];

const fn pixel(
    name: &'static str,
    names: &'static [&'static str],
    protocol: Protocol,
    codes: &'static [&'static str],
    groups: &'static [&'static [Offer]],
) -> Model {
    Model {
        name,
        maker: Maker::Google,
        names,
        protocol,
        body: Body::Earbuds,
        codes,
        tried: &[],
        groups,
    }
}

const A_SERIES: &[&str] = &["Pixel Buds A-Series", "Google Pixel Buds A-Series"];

pub(super) static PIXEL: &[Model] = &[
    pixel(
        "Pixel Buds (2020)",
        &["Pixel Buds", "Google Pixel Buds"],
        Protocol::Pixel2020,
        &["1"],
        &[BOTH, WEAR, OF_2020],
    ),
    pixel(
        first(A_SERIES),
        A_SERIES,
        Protocol::PixelA,
        &["2"],
        &[BOTH, OF_A_SERIES, WEAR],
    ),
];
