//! Baseus' earbuds and headphones on a serial link: those whose messages are `BA`/`AA` as they stand, and those that wrap them
//! with a length and a CRC. Those on Bluetooth LE are not built: nothing they say tells whose address they are
//! (`docs/earbuds-id-audit.md`).
//!
//! derived-upstream: PairFree 67877f47, `data/baseus/catalogue.json` (each model's transport, panel rows and other names),
//! `docs/baseus/` and `BaseusAnc.kt` (the scenes and strengths of the noise control of each model), all read from Baseus 2.18.0
//! (`DeviceManager.H0` and `Q0`, `NoiseReduceDataModel.f`, `DeviceManager.l`).
//!
//! A model without its own list of scenes has noise cancelling as the app's default, strength `ff`. The scene "adaptive" that the
//! app adds to the Bass BH1 NC and EH10 NC from firmware 1.1.16 is not offered: the offer cannot depend on the firmware.
//!
//! Left out on purpose: the equalizer (a preset is written with its whole curve), spatial audio, wind noise and buttons (not
//! built), LDAC, two devices, sleep mode and the volume limit, and the Sleep SK1 and the test model.

use super::super::words::{Choice, What};
use super::super::{Offer, Protocol};
use super::{Body, Maker, Model, ONE_ZERO, first, plain};

const OFF: (Choice, u8) = (Choice::Off, 0);
const THROUGH: (Choice, u8) = (Choice::Transparency, 2);
const ADAPTIVE: (Choice, u8) = (Choice::Adaptive, 0x68);
const INDOOR: (Choice, u8) = (Choice::Indoor, 0x66);
const OUTDOOR: (Choice, u8) = (Choice::Outdoor, 0x67);
const COMMUTE: (Choice, u8) = (Choice::Commuting, 0x65);
const TRAVEL: (Choice, u8) = (Choice::Travelling, 0x6C);

/// A strength of one's own, 1 to 10. The byte in this table is `F0` and the strength, as 0 and 2 are the modes.
const fn level(n: u8) -> (Choice, u8) {
    (Choice::Level(n), 0xF0 | n)
}

/// No list of scenes in the app: noise cancelling is the default strength.
static PLAIN: &[Offer] = &[plain(
    What::Noise,
    &[OFF, (Choice::NoiseCancelling, 0xFF), THROUGH],
)];
static TRAVEL_SET: &[Offer] = &[plain(
    What::Noise,
    &[
        OFF,
        THROUGH,
        ADAPTIVE,
        INDOOR,
        OUTDOOR,
        COMMUTE,
        TRAVEL,
        level(1),
        level(2),
        level(3),
        level(4),
        level(5),
    ],
)];
static MH1: &[Offer] = TRAVEL_SET;
static ADAPTIVE_COMMUTE: &[Offer] = &[plain(
    What::Noise,
    &[
        OFF,
        THROUGH,
        ADAPTIVE,
        INDOOR,
        OUTDOOR,
        COMMUTE,
        level(1),
        level(2),
        level(3),
        level(4),
        level(5),
    ],
)];
static COMMUTE_TRAVEL: &[Offer] = &[plain(
    What::Noise,
    &[
        OFF,
        THROUGH,
        INDOOR,
        OUTDOOR,
        COMMUTE,
        TRAVEL,
        level(1),
        level(2),
        level(3),
        level(4),
        level(5),
    ],
)];
static LEVELS_3: &[Offer] = &[plain(
    What::Noise,
    &[OFF, THROUGH, level(1), level(2), level(3)],
)];
static ADAPTIVE_ONLY: &[Offer] = &[plain(
    What::Noise,
    &[
        OFF,
        THROUGH,
        ADAPTIVE,
        level(1),
        level(2),
        level(3),
        level(4),
        level(5),
    ],
)];
static ADAPTIVE_TRAVEL: &[Offer] = &[plain(
    What::Noise,
    &[OFF, THROUGH, ADAPTIVE, TRAVEL, level(1), level(2), level(3)],
)];
static COMMUTE_10: &[Offer] = &[plain(
    What::Noise,
    &[
        OFF,
        THROUGH,
        INDOOR,
        OUTDOOR,
        COMMUTE,
        level(1),
        level(2),
        level(3),
        level(4),
        level(5),
        level(6),
        level(7),
        level(8),
        level(9),
        level(10),
    ],
)];
static GAME: &[Offer] = &[plain(What::GameMode, ONE_ZERO)];
static BASS: &[Offer] = &[plain(What::Bass, ONE_ZERO)];

const fn direct(
    names: &'static [&'static str],
    body: Body,
    groups: &'static [&'static [Offer]],
) -> Model {
    Model {
        name: first(names),
        maker: Maker::Baseus,
        names,
        protocol: Protocol::Baseus,
        body,
        codes: &[],
        tried: &[],
        groups,
    }
}

const fn wrapped(
    names: &'static [&'static str],
    body: Body,
    groups: &'static [&'static [Offer]],
) -> Model {
    Model {
        protocol: Protocol::BaseusWrapped,
        ..direct(names, body, groups)
    }
}

pub(super) static BASEUS: &[Model] = &[
    direct(&["Baseus AS01"], Body::Earbuds, &[]),
    direct(&["Baseus Bass 1+", "Bass 1+"], Body::Earbuds, &[]),
    direct(&["Baseus Bass BC1", "Bass BC1"], Body::Earbuds, &[]),
    direct(&["Baseus Bass BD1", "Bass BD1"], Body::Earbuds, &[]),
    direct(&["Baseus Bass BF1", "Bass BF1"], Body::Earbuds, &[]),
    direct(&["Baseus Bass BH1", "Bass BH1"], Body::Headphones, &[]),
    direct(
        &["Baseus Bass BH1 Air", "Bass BH1 Air"],
        Body::Headphones,
        &[PLAIN, GAME],
    ),
    direct(
        &["Baseus Bass BH1 Lite", "Bass BH1 Lite"],
        Body::Headphones,
        &[],
    ),
    direct(
        &["Baseus Bass BH1 NC", "Bass BH1 NC"],
        Body::Headphones,
        &[COMMUTE_TRAVEL, GAME],
    ),
    direct(
        &["Baseus Bass BP1 Pro", "Bass BP1 Pro"],
        Body::Earbuds,
        &[ADAPTIVE_COMMUTE, GAME],
    ),
    direct(&["Baseus Bass BS1", "Bass BS1"], Body::Earbuds, &[]),
    direct(
        &["Baseus Bass BS1 Lite", "Bass BS1 Lite"],
        Body::Earbuds,
        &[],
    ),
    direct(
        &["Baseus Bass BS1 NC", "Bass BS1 NC"],
        Body::Earbuds,
        &[ADAPTIVE_ONLY, GAME],
    ),
    direct(
        &["Baseus Bass BS2 Lite", "Bass BS2 Lite"],
        Body::Earbuds,
        &[],
    ),
    direct(&["Baseus Bass E19s", "Bass E19s"], Body::Earbuds, &[]),
    direct(
        &["Baseus Bass EH10 NC", "Bass EH10 NC"],
        Body::Headphones,
        &[COMMUTE_TRAVEL, GAME],
    ),
    direct(
        &["Baseus Bass EP10 Pro", "Bass EP10 Pro"],
        Body::Earbuds,
        &[ADAPTIVE_COMMUTE, GAME],
    ),
    direct(&["Baseus Bass TWS 1", "Bass TWS 1"], Body::Earbuds, &[]),
    direct(
        &["Baseus Bowie E3 2025", "Bowie E3 2025"],
        Body::Earbuds,
        &[],
    ),
    direct(
        &["Baseus Bowie M3s", "Bowie M3s"],
        Body::Earbuds,
        &[ADAPTIVE_COMMUTE, GAME],
    ),
    direct(
        &["Baseus Bowie MA10s", "Bowie MA10s"],
        Body::Earbuds,
        &[COMMUTE_10, GAME],
    ),
    direct(&["Baseus Bowie MC1", "Bowie MC1"], Body::Earbuds, &[]),
    direct(
        &["Baseus Bowie MC1 Pro", "Bowie MC1 Pro"],
        Body::Earbuds,
        &[],
    ),
    direct(
        &["Baseus Bowie MC2 Air", "Bowie MC2 Air"],
        Body::Earbuds,
        &[GAME],
    ),
    direct(
        &["Baseus Bowie MC2 S", "Bowie MC2 S"],
        Body::Earbuds,
        &[GAME],
    ),
    direct(
        &["Baseus Bowie MC2 S 先锋版", "MC2 S 先锋"],
        Body::Earbuds,
        &[GAME],
    ),
    direct(&["Baseus Bowie MF1", "Bowie MF1"], Body::Earbuds, &[]),
    direct(
        &["Baseus Bowie MH1", "Bowie MH1"],
        Body::Headphones,
        &[MH1, GAME, BASS],
    ),
    direct(&["Baseus Eli 15i Fit", "Eli 15i Fit"], Body::Earbuds, &[]),
    direct(&["Baseus Eli Sport2", "Eli Sport2"], Body::Earbuds, &[]),
    direct(
        &["Baseus NoraClip Air", "NoraClip Air"],
        Body::Earbuds,
        &[GAME],
    ),
    wrapped(&["Baseus AS01 Air"], Body::Earbuds, &[]),
    wrapped(
        &["Baseus Bass BC1 Lite", "Bass BC1 Lite"],
        Body::Earbuds,
        &[],
    ),
    wrapped(
        &["Baseus Bass BC1 星光版", "BC1 星光版"],
        Body::Earbuds,
        &[],
    ),
    wrapped(&["Baseus Bass BC2", "Bass BC2"], Body::Earbuds, &[]),
    wrapped(&["Baseus Bass BC2s", "Bass BC2s"], Body::Earbuds, &[]),
    wrapped(
        &["Baseus Bass BF1 Lite", "Bass BF1 Lite"],
        Body::Earbuds,
        &[],
    ),
    wrapped(
        &["Baseus Bass BP1 NC", "Bass BP1 NC"],
        Body::Earbuds,
        &[PLAIN, GAME],
    ),
    wrapped(
        &["Baseus Bass BP1 Ultra", "BP1 Ultra"],
        Body::Earbuds,
        &[TRAVEL_SET, GAME],
    ),
    wrapped(
        &["Baseus Bass BS2 NC", "Bass BS2 NC"],
        Body::Earbuds,
        &[LEVELS_3, GAME],
    ),
    wrapped(
        &["Baseus Bass EP10 NC", "Bass EP10 NC"],
        Body::Earbuds,
        &[PLAIN, GAME],
    ),
    wrapped(
        &["Baseus Bass EP10 Ultra", "EP10 Ultra"],
        Body::Earbuds,
        &[TRAVEL_SET, GAME],
    ),
    wrapped(
        &["Baseus Bass GH03", "Bass GH03"],
        Body::Headphones,
        &[GAME, BASS],
    ),
    wrapped(&["Baseus Bass W04", "Bass W04"], Body::Earbuds, &[]),
    wrapped(&["Baseus Bass WM01s", "Bass WM01s"], Body::Earbuds, &[GAME]),
    wrapped(&["Baseus Bass WM02s", "Bass WM02s"], Body::Earbuds, &[GAME]),
    wrapped(
        &["Baseus BH1 NC Lite", "BH1 NC Lite"],
        Body::Headphones,
        &[LEVELS_3, GAME],
    ),
    wrapped(
        &["Baseus Bowie M4s", "Bowie M4s"],
        Body::Earbuds,
        &[TRAVEL_SET, GAME],
    ),
    wrapped(&["Baseus Bowie MC2", "Bowie MC2"], Body::Earbuds, &[GAME]),
    wrapped(
        &["Baseus Bowie MC2 NC", "Bowie MC2 NC"],
        Body::Earbuds,
        &[ADAPTIVE_TRAVEL, GAME],
    ),
    wrapped(
        &["Baseus Bowie MP1", "Bowie MP1"],
        Body::Earbuds,
        &[TRAVEL_SET, GAME],
    ),
    wrapped(
        &["Baseus Bowie MS1", "Bowie MS1"],
        Body::Earbuds,
        &[ADAPTIVE_ONLY, GAME],
    ),
    wrapped(
        &["Baseus EH10 NC Lite", "EH10 NC Lite"],
        Body::Headphones,
        &[LEVELS_3, GAME],
    ),
    wrapped(
        &["Baseus Inspire XC1", "Inspire XC1"],
        Body::Earbuds,
        &[GAME],
    ),
    wrapped(
        &["Baseus Inspire XH1", "Inspire XH1"],
        Body::Headphones,
        &[TRAVEL_SET, GAME],
    ),
    wrapped(
        &["Baseus Inspire XP1", "Inspire XP1"],
        Body::Earbuds,
        &[ADAPTIVE_COMMUTE, GAME],
    ),
];
