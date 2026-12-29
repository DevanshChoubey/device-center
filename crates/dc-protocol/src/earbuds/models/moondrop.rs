//! The Moondrop models of which a real one was seen to answer over the serial port. Sources: [`super::super::moondrop`] and
//! `docs/earbuds-id-audit.md`, "Moondrop".
//!
//! The maker's catalogue has more names, but what each answers is not known, so they are not here. The Golden Ages 2 was seen
//! only over Bluetooth LE. Left out on purpose: noise control of the Pudding and MIRAGE (two projects give 1 and 4 opposite
//! meanings), gestures (one change carries all of them, and the answer may hold a serial number), the output level, codecs, two
//! devices, and equalizer curves.

use super::super::words::{Choice, Preset, What};
use super::super::{Offer, Protocol};
use super::{Body, Maker, Model, Values, plain};

static NOISE: &[Offer] = &[plain(
    What::Noise,
    &[
        (Choice::Off, 0),
        (Choice::NoiseCancelling, 1),
        (Choice::Transparency, 2),
    ],
)];
/// The first Space Travel: the names in the maker's app when the bytes were recorded.
static NAMED: &[Offer] = &[plain(
    What::Equalizer,
    &[
        (Choice::Preset(Preset::Reference), 0),
        (Choice::Preset(Preset::Basshead), 1),
        (Choice::Preset(Preset::Monitor), 2),
    ],
)];
/// The presets that a Space Travel 2 and a PILL list (`06 00 01 02 03 04 3F`). Only the maker's server has their names.
static LISTED: Values = &[
    (Choice::Slot(1), 0),
    (Choice::Slot(2), 1),
    (Choice::Slot(3), 2),
    (Choice::Slot(4), 3),
    (Choice::Slot(5), 4),
    (Choice::Preset(Preset::Custom), 0x3F),
];
static NUMBERED: &[Offer] = &[plain(What::Equalizer, LISTED)];

const fn moondrop(
    name: &'static str,
    names: &'static [&'static str],
    body: Body,
    tried: &'static [What],
    groups: &'static [&'static [Offer]],
) -> Model {
    Model {
        name,
        maker: Maker::Moondrop,
        names,
        protocol: Protocol::Moondrop,
        body,
        codes: &[],
        tried,
        groups,
    }
}

/// All of them, by the name that Bluetooth gives, which must match whole.
#[rustfmt::skip]
pub(super) static MOONDROP: &[Model] = &[
    moondrop("Moondrop Space Travel", &["Moondrop Space Travel"], Body::EarbudsOnly, &[What::Equalizer], &[NAMED]),
    moondrop("Moondrop Space Travel 2", &["Space Travel 2", "Moondrop Space Travel 2"], Body::EarbudsOnly, &[What::Noise, What::Equalizer], &[NOISE, NUMBERED]),
    moondrop("Moondrop PILL", &["MOONDROP PILL"], Body::EarbudsOnly, &[], &[NUMBERED]),
    moondrop("Moondrop EDGE", &["MOONDROP EDGE"], Body::Headphones, &[What::Noise], &[NOISE]),
    moondrop("Moondrop EVO 2", &["MOONDROP EVO 2"], Body::EarbudsOnly, &[], &[]),
    moondrop("Moondrop Pudding", &["MOONDROP Pudding"], Body::Earbuds, &[], &[]),
    moondrop("Moondrop MIRAGE", &["MOONDROP MIRAGE"], Body::Earbuds, &[], &[]),
];
