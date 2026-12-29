//! The QCY models with `JieLi`'s chips.
//!
//! derived-upstream: PairFree 67877f47, `data/qcy/devices.json`: the products that QCY's app gets from QCY's server, with the
//! rows of their control panels. Two products with one name have here what both have.
//!
//! Left out on purpose: the products with other chips (their battery is on a characteristic that our link does not carry), and
//! those of whose name some have another chip; LDAC and, where it is switched with LDAC, two devices (the earbuds restart); the
//! "sleep mode" that QCY's two apps read the opposite way; noise control of the T13 ANC models and the DT10, which goes with
//! gains; the gestures of the older models, and every equalizer curve.

use super::super::qcy::{
    ADAPTIVE, AGAINST_WIND, CANCELLING, OFF, PLAIN_CANCELLING, PLAIN_TRANSPARENCY, TRANSPARENCY,
};
use super::super::words::{Choice, Press, Side, What};
use super::super::{Offer, Protocol};
use super::{Body, Maker, Model, ONE_ZERO, Values, keys, plain, press};

/// The bytes of noise control are ours: the earbuds have three per mode (`super::super::qcy`).
static NOISE: &[Offer] = &[plain(
    What::Noise,
    &[
        (Choice::Off, OFF),
        (Choice::Transparency, TRANSPARENCY),
        (Choice::NoiseCancelling, CANCELLING),
        (Choice::Adaptive, ADAPTIVE),
        (Choice::Wind, AGAINST_WIND),
    ],
)];
static NOISE_PLAIN: &[Offer] = &[plain(
    What::Noise,
    &[
        (Choice::Off, OFF),
        (Choice::Transparency, PLAIN_TRANSPARENCY),
        (Choice::NoiseCancelling, PLAIN_CANCELLING),
    ],
)];
static NOISE_ADAPTIVE: &[Offer] = &[plain(
    What::Noise,
    &[(Choice::Off, OFF), (Choice::Adaptive, ADAPTIVE)],
)];
static WIND: &[Offer] = &[plain(What::WindNoise, ONE_ZERO)];
/// The chip maker's work mode: 1 is the usual one.
static GAME: &[Offer] = &[plain(What::GameMode, &[(Choice::On, 2), (Choice::Off, 1)])];
static GAME_NEW: &[Offer] = &[plain(What::GameMode, &[(Choice::On, 1), (Choice::Off, 2)])];
static GAME_NEW_0: &[Offer] = &[plain(What::GameMode, ONE_ZERO)];
static DYNAMIC: &[Offer] = &[plain(What::DynamicEq, ONE_ZERO)];
static TWO: &[Offer] = &[plain(What::TwoDevices, ONE_ZERO)];

#[rustfmt::skip]
static ACTIONS: Values = &[(Choice::Nothing, 0), (Choice::PlayPause, 1), (Choice::Previous, 2), (Choice::Next, 3), (Choice::Assistant, 4), (Choice::VolumeUp, 5), (Choice::VolumeDown, 6), (Choice::GameMode, 7), (Choice::NoiseControl, 11)];
static KEYS: &[Offer] = &taps(ACTIONS);
static KEYS_HOLD: &[Offer] = &keys(ACTIONS, ACTIONS);
#[rustfmt::skip]
static ACTIONS_NO_GAME: Values = &[(Choice::Nothing, 0), (Choice::PlayPause, 1), (Choice::Previous, 2), (Choice::Next, 3), (Choice::Assistant, 4), (Choice::VolumeUp, 5), (Choice::VolumeDown, 6), (Choice::NoiseControl, 11)];
static KEYS_HOLD_NO_GAME: &[Offer] = &keys(ACTIONS_NO_GAME, ACTIONS_NO_GAME);
#[rustfmt::skip]
static ACTIONS_NO_NOISE: Values = &[(Choice::Nothing, 0), (Choice::PlayPause, 1), (Choice::Previous, 2), (Choice::Next, 3), (Choice::Assistant, 4), (Choice::VolumeUp, 5), (Choice::VolumeDown, 6), (Choice::GameMode, 7)];
static KEYS_NO_NOISE: &[Offer] = &taps(ACTIONS_NO_NOISE);

const fn taps(values: Values) -> [Offer; 6] {
    [
        plain(What::Key(press(Side::Left, Press::Single)), values),
        plain(What::Key(press(Side::Right, Press::Single)), values),
        plain(What::Key(press(Side::Left, Press::Double)), values),
        plain(What::Key(press(Side::Right, Press::Double)), values),
        plain(What::Key(press(Side::Left, Press::Triple)), values),
        plain(What::Key(press(Side::Right, Press::Triple)), values),
    ]
}

const fn qcy(
    name: &'static str,
    names: &'static [&'static str],
    protocol: Protocol,
    body: Body,
    groups: &'static [&'static [Offer]],
) -> Model {
    Model {
        name,
        maker: Maker::Qcy,
        names,
        protocol,
        body,
        codes: &[],
        tried: &[],
        groups,
    }
}

/// The H3 and H3 Pro: people who have one change both on it with programs of their own
/// (`lucianothesilva/qcy-menubar` 645e6c1; `GMarzochi/QCY_H3_WIndowsEdition` 0f98016 noise control on the H3).
const fn owned(model: Model) -> Model {
    Model {
        tried: &[What::Noise, What::GameMode],
        ..model
    }
}

/// All of them, by the name that Bluetooth gives, which must match whole.
#[rustfmt::skip]
pub(super) static QCY: &[Model] = &[
    qcy("QCY AT02", &["QCY AT02", "QCY-AT02"], Protocol::Qcy, Body::Earbuds, &[]),
    qcy("QCY AilyBuds Clear", &["QCY AilyBuds Clear"], Protocol::Qcy, Body::Earbuds, &[GAME]),
    qcy("QCY AilyBuds E10", &["QCY AilyBuds E10"], Protocol::Qcy, Body::Earbuds, &[GAME]),
    qcy("QCY AilyBuds E20", &["QCY AilyBuds E20"], Protocol::Qcy, Body::Earbuds, &[NOISE_ADAPTIVE, WIND, GAME]),
    qcy("QCY AilyBuds Lite", &["QCY AilyBuds Lite"], Protocol::Qcy, Body::Earbuds, &[GAME]),
    qcy("QCY AilyPods", &["QCY AilyPods"], Protocol::Qcy, Body::Earbuds, &[GAME]),
    qcy("QCY Ailypods Neo", &["QCY Ailypods Neo"], Protocol::Qcy, Body::Earbuds, &[]),
    qcy("QCY Air", &["QCY Air"], Protocol::Qcy, Body::Earbuds, &[GAME]),
    qcy("QCY ArcBuds Lite", &["QCY ArcBuds Lite"], Protocol::Qcy, Body::Earbuds, &[GAME]),
    qcy("QCY Buds", &["QCY Buds"], Protocol::Qcy, Body::Earbuds, &[GAME]),
    qcy("QCY Buds ANC", &["QCY Buds ANC"], Protocol::QcyNew, Body::Earbuds, &[NOISE, GAME_NEW, KEYS, TWO]),
    qcy("QCY CT01 APP", &["QCY CT01 APP"], Protocol::Qcy, Body::Earbuds, &[GAME, TWO]),
    qcy("QCY Crossky C10", &["QCY Crossky C10"], Protocol::Qcy, Body::Earbuds, &[GAME, TWO]),
    qcy("QCY Crossky C50i", &["QCY Crossky C50i"], Protocol::QcyNew, Body::Earbuds, &[GAME_NEW_0, KEYS_NO_NOISE]),
    qcy("QCY Crossky GTR", &["QCY Crossky GTR"], Protocol::Qcy, Body::Earbuds, &[GAME]),
    qcy("QCY Crossky GTR2", &["QCY Crossky GTR2"], Protocol::Qcy, Body::Earbuds, &[GAME]),
    qcy("QCY DT08", &["QCY DT08"], Protocol::Qcy, Body::Earbuds, &[GAME]),
    qcy("QCY DT10", &["QCY DT10", "QCY-DT10"], Protocol::Qcy, Body::Earbuds, &[GAME]),
    qcy("QCY Era 7", &["QCY Era 7"], Protocol::Qcy, Body::Headphones, &[GAME]),
    qcy("QCY FairyBuds", &["QCY FairyBuds"], Protocol::Qcy, Body::Earbuds, &[GAME]),
    qcy("QCY H2", &["QCY H2", "QCY-H2"], Protocol::Qcy, Body::Headphones, &[GAME]),
    qcy("QCY H2 Pro", &["QCY H2 Pro", "QCY-H2 Pro"], Protocol::Qcy, Body::Headphones, &[GAME]),
    qcy("QCY H2APP PRO HEADSET", &["QCY H2APP PRO HEADSET"], Protocol::Qcy, Body::Headphones, &[GAME]),
    owned(qcy("QCY H3", &["QCY H3"], Protocol::Qcy, Body::Headphones, &[NOISE, GAME])),
    qcy("QCY H3 ANC HEADSET", &["QCY H3 ANC HEADSET"], Protocol::Qcy, Body::Headphones, &[NOISE, GAME]),
    qcy("QCY H3 Lite", &["QCY H3 Lite"], Protocol::Qcy, Body::Headphones, &[NOISE_PLAIN, GAME]),
    qcy("QCY H3 Lite ANC APP", &["QCY H3 Lite ANC APP"], Protocol::Qcy, Body::Headphones, &[NOISE_PLAIN, GAME]),
    qcy("QCY H3 PRO ANC", &["QCY H3 PRO ANC"], Protocol::Qcy, Body::Headphones, &[NOISE, GAME]),
    owned(qcy("QCY H3 Pro", &["QCY H3 Pro"], Protocol::Qcy, Body::Headphones, &[NOISE, GAME])),
    qcy("QCY H3S", &["QCY H3S"], Protocol::Qcy, Body::Headphones, &[NOISE]),
    qcy("QCY H3S EXTREME ANC", &["QCY H3S EXTREME ANC"], Protocol::Qcy, Body::Headphones, &[NOISE]),
    qcy("QCY HT12 MeloBuds N50", &["QCY HT12 MeloBuds N50"], Protocol::Qcy, Body::Earbuds, &[NOISE, GAME, TWO]),
    qcy("QCY HT16 MeloBuds", &["QCY HT16 MeloBuds"], Protocol::QcyNew, Body::Earbuds, &[NOISE, GAME_NEW, KEYS, TWO]),
    qcy("QCY HT20 MeloBuds NEO BT6", &["QCY HT20 MeloBuds NEO BT6"], Protocol::QcyNew, Body::Earbuds, &[NOISE, KEYS_HOLD_NO_GAME, TWO]),
    qcy("QCY M18", &["QCY M18", "QCY-M18"], Protocol::Qcy, Body::Earbuds, &[]),
    qcy("QCY MeloBuds N20", &["QCY MeloBuds N20"], Protocol::QcyNew, Body::Earbuds, &[NOISE, GAME_NEW, KEYS_HOLD, TWO]),
    qcy("QCY MeloBuds N20 Pro", &["QCY MeloBuds N20 Pro"], Protocol::QcyNew, Body::Earbuds, &[NOISE, KEYS_HOLD_NO_GAME]),
    qcy("QCY MeloBuds N30", &["QCY MeloBuds N30"], Protocol::QcyNew, Body::Earbuds, &[NOISE, GAME_NEW, KEYS, TWO]),
    qcy("QCY MeloBuds N50", &["QCY MeloBuds N50"], Protocol::Qcy, Body::Earbuds, &[NOISE, GAME, TWO]),
    qcy("QCY MeloBuds N65", &["QCY MeloBuds N65"], Protocol::QcyNew, Body::Earbuds, &[NOISE, DYNAMIC, KEYS_HOLD_NO_GAME]),
    qcy("QCY MeloBuds Neo", &["QCY MeloBuds Neo"], Protocol::Qcy, Body::Earbuds, &[GAME]),
    qcy("QCY T13 ANC", &["QCY T13 ANC", "QCY-T13 ANC"], Protocol::Qcy, Body::Earbuds, &[GAME]),
    qcy("QCY T13 ANC2", &["QCY T13 ANC2"], Protocol::Qcy, Body::Earbuds, &[GAME]),
    qcy("QCY T13 ANC2 APP", &["QCY T13 ANC2 APP"], Protocol::Qcy, Body::Earbuds, &[GAME]),
    qcy("QCY T13 PRO ANC BT6", &["QCY T13 PRO ANC BT6"], Protocol::QcyNew, Body::Earbuds, &[NOISE, KEYS_HOLD_NO_GAME, TWO]),
    qcy("QCY T13 Plus", &["QCY T13 Plus"], Protocol::QcyNew, Body::Earbuds, &[NOISE, GAME_NEW, KEYS_HOLD, TWO]),
    qcy("QCY T13X", &["QCY T13X"], Protocol::Qcy, Body::Earbuds, &[GAME]),
    qcy("QCY T13X APP", &["QCY T13X APP"], Protocol::Qcy, Body::Earbuds, &[GAME]),
    qcy("QCY T17", &["QCY T17", "QCY-T17"], Protocol::Qcy, Body::Earbuds, &[]),
    qcy("QCY T19", &["QCY T19", "QCY-T19"], Protocol::Qcy, Body::Earbuds, &[GAME]),
    qcy("QCY T1C Pro", &["QCY T1C Pro", "QCY-T1C Pro"], Protocol::Qcy, Body::Earbuds, &[]),
    qcy("QCY T29 APP", &["QCY T29 APP"], Protocol::Qcy, Body::Earbuds, &[GAME]),
    qcy("QCY T30 AIR", &["QCY T30 AIR"], Protocol::Qcy, Body::Earbuds, &[GAME]),
    qcy("QCY T31 MeloBuds Neo", &["QCY T31 MeloBuds Neo"], Protocol::Qcy, Body::Earbuds, &[GAME]),
    qcy("QCY T41 Motif", &["QCY T41 Motif"], Protocol::Qcy, Body::Earbuds, &[GAME]),
    qcy("QCY T43 Buds", &["QCY T43 Buds"], Protocol::Qcy, Body::Earbuds, &[GAME]),
    qcy("QCY TWS QT26", &["QCY TWS QT26"], Protocol::Qcy, Body::Earbuds, &[GAME]),
    qcy("QCY TWS QT27", &["QCY TWS QT27"], Protocol::Qcy, Body::Earbuds, &[GAME]),
    qcy("QCY TWS QT29", &["QCY TWS QT29"], Protocol::Qcy, Body::Earbuds, &[GAME]),
    qcy("QCY-T35 AilyBuds", &["QCY-T35 AilyBuds"], Protocol::Qcy, Body::Earbuds, &[GAME]),
    qcy("QCY-T37 ANC AilyBuds", &["QCY-T37 ANC AilyBuds"], Protocol::Qcy, Body::Earbuds, &[NOISE_ADAPTIVE, WIND, GAME]),
];
