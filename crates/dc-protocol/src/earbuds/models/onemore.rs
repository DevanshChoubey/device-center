//! The 1MORE models.
//!
//! derived-upstream: PairFree 67877f47, `data/1more/devices.json`: 1MORE's own product list, which its app downloads, and for
//! the older models the classes of 1MORE Life 5.0.3; the bytes from `data/1more/commands.json`.
//!
//! Left out on purpose: the 22 numbered presets of the `ColorBuds` 2 and `ComfoBuds` Pro, gestures that count for both earbuds at
//! once, `THX` and "Sound by Luca" on the HQ60, lights, sleep detection, the voice prompt word, hearing the own voice, the volume
//! limit, and the S52 and `S22Ultra`, which 1MORE's app reaches in another way.

use super::super::words::{Choice, Preset, Press, Side, What};
use super::super::{Offer, Protocol};
use super::{Body, Maker, Model, ONE_ZERO, Values, first, plain, press};

const RESTARTS: Offer = Offer {
    only_shown: Some("Only shown: a change restarts the earbuds. Change it in the maker's app."),
    ..plain(What::TwoDevices, ONE_ZERO)
};

static TAKEN_OUT: Values = &[
    (Choice::Pause, 0),
    (Choice::PauseAndPlay, 1),
    (Choice::Nothing, 2),
];
static ACTIONS: Values = &[
    (Choice::Nothing, 0),
    (Choice::PlayPause, 5),
    (Choice::Next, 1),
    (Choice::Previous, 2),
    (Choice::VolumeUp, 4),
    (Choice::VolumeDown, 3),
    (Choice::Assistant, 6),
];
static ACTIONS_NO_ASSISTANT: Values = &[
    (Choice::Nothing, 0),
    (Choice::PlayPause, 5),
    (Choice::Next, 1),
    (Choice::Previous, 2),
    (Choice::VolumeUp, 4),
    (Choice::VolumeDown, 3),
];

const fn touch(values: Values) -> [Offer; 4] {
    [
        plain(What::Key(press(Side::Left, Press::Double)), values),
        plain(What::Key(press(Side::Right, Press::Double)), values),
        plain(What::Key(press(Side::Left, Press::Triple)), values),
        plain(What::Key(press(Side::Right, Press::Triple)), values),
    ]
}

static TOUCH: &[Offer] = &touch(ACTIONS);
static TOUCH_NO_ASSISTANT: &[Offer] = &touch(ACTIONS_NO_ASSISTANT);

const fn onemore(
    names: &'static [&'static str],
    body: Body,
    groups: &'static [&'static [Offer]],
) -> Model {
    Model {
        name: first(names),
        maker: Maker::OneMore,
        names,
        protocol: Protocol::OneMore,
        body,
        codes: &[],
        tried: &[],
        groups,
    }
}

/// The Q30: an owner of one says that these work with another program (PairFree, issue 63).
const fn owned(model: Model) -> Model {
    Model {
        tried: &[
            What::Noise,
            What::Equalizer,
            What::GameMode,
            super::super::commands::KEY,
        ],
        ..model
    }
}

#[rustfmt::skip]
static NOISE_1: Values = &[(Choice::Off, 0), (Choice::Adaptive, 7), (Choice::Strong, 1), (Choice::Mild, 2), (Choice::Wind, 4), (Choice::Transparency, 3), (Choice::Full, 5)];
#[rustfmt::skip]
static PRESETS_1: Values = &[(Choice::Preset(Preset::Studio), 0), (Choice::Preset(Preset::LessBass), 1), (Choice::Preset(Preset::MoreBass), 2), (Choice::Preset(Preset::Acoustic), 3), (Choice::Preset(Preset::Classical), 4), (Choice::Preset(Preset::Podcast), 5), (Choice::Preset(Preset::Deep), 6), (Choice::Preset(Preset::Electronic), 7), (Choice::Preset(Preset::HipHop), 8), (Choice::Preset(Preset::Lounge), 9), (Choice::Preset(Preset::Pop), 10), (Choice::Preset(Preset::Loud), 11), (Choice::Preset(Preset::Custom), 12)];
#[rustfmt::skip]
static NOISE_2: Values = &[(Choice::Off, 0), (Choice::NoiseCancelling, 1), (Choice::Transparency, 3)];
#[rustfmt::skip]
static PRESETS_2: Values = &[(Choice::Preset(Preset::Studio), 0), (Choice::Preset(Preset::LessBass), 1), (Choice::Preset(Preset::MoreBass), 2), (Choice::Preset(Preset::Loud), 11), (Choice::Preset(Preset::Classical), 4), (Choice::Preset(Preset::Pop), 10)];
#[rustfmt::skip]
static CONNECTION_1: Values = &[(Choice::Standard, 0), (Choice::GameMode, 1), (Choice::HighQuality, 2)];
#[rustfmt::skip]
static NOISE_3: Values = &[(Choice::Off, 0), (Choice::Strong, 1), (Choice::Mild, 2), (Choice::Wind, 4), (Choice::Transparency, 3)];
#[rustfmt::skip]
static NOISE_4: Values = &[(Choice::Off, 0), (Choice::Adaptive, 7), (Choice::Strong, 1), (Choice::Mild, 2), (Choice::Wind, 4), (Choice::Transparency, 3), (Choice::Full, 5), (Choice::Voice, 6)];
#[rustfmt::skip]
static CONNECTION_2: Values = &[(Choice::Standard, 0), (Choice::HighQuality, 2)];
#[rustfmt::skip]
static PRESETS_3: Values = &[(Choice::Preset(Preset::Studio), 0), (Choice::Preset(Preset::LessBass), 1), (Choice::Preset(Preset::MoreBass), 2), (Choice::Preset(Preset::Acoustic), 3), (Choice::Preset(Preset::Classical), 4), (Choice::Preset(Preset::Podcast), 5), (Choice::Preset(Preset::Deep), 6), (Choice::Preset(Preset::Electronic), 7), (Choice::Preset(Preset::HipHop), 8), (Choice::Preset(Preset::Lounge), 9), (Choice::Preset(Preset::Pop), 10), (Choice::Preset(Preset::Loud), 11)];
#[rustfmt::skip]
static PRESETS_4: Values = &[(Choice::Preset(Preset::Studio), 0), (Choice::Preset(Preset::LessBass), 1), (Choice::Preset(Preset::MoreBass), 2), (Choice::Preset(Preset::Loud), 11), (Choice::Preset(Preset::Classical), 4), (Choice::Preset(Preset::Pop), 10), (Choice::Preset(Preset::Custom), 12)];
#[rustfmt::skip]
static PRESETS_5: Values = &[(Choice::Preset(Preset::Studio), 0), (Choice::Preset(Preset::LessBass), 1), (Choice::Preset(Preset::MoreBass), 2), (Choice::Preset(Preset::Classical), 4), (Choice::Preset(Preset::Podcast), 5), (Choice::Preset(Preset::Deep), 6), (Choice::Preset(Preset::Electronic), 7), (Choice::Preset(Preset::HipHop), 8), (Choice::Preset(Preset::Lounge), 9), (Choice::Preset(Preset::Pop), 10), (Choice::Preset(Preset::Loud), 11), (Choice::Preset(Preset::Custom), 12)];
#[rustfmt::skip]
static NOISE_5: Values = &[(Choice::Off, 0), (Choice::NoiseCancelling, 1), (Choice::Wind, 4), (Choice::Transparency, 3)];
#[rustfmt::skip]
static NOISE_6: Values = &[(Choice::Off, 0), (Choice::Adaptive, 7), (Choice::Strong, 1), (Choice::Mild, 2), (Choice::Wind, 4), (Choice::Transparency, 3)];
#[rustfmt::skip]
static PRESETS_6: Values = &[(Choice::Preset(Preset::Studio), 0), (Choice::Preset(Preset::LessBass), 1), (Choice::Preset(Preset::MoreBass), 2), (Choice::Preset(Preset::Loud), 11)];

static AERO: &[Offer] = &[
    plain(What::Noise, NOISE_1),
    plain(What::Equalizer, PRESETS_1),
    plain(What::SpatialAudio, ONE_ZERO),
    plain(What::TakenOut, TAKEN_OUT),
    RESTARTS,
];
static AERO_Q32: &[Offer] = &[
    plain(What::Noise, NOISE_2),
    plain(What::Equalizer, PRESETS_2),
    plain(What::Connection, CONNECTION_1),
    plain(What::SpatialAudio, ONE_ZERO),
    RESTARTS,
];
static COLORBUDS_2: &[Offer] = &[
    plain(What::Noise, NOISE_2),
    plain(What::SpatialAudio, ONE_ZERO),
    plain(What::TakenOut, TAKEN_OUT),
];
static COMFOBUDS_2: &[Offer] = &[
    plain(What::Equalizer, PRESETS_1),
    plain(What::GameMode, ONE_ZERO),
    plain(What::SpatialAudio, ONE_ZERO),
    plain(What::TakenOut, TAKEN_OUT),
];
static COMFOBUDS_MINI: &[Offer] = &[
    plain(What::Noise, NOISE_3),
    plain(What::TakenOut, TAKEN_OUT),
];
static COMFOBUDS_PRO: &[Offer] = &[
    plain(What::Noise, NOISE_3),
    plain(What::SpatialAudio, ONE_ZERO),
    plain(What::TakenOut, TAKEN_OUT),
];
static EVO: &[Offer] = &[
    plain(What::Noise, NOISE_4),
    plain(What::Equalizer, PRESETS_1),
    plain(What::Connection, CONNECTION_2),
    plain(What::TakenOut, TAKEN_OUT),
    RESTARTS,
];
static FIT: &[Offer] = &[
    plain(What::Equalizer, PRESETS_3),
    plain(What::GameMode, ONE_ZERO),
    plain(What::SpatialAudio, ONE_ZERO),
    plain(What::TakenOut, TAKEN_OUT),
    RESTARTS,
];
static FIT_SE: &[Offer] = &[plain(What::SpatialAudio, ONE_ZERO)];
static G50: &[Offer] = &[
    plain(What::Equalizer, PRESETS_4),
    plain(What::Connection, CONNECTION_1),
    plain(What::SpatialAudio, ONE_ZERO),
    RESTARTS,
];
static HQ20: &[Offer] = &[
    plain(What::Equalizer, PRESETS_4),
    plain(What::GameMode, ONE_ZERO),
    RESTARTS,
];
static HQ31: &[Offer] = &[
    plain(What::Noise, NOISE_2),
    plain(What::Equalizer, PRESETS_1),
    plain(What::Connection, CONNECTION_1),
    plain(What::SpatialAudio, ONE_ZERO),
    RESTARTS,
];
static HQ36: &[Offer] = &[
    plain(What::Noise, NOISE_2),
    plain(What::Equalizer, PRESETS_4),
    plain(What::Connection, CONNECTION_1),
    RESTARTS,
];
static HQ51: &[Offer] = &[
    plain(What::Noise, NOISE_2),
    plain(What::Equalizer, PRESETS_1),
    plain(What::Connection, CONNECTION_1),
    plain(What::SpatialAudio, ONE_ZERO),
    RESTARTS,
];
static HQ60: &[Offer] = &[
    plain(What::Noise, NOISE_2),
    plain(What::Equalizer, PRESETS_5),
    plain(What::Connection, CONNECTION_1),
    plain(What::SpatialAudio, ONE_ZERO),
    RESTARTS,
];
static NANO: &[Offer] = &[plain(What::Equalizer, PRESETS_2), RESTARTS];
static PISTONBUDS_PRO: &[Offer] = &[
    plain(What::Noise, NOISE_5),
    plain(What::Equalizer, PRESETS_1),
    plain(What::GameMode, ONE_ZERO),
    plain(What::SpatialAudio, ONE_ZERO),
    plain(What::TakenOut, TAKEN_OUT),
];
static PISTONBUDS_PRO_Q30: &[Offer] = &[
    plain(What::Noise, NOISE_6),
    plain(What::Equalizer, PRESETS_1),
    plain(What::GameMode, ONE_ZERO),
    plain(What::SpatialAudio, ONE_ZERO),
    RESTARTS,
];
static Q12: &[Offer] = &[
    plain(What::Equalizer, PRESETS_4),
    plain(What::GameMode, ONE_ZERO),
    RESTARTS,
];
static Q21: &[Offer] = &[
    plain(What::Noise, NOISE_2),
    plain(What::Equalizer, PRESETS_2),
    plain(What::Connection, CONNECTION_1),
    RESTARTS,
];
static Q22: &[Offer] = &[
    plain(What::Noise, NOISE_2),
    plain(What::Equalizer, PRESETS_3),
    plain(What::Connection, CONNECTION_1),
    RESTARTS,
];
static Q50: &[Offer] = &[
    plain(What::Noise, NOISE_3),
    plain(What::Equalizer, PRESETS_2),
    plain(What::Connection, CONNECTION_1),
    plain(What::TakenOut, TAKEN_OUT),
    RESTARTS,
];
static S_DASH_31: &[Offer] = &[plain(What::Equalizer, PRESETS_6)];
static S10AI: &[Offer] = &[
    plain(What::Equalizer, PRESETS_2),
    plain(What::GameMode, ONE_ZERO),
];
static S10S: &[Offer] = &[
    plain(What::Equalizer, PRESETS_2),
    plain(What::GameMode, ONE_ZERO),
];
static S11: &[Offer] = &[
    plain(What::Equalizer, PRESETS_2),
    plain(What::GameMode, ONE_ZERO),
];
static S12: &[Offer] = &[
    plain(What::Equalizer, PRESETS_2),
    plain(What::GameMode, ONE_ZERO),
];
static S15: &[Offer] = &[
    plain(What::Equalizer, PRESETS_1),
    plain(What::Connection, CONNECTION_1),
    plain(What::SpatialAudio, ONE_ZERO),
    RESTARTS,
];
static S20: &[Offer] = &[
    plain(What::Equalizer, PRESETS_2),
    plain(What::Connection, CONNECTION_1),
];
static S20NOVA: &[Offer] = &[
    plain(What::Equalizer, PRESETS_2),
    plain(What::Connection, CONNECTION_1),
    RESTARTS,
];
static S20PRO: &[Offer] = &[
    plain(What::Equalizer, PRESETS_2),
    plain(What::Connection, CONNECTION_1),
    RESTARTS,
];
static S20ULTRA: &[Offer] = &[
    plain(What::Equalizer, PRESETS_2),
    plain(What::Connection, CONNECTION_1),
    RESTARTS,
];
static S21: &[Offer] = &[
    plain(What::Equalizer, PRESETS_2),
    plain(What::Connection, CONNECTION_1),
    plain(What::SpatialAudio, ONE_ZERO),
    RESTARTS,
];
static S21AIR: &[Offer] = &[
    plain(What::Equalizer, PRESETS_3),
    plain(What::Connection, CONNECTION_1),
    RESTARTS,
];
static S22: &[Offer] = &[
    plain(What::Equalizer, PRESETS_2),
    plain(What::Connection, CONNECTION_1),
    RESTARTS,
];
static S25: &[Offer] = &[
    plain(What::Equalizer, PRESETS_2),
    plain(What::Connection, CONNECTION_1),
    plain(What::SpatialAudio, ONE_ZERO),
    RESTARTS,
];
static S31: &[Offer] = &[
    plain(What::Equalizer, PRESETS_3),
    plain(What::SpatialAudio, ONE_ZERO),
];
static S32: &[Offer] = &[
    plain(What::Equalizer, PRESETS_3),
    plain(What::GameMode, ONE_ZERO),
];
static S51: &[Offer] = &[
    plain(What::Equalizer, PRESETS_2),
    plain(What::GameMode, ONE_ZERO),
    RESTARTS,
];
static S70: &[Offer] = &[
    plain(What::Equalizer, PRESETS_2),
    plain(What::GameMode, ONE_ZERO),
    RESTARTS,
];
static S90: &[Offer] = &[
    plain(What::Noise, NOISE_4),
    plain(What::Equalizer, PRESETS_3),
    plain(What::Connection, CONNECTION_1),
    plain(What::TakenOut, TAKEN_OUT),
    RESTARTS,
];
static SONOFLOW: &[Offer] = &[
    plain(What::Noise, NOISE_2),
    plain(What::Equalizer, PRESETS_1),
    RESTARTS,
];
static SONOFLOW_QC30: &[Offer] = &[
    plain(What::Noise, NOISE_2),
    plain(What::Equalizer, PRESETS_1),
    plain(What::Connection, CONNECTION_1),
    plain(What::SpatialAudio, ONE_ZERO),
    RESTARTS,
];
static SONOFLOW_S: &[Offer] = &[
    plain(What::Noise, NOISE_2),
    plain(What::Equalizer, PRESETS_1),
    plain(What::Connection, CONNECTION_1),
    plain(What::SpatialAudio, ONE_ZERO),
    RESTARTS,
];
static SONOFLOW_SE: &[Offer] = &[
    plain(What::Noise, NOISE_2),
    plain(What::Equalizer, PRESETS_1),
    RESTARTS,
];

/// All of them, by the name that Bluetooth gives, which must match whole.
#[rustfmt::skip]
pub(super) static ONEMORE: &[Model] = &[
    onemore(&["1MORE Aero"], Body::Earbuds, &[AERO, TOUCH]),
    onemore(&["1MORE AERO Q32"], Body::Earbuds, &[AERO_Q32, TOUCH]),
    onemore(&["1MORE ColorBuds 2"], Body::Earbuds, &[COLORBUDS_2]),
    onemore(&["1MORE ComfoBuds 2"], Body::Earbuds, &[COMFOBUDS_2]),
    onemore(&["1MORE ComfoBuds Mini", "1MORE ComfoBuds Mi"], Body::Earbuds, &[COMFOBUDS_MINI]),
    onemore(&["1MORE ComfoBuds Pro"], Body::Earbuds, &[COMFOBUDS_PRO]),
    onemore(&["1MORE EVO"], Body::Earbuds, &[EVO]),
    onemore(&["1MORE Fit"], Body::Earbuds, &[FIT, TOUCH]),
    onemore(&["1MORE Fit SE"], Body::Earbuds, &[FIT_SE, TOUCH]),
    onemore(&["1MORE G50"], Body::Headphones, &[G50]),
    onemore(&["1MORE HQ20"], Body::Headphones, &[HQ20]),
    onemore(&["1MORE HQ31"], Body::Headphones, &[HQ31]),
    onemore(&["1MORE HQ36"], Body::Headphones, &[HQ36]),
    onemore(&["1MORE HQ51"], Body::Headphones, &[HQ51]),
    onemore(&["1MORE HQ60"], Body::Headphones, &[HQ60]),
    onemore(&["1MORE NANO"], Body::Headphones, &[NANO]),
    onemore(&["1MORE PistonBuds Pro"], Body::Earbuds, &[PISTONBUDS_PRO]),
    owned(onemore(&["1MORE PistonBuds PRO Q30", "1MORE PistonBuds PRO"], Body::Earbuds, &[PISTONBUDS_PRO_Q30, TOUCH])),
    onemore(&["1MORE Q12"], Body::Earbuds, &[Q12, TOUCH]),
    onemore(&["1MORE Q21"], Body::Earbuds, &[Q21, TOUCH]),
    onemore(&["1MORE Q22"], Body::Earbuds, &[Q22, TOUCH]),
    onemore(&["1MORE Q50"], Body::Earbuds, &[Q50, TOUCH]),
    onemore(&["1MORE S-31"], Body::Earbuds, &[S_DASH_31, TOUCH_NO_ASSISTANT]),
    onemore(&["1MORE S10AI"], Body::Earbuds, &[S10AI, TOUCH]),
    onemore(&["1MORE S10S"], Body::Earbuds, &[S10S, TOUCH]),
    onemore(&["1MORE S11"], Body::EarbudsOnly, &[S11, TOUCH]),
    onemore(&["1MORE S12"], Body::EarbudsOnly, &[S12, TOUCH]),
    onemore(&["1MORE S15"], Body::Earbuds, &[S15, TOUCH]),
    onemore(&["1MORE S20"], Body::Earbuds, &[S20, TOUCH]),
    onemore(&["1MORE S20NOVA"], Body::Earbuds, &[S20NOVA, TOUCH]),
    onemore(&["1MORE S20PRO"], Body::Earbuds, &[S20PRO, TOUCH]),
    onemore(&["1MORE S20Ultra"], Body::Earbuds, &[S20ULTRA, TOUCH]),
    onemore(&["1MORE S21"], Body::Earbuds, &[S21, TOUCH]),
    onemore(&["1MORE S21Air"], Body::Earbuds, &[S21AIR, TOUCH]),
    onemore(&["1MORE S22"], Body::Earbuds, &[S22, TOUCH]),
    onemore(&["1MORE S25"], Body::Earbuds, &[S25, TOUCH_NO_ASSISTANT]),
    onemore(&["1MORE S31"], Body::Earbuds, &[S31, TOUCH_NO_ASSISTANT]),
    onemore(&["1MORE S32"], Body::Earbuds, &[S32]),
    onemore(&["1MORE S51", "1MORE Fit S51"], Body::Earbuds, &[S51, TOUCH_NO_ASSISTANT]),
    onemore(&["1MORE S70"], Body::Earbuds, &[S70, TOUCH_NO_ASSISTANT]),
    onemore(&["1MORE S90"], Body::Earbuds, &[S90, TOUCH]),
    onemore(&["1MORE SonoFlow"], Body::Headphones, &[SONOFLOW]),
    onemore(&["1MORE SonoFlow QC30"], Body::Headphones, &[SONOFLOW_QC30]),
    onemore(&["1MORE SonoFlow S"], Body::Headphones, &[SONOFLOW_S]),
    onemore(&["1MORE SonoFlow SE"], Body::Headphones, &[SONOFLOW_SE]),
    onemore(&["1MORE Z30"], Body::Earbuds, &[]),
];
