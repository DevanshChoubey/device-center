//! The `EarFun` models.
//!
//! derived-upstream: PairFree 67877f47, `data/earfun/devices.json` and the values in `data/earfun/commands.json`, which name
//! the class of `EarFun`'s app that each is from (`DeviceType`, `HeadsetConfig`, `KeyOperateEnum` and the parsers).
//!
//! Left out on purpose: the actions "power off" and "privacy mode", the buttons of the headphones and the gestures during
//! calls (not built), the pausing and answering bits of the Air Pro 4+ and 5, and the models with other chips.
//! The two noise cancelling modes of the Tune Pro and Wave Pro 2 are named level 1 and 2 here.

use super::super::words::{Choice, What};
use super::super::{Offer, Protocol};
use super::{Body, Maker, Model, ONE_ZERO, TWO_ONE, Values, ZERO_ONE, keys, plain};

const DROPS: &str = "Only shown: on this model a change restarts the earbuds or also changes the sound quality. Change \
                     it in the maker's app.";
const WHOLE: &str = "Only shown: this model takes all gestures at once, with those for calls. Change them in the maker's app.";

const fn shown(what: What, values: Values) -> Offer {
    Offer {
        only_shown: Some(DROPS),
        ..plain(what, values)
    }
}

const fn shown_keys(offers: [Offer; 8]) -> [Offer; 8] {
    let [a, b, c, d, e, f, g, h] = offers;
    const fn only(offer: Offer) -> Offer {
        Offer {
            only_shown: Some(WHOLE),
            ..offer
        }
    }
    [
        only(a),
        only(b),
        only(c),
        only(d),
        only(e),
        only(f),
        only(g),
        only(h),
    ]
}

/// One tap, two taps, and three taps or holding, each with a list of its own.
const fn three_lists(one: Values, two: Values, long: Values) -> [Offer; 8] {
    let [a, b, _, _, e, f, g, h] = keys(one, long);
    let [_, _, c, d, ..] = keys(two, long);
    [a, b, c, d, e, f, g, h]
}

const fn own(
    names: &'static [&'static str],
    protocol: Protocol,
    body: Body,
    groups: &'static [&'static [Offer]],
) -> Model {
    Model {
        name: names[0],
        maker: Maker::Earfun,
        names,
        protocol,
        body,
        codes: &[],
        tried: &[],
        groups,
    }
}

#[rustfmt::skip]
static NOISE_1: Values = &[(Choice::Off, 0), (Choice::NoiseCancelling, 1), (Choice::Transparency, 2)];
#[rustfmt::skip]
static CANCELLING_1: Values = &[(Choice::Standard, 0), (Choice::Wind, 1)];
#[rustfmt::skip]
static AMBIENT_1: Values = &[(Choice::Standard, 0), (Choice::Full, 1)];
#[rustfmt::skip]
static MICROPHONE_1: Values = &[(Choice::Automatic, 0), (Choice::Left, 1), (Choice::Right, 2)];
#[rustfmt::skip]
static ACTIONS_1: Values = &[(Choice::Nothing, 16), (Choice::PlayPause, 1), (Choice::Next, 5), (Choice::Previous, 4), (Choice::VolumeUp, 2), (Choice::VolumeDown, 3), (Choice::Assistant, 6), (Choice::NoiseControl, 8)];
#[rustfmt::skip]
static ACTIONS_2: Values = &[(Choice::Nothing, 16), (Choice::PlayPause, 1), (Choice::Next, 5), (Choice::Previous, 4), (Choice::VolumeUp, 2), (Choice::VolumeDown, 3), (Choice::Assistant, 6), (Choice::NoiseSwitch, 9), (Choice::GameMode, 7)];
#[rustfmt::skip]
static CANCELLING_2: Values = &[(Choice::Standard, 2), (Choice::Balanced, 3), (Choice::Adaptive, 4), (Choice::EarAdaptive, 0), (Choice::Wind, 1)];
#[rustfmt::skip]
static AUTO_OFF_1: Values = &[(Choice::Minutes(5), 1), (Choice::Minutes(10), 2), (Choice::Minutes(30), 3), (Choice::Minutes(60), 4), (Choice::Minutes(120), 5), (Choice::Never, 255)];
#[rustfmt::skip]
static CANCELLING_3: Values = &[(Choice::EarAdaptive, 0), (Choice::Adaptive, 4), (Choice::Level(4), 2), (Choice::Level(3), 3), (Choice::Level(2), 5), (Choice::Level(1), 6), (Choice::Wind, 1)];
#[rustfmt::skip]
static ACTIONS_3: Values = &[(Choice::Nothing, 16), (Choice::PlayPause, 1), (Choice::Next, 5), (Choice::Previous, 4), (Choice::VolumeUp, 2), (Choice::VolumeDown, 3), (Choice::Assistant, 6), (Choice::NoiseSwitch, 9), (Choice::GameMode, 7), (Choice::Redial, 13)];
#[rustfmt::skip]
static ACTIONS_4: Values = &[(Choice::Nothing, 16), (Choice::PlayPause, 1), (Choice::Next, 5), (Choice::Previous, 4), (Choice::VolumeUp, 2), (Choice::VolumeDown, 3), (Choice::Assistant, 6), (Choice::NoiseControl, 8), (Choice::GameMode, 7)];
#[rustfmt::skip]
static ACTIONS_5: Values = &[(Choice::Nothing, 16), (Choice::Next, 5), (Choice::Previous, 4), (Choice::VolumeUp, 2), (Choice::VolumeDown, 3)];
#[rustfmt::skip]
static ACTIONS_6: Values = &[(Choice::PlayPause, 1), (Choice::Next, 5), (Choice::Previous, 4), (Choice::Assistant, 6)];
#[rustfmt::skip]
static ACTIONS_7: Values = &[(Choice::Nothing, 16), (Choice::PlayPause, 1), (Choice::Next, 5), (Choice::Previous, 4), (Choice::Assistant, 6), (Choice::GameMode, 7)];
#[rustfmt::skip]
static CANCELLING_4: Values = &[(Choice::EarAdaptive, 6), (Choice::Adaptive, 0), (Choice::Level(4), 2), (Choice::Level(3), 3), (Choice::Level(2), 4), (Choice::Level(1), 5), (Choice::Wind, 1)];
#[rustfmt::skip]
static AUTO_OFF_2: Values = &[(Choice::Minutes(30), 3), (Choice::Minutes(60), 4), (Choice::Minutes(90), 2), (Choice::Minutes(120), 5), (Choice::Never, 255)];
#[rustfmt::skip]
static NOISE_2: Values = &[(Choice::Off, 1), (Choice::NoiseCancelling, 4), (Choice::Adaptive, 5), (Choice::Wind, 3), (Choice::Transparency, 2)];
#[rustfmt::skip]
static AUTO_OFF_3: Values = &[(Choice::Minutes(5), 1), (Choice::Minutes(10), 2), (Choice::Minutes(30), 3), (Choice::Minutes(60), 4), (Choice::Minutes(90), 5), (Choice::Minutes(120), 6), (Choice::Never, 255)];
#[rustfmt::skip]
static ACTIONS_8: Values = &[(Choice::Nothing, 0), (Choice::PlayPause, 1), (Choice::Next, 5), (Choice::Previous, 4), (Choice::VolumeUp, 2), (Choice::VolumeDown, 3), (Choice::Assistant, 6)];
#[rustfmt::skip]
static ACTIONS_9: Values = &[(Choice::Nothing, 0), (Choice::PlayPause, 1), (Choice::Next, 5), (Choice::Previous, 4), (Choice::VolumeUp, 2), (Choice::VolumeDown, 3), (Choice::Assistant, 6), (Choice::NoiseSwitch, 9), (Choice::GameMode, 7), (Choice::Redial, 11)];
#[rustfmt::skip]
static ACTIONS_10: Values = &[(Choice::Nothing, 0), (Choice::PlayPause, 1), (Choice::Next, 5), (Choice::Previous, 4), (Choice::VolumeUp, 2), (Choice::VolumeDown, 3), (Choice::Assistant, 6), (Choice::GameMode, 7), (Choice::Redial, 11)];
#[rustfmt::skip]
static AUTO_OFF_4: Values = &[(Choice::Minutes(5), 1), (Choice::Minutes(10), 2), (Choice::Minutes(30), 3), (Choice::Minutes(60), 4), (Choice::Minutes(120), 6), (Choice::Never, 255)];
#[rustfmt::skip]
static NOISE_3: Values = &[(Choice::Off, 1), (Choice::NoiseCancelling, 3), (Choice::Transparency, 2)];
#[rustfmt::skip]
static CANCELLING_5: Values = &[(Choice::Standard, 1), (Choice::Balanced, 2), (Choice::Adaptive, 4), (Choice::Wind, 3)];
#[rustfmt::skip]
static AMBIENT_2: Values = &[(Choice::Standard, 1), (Choice::Natural, 2)];
#[rustfmt::skip]
static ACTIONS_11: Values = &[(Choice::Nothing, 0), (Choice::PlayPause, 1), (Choice::Next, 5), (Choice::Previous, 4), (Choice::VolumeUp, 2), (Choice::VolumeDown, 3), (Choice::Assistant, 6), (Choice::NoiseSwitch, 9), (Choice::GameMode, 7), (Choice::SpatialAudio, 12), (Choice::Redial, 11)];
#[rustfmt::skip]
static NOISE_4: Values = &[(Choice::Off, 1), (Choice::NoiseCancelling, 4), (Choice::Wind, 3), (Choice::Transparency, 2)];
#[rustfmt::skip]
static NOISE_5: Values = &[(Choice::Off, 1), (Choice::Level(1), 5), (Choice::Level(2), 4), (Choice::Wind, 3), (Choice::Transparency, 2)];

static FREE_PRO_3: &[Offer] = &[
    plain(What::Noise, NOISE_1),
    plain(What::Cancelling, CANCELLING_1),
    plain(What::Ambient, AMBIENT_1),
    plain(What::GameMode, ONE_ZERO),
    plain(What::TwoDevices, ONE_ZERO),
    plain(What::Microphone, MICROPHONE_1),
];
static FREE_PRO_3_KEYS: &[Offer] = &keys(ACTIONS_1, ACTIONS_2);
static AIR_PRO_3: &[Offer] = &[
    plain(What::Noise, NOISE_1),
    plain(What::Cancelling, CANCELLING_1),
    plain(What::GameMode, ONE_ZERO),
    plain(What::TwoDevices, ONE_ZERO),
    plain(What::Microphone, MICROPHONE_1),
];
static AIR_PRO_3_KEYS: &[Offer] = &keys(ACTIONS_1, ACTIONS_2);
static AIR_PRO_4: &[Offer] = &[
    plain(What::Noise, NOISE_1),
    plain(What::Cancelling, CANCELLING_2),
    plain(What::Ambient, AMBIENT_1),
    plain(What::GameMode, ONE_ZERO),
    shown(What::TwoDevices, ONE_ZERO),
    plain(What::InEar, ZERO_ONE),
    plain(What::Microphone, MICROPHONE_1),
    plain(What::AutoOff, AUTO_OFF_1),
];
static AIR_PRO_4_KEYS: &[Offer] = &keys(ACTIONS_1, ACTIONS_2);
static AIR_PRO_4_PLUS: &[Offer] = &[
    plain(What::Noise, NOISE_1),
    plain(What::Cancelling, CANCELLING_3),
    plain(What::Ambient, AMBIENT_1),
    plain(What::GameMode, ONE_ZERO),
    shown(What::TwoDevices, ONE_ZERO),
    plain(What::Microphone, MICROPHONE_1),
    plain(What::AutoOff, AUTO_OFF_1),
];
static AIR_PRO_4_PLUS_KEYS: &[Offer] = &keys(ACTIONS_1, ACTIONS_3);
static AIR_PRO_5: &[Offer] = &[
    plain(What::Noise, NOISE_1),
    plain(What::Cancelling, CANCELLING_3),
    plain(What::Ambient, AMBIENT_1),
    plain(What::GameMode, ONE_ZERO),
    shown(What::TwoDevices, ONE_ZERO),
    plain(What::Microphone, MICROPHONE_1),
    plain(What::AutoOff, AUTO_OFF_1),
];
static AIR_PRO_5_KEYS: &[Offer] = &keys(ACTIONS_1, ACTIONS_3);
static AIR_S: &[Offer] = &[plain(What::Noise, NOISE_1), plain(What::GameMode, ONE_ZERO)];
static AIR_S_KEYS: &[Offer] = &keys(ACTIONS_4, ACTIONS_4);
static FREE_2S: &[Offer] = &[plain(What::GameMode, ONE_ZERO)];
static FREE_2S_KEYS: &[Offer] = &three_lists(ACTIONS_5, ACTIONS_6, ACTIONS_7);
static WAVE_PRO_X: &[Offer] = &[
    plain(What::Noise, NOISE_1),
    plain(What::Cancelling, CANCELLING_4),
    plain(What::Ambient, AMBIENT_1),
    plain(What::GameMode, ONE_ZERO),
    shown(What::TwoDevices, ONE_ZERO),
    plain(What::AutoOff, AUTO_OFF_2),
];
static AIR_2_NC: &[Offer] = &[
    plain(What::Noise, NOISE_2),
    plain(What::GameMode, TWO_ONE),
    plain(What::SpatialAudio, TWO_ONE),
    shown(What::TwoDevices, TWO_ONE),
    plain(What::AutoOff, AUTO_OFF_3),
];
static AIR_2_NC_KEYS: &[Offer] = &keys(ACTIONS_8, ACTIONS_9);
static AIR_LIFE: &[Offer] = &[
    plain(What::GameMode, TWO_ONE),
    plain(What::AutoOff, AUTO_OFF_3),
];
static AIR_LIFE_KEYS: &[Offer] = &keys(ACTIONS_8, ACTIONS_10);
static OPENJUMP: &[Offer] = &[
    plain(What::GameMode, TWO_ONE),
    plain(What::SpatialAudio, TWO_ONE),
    shown(What::TwoDevices, TWO_ONE),
    plain(What::AutoOff, AUTO_OFF_3),
];
static OPENJUMP_KEYS: &[Offer] = &keys(ACTIONS_8, ACTIONS_10);
static CLIP: &[Offer] = &[
    plain(What::GameMode, TWO_ONE),
    plain(What::Bass, TWO_ONE),
    shown(What::TwoDevices, TWO_ONE),
    plain(What::AutoOff, AUTO_OFF_4),
];
static CLIP_KEYS: &[Offer] = &keys(ACTIONS_8, ACTIONS_10);
static CLIP_2: &[Offer] = &[
    plain(What::GameMode, TWO_ONE),
    plain(What::Bass, TWO_ONE),
    shown(What::TwoDevices, TWO_ONE),
    plain(What::AutoOff, AUTO_OFF_4),
];
static CLIP_2_KEYS: &[Offer] = &shown_keys(keys(ACTIONS_8, ACTIONS_10));
static AIR_PRO_4I: &[Offer] = &[
    plain(What::Noise, NOISE_3),
    plain(What::Cancelling, CANCELLING_5),
    plain(What::Ambient, AMBIENT_2),
    plain(What::GameMode, TWO_ONE),
    shown(What::TwoDevices, TWO_ONE),
    plain(What::AutoOff, AUTO_OFF_4),
];
static AIR_PRO_4I_KEYS: &[Offer] = &keys(ACTIONS_8, ACTIONS_11);
static WAVE_LIFE: &[Offer] = &[
    plain(What::Noise, NOISE_4),
    plain(What::GameMode, TWO_ONE),
    plain(What::TwoDevices, TWO_ONE),
    plain(What::AutoOff, AUTO_OFF_4),
];
static TUNE_PRO: &[Offer] = &[
    plain(What::Noise, NOISE_5),
    plain(What::GameMode, TWO_ONE),
    plain(What::SpatialAudio, TWO_ONE),
    plain(What::TwoDevices, TWO_ONE),
    plain(What::AutoOff, AUTO_OFF_4),
];
static WAVE_PRO_2: &[Offer] = &[
    plain(What::Noise, NOISE_5),
    plain(What::GameMode, TWO_ONE),
    plain(What::SpatialAudio, TWO_ONE),
    plain(What::TwoDevices, TWO_ONE),
    plain(What::AutoOff, AUTO_OFF_4),
];

/// All of them, by the name that Bluetooth gives, which must match whole.
#[rustfmt::skip]
pub(super) static EARFUN: &[Model] = &[
    own(&["EarFun Free Pro 3"], Protocol::EarfunGaia, Body::Earbuds, &[FREE_PRO_3, FREE_PRO_3_KEYS]),
    own(&["EarFun Air Pro 3"], Protocol::EarfunGaia, Body::Earbuds, &[AIR_PRO_3, AIR_PRO_3_KEYS]),
    own(&["EarFun Air Pro 4"], Protocol::EarfunGaia, Body::Earbuds, &[AIR_PRO_4, AIR_PRO_4_KEYS]),
    own(&["EarFun Air Pro 4+", "EarFun Air Pro 4+AI"], Protocol::EarfunGaia, Body::Earbuds, &[AIR_PRO_4_PLUS, AIR_PRO_4_PLUS_KEYS]),
    own(&["EarFun Air Pro 5"], Protocol::EarfunGaia, Body::Earbuds, &[AIR_PRO_5, AIR_PRO_5_KEYS]),
    own(&["EarFun Air S"], Protocol::EarfunGaia, Body::EarbudsOnly, &[AIR_S, AIR_S_KEYS]),
    own(&["EarFun Free 2S"], Protocol::EarfunGaia, Body::EarbudsOnly, &[FREE_2S, FREE_2S_KEYS]),
    own(&["EarFun Wave Pro X"], Protocol::EarfunGaia, Body::Headphones, &[WAVE_PRO_X]),
    own(&["EarFun Air 2 NC"], Protocol::Earfun, Body::Earbuds, &[AIR_2_NC, AIR_2_NC_KEYS]),
    own(&["EarFun Air Life"], Protocol::Earfun, Body::EarbudsOnly, &[AIR_LIFE, AIR_LIFE_KEYS]),
    own(&["EarFun OpenJump"], Protocol::Earfun, Body::Earbuds, &[OPENJUMP, OPENJUMP_KEYS]),
    own(&["EarFun Clip"], Protocol::Earfun, Body::Earbuds, &[CLIP, CLIP_KEYS]),
    own(&["EarFun Clip 2"], Protocol::Earfun, Body::Earbuds, &[CLIP_2, CLIP_2_KEYS]),
    own(&["EarFun Air Pro 4i"], Protocol::Earfun, Body::Earbuds, &[AIR_PRO_4I, AIR_PRO_4I_KEYS]),
    own(&["EarFun Wave Life"], Protocol::Earfun, Body::Headphones, &[WAVE_LIFE]),
    own(&["EarFun Tune Pro"], Protocol::Earfun, Body::Headphones, &[TUNE_PRO]),
    own(&["EarFun Wave Pro 2"], Protocol::Earfun, Body::Headphones, &[WAVE_PRO_2]),
];
