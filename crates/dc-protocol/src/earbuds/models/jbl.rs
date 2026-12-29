//! JBL's models with Airoha's chips. The others are in `crate::jbl`.
//!
//! derived-doc: gijogadds/JBL-Headphones 797cb5a, files of JBL Headphones 5.38.2: the names and product ids are
//! `data/product_list.json`'s, and what each model has the cards of its file in `data/models`; PairFree 67877f47
//! `data/jbl/devices.json` has the same from 5.37.10.
//!
//! Left out on purpose: `SafeSound` (it protects the hearing), the balance and the levels (no row for them on this page yet), adaptive noise
//! cancelling (the answer to a change looks like a value), in-ear detection (no card of it in the files of the two models that answered for it), Hi-Res and LE Audio (they drop the link), Smart Audio & Video (its command is the
//! one that also turns the device off and resets it), touch controls and the equalizer (they write to the chip's stored keys), and
//! finding the earbuds by a sound. The Quantum headsets have a dongle and settings of their own; the older ones without a file are left out.

use super::super::words::{Choice, What};
use super::super::{Offer, Protocol};
use super::{Body, Maker, Model, ONE_ZERO, first, plain};

static NOISE: &[Offer] = &[plain(
    What::Noise,
    &[
        (Choice::Off, 0),
        (Choice::TalkThru, 10),
        (Choice::AmbientAware, 9),
        (Choice::NoiseCancelling, 1),
    ],
)];
static VOICE: &[Offer] = &[
    plain(What::VoiceAware, ONE_ZERO),
    plain(What::Prompts, &[(Choice::Spoken, 0), (Choice::Tones, 255)]),
];
static SPATIAL: &[Offer] = &[plain(What::SpatialAudio, ONE_ZERO)];
static AUTO_OFF: &[Offer] = &[plain(
    What::AutoOff,
    &[
        (Choice::Never, 0),
        (Choice::Minutes(30), 30),
        (Choice::Minutes(60), 60),
        (Choice::Minutes(120), 120),
    ],
)];
static USUAL: &[&[Offer]] = &[NOISE, VOICE];
static OF_LIVE_BUDS_3: &[&[Offer]] = &[NOISE, SPATIAL, VOICE, AUTO_OFF];
static OF_TOUR_PRO_3: &[&[Offer]] = &[NOISE, VOICE, AUTO_OFF];

const fn jbl(
    protocol: Protocol,
    names: &'static [&'static str],
    codes: &'static [&'static str],
    body: Body,
    groups: &'static [&'static [Offer]],
) -> Model {
    Model {
        name: first(names),
        maker: Maker::Jbl,
        names,
        protocol,
        body,
        codes,
        tried: &[],
        groups,
    }
}

type Texts = &'static [&'static str];

/// Headphones with the usual settings.
const fn phones(protocol: Protocol, names: Texts, codes: Texts) -> Model {
    jbl(protocol, names, codes, Body::Headphones, USUAL)
}

/// Earbuds with the usual settings.
const fn buds(protocol: Protocol, names: Texts, codes: Texts) -> Model {
    jbl(protocol, names, codes, Body::Earbuds, USUAL)
}

/// The form of a model whose chip is known from a real one: `known`, or [`Protocol::JblChip`] before the chip has said so. No other form of it
/// exists, so the commands of another chip cannot be built for it.
const fn only(p: Protocol, known: Protocol) -> Protocol {
    if matches!(p, Protocol::JblChip) {
        p
    } else {
        known
    }
}

const COUNT: usize = 11;

const fn all_in(p: Protocol) -> [Model; COUNT] {
    [
        phones(p, &["JBL Tune 670NC"], &["20B5", "20B6"]),
        phones(p, &["JBL Tune 770NC"], &["20B7", "20B8"]),
        phones(p, &["JBL Tune 775NC"], &["2123"]),
        phones(p, &["JBL Tune 777NC"], &["215D"]),
        // Real ones have an AB1577S and an AB1585 (PairFree 67877f47 data/jbl/reports/20F1_v8.1.5.txt, 20F2_v6.0.1.txt). The time until they turn
        // off is among the chip's settings only on the later chips.
        Model {
            groups: OF_LIVE_BUDS_3,
            ..buds(only(p, Protocol::JblAb158), &["JBL Live Buds 3"], &["20F1"])
        },
        Model {
            groups: OF_TOUR_PRO_3,
            ..buds(only(p, Protocol::JblAb158), &["JBL Tour Pro 3"], &["20F2"])
        },
        buds(p, &["JBL Endurance Race 2"], &["2110"]),
        // A real one has an AB1562E and took noise control in its form. In the form of the later chips the same change made it drop its link
        // (PairFree 67877f47 data/jbl/reports/20FE_Wave_Beam_2_0.23.1.txt and _0.24.2.txt).
        Model {
            tried: &[What::Noise],
            ..buds(
                only(p, Protocol::JblAb1562),
                &["JBL Wave Beam 2"],
                &["20FE"],
            )
        },
        buds(p, &["JBL Vibe Beam 2"], &["2102"]),
        buds(p, &["JBL LIVE FREE 2 TWS"], &["2067", "2068"]),
        buds(p, &["JBL Reflect Aero"], &["207B"]),
    ]
}

pub(super) static JBL: &[Model] = &all_in(Protocol::JblAb158);
/// The same models before their chip is known, and with the older chips.
static FORMS: [[Model; COUNT]; 3] = [
    all_in(Protocol::JblChip),
    all_in(Protocol::JblAb155),
    all_in(Protocol::JblAb1562),
];

/// `model` with the commands of `protocol`; `None` for a chip that is not the model's.
pub(super) fn in_form(model: &'static Model, protocol: Protocol) -> Option<&'static Model> {
    JBL.iter()
        .chain(FORMS.iter().flatten())
        .find(|m| m.name == model.name && m.protocol == protocol)
}
