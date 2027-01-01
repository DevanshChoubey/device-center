//! The TOZO models that talk the maker's own protocol.
//!
//! derived-upstream: PairFree 67877f47, `data/tozo/server_products.json` (the names, which are the ones over Bluetooth, and
//! which protocol each has, from the list that TOZO's app gets from its server) and `data/tozo/commands.json` (what each has,
//! from the app's `FunctionSupportHelp`, `CommonAncBean` and `TouchConvertAdapter`). Two products with one name have here what
//! both have.
//!
//! The products on Airoha's SDK are opened only with its serial service listed (`docs/tozo/PROTOCOL.md` section 10.1).
//!
//! Left out on purpose: the models that talk `JuXin`'s protocol; the charging cases and speakers; noise control of
//! the NC9 Pro and Open X2 Pro, whose mark "only anc normal" nobody explains, and the modes "leisure" and "custom pattern";
//! the gestures of the models that keep some of theirs fixed; spatial audio and LDAC (the earbuds restart), the equalizer, and
//! the start mode.

use super::super::words::{Choice, Press, Side, What};
use super::super::{Offer, Protocol};
use super::{Body, Maker, Model, ONE_ZERO, Values, plain, press};

static AIROHA_NOISE: &[Offer] = &[plain(
    What::Noise,
    &[
        (Choice::Off, 0),
        (Choice::NoiseCancelling, 1),
        (Choice::Transparency, 2),
    ],
)];

const fn airoha(
    name: &'static str,
    names: &'static [&'static str],
    groups: &'static [&'static [Offer]],
) -> Model {
    Model {
        name,
        maker: Maker::Tozo,
        names,
        protocol: Protocol::TozoAiroha,
        body: Body::EarbudsOnly,
        codes: &[],
        tried: &[],
        groups,
    }
}

static NOISE_1: &[Offer] = &[plain(
    What::Noise,
    &[
        (Choice::Off, 0),
        (Choice::Transparency, 2),
        (Choice::NoiseCancelling, 1),
        (Choice::Wind, 3),
    ],
)];
static NOISE_2: &[Offer] = &[plain(
    What::Noise,
    &[
        (Choice::Off, 0),
        (Choice::Transparency, 2),
        (Choice::NoiseCancelling, 1),
        (Choice::Adaptive, 6),
        (Choice::Wind, 3),
    ],
)];
static NOISE_3: &[Offer] = &[plain(
    What::Noise,
    &[
        (Choice::Off, 0),
        (Choice::Transparency, 2),
        (Choice::NoiseCancelling, 1),
    ],
)];
static GAME: &[Offer] = &[plain(What::GameMode, ONE_ZERO)];
static WEAR: &[Offer] = &[plain(What::InEar, ONE_ZERO)];
static TWO: &[Offer] = &[plain(What::TwoDevices, ONE_ZERO)];

const fn gestures(tap: Values, hold: Values) -> [Offer; 8] {
    [
        plain(What::Key(press(Side::Left, Press::Single)), tap),
        plain(What::Key(press(Side::Right, Press::Single)), tap),
        plain(What::Key(press(Side::Left, Press::Double)), tap),
        plain(What::Key(press(Side::Right, Press::Double)), tap),
        plain(What::Key(press(Side::Left, Press::Triple)), tap),
        plain(What::Key(press(Side::Right, Press::Triple)), tap),
        plain(What::Key(press(Side::Left, Press::Hold)), hold),
        plain(What::Key(press(Side::Right, Press::Hold)), hold),
    ]
}

#[rustfmt::skip]
static KEYS_6: &[Offer] = &gestures(
    &[(Choice::PlayPause, 1), (Choice::Previous, 3), (Choice::Next, 2), (Choice::Assistant, 4), (Choice::VolumeDown, 6), (Choice::VolumeUp, 5), (Choice::Nothing, 0)],
    &[(Choice::Assistant, 4), (Choice::VolumeDown, 6), (Choice::VolumeUp, 5), (Choice::Nothing, 0)],
);
#[rustfmt::skip]
static KEYS_7: &[Offer] = &gestures(
    &[(Choice::PlayPause, 1), (Choice::Previous, 3), (Choice::Next, 2), (Choice::NoiseControl, 8), (Choice::Assistant, 4), (Choice::VolumeDown, 6), (Choice::VolumeUp, 5), (Choice::Nothing, 0)],
    &[(Choice::NoiseControl, 8), (Choice::Assistant, 4), (Choice::VolumeDown, 6), (Choice::VolumeUp, 5), (Choice::Nothing, 0)],
);
#[rustfmt::skip]
static KEYS_11: &[Offer] = &gestures(
    &[(Choice::PlayPause, 1), (Choice::Previous, 3), (Choice::Next, 2), (Choice::Assistant, 4), (Choice::VolumeDown, 6), (Choice::VolumeUp, 5), (Choice::Nothing, 0)],
    &[(Choice::Assistant, 4), (Choice::VolumeDown, 6), (Choice::VolumeUp, 5), (Choice::Nothing, 0)],
);
#[rustfmt::skip]
static KEYS_13: &[Offer] = &gestures(
    &[(Choice::PlayPause, 1), (Choice::Previous, 3), (Choice::Next, 2), (Choice::Assistant, 4), (Choice::VolumeDown, 6), (Choice::VolumeUp, 5), (Choice::Nothing, 0)],
    &[(Choice::Assistant, 4), (Choice::VolumeDown, 6), (Choice::VolumeUp, 5), (Choice::Nothing, 0)],
);
#[rustfmt::skip]
static KEYS_14: &[Offer] = &gestures(
    &[(Choice::PlayPause, 1), (Choice::Previous, 3), (Choice::Next, 2), (Choice::NoiseControl, 8), (Choice::Assistant, 4), (Choice::VolumeDown, 6), (Choice::VolumeUp, 5), (Choice::Nothing, 0)],
    &[(Choice::PlayPause, 1), (Choice::Previous, 3), (Choice::Next, 2), (Choice::NoiseControl, 8), (Choice::Assistant, 4), (Choice::VolumeDown, 6), (Choice::VolumeUp, 5), (Choice::Nothing, 0)],
);
#[rustfmt::skip]
static KEYS_15: &[Offer] = &gestures(
    &[(Choice::PlayPause, 1), (Choice::Previous, 3), (Choice::Next, 2), (Choice::NoiseControl, 8), (Choice::Assistant, 4), (Choice::VolumeDown, 6), (Choice::VolumeUp, 5), (Choice::Nothing, 0)],
    &[(Choice::NoiseControl, 8), (Choice::Assistant, 4), (Choice::VolumeDown, 6), (Choice::VolumeUp, 5), (Choice::Nothing, 0)],
);

const fn tozo(
    name: &'static str,
    names: &'static [&'static str],
    body: Body,
    groups: &'static [&'static [Offer]],
) -> Model {
    Model {
        name,
        maker: Maker::Tozo,
        names,
        protocol: Protocol::Tozo,
        body,
        codes: &[],
        tried: &[],
        groups,
    }
}

const LEFT_TAP: What = What::Key(press(Side::Left, Press::Single));

/// The `AeroSound6` Pro: the maker's own app was recorded while it changed these (`docs/tozo/PROTOCOL.md`).
const fn recorded(model: Model) -> Model {
    Model {
        tried: &[What::Noise, What::GameMode, What::InEar, LEFT_TAP],
        ..model
    }
}

/// The `AeroSound3`: its owner changes these with a program of their own (`OurKode/tozo-control` edb421b).
const fn owned(model: Model) -> Model {
    Model {
        tried: &[What::Noise, What::GameMode],
        ..model
    }
}

/// All of them, by the name that Bluetooth gives, which must match whole.
#[rustfmt::skip]
pub(super) static TOZO: &[Model] = &[
    tozo("TOZO NC9 Pro", &["TOZO NC9 Pro", "TOZ0 NC9 Pro"], Body::EarbudsOnly, &[GAME, KEYS_7, TWO]),
    tozo("TOZO A1", &["TOZO A1"], Body::EarbudsOnly, &[GAME, KEYS_6]),
    tozo("TOZO A3", &["TOZO A3"], Body::EarbudsOnly, &[]),
    tozo("TOZO A5 NC", &["TOZO A5 NC"], Body::EarbudsOnly, &[NOISE_2, GAME, KEYS_14, TWO]),
    tozo("TOZO AeroSound", &["TOZO AeroSound"], Body::EarbudsOnly, &[NOISE_1, GAME]),
    tozo("TOZO AeroSound Pro", &["TOZO AeroSound Pro"], Body::EarbudsOnly, &[NOISE_2, GAME, KEYS_7, TWO]),
    tozo("TOZO AeroSound2", &["TOZO AeroSound2"], Body::EarbudsOnly, &[NOISE_1, GAME]),
    owned(tozo("TOZO AeroSound3", &["TOZO AeroSound3", "TOZO AeroSound 3"], Body::EarbudsOnly, &[NOISE_1, GAME, KEYS_15])),
    tozo("TOZO AeroSound4", &["TOZO AeroSound4"], Body::EarbudsOnly, &[NOISE_1, GAME, KEYS_7]),
    recorded(tozo("TOZO AeroSound6 Pro", &["TOZO AeroSound6 Pro"], Body::EarbudsOnly, &[NOISE_2, GAME, WEAR, KEYS_7, TWO])),
    tozo("TOZO Agile Dots", &["TOZO Agile Dots"], Body::EarbudsOnly, &[]),
    tozo("TOZO Agile Dots 2", &["TOZO Agile Dots 2"], Body::EarbudsOnly, &[]),
    tozo("TOZO Agile Nova", &["TOZO Agile Nova"], Body::EarbudsOnly, &[GAME]),
    tozo("TOZO Agile Solo", &["TOZO Agile Solo"], Body::EarbudsOnly, &[GAME]),
    tozo("TOZO Agile Vela", &["TOZO Agile Vela"], Body::EarbudsOnly, &[GAME, KEYS_6]),
    tozo("TOZO Anybuds Fits", &["TOZO Anybuds Fits"], Body::EarbudsOnly, &[]),
    tozo("TOZO Anybuds Pro", &["TOZO Anybuds Pro"], Body::EarbudsOnly, &[NOISE_1]),
    tozo("TOZO Color Pods", &["TOZO Color Pods"], Body::EarbudsOnly, &[NOISE_3, GAME]),
    tozo("TOZO Crystal Buds", &["TOZO Crystal Buds"], Body::EarbudsOnly, &[]),
    tozo("TOZO Crystal Pods", &["TOZO Crystal Pods"], Body::EarbudsOnly, &[NOISE_1, GAME, KEYS_15]),
    tozo("TOZO E1", &["TOZO E1"], Body::EarbudsOnly, &[GAME]),
    tozo("TOZO E2", &["TOZO E2"], Body::EarbudsOnly, &[GAME]),
    tozo("TOZO E20", &["TOZO E20"], Body::EarbudsOnly, &[]),
    tozo("TOZO E21", &["TOZO E21"], Body::EarbudsOnly, &[]),
    tozo("TOZO E3", &["TOZO E3"], Body::EarbudsOnly, &[GAME, KEYS_6]),
    tozo("TOZO Golden X1", &["TOZO Golden X1"], Body::EarbudsOnly, &[NOISE_1]),
    tozo("TOZO H10", &["TOZO H10"], Body::Headphones, &[NOISE_2]),
    tozo("TOZO H100", &["TOZO H100"], Body::Headphones, &[]),
    tozo("TOZO H20", &["TOZO H20"], Body::Headphones, &[NOISE_2, GAME, TWO]),
    tozo("TOZO HA1", &["TOZO HA1"], Body::Headphones, &[]),
    tozo("TOZO HT1", &["TOZO HT1"], Body::Headphones, &[]),
    tozo("TOZO HT2", &["TOZO HT2"], Body::Headphones, &[NOISE_2]),
    tozo("TOZO HT3", &["TOZO HT3"], Body::Headphones, &[NOISE_2, GAME]),
    tozo("TOZO NC11", &["TOZO NC11"], Body::EarbudsOnly, &[NOISE_1, GAME, KEYS_7]),
    tozo("TOZO NC20", &["TOZO NC20"], Body::EarbudsOnly, &[NOISE_2, GAME, WEAR, KEYS_7, TWO]),
    tozo("TOZO NC20 Pro", &["TOZO NC20 Pro"], Body::EarbudsOnly, &[NOISE_2, GAME, WEAR, KEYS_7, TWO]),
    tozo("TOZO NC3", &["TOZO NC3"], Body::EarbudsOnly, &[NOISE_1, GAME]),
    tozo("TOZO NC9", &["TOZO NC9"], Body::EarbudsOnly, &[NOISE_1, GAME]),
    tozo("TOZO O2", &["TOZO O2"], Body::EarbudsOnly, &[]),
    tozo("TOZO Open EarRing", &["TOZO Open EarRing"], Body::EarbudsOnly, &[GAME]),
    tozo("TOZO Open EarRing 2", &["TOZO Open EarRing 2"], Body::EarbudsOnly, &[GAME, KEYS_13]),
    tozo("TOZO Open X2 Pro", &["TOZO Open X2 Pro"], Body::EarbudsOnly, &[GAME, KEYS_11, TWO]),
    tozo("TOZO OpenBuds", &["TOZO OpenBuds"], Body::EarbudsOnly, &[]),
    tozo("TOZO OpenEgo", &["TOZO OpenEgo"], Body::EarbudsOnly, &[]),
    tozo("TOZO OpenReal", &["TOZO OpenReal"], Body::Headphones, &[]),
    tozo("TOZO OpenRhyme", &["TOZO OpenRhyme"], Body::EarbudsOnly, &[GAME]),
    tozo("TOZO OpenRhyme 2", &["TOZO OpenRhyme 2"], Body::EarbudsOnly, &[GAME, KEYS_13]),
    tozo("TOZO OpenWear", &["TOZO OpenWear"], Body::EarbudsOnly, &[GAME, KEYS_6]),
    tozo("TOZO OpenZeo", &["TOZO OpenZeo"], Body::EarbudsOnly, &[GAME]),
    tozo("TOZO QuietFit", &["TOZO QuietFit"], Body::EarbudsOnly, &[NOISE_1, GAME, KEYS_7]),
    tozo("TOZO T10", &["TOZO T10"], Body::EarbudsOnly, &[]),
    tozo("TOZO T10S", &["TOZO T10S"], Body::EarbudsOnly, &[GAME]),
    tozo("TOZO T12S", &["TOZO T12S"], Body::EarbudsOnly, &[]),
    tozo("TOZO T20", &["TOZO T20"], Body::EarbudsOnly, &[]),
    tozo("TOZO T21", &["TOZO T21"], Body::EarbudsOnly, &[]),
    tozo("TOZO T6", &["TOZO T6"], Body::EarbudsOnly, &[]),
    tozo("TOZO T6S", &["TOZO T6S"], Body::EarbudsOnly, &[GAME]),
    tozo("TOZO Tonal Dots", &["TOZO Tonal Dots"], Body::EarbudsOnly, &[]),
    tozo("TOZO Tonal Fits", &["TOZO Tonal Fits"], Body::EarbudsOnly, &[]),
    tozo("TOZO Tonal Pods", &["TOZO Tonal Pods"], Body::EarbudsOnly, &[]),
    tozo("TOZO Z6", &["TOZO Z6"], Body::EarbudsOnly, &[]),
    tozo("TOZO-A1", &["TOZO-A1"], Body::EarbudsOnly, &[]),
    tozo("TOZO-T12", &["TOZO-T12"], Body::EarbudsOnly, &[]),
    airoha("TOZO-NC2", &["TOZO-NC2"], &[AIROHA_NOISE]),
    airoha("TOZO-NC2 Pro", &["TOZO-NC2 Pro"], &[AIROHA_NOISE]),
    airoha("TOZO-NC7", &["TOZO-NC7"], &[AIROHA_NOISE]),
    airoha("TOZO-NC7 Pro", &["TOZO-NC7 Pro"], &[AIROHA_NOISE]),
    airoha("TOZO NC7", &["TOZO NC7"], &[AIROHA_NOISE]),
    airoha("TOZO NC7 Pro", &["TOZO NC7 Pro"], &[AIROHA_NOISE]),
    airoha("TOZO-NC9", &["TOZO-NC9"], &[AIROHA_NOISE]),
    airoha("TOZO-NC9 Plus", &["TOZO-NC9 Plus"], &[AIROHA_NOISE]),
    airoha("TOZO-NC9 Pro", &["TOZO-NC9 Pro"], &[AIROHA_NOISE]),
    airoha("TOZO-NC9 Pro Max", &["TOZO-NC9 Pro Max"], &[AIROHA_NOISE]),
    airoha("TOZO-T10", &["TOZO-T10"], &[]),
    airoha("TOZO-T10S", &["TOZO-T10S"], &[]),
    airoha("TOZO-T20", &["TOZO-T20"], &[]),
    airoha("TOZO-T6", &["TOZO-T6"], &[]),
    airoha("TOZO-T6S", &["TOZO-T6S"], &[]),
];
