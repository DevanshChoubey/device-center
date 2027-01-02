//! The Motorola models.
//!
//! derived-upstream: PairFree 67877f47, `data/motorola/commands.json`: the list of models and features that Moto Buds 2.001 has
//! built in (`assets/buds_features.json`). An owner of the moto buds 2 fusion has no bass boost, though the list has it
//! (issue 482), so it is not there. The code names in that list are left out.
//!
//! The preset "Manual" (63) is the person's own curve (`super::super::motorola_eq`). Left out on purpose: head tracking, high-resolution sound (it excludes game
//! mode), gestures, two devices, everything that changes the volume or measures the ear.

use super::super::words::{Choice, Preset, What};
use super::super::{Offer, Protocol};
use super::{Body, Maker, Model, ONE_ZERO, plain};

/// The bytes of noise control are ours: the earbuds have two per mode (`super::super::motorola`).
static NOISE: &[Offer] = &[plain(
    What::Noise,
    &[
        (Choice::Off, 0),
        (Choice::NoiseCancelling, 2),
        (Choice::Adaptive, 1),
        (Choice::Transparency, 3),
    ],
)];
static PRESETS: &[Offer] = &[plain(
    What::Equalizer,
    &[
        (Choice::Balanced, 4),
        (Choice::Preset(Preset::MoreBass), 2),
        (Choice::Preset(Preset::MoreTreble), 1),
        (Choice::Preset(Preset::Vocal), 3),
        (Choice::Preset(Preset::Custom), 63),
    ],
)];
static SPATIAL: &[Offer] = &[plain(What::SpatialAudio, ONE_ZERO)];
static GAME: &[Offer] = &[plain(What::GameMode, ONE_ZERO)];
static BASS: &[Offer] = &[plain(What::Bass, ONE_ZERO)];
static IN_EAR: &[Offer] = &[plain(What::InEar, ONE_ZERO)];

const fn moto(
    name: &'static str,
    names: &'static [&'static str],
    groups: &'static [&'static [Offer]],
) -> Model {
    Model {
        name,
        maker: Maker::Motorola,
        names,
        protocol: Protocol::Motorola,
        body: Body::Earbuds,
        codes: &[],
        tried: &[],
        groups,
    }
}

/// All of them, by the name that Bluetooth gives, which must match whole.
#[rustfmt::skip]
pub(super) static MOTOROLA: &[Model] = &[
    moto("Moto Buds", &["Moto Buds"], &[NOISE, PRESETS, GAME, BASS, IN_EAR]),
    moto("Moto Buds +", &["Moto Buds +", "moto buds+"], &[NOISE, PRESETS, SPATIAL, GAME, BASS, IN_EAR]),
    moto("moto buds bass", &["moto buds bass"], &[NOISE, PRESETS, GAME, BASS, IN_EAR]),
    moto("moto buds loop", &["moto buds loop", "moto buds Clip"], &[PRESETS, GAME, IN_EAR]),
    moto("moto buds 2", &["moto buds 2"], &[NOISE, PRESETS, GAME, BASS, IN_EAR]),
    moto("moto buds 2 plus", &["moto buds 2 plus", "moto buds 2 Pro"], &[NOISE, PRESETS, SPATIAL, GAME, BASS, IN_EAR]),
    moto("moto buds 2 fusion", &["moto buds 2 fusion"], &[NOISE, PRESETS, GAME, IN_EAR]),
    moto("moto buds 2 ultra", &["moto buds 2 ultra"], &[NOISE, PRESETS, SPATIAL, GAME, BASS, IN_EAR]),
];
