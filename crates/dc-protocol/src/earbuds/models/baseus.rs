//! The one Baseus model of which recordings exist. The maker's app has 30 more on this wire format, but each has answers of its
//! own length, and nobody has recorded them.
//!
//! derived-upstream: PairFree 67877f47, `docs/baseus/PROTOCOL.md`.
//!
//! Left out on purpose: the equalizer (a preset is written with its whole curve), spatial audio, wind noise and buttons (not
//! built), LDAC, two devices, sleep mode and the volume limit.

use super::super::words::{Choice, What};
use super::super::{Offer, Protocol};
use super::{Body, Maker, Model, ONE_ZERO, plain};

/// Noise cancelling has a scene; the bytes are the scenes', and 0 and 2 the modes without one.
static SETTINGS: &[Offer] = &[
    plain(
        What::Noise,
        &[
            (Choice::Off, 0),
            (Choice::Transparency, 2),
            (Choice::Adaptive, 0x68),
            (Choice::Indoor, 0x66),
            (Choice::Outdoor, 0x67),
            (Choice::Commuting, 0x65),
            (Choice::Travelling, 0x6C),
        ],
    ),
    plain(What::GameMode, ONE_ZERO),
    plain(What::Bass, ONE_ZERO),
];

pub(super) static BASEUS: &[Model] = &[Model {
    name: "Baseus Bowie MH1",
    maker: Maker::Baseus,
    names: &["Baseus Bowie MH1"],
    protocol: Protocol::Baseus,
    body: Body::Headphones,
    codes: &[],
    tried: &[],
    groups: &[SETTINGS],
}];
