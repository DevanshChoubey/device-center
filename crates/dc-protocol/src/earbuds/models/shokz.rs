//! Shokz. Which model has what is from the screens of the Shokz app 6.3.0 (`PairFree` 67877f47, `data/shokz/research/FINDINGS.md`,
//! sections 2 and 3; see `super::super::shokz`).
//!
//! Left out: the button controls (a choice writes two messages), the equalizers (another page), two devices at once (turning it off
//! needs the address of this computer), and what finds the earbuds by sound, renames or resets them. The names that the app takes
//! and that are too short to be told apart from another device (`cct`, `va`, `sl`, `bos` and the like) are not taken either, and the
//! original `OpenRun Pro`, which speaks another protocol, is not here.

use super::super::Offer;
use super::super::Protocol;
use super::super::words::{Choice, What};
use super::{Body, Maker, Model, ONE_ZERO, ZERO_ONE, first, plain};
use crate::model::{SPP_UUID, Uuid128};

/// The serial service of most models.
const FEF0: Uuid128 = Uuid128::from_short(0xFEF0);
/// That of the newer ones.
const FC4A: Uuid128 = Uuid128::from_short(0xFC4A);

static DOLBY: &[Offer] = &[plain(What::SpatialAudio, ONE_ZERO)];
static WEAR: &[Offer] = &[plain(What::InEar, ONE_ZERO)];
static CALLS: &[Offer] = &[plain(What::CallNoise, ONE_ZERO)];
static DOTS2: &[Offer] = &[
    plain(What::DropAlert, ONE_ZERO),
    plain(What::OneEarStereo, ONE_ZERO),
];
static SWAP: &[Offer] = &[plain(What::SwapSides, ONE_ZERO)];
/// The app sends 0 for on.
static OPEN_FIT_AIR: &[Offer] = &[
    plain(What::HoldVolume, ZERO_ONE),
    plain(What::Mistouch, ONE_ZERO),
];
static LATENCY: &[Offer] = &[plain(
    What::Delay,
    &[
        (Choice::Standard, 0),
        (Choice::LowLatency, 1),
        (Choice::HighStability, 2),
    ],
)];
static NOISE: &[Offer] = &[plain(
    What::Noise,
    &[(Choice::Off, 0), (Choice::NoiseCancelling, 1)],
)];
static OFFICE: &[Offer] = &[
    plain(What::ButtonSounds, ONE_ZERO),
    plain(What::BusyLight, ONE_ZERO),
    plain(What::RefuseCalls, ONE_ZERO),
    plain(What::MuteReminder, ONE_ZERO),
];
static LIFT: &[Offer] = &[plain(What::LiftToMute, ONE_ZERO)];

const fn shokz(
    names: &'static [&'static str],
    body: Body,
    groups: &'static [&'static [Offer]],
) -> Model {
    Model {
        name: first(names),
        maker: Maker::Shokz,
        names,
        protocol: Protocol::Shokz,
        body,
        codes: &[],
        tried: &[],
        groups,
    }
}

/// True wireless.
const BUDS: Body = Body::Earbuds;
/// Earbuds without a case level the app reads as a percentage.
const PAIR: Body = Body::EarbudsOnly;
/// A band or headset with one battery.
const BAND: Body = Body::Headphones;

pub(super) static SHOKZ: &[Model] = &[
    shokz(&["OpenFit by Shokz", "cws by shokz"], BUDS, &[]),
    shokz(&["OpenFit SE by Shokz"], BUDS, &[]),
    shokz(
        &["OpenFit Air by Shokz", "cct by shokz"],
        BUDS,
        &[OPEN_FIT_AIR],
    ),
    shokz(&["OpenFit Air SE by Shokz"], BUDS, &[OPEN_FIT_AIR]),
    shokz(
        &["OpenFit 2 by Shokz", "OpenFit 2", "ucs by shokz"],
        BUDS,
        &[DOLBY],
    ),
    shokz(
        &["OpenFit 2+ by Shokz", "OpenFit 2+", "ucs plus by shokz"],
        BUDS,
        &[DOLBY, CALLS],
    ),
    shokz(&["OpenFit 2 SE by Shokz"], BUDS, &[DOLBY]),
    shokz(
        &["OpenFit Pro by Shokz", "NT By Shokz"],
        BUDS,
        &[NOISE, DOLBY, WEAR, LATENCY],
    ),
    // The app reads the case of this one as another scale, so it is not shown.
    shokz(&["OpenFit 2 AI by Shokz", "UAS by Shokz"], PAIR, &[]),
    shokz(
        &["OpenFit Air 2 by Shokz", "XS by Shokz"],
        BUDS,
        &[CALLS, LATENCY],
    ),
    shokz(
        &[
            "OpenDots ONE by Shokz",
            "OpenDots by Shokz",
            "OpenDots One",
            "Thinking By Shokz",
        ],
        BUDS,
        &[DOLBY, WEAR, CALLS],
    ),
    shokz(&["OpenDots ONE SE by Shokz"], BUDS, &[DOLBY, WEAR, CALLS]),
    shokz(
        &[
            "OpenDots 2 by Shokz",
            "Being by Shokz",
            "OpenDots 2 Dio by Shokz",
        ],
        BUDS,
        &[DOLBY, WEAR, DOTS2, SWAP],
    ),
    shokz(
        &["OpenDots Air by Shokz", "Looking By Shokz"],
        BUDS,
        &[DOLBY, WEAR, CALLS, SWAP],
    ),
    shokz(
        &[
            "OpenRun Pro 2 by Shokz",
            "OpenRun Pro2 by Shokz",
            "bos by shokz",
            "OpenRun Pro 2 JOJO by Shokz",
        ],
        BAND,
        &[],
    ),
    shokz(&["OpenRun Pro 2s by Shokz"], BAND, &[DOLBY]),
    shokz(&["OpenRun Air 2 by Shokz", "NCE by Shokz"], BAND, &[CALLS]),
    shokz(
        &["OpenSwim Pro by Shokz", "sl by shokz", "seal by shokz"],
        BAND,
        &[],
    ),
    shokz(&["OpenSwim Pro 2 by Shokz", "ORCA by Shokz"], BAND, &[]),
    shokz(&["OpenTri by Shokz"], BAND, &[]),
    shokz(
        &["OpenMeet by Shokz", "OpenMeet", "va by shokz"],
        BAND,
        &[OFFICE],
    ),
    Model {
        protocol: Protocol::ShokzMeet2,
        ..shokz(
            &["OpenMeet2 by Shokz", "IWE by Shokz"],
            BAND,
            &[OFFICE, LIFT],
        )
    },
    shokz(
        &[
            "OpenComm2 by Shokz_II",
            "OpenComm 3 by Shokz",
            "OpenComm2 2025 Upgrade",
        ],
        BAND,
        &[],
    ),
    shokz(&["OpenComm2 by Shokz_MER"], BAND, &[]),
];

/// Every service a Shokz model is talked to over.
pub(super) const SERVICES: [Uuid128; 3] = [SPP_UUID, FEF0, FC4A];

/// The serial service of the model with this name (`FINDINGS.md`, section 2).
pub(super) fn service(name: &str) -> Uuid128 {
    const ON_FC4A: [&str; 7] = [
        "OpenSwim Pro 2 by Shokz",
        "OpenDots Air by Shokz",
        "OpenDots 2 by Shokz",
        "OpenMeet2 by Shokz",
        "OpenFit Air 2 by Shokz",
        "OpenRun Air 2 by Shokz",
        "OpenRun Pro 2s by Shokz",
    ];
    match name {
        "OpenFit by Shokz" | "OpenFit SE by Shokz" => SPP_UUID,
        name if ON_FC4A.contains(&name) => FC4A,
        _ => FEF0,
    }
}
