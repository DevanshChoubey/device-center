//! What SOUNDPEATS models have, setting by setting. The bytes: PairFree 67877f47, `docs/soundpeats/PROTOCOL.md` section 3.

use super::super::{Choice, Offer, What};
use super::{ONE_ZERO, ZERO_ONE, keys, plain};

pub(super) type Group = &'static [Offer];

pub(super) static NOISE: Group = &[plain(
    What::Noise,
    &[
        (Choice::Off, 0),
        (Choice::NoiseCancelling, 1),
        (Choice::Transparency, 2),
    ],
)];
pub(super) static NOISE_TWO: Group = &[plain(
    What::Noise,
    &[(Choice::Off, 0), (Choice::NoiseCancelling, 1)],
)];
pub(super) static SCENES: Group = &[plain(
    What::Cancelling,
    &[
        (Choice::Standard, 0x11),
        (Choice::Indoor, 0x12),
        (Choice::Outdoor, 0x13),
        (Choice::Traffic, 0x14),
    ],
)];
pub(super) static SCENES_WIND: Group = &[plain(
    What::Cancelling,
    &[
        (Choice::Standard, 0x11),
        (Choice::Indoor, 0x12),
        (Choice::Outdoor, 0x13),
        (Choice::Traffic, 0x14),
        (Choice::Wind, 0x16),
    ],
)];
pub(super) static LETS_IN: Group = &[plain(
    What::Ambient,
    &[(Choice::Voice, 1), (Choice::Standard, 2)],
)];
pub(super) static GAME: Group = &[plain(What::GameMode, ONE_ZERO)];
pub(super) static MOVIE: Group = &[plain(What::MovieMode, ONE_ZERO)];
pub(super) static SPATIAL: Group = &[plain(What::SpatialAudio, ONE_ZERO)];
pub(super) static DYNAMIC_EQ: Group = &[plain(What::DynamicEq, ONE_ZERO)];
pub(super) static BASS: Group = &[plain(What::Bass, ONE_ZERO)];
pub(super) static IN_EAR: Group = &[plain(What::InEar, ONE_ZERO)];
/// The earbuds' switch says whether touch is off.
pub(super) static TOUCH: Group = &[plain(What::Touch, ZERO_ONE)];
pub(super) static TWO_DEVICES: Group = &[Offer {
    what: What::TwoDevices,
    values: ONE_ZERO,
    only_shown: Some(
        "Only shown: a change drops the connection, and on some models it also changes the sound quality. Change it in \
         the maker's app.",
    ),
}];

static ACTIONS: &[(Choice, u8)] = &[
    (Choice::Nothing, 0),
    (Choice::PlayPause, 3),
    (Choice::Next, 6),
    (Choice::Previous, 5),
    (Choice::VolumeUp, 1),
    (Choice::VolumeDown, 2),
    (Choice::GameMode, 4),
    (Choice::NoiseControl, 7),
    (Choice::Assistant, 8),
];
static ACTIONS_NO_NOISE: &[(Choice, u8)] = &[
    (Choice::Nothing, 0),
    (Choice::PlayPause, 3),
    (Choice::Next, 6),
    (Choice::Previous, 5),
    (Choice::VolumeUp, 1),
    (Choice::VolumeDown, 2),
    (Choice::GameMode, 4),
    (Choice::Assistant, 8),
];

pub(super) static KEYS: Group = &keys(ACTIONS, ACTIONS);
pub(super) static KEYS_NO_NOISE: Group = &keys(ACTIONS_NO_NOISE, ACTIONS_NO_NOISE);
