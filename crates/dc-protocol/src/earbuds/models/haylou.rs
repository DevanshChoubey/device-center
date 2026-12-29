//! The Haylou S40. Its sources are at `super::super::haylou`.
//!
//! Left out on purpose: the other models of HL Control, whose author has only the S40; LDAC (the headphones restart); the
//! equalizer, whose values come back changed; spatial audio, of whose two kinds nobody says what they do; and what the S40
//! takes without doing anything (the strength of noise cancelling, and wear detection).

use super::super::words::{Choice, What};
use super::super::{Offer, Protocol};
use super::{Body, Maker, Model, ONE_ZERO, plain};

static SETTINGS: &[Offer] = &[
    plain(
        What::Noise,
        &[
            (Choice::Off, 0),
            (Choice::Transparency, 2),
            (Choice::NoiseCancelling, 1),
            (Choice::Adaptive, 4),
        ],
    ),
    plain(What::WindNoise, ONE_ZERO),
    plain(What::GameMode, ONE_ZERO),
    plain(What::TwoDevices, ONE_ZERO),
];

pub(super) static HAYLOU: &[Model] = &[Model {
    name: "Haylou S40",
    maker: Maker::Haylou,
    names: &["Haylou S40"],
    protocol: Protocol::Haylou,
    body: Body::Headphones,
    codes: &[],
    tried: &[
        What::Noise,
        What::WindNoise,
        What::GameMode,
        What::TwoDevices,
    ],
    groups: &[SETTINGS],
}];
