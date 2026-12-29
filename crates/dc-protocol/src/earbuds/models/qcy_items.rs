//! The QCY models with other chips than `JieLi`'s.
//!
//! derived-upstream: PairFree 67877f47, `data/qcy/devices.json`: the products that QCY's app gets from QCY's server, with the
//! rows of their control panels. Products that share a Bluetooth name have here what each of them has.
//!
//! Left out on purpose: names that a product with `JieLi`'s chip has too, and one that is a pair of earbuds and a headset; LDAC,
//! and two devices where the panel says that LDAC ends it (the earbuds restart); the "sleep mode" that QCY's two apps read the opposite way;
//! the newer in-ear detection (`2C`), which carries actions; adaptive volume and balance; the gestures of the models with ZR's chips, which have
//! a table of their own; and every equalizer curve. The number 11 for noise control as a gesture is QCY's app's (`FUNID_`, Samakz777/qcy-pc
//! 90c67ed `docs/PROCESSO-QCY-PC.md` L34).

use super::super::qcy::{
    ADAPTIVE, AGAINST_WIND, CANCELLING, OFF, OTHER_TRANSPARENCY, TRANSPARENCY,
};
use super::super::words::{Choice, Press, Side, What};
use super::super::{Offer, Protocol};
use super::{Body, Maker, Model, ONE_ZERO, Values, first, keys, plain, press};

/// The bytes of noise control are ours; what the earbuds have is in `super::super::qcy`.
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
static NOISE_H4: &[Offer] = &[plain(
    What::Noise,
    &[
        (Choice::Off, OFF),
        (Choice::Transparency, OTHER_TRANSPARENCY),
        (Choice::NoiseCancelling, CANCELLING),
        (Choice::Wind, AGAINST_WIND),
    ],
)];
static NOISE_OLD_WIND: &[Offer] = &[plain(
    What::Noise,
    &[
        (Choice::Off, OFF),
        (Choice::Transparency, TRANSPARENCY),
        (Choice::NoiseCancelling, CANCELLING),
        (Choice::Wind, AGAINST_WIND),
    ],
)];
static NOISE_OLD: &[Offer] = &[plain(
    What::Noise,
    &[
        (Choice::Off, OFF),
        (Choice::Transparency, TRANSPARENCY),
        (Choice::NoiseCancelling, CANCELLING),
    ],
)];
static NOISE_ADAPTIVE: &[Offer] = &[plain(
    What::Noise,
    &[(Choice::Off, OFF), (Choice::Adaptive, ADAPTIVE)],
)];
static NOISE_ADAPTIVE_BOTH: &[Offer] = &[plain(
    What::Noise,
    &[
        (Choice::Off, OFF),
        (Choice::Transparency, TRANSPARENCY),
        (Choice::Adaptive, ADAPTIVE),
    ],
)];
static NOISE_TRANSPARENT: &[Offer] = &[plain(
    What::Noise,
    &[(Choice::Off, OFF), (Choice::Transparency, TRANSPARENCY)],
)];
const ONE_TWO: Values = &[(Choice::On, 1), (Choice::Off, 2)];
static WIND: &[Offer] = &[plain(What::WindNoise, ONE_ZERO)];
static GAME: &[Offer] = &[plain(What::GameMode, ONE_TWO)];
static DYNAMIC: &[Offer] = &[plain(What::DynamicEq, ONE_ZERO)];
static SPATIAL: &[Offer] = &[plain(What::SpatialAudio, ONE_ZERO)];
static IN_EAR: &[Offer] = &[plain(What::InEar, ONE_TWO)];
static TWO: &[Offer] = &[plain(What::TwoDevices, ONE_TWO)];

#[rustfmt::skip]
static ACTIONS: Values = &[(Choice::Nothing, 0), (Choice::PlayPause, 1), (Choice::Previous, 2), (Choice::Next, 3), (Choice::Assistant, 4), (Choice::VolumeUp, 5), (Choice::VolumeDown, 6), (Choice::GameMode, 7), (Choice::NoiseControl, 11)];
#[rustfmt::skip]
static ACTIONS_NO_GAME: Values = &[(Choice::Nothing, 0), (Choice::PlayPause, 1), (Choice::Previous, 2), (Choice::Next, 3), (Choice::Assistant, 4), (Choice::VolumeUp, 5), (Choice::VolumeDown, 6), (Choice::NoiseControl, 11)];
#[rustfmt::skip]
static ACTIONS_NO_NOISE: Values = &[(Choice::Nothing, 0), (Choice::PlayPause, 1), (Choice::Previous, 2), (Choice::Next, 3), (Choice::Assistant, 4), (Choice::VolumeUp, 5), (Choice::VolumeDown, 6), (Choice::GameMode, 7)];
#[rustfmt::skip]
static ACTIONS_NO_NOTHING_NO_GAME_NO_NOISE: Values = &[(Choice::PlayPause, 1), (Choice::Previous, 2), (Choice::Next, 3), (Choice::Assistant, 4), (Choice::VolumeUp, 5), (Choice::VolumeDown, 6)];
#[rustfmt::skip]
static ACTIONS_NO_NOTHING_NO_NOISE: Values = &[(Choice::PlayPause, 1), (Choice::Previous, 2), (Choice::Next, 3), (Choice::Assistant, 4), (Choice::VolumeUp, 5), (Choice::VolumeDown, 6), (Choice::GameMode, 7)];
static KEYS_HOLD: &[Offer] = &keys(ACTIONS, ACTIONS);
static KEYS_ONE_TWO_NO_NOTHING_NO_GAME_NO_NOISE: &[Offer] =
    &to_two(ACTIONS_NO_NOTHING_NO_GAME_NO_NOISE);
static KEYS_THREE: &[Offer] = &taps(ACTIONS);
static KEYS_THREE_NO_GAME: &[Offer] = &taps(ACTIONS_NO_GAME);
static KEYS_THREE_NO_NOISE: &[Offer] = &taps(ACTIONS_NO_NOISE);
static KEYS_THREE_NO_NOTHING_NO_GAME_NO_NOISE: &[Offer] =
    &taps(ACTIONS_NO_NOTHING_NO_GAME_NO_NOISE);
static KEYS_TWO_THREE_NO_NOTHING_NO_GAME_NO_NOISE: &[Offer] =
    &from_two(ACTIONS_NO_NOTHING_NO_GAME_NO_NOISE);
static KEYS_TWO_THREE_NO_NOTHING_NO_NOISE: &[Offer] = &from_two(ACTIONS_NO_NOTHING_NO_NOISE);

const fn to_two(values: Values) -> [Offer; 4] {
    let [left, right, left_two, right_two, _, _] = taps(values);
    [left, right, left_two, right_two]
}

const fn from_two(values: Values) -> [Offer; 4] {
    let [_, _, left_two, right_two, left_three, right_three] = taps(values);
    [left_two, right_two, left_three, right_three]
}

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

const fn items(
    names: &'static [&'static str],
    protocol: Protocol,
    body: Body,
    groups: &'static [&'static [Offer]],
) -> Model {
    Model {
        name: first(names),
        maker: Maker::Qcy,
        names,
        protocol,
        body,
        codes: &[],
        tried: &[],
        groups,
    }
}

/// Changed on a real HT05 (`Samakz777/qcy-pc` 90c67ed `docs/PROCESSO-QCY-PC.md` section 7, each read back): noise control,
/// game mode and gestures.
const fn ht05(model: Model) -> Model {
    Model {
        tried: &[What::Noise, What::GameMode, super::super::commands::KEY],
        ..model
    }
}

/// Noise control changed on a real N70 (`GiorgioRafael/OpenQCY-Desktop` ee7e849 `docs/protocol-research.md` L74-L86; `hamidriaz1998/qcy`
/// bf2ffa8).
const fn n70(model: Model) -> Model {
    Model {
        tried: &[What::Noise],
        ..model
    }
}

/// All of them, by the name that Bluetooth gives, which must match whole.
#[rustfmt::skip]
pub(super) static QCY_ITEMS: &[Model] = &[
    items(&["QCY AilyBuds E50"], Protocol::QcyItems, Body::Earbuds, &[NOISE_ADAPTIVE_BOTH, WIND, GAME, SPATIAL, KEYS_HOLD, TWO]),
    items(&["QCY AilyBuds Pro"], Protocol::QcyItems, Body::Earbuds, &[NOISE_ADAPTIVE, WIND, GAME, KEYS_THREE_NO_NOISE]),
    items(&["QCY AilyBuds Pro+"], Protocol::QcyItems, Body::Earbuds, &[NOISE_ADAPTIVE, WIND, GAME, KEYS_THREE_NO_NOISE]),
    items(&["QCY AilyPodsBuds Lite"], Protocol::QcyItems, Body::Earbuds, &[]),
    items(&["QCY ArcBuds"], Protocol::QcyItemsOld, Body::Earbuds, &[NOISE_OLD_WIND, GAME, KEYS_THREE]),
    items(&["QCY BARAM"], Protocol::QcyItems, Body::Headphones, &[GAME, TWO]),
    items(&["QCY C1", "QCY-C1"], Protocol::QcyItems, Body::Headphones, &[GAME]),
    items(&["QCY C1 CANAL"], Protocol::QcyItems, Body::Headphones, &[GAME]),
    items(&["QCY C1 OPEN"], Protocol::QcyItems, Body::Headphones, &[GAME]),
    items(&["QCY C2", "QCY-C2"], Protocol::QcyItems, Body::Headphones, &[GAME]),
    items(&["QCY CT03"], Protocol::QcyItems, Body::Earbuds, &[]),
    items(&["QCY CT06 BlueTooth 6.0"], Protocol::QcyItems, Body::Earbuds, &[GAME, DYNAMIC, KEYS_THREE_NO_NOISE, TWO]),
    items(&["QCY Crossky C30"], Protocol::QcyItems, Body::Earbuds, &[GAME, SPATIAL, KEYS_THREE_NO_NOISE]),
    items(&["QCY Crossky C30S"], Protocol::QcyItems, Body::Earbuds, &[GAME, SPATIAL, KEYS_THREE_NO_NOISE]),
    items(&["QCY Crossky C50"], Protocol::QcyItems, Body::Earbuds, &[GAME, DYNAMIC, KEYS_THREE_NO_NOISE, TWO]),
    items(&["QCY Crossky C50S"], Protocol::QcyItems, Body::Earbuds, &[GAME, DYNAMIC, KEYS_THREE_NO_NOISE]),
    items(&["QCY Crossky Link"], Protocol::QcyItems, Body::Headphones, &[GAME]),
    items(&["QCY Crossky R50"], Protocol::QcyItems, Body::Earbuds, &[GAME, KEYS_THREE_NO_NOISE, TWO]),
    items(&["QCY Crossky R70"], Protocol::QcyItems, Body::Earbuds, &[GAME, KEYS_THREE_NO_NOISE]),
    items(&["QCY DT06", "QCY-DT06"], Protocol::QcyItems, Body::Earbuds, &[GAME, KEYS_THREE_NO_NOISE]),
    items(&["QCY Era 5"], Protocol::QcyItems, Body::Headphones, &[NOISE_TRANSPARENT, GAME, SPATIAL, TWO]),
    items(&["QCY G1", "QCY-G1"], Protocol::QcyItems, Body::Earbuds, &[GAME, KEYS_THREE_NO_NOISE]),
    items(&["QCY H2S Lite"], Protocol::QcyItems, Body::Headphones, &[GAME, TWO]),
    items(&["QCY H4"], Protocol::QcyItems, Body::Headphones, &[NOISE_H4, GAME]),
    items(&["QCY H4 ANC HEADSET"], Protocol::QcyItems, Body::Headphones, &[NOISE_H4, GAME]),
    items(&["QCY HEROAD GT2"], Protocol::QcyItems, Body::Headphones, &[]),
    items(&["QCY HT01", "QCY-HT01"], Protocol::QcyItems, Body::Earbuds, &[GAME, IN_EAR, KEYS_THREE]),
    items(&["QCY HT01C", "QCY-HT01C"], Protocol::QcyItems, Body::Earbuds, &[GAME, IN_EAR, KEYS_THREE]),
    items(&["QCY HT02", "QCY-HT02"], Protocol::QcyItems, Body::Earbuds, &[KEYS_THREE_NO_GAME]),
    items(&["QCY HT03", "QCY-HT03"], Protocol::QcyItems, Body::Earbuds, &[GAME, KEYS_THREE]),
    items(&["QCY HT03S", "QCY-HT03S"], Protocol::QcyItems, Body::Earbuds, &[GAME, KEYS_THREE]),
    items(&["QCY HT07 ANC APP"], Protocol::QcyItemsOld, Body::Earbuds, &[NOISE_OLD_WIND, GAME, KEYS_THREE]),
    items(&["QCY HT08"], Protocol::QcyItems, Body::Earbuds, &[NOISE, GAME, IN_EAR, KEYS_THREE, TWO]),
    items(&["QCY HT08 MeloBuds Pro Plus"], Protocol::QcyItems, Body::Earbuds, &[NOISE, GAME, KEYS_THREE]),
    items(&["QCY HT10 Hires ANC APP"], Protocol::QcyItems, Body::Earbuds, &[NOISE_ADAPTIVE, WIND, GAME, KEYS_THREE_NO_NOISE]),
    items(&["QCY HT10ANC APP"], Protocol::QcyItems, Body::Earbuds, &[NOISE_ADAPTIVE, WIND, GAME, KEYS_THREE_NO_NOISE]),
    items(&["QCY HT19 MeloBuds DUAL BT6"], Protocol::QcyItems, Body::Earbuds, &[NOISE, WIND, GAME, KEYS_HOLD, TWO]),
    items(&["QCY HT27"], Protocol::QcyItems, Body::Earbuds, &[]),
    items(&["QCY Heroad V200"], Protocol::QcyItems, Body::Headphones, &[]),
    items(&["QCY Heroad VT200"], Protocol::QcyItems, Body::Headphones, &[]),
    items(&["QCY M10", "QCY-M10"], Protocol::QcyItems, Body::Earbuds, &[]),
    items(&["QCY MeloBuds HT18 Lite"], Protocol::QcyItems, Body::Earbuds, &[NOISE, WIND, GAME, KEYS_HOLD, TWO]),
    items(&["QCY MeloBuds N60"], Protocol::QcyItems, Body::Earbuds, &[NOISE, WIND, GAME, KEYS_HOLD, TWO]),
    n70(items(&["QCY MeloBuds N70"], Protocol::QcyItems, Body::Earbuds, &[NOISE, WIND, GAME, KEYS_HOLD, TWO])),
    items(&["QCY MeloBuds N70i"], Protocol::QcyItems, Body::Earbuds, &[NOISE, WIND, GAME, KEYS_HOLD, TWO]),
    items(&["QCY MeloBuds Pro"], Protocol::QcyItems, Body::Earbuds, &[NOISE, GAME, KEYS_THREE]),
    ht05(items(&["QCY Melobuds ANC"], Protocol::QcyItemsOld, Body::Earbuds, &[NOISE_OLD, GAME, KEYS_THREE])),
    items(&["QCY QT10", "QCY-QT10"], Protocol::QcyItems, Body::Earbuds, &[KEYS_TWO_THREE_NO_NOTHING_NO_GAME_NO_NOISE]),
    items(&["QCY QT10 Pro"], Protocol::QcyItems, Body::Earbuds, &[GAME, KEYS_TWO_THREE_NO_NOTHING_NO_NOISE]),
    items(&["QCY QT10S", "QCY-QT10S"], Protocol::QcyItems, Body::Earbuds, &[KEYS_THREE_NO_NOTHING_NO_GAME_NO_NOISE]),
    items(&["QCY QT11", "QCY-QT11"], Protocol::QcyItems, Body::Earbuds, &[GAME, KEYS_TWO_THREE_NO_NOTHING_NO_NOISE]),
    items(&["QCY QT12S", "QCY-QT12S"], Protocol::QcyItems, Body::Earbuds, &[]),
    items(&["QCY QT16", "QCY-QT16"], Protocol::QcyItems, Body::Earbuds, &[GAME, KEYS_TWO_THREE_NO_NOTHING_NO_NOISE]),
    items(&["QCY RACE"], Protocol::QcyItems, Body::Earbuds, &[GAME, KEYS_THREE_NO_NOISE, TWO]),
    items(&["QCY T11S", "QCY-QT11S"], Protocol::QcyItems, Body::Earbuds, &[GAME, IN_EAR, KEYS_THREE_NO_NOISE]),
    items(&["QCY T17S", "QCY-T17S"], Protocol::QcyItems, Body::Earbuds, &[GAME, KEYS_THREE_NO_NOISE]),
    items(&["QCY T18", "QCY-T18"], Protocol::QcyItems, Body::Earbuds, &[]),
    items(&["QCY T1S", "QCY-T1S"], Protocol::QcyItems, Body::Earbuds, &[]),
    items(&["QCY T1X", "QCY-T1X"], Protocol::QcyItems, Body::Earbuds, &[KEYS_ONE_TWO_NO_NOTHING_NO_GAME_NO_NOISE]),
    items(&["QCY T3", "QCY-T3"], Protocol::QcyItems, Body::Earbuds, &[KEYS_TWO_THREE_NO_NOTHING_NO_NOISE]),
    items(&["QCY T33 APP"], Protocol::QcyItems, Body::Earbuds, &[GAME, SPATIAL, KEYS_THREE_NO_NOISE]),
    items(&["QCY T4", "QCY-T4"], Protocol::QcyItems, Body::Earbuds, &[]),
    items(&["QCY T4S", "QCY-T4S"], Protocol::QcyItems, Body::Earbuds, &[KEYS_ONE_TWO_NO_NOTHING_NO_GAME_NO_NOISE]),
    items(&["QCY T5 Pro", "QCY-T5 Pro"], Protocol::QcyItems, Body::Earbuds, &[KEYS_TWO_THREE_NO_NOTHING_NO_NOISE]),
    items(&["QCY T5S", "QCY-T5S"], Protocol::QcyItems, Body::Earbuds, &[KEYS_TWO_THREE_NO_NOTHING_NO_NOISE]),
    items(&["QCY T6", "QCY-T6"], Protocol::QcyItems, Body::Earbuds, &[]),
    items(&["QCY T7S", "QCY-T7S"], Protocol::QcyItems, Body::Earbuds, &[KEYS_TWO_THREE_NO_NOTHING_NO_NOISE]),
    items(&["QCY T9", "QCY-T9"], Protocol::QcyItems, Body::Earbuds, &[]),
    items(&["QCY T9S", "QCY-T9S"], Protocol::QcyItems, Body::Earbuds, &[KEYS_THREE_NO_NOTHING_NO_GAME_NO_NOISE]),
    ht05(items(&["QCY TWS HT05"], Protocol::QcyItemsOld, Body::Earbuds, &[NOISE_OLD, GAME, KEYS_THREE])),
    items(&["QCY TWS HT07"], Protocol::QcyItems, Body::Earbuds, &[GAME, KEYS_THREE_NO_NOISE]),
    items(&["QCY-T22APP"], Protocol::QcyItems, Body::Headphones, &[GAME]),
];
