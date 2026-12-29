//! The Technics models.
//!
//! derived-upstream: PairFree 67877f47, `data/technics/devices.json` (names and model ids, from the app's `Constants` and
//! `DeviceMmiConstants`) and `docs/technics/PROTOCOL.md` ("Settings", "Equalizer"). The `AZ100`'s id, noise control, adaptive
//! noise cancelling, ambient style and delay were also seen on a real one (benk7557/technics-az100-windows-app fe4ce85).
//!
//! Left out on purpose: noise control of the `AZ40` and `AZ40M2` (no noise cancelling or no strength, so what a change carries
//! back is not known), the delay on models other than the `AZ100` (a capability byte decides), LDAC and LE Audio (they drop the link or
//! clear all pairings), two devices, wearing detection, gestures and everything with a sound in the ear.

use super::super::words::{Choice, Preset, What};
use super::super::{Offer, Protocol};
use super::{Body, Maker, Model, ONE_ZERO, Values, plain};

static NOISE: &[Offer] = &[plain(
    What::Noise,
    &[
        (Choice::Off, 0),
        (Choice::NoiseCancelling, 1),
        (Choice::Transparency, 2),
    ],
)];
static ADAPTIVE: &[Offer] = &[plain(What::AdaptiveCancelling, ONE_ZERO)];
static STYLE: &[Offer] = &[plain(
    What::Ambient,
    &[(Choice::Full, 0), (Choice::Attention, 1)],
)];
static DELAY: &[Offer] = &[plain(
    What::Delay,
    &[
        (Choice::Automatic, 0),
        (Choice::Music, 1),
        (Choice::Video, 2),
    ],
)];
static AUTO_OFF: &[Offer] = &[plain(
    What::AutoOff,
    &[
        (Choice::Minutes(5), 5),
        (Choice::Minutes(10), 10),
        (Choice::Minutes(30), 30),
        (Choice::Minutes(60), 60),
        (Choice::Never, 0),
    ],
)];

const fn equalizer(values: Values) -> [Offer; 1] {
    [plain(What::Equalizer, values)]
}

#[rustfmt::skip]
static EQUALIZER_1: &[Offer] = &equalizer(&[(Choice::Off, 0), (Choice::Preset(Preset::MoreBass), 1), (Choice::Preset(Preset::Vocal), 2), (Choice::Preset(Preset::Custom), 3)]);
#[rustfmt::skip]
static EQUALIZER_2: &[Offer] = &equalizer(&[(Choice::Off, 0), (Choice::Preset(Preset::MoreBass), 1), (Choice::Preset(Preset::Vocal), 2), (Choice::Preset(Preset::Custom), 3), (Choice::Preset(Preset::MoreTreble), 4), (Choice::Preset(Preset::Dynamic), 5)]);
#[rustfmt::skip]
static EQUALIZER_3: &[Offer] = &equalizer(&[(Choice::Preset(Preset::Direct), 0), (Choice::Preset(Preset::MoreBass), 1), (Choice::Preset(Preset::Vocal), 2), (Choice::Preset(Preset::Custom), 3), (Choice::Preset(Preset::MoreTreble), 4), (Choice::Preset(Preset::Dynamic), 5), (Choice::Preset(Preset::MostBass), 9)]);
#[rustfmt::skip]
static EQUALIZER_4: &[Offer] = &equalizer(&[(Choice::Preset(Preset::Direct), 0), (Choice::Preset(Preset::MoreBass), 1), (Choice::Preset(Preset::Vocal), 2), (Choice::Preset(Preset::Custom), 3), (Choice::Preset(Preset::MoreTreble), 4), (Choice::Preset(Preset::Dynamic), 5), (Choice::Preset(Preset::MostBass), 9), (Choice::Preset(Preset::Custom2), 10), (Choice::Preset(Preset::Custom3), 11)]);

const fn technics(
    name: &'static str,
    names: &'static [&'static str],
    codes: &'static [&'static str],
    body: Body,
    groups: &'static [&'static [Offer]],
) -> Model {
    Model {
        name,
        maker: Maker::Technics,
        names,
        protocol: Protocol::Technics,
        body,
        codes,
        tried: &[],
        groups,
    }
}

/// The `AZ100`: another project changed these on a real one and read them back.
const fn real(model: Model) -> Model {
    Model {
        tried: &[
            What::Noise,
            What::AdaptiveCancelling,
            What::Ambient,
            What::Delay,
        ],
        ..model
    }
}

/// All of them, by the name that Bluetooth gives, which must match whole; then the model id decides.
#[rustfmt::skip]
pub(super) static TECHNICS: &[Model] = &[
    technics("Technics EAH-AZ70W", &["EAH-AZ70W", "Technics EAH-AZ70W", "EAH-AZ70WE", "Technics EAH-AZ70WE", "EAH-AZ70WPP", "Technics EAH-AZ70WPP"], &["0010", "0013", "0014"], Body::Earbuds, &[NOISE, EQUALIZER_1, AUTO_OFF]),
    technics("Technics EAH-A800", &["EAH-A800", "Technics EAH-A800", "EAH-A800E", "Technics EAH-A800E", "EAH-A800G", "Technics EAH-A800G"], &["0041", "0042"], Body::Headphones, &[NOISE, STYLE, EQUALIZER_2, AUTO_OFF]),
    technics("Technics EAH-AZ60", &["EAH-AZ60", "Technics EAH-AZ60", "EAH-AZ60E", "Technics EAH-AZ60E", "EAH-AZ60G", "Technics EAH-AZ60G", "EAH-AZ60P", "Technics EAH-AZ60P"], &["0050", "0051", "0052", "0053"], Body::Earbuds, &[NOISE, STYLE, EQUALIZER_2, AUTO_OFF]),
    technics("Technics EAH-AZ40", &["EAH-AZ40", "Technics EAH-AZ40", "EAH-AZ40E", "Technics EAH-AZ40E", "EAH-AZ40G", "Technics EAH-AZ40G", "EAH-AZ40P", "Technics EAH-AZ40P"], &["0060", "0061", "0062", "0063"], Body::Earbuds, &[STYLE, EQUALIZER_2, AUTO_OFF]),
    technics("Technics EAH-AZ80", &["EAH-AZ80", "Technics EAH-AZ80", "EAH-AZ80E", "Technics EAH-AZ80E", "EAH-AZ80G", "Technics EAH-AZ80G", "EAH-AZ80P", "Technics EAH-AZ80P"], &["0070", "0071", "0072", "0073"], Body::Earbuds, &[NOISE, STYLE, EQUALIZER_3, AUTO_OFF]),
    technics("Technics EAH-AZ60M2", &["EAH-AZ60M2", "Technics EAH-AZ60M2", "EAH-AZ60M2E", "Technics EAH-AZ60M2E", "EAH-AZ60M2G", "Technics EAH-AZ60M2G", "EAH-AZ60M2P", "Technics EAH-AZ60M2P"], &["0080", "0081", "0082", "0083"], Body::Earbuds, &[NOISE, STYLE, EQUALIZER_3, AUTO_OFF]),
    technics("Technics EAH-AZ40M2", &["EAH-AZ40M2", "Technics EAH-AZ40M2", "EAH-AZ40M2E", "Technics EAH-AZ40M2E", "EAH-AZ40M2G", "Technics EAH-AZ40M2G", "EAH-AZ40M2P", "Technics EAH-AZ40M2P"], &["0090", "0091", "0092", "0093"], Body::Earbuds, &[STYLE, EQUALIZER_3, AUTO_OFF]),
    real(technics("Technics EAH-AZ100", &["EAH-AZ100", "Technics EAH-AZ100", "EAH-AZ100E", "Technics EAH-AZ100E", "EAH-AZ100G", "Technics EAH-AZ100G", "EAH-AZ100P", "Technics EAH-AZ100P"], &["00A0", "00A1", "00A2", "00A3"], Body::Earbuds, &[NOISE, ADAPTIVE, STYLE, EQUALIZER_4, DELAY, AUTO_OFF])),
    technics("Technics EAH-A1000", &["EAH-A1000", "Technics EAH-A1000", "EAH-A1000E", "Technics EAH-A1000E", "EAH-A1000G", "Technics EAH-A1000G"], &["00C0", "00C1", "00C2"], Body::Headphones, &[NOISE, ADAPTIVE, STYLE, EQUALIZER_4, AUTO_OFF]),
];
