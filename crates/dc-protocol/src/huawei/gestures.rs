// The commands, their fields and the lists of each model are facts from the projects named below; no code is copied.

//! The gestures of Huawei earbuds: what each model's taps, press and hold, swipe and pinch can do, and how that is asked for, read and
//! changed.
//!
//! Which model has which gesture, and which values, is Huawei's own: the `touchsetting` files of HUAWEI Audio Connect 2.0.7.390, read in
//! `PairFree` 629c134 (GPL-3.0), `data/huawei/devices.json`; each row below names its product and each gesture its line there. The commands
//! and tags are in its `docs/huawei/PROTOCOL.md` L115-L122, L206 and L341, and `OpenFreebuds` d362277 has frames of real earbuds for the
//! taps, press and hold, its noise modes and the swipe (`test/test_gestures.py`, `test_buds_se4.py`, `test_buds7.py`).
//!
//! Left out: values that only work with Huawei's app (quick play 15 and, on a triple tap, 5; song recognition 14; workout summary 20;
//! recording 21), and the gestures during a call. Such a value is [`GestureAction::Unknown`].

use super::frame::Frame;
use super::messages::{
    DOUBLE_TAP, DOUBLE_TAP_SET, HOLD, HOLD_MODES, HOLD_MODES_SET, HOLD_SET, PINCH, PINCH_SET,
    SWIPE, SWIPE_SET, TRIPLE_TAP, TRIPLE_TAP_SET,
};
use super::models::HuaweiModel;
use crate::wire::{Basis, Source};

/// The byte for nothing.
const NONE: u8 = 0xFF;

/// One gesture that has a setting of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Slot {
    /// A double tap, on both earbuds alike.
    DoubleTap,
    /// A double tap on the left earbud.
    DoubleTapLeft,
    /// A double tap on the right earbud.
    DoubleTapRight,
    /// A triple tap on the left earbud.
    TripleTapLeft,
    /// A triple tap on the right earbud.
    TripleTapRight,
    /// Press and hold, one setting.
    Hold,
    /// Press and hold on the left earbud.
    HoldLeft,
    /// Press and hold on the right earbud.
    HoldRight,
    /// Press and hold of the earbuds whose value is the noise modes it steps through, one setting.
    HoldCycle,
    /// The noise modes press and hold steps through, one setting.
    Steps,
    /// The noise modes press and hold on the left earbud steps through.
    StepsLeft,
    /// The noise modes press and hold on the right earbud steps through.
    StepsRight,
    /// A swipe, on both earbuds alike.
    Swipe,
    /// A swipe on the left earbud.
    SwipeLeft,
    /// A swipe on the right earbud.
    SwipeRight,
    /// One pinch.
    PinchOnce,
    /// Two pinches.
    PinchTwice,
    /// Three pinches.
    PinchThreeTimes,
    /// Pinch and hold on the left earbud.
    PinchHoldLeft,
    /// Pinch and hold on the right earbud.
    PinchHoldRight,
}

/// One question about gestures; its answer may have several [`Slot`]s.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ask {
    /// The double taps.
    DoubleTap,
    /// The triple taps.
    TripleTap,
    /// Press and hold.
    Hold,
    /// The noise modes press and hold steps through.
    Steps,
    /// The swipe.
    Swipe,
    /// One pinch.
    PinchOnce,
    /// Two pinches.
    PinchTwice,
    /// Three pinches.
    PinchThreeTimes,
    /// Pinch and hold.
    PinchHold,
}

/// What a gesture does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum GestureAction {
    /// Play or pause.
    PlayPause,
    /// The next track.
    Next,
    /// The previous track.
    Previous,
    /// The voice assistant.
    Assistant,
    /// Steps through the noise control modes.
    NoiseControl,
    /// Louder.
    VolumeUp,
    /// Quieter.
    VolumeDown,
    /// Game mode on or off.
    GameMode,
    /// The volume, by the way of the swipe.
    Volume,
    /// The next or previous track, by the way of the swipe.
    Track,
    /// Steps: noise cancelling and off.
    CancellingOff,
    /// Steps: noise cancelling, awareness and off.
    AllModes,
    /// Steps: noise cancelling and awareness.
    CancellingAwareness,
    /// Steps: awareness and off.
    OffAwareness,
    /// Nothing.
    Nothing,
    /// One setting for both earbuds, and the earbuds say two values: the bytes of the left and the right one.
    Differs(u8, u8),
    /// A byte the maker's list does not have for this gesture of the model.
    Unknown(u8),
}

/// How the settings of a kind of gesture are laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A double tap for each earbud.
    DoubleTap,
    /// One double tap for both.
    DoubleTapBoth,
    /// A triple tap for each earbud.
    TripleTap,
    /// Press and hold for each earbud.
    Hold,
    /// One press and hold.
    HoldOne,
    /// One press and hold whose value is the noise modes it steps through.
    HoldCycle,
    /// The noise modes of each earbud's press and hold.
    Steps,
    /// The noise modes of the one press and hold.
    StepsOne,
    /// One swipe for both.
    Swipe,
    /// A swipe for each earbud.
    SwipeSides,
    /// One, two and three pinches, each on or off for both earbuds.
    Pinch,
    /// Pinch and hold for each earbud.
    PinchHold,
}

impl Kind {
    /// The settings of this kind.
    #[must_use]
    pub const fn slots(self) -> &'static [Slot] {
        match self {
            Self::DoubleTap => &[Slot::DoubleTapLeft, Slot::DoubleTapRight],
            Self::DoubleTapBoth => &[Slot::DoubleTap],
            Self::TripleTap => &[Slot::TripleTapLeft, Slot::TripleTapRight],
            Self::Hold => &[Slot::HoldLeft, Slot::HoldRight],
            Self::HoldOne => &[Slot::Hold],
            Self::HoldCycle => &[Slot::HoldCycle],
            Self::Steps => &[Slot::StepsLeft, Slot::StepsRight],
            Self::StepsOne => &[Slot::Steps],
            Self::Swipe => &[Slot::Swipe],
            Self::SwipeSides => &[Slot::SwipeLeft, Slot::SwipeRight],
            Self::Pinch => &[Slot::PinchOnce, Slot::PinchTwice, Slot::PinchThreeTimes],
            Self::PinchHold => &[Slot::PinchHoldLeft, Slot::PinchHoldRight],
        }
    }
}

/// One kind of gesture of one model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offer {
    /// The kind.
    pub kind: Kind,
    /// The values Huawei's app offers and this app has a word for. Empty for the pinches, which do one thing or nothing.
    pub values: &'static [u8],
    /// The line in `data/huawei/devices.json`; for a [`walrus`] gesture, the line in `docs/huawei/PROTOCOL.md`.
    pub line: u16,
    /// Whether a project ticks it as tried on a real pair of this model (`OpenFreebuds` d362277, `docs/devices`).
    pub tried: bool,
    /// Whether only what the earbuds list is offered. They are then asked for the list, and without it nothing is.
    pub listed_only: bool,
}

const fn offer(kind: Kind, values: &'static [u8], line: u16) -> Offer {
    Offer {
        kind,
        values,
        line,
        tried: false,
        listed_only: false,
    }
}
const fn walrus(kind: Kind, values: &'static [u8], line: u16) -> Offer {
    Offer {
        listed_only: true,
        ..offer(kind, values, line)
    }
}
const fn tried(kind: Kind, values: &'static [u8], line: u16) -> Offer {
    Offer {
        tried: true,
        ..offer(kind, values, line)
    }
}

/// The gestures of one model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row {
    /// The model's name in the table.
    pub model: &'static str,
    /// Its product in Huawei's app, which names its files: `touchsetting` and `config_<product>.json`.
    pub product: &'static str,
    /// What it has.
    pub offers: &'static [Offer],
}

/// The models with gestures.
pub static GESTURES: &[Row] = &[
    Row {
        model: "HUAWEI FreeBuds 3i",
        product: "ZA02",
        offers: &[
            walrus(Kind::DoubleTap, &[1, 2, 7, 0, 3, NONE], 194),
            walrus(Kind::HoldCycle, &[3, 5, 6, 9, NONE], 195),
        ],
    },
    Row {
        model: "HUAWEI FreeBuds 4i",
        product: "ZA08",
        offers: &[
            tried(Kind::DoubleTap, &[1, 2, 7, 0, NONE], 148),
            tried(Kind::HoldOne, &[10, NONE], 155),
            tried(Kind::StepsOne, &[2, 3, 1, 4], 141),
        ],
    },
    Row {
        model: "HUAWEI FreeBuds 5i",
        product: "ZAA9",
        offers: &[
            tried(Kind::DoubleTap, &[1, 2, 7, 0, NONE], 195),
            tried(Kind::TripleTap, &[2, 7, NONE], 202),
            tried(Kind::Swipe, &[0, NONE], 207),
        ],
    },
    Row {
        model: "HUAWEI FreeBuds 6i",
        product: "ZAAK",
        offers: &[
            tried(Kind::DoubleTap, &[1, 2, 7, 0, NONE], 253),
            tried(Kind::TripleTap, &[2, 7, NONE], 260),
            tried(Kind::Hold, &[10, 0, NONE], 265),
            tried(Kind::Steps, &[2, 3, 1, 4], 237),
            tried(Kind::Swipe, &[0, NONE], 271),
        ],
    },
    Row {
        model: "HUAWEI FreeBuds Pro 2",
        product: "ZAA7",
        offers: &[
            offer(Kind::Swipe, &[0, NONE], 404),
            offer(Kind::Pinch, &[], 350),
        ],
    },
    Row {
        model: "HUAWEI FreeBuds Pro 2+",
        product: "ZAA6",
        offers: &[
            offer(Kind::Swipe, &[0, NONE], 1901),
            offer(Kind::Pinch, &[], 1886),
        ],
    },
    Row {
        model: "HUAWEI FreeBuds Pro 3",
        product: "ZAAG",
        offers: &[
            offer(Kind::Hold, &[10, 0, NONE], 490),
            offer(Kind::Steps, &[2, 3, 1, 4], 440),
            offer(Kind::Swipe, &[0, NONE], 496),
            offer(Kind::Pinch, &[], 433),
        ],
    },
    Row {
        model: "HUAWEI FreeBuds Pro 4",
        product: "ZAAM",
        offers: &[
            tried(Kind::DoubleTap, &[1, 2, 7, 0, NONE], 1403),
            offer(Kind::TripleTap, &[2, 7, NONE], 1410),
            tried(Kind::Hold, &[10, 0, NONE], 1415),
            tried(Kind::Steps, &[2, 3, 1, 4], 1356),
            tried(Kind::Swipe, &[0, NONE], 1421),
            offer(Kind::Pinch, &[], 1339),
        ],
    },
    Row {
        model: "HUAWEI FreeBuds Pro 5",
        product: "ZAAV",
        offers: &[
            tried(Kind::DoubleTapBoth, &[1, NONE], 583),
            tried(Kind::TripleTap, &[2, 7, NONE], 588),
            tried(Kind::Hold, &[0, 10, NONE], 593),
            tried(Kind::Steps, &[2, 3, 1, 4], 544),
            tried(Kind::Swipe, &[0, NONE], 599),
            tried(Kind::Pinch, &[], 534),
            tried(Kind::PinchHold, &[6, 5, NONE], 535),
        ],
    },
    Row {
        model: "HUAWEI FreeBuds SE",
        product: "ZAA1",
        offers: &[tried(Kind::DoubleTap, &[1, 2, 7, 0, NONE], 621)],
    },
    Row {
        model: "HUAWEI FreeBuds SE 2",
        product: "ZAAF",
        offers: &[
            tried(Kind::DoubleTap, &[1, 2, 7, 0, NONE], 654),
            tried(Kind::TripleTap, &[2, 7, NONE], 661),
        ],
    },
    Row {
        model: "HUAWEI FreeBuds SE 3",
        product: "ZAAO",
        offers: &[
            offer(Kind::DoubleTap, &[1, 2, 7, 0, NONE], 1611),
            offer(Kind::TripleTap, &[2, 7, NONE], 1618),
            offer(Kind::Hold, &[18, 19, NONE], 1623),
        ],
    },
    Row {
        model: "HUAWEI FreeBuds SE 4 ANC",
        product: "ZAAT",
        offers: &[
            tried(Kind::DoubleTap, &[1, 2, 7, NONE], 701),
            tried(Kind::TripleTap, &[2, 7, NONE], 707),
            tried(Kind::Hold, &[10, 18, 19, 0, NONE], 712),
            tried(Kind::Steps, &[2, 3, 1, 4], 686),
        ],
    },
    Row {
        model: "HUAWEI FreeBuds SE 5 MAX",
        product: "2SFW",
        offers: &[
            offer(Kind::DoubleTap, &[1, 2, 7, NONE], 1656),
            offer(Kind::TripleTap, &[2, 7, NONE], 1662),
            offer(Kind::Hold, &[10, 18, 19, 0, NONE], 1667),
            offer(Kind::Steps, &[2, 3, 1, 4], 1643),
        ],
    },
    Row {
        model: "HUAWEI FreeBuds 4",
        product: "ZA09",
        offers: &[
            offer(Kind::DoubleTap, &[1, 2, 7, 0, NONE], 884),
            offer(Kind::Hold, &[3, NONE], 891),
        ],
    },
    Row {
        model: "HUAWEI FreeBuds 4E",
        product: "ZAA4",
        offers: &[
            offer(Kind::DoubleTap, &[1, 2, 7, 0, NONE], 928),
            offer(Kind::TripleTap, &[2, 7, NONE], 935),
            offer(Kind::Hold, &[3, NONE], 940),
        ],
    },
    Row {
        model: "HUAWEI FreeBuds 5",
        product: "ZAAB",
        offers: &[
            offer(Kind::DoubleTap, &[1, 2, 7, 0, NONE], 1002),
            offer(Kind::TripleTap, &[2, 7, NONE], 1009),
            offer(Kind::Hold, &[3, NONE], 1014),
            offer(Kind::Swipe, &[0, NONE], 1019),
        ],
    },
    Row {
        model: "HUAWEI FreeBuds 6",
        product: "ZAAL",
        offers: &[
            offer(Kind::DoubleTap, &[1, 2, 7, 0, NONE], 1105),
            offer(Kind::TripleTap, &[2, 7, NONE], 1112),
            offer(Kind::Hold, &[3, 0, NONE], 1117),
            offer(Kind::Swipe, &[0, NONE], 1123),
        ],
    },
    Row {
        model: "HUAWEI FreeBuds 7",
        product: "ZAB1",
        offers: &[
            offer(Kind::DoubleTapBoth, &[1, NONE], 1186),
            offer(Kind::TripleTap, &[2, 7, NONE], 1191),
            offer(Kind::Hold, &[0, 10, NONE], 1196),
            offer(Kind::Steps, &[2, 3, 1, 4], 1160),
            offer(Kind::Swipe, &[0, NONE], 1202),
            tried(Kind::Pinch, &[], 1164),
            offer(Kind::PinchHold, &[6, 5, NONE], 1165),
        ],
    },
    Row {
        model: "HUAWEI FreeBuds 7i",
        product: "ZAAU",
        offers: &[
            tried(Kind::DoubleTap, &[1, 2, 7, 0, NONE], 1269),
            tried(Kind::TripleTap, &[2, 7, NONE], 1276),
            tried(Kind::Hold, &[10, 0, NONE], 1281),
            tried(Kind::Steps, &[2, 3, 1, 4], 1250),
            tried(Kind::Swipe, &[0, NONE], 1287),
        ],
    },
    Row {
        model: "HUAWEI FreeBuds Neo",
        product: "ZAB4",
        offers: &[
            offer(Kind::DoubleTap, &[1, 2, 7, NONE], 1717),
            offer(Kind::TripleTap, &[2, 7, NONE], 1723),
            offer(Kind::Hold, &[10, 0, 22, NONE], 1728),
            offer(Kind::Steps, &[2, 3, 1, 4], 1694),
            offer(Kind::Swipe, &[0, NONE], 1735),
        ],
    },
    Row {
        model: "HUAWEI FreeBuds Lipstick",
        product: "ZAA0",
        offers: &[
            offer(Kind::DoubleTap, &[1, 2, 7, 0, NONE], 1803),
            offer(Kind::Hold, &[3, NONE], 1810),
        ],
    },
    Row {
        model: "HUAWEI FreeBuds Lipstick 2",
        product: "ZAAJ",
        offers: &[
            offer(Kind::DoubleTap, &[1, 2, 7, 0, NONE], 1849),
            offer(Kind::TripleTap, &[2, 7, NONE], 1856),
            offer(Kind::Hold, &[3, NONE], 1861),
            offer(Kind::Swipe, &[0, NONE], 1866),
        ],
    },
    Row {
        model: "HUAWEI FreeArc",
        product: "ZAAP",
        offers: &[
            offer(Kind::DoubleTap, &[1, 2, 7, NONE], 1466),
            offer(Kind::TripleTap, &[2, 7, NONE], 1472),
            offer(Kind::Hold, &[0, NONE], 1477),
            offer(Kind::SwipeSides, &[0, 1, NONE], 1482),
        ],
    },
    Row {
        model: "HUAWEI FreeClip",
        product: "ZAAI",
        offers: &[
            tried(Kind::DoubleTap, &[1, 2, 7, 0, NONE], 1515),
            offer(Kind::TripleTap, &[2, 7, NONE], 1522),
        ],
    },
    Row {
        model: "HUAWEI FreeClip 2",
        product: "ZAAS",
        offers: &[
            tried(Kind::DoubleTap, &[1, 2, 7, 0, NONE], 786),
            tried(Kind::TripleTap, &[2, 7, NONE], 793),
            tried(Kind::Hold, &[0, NONE], 799),
            offer(Kind::SwipeSides, &[0, 1, NONE], 803),
        ],
    },
    Row {
        model: "HUAWEI FreeLace Pro 2",
        product: "ZAAH",
        offers: &[
            tried(Kind::HoldOne, &[10, NONE], 833),
            tried(Kind::StepsOne, &[2, 3, 1, 4], 826),
        ],
    },
];

/// What says that a model's gesture is one of the [`walrus`] kind: the values and what they do.
pub const WALRUS_BASIS: Basis = Basis::Official {
    app: "HUAWEI AI Life 11.0.2.305",
    place: "the gestures of the product ZA02 (Walrus)",
    read_in: Source::Command {
        name: "Walrus double tap and long press",
        id: DOUBLE_TAP_SET,
        url: "https://github.com/Omega-Destroyer/PairFree/blob/67877f47/docs/huawei/PROTOCOL.md#L194-L195",
        date: "2027-01-02",
    },
};

/// What says that a model has a gesture.
pub const BASIS: Basis = Basis::Official {
    app: "HUAWEI Audio Connect 2.0.7.390",
    place: "the product's touchsetting and config files; the lines are in the rows",
    read_in: Source::Command {
        name: "gestures, by product",
        id: DOUBLE_TAP_SET,
        url: "https://github.com/Omega-Destroyer/PairFree/blob/629c1344a354dc25a29b02ee1e3cf8718f97fafa/data/huawei/devices.json",
        date: "2026-12-29",
    },
};

impl Slot {
    /// The question whose answer has it.
    #[must_use]
    pub const fn ask(self) -> Ask {
        match self {
            Self::DoubleTap | Self::DoubleTapLeft | Self::DoubleTapRight => Ask::DoubleTap,
            Self::TripleTapLeft | Self::TripleTapRight => Ask::TripleTap,
            Self::Hold | Self::HoldLeft | Self::HoldRight | Self::HoldCycle => Ask::Hold,
            Self::Steps | Self::StepsLeft | Self::StepsRight => Ask::Steps,
            Self::Swipe | Self::SwipeLeft | Self::SwipeRight => Ask::Swipe,
            Self::PinchOnce => Ask::PinchOnce,
            Self::PinchTwice => Ask::PinchTwice,
            Self::PinchThreeTimes => Ask::PinchThreeTimes,
            Self::PinchHoldLeft | Self::PinchHoldRight => Ask::PinchHold,
        }
    }

    /// The press and hold whose noise modes these are.
    #[must_use]
    pub const fn steps_of(self) -> Option<Self> {
        match self {
            Self::Steps => Some(Self::Hold),
            Self::StepsLeft => Some(Self::HoldLeft),
            Self::StepsRight => Some(Self::HoldRight),
            Self::DoubleTap
            | Self::DoubleTapLeft
            | Self::DoubleTapRight
            | Self::TripleTapLeft
            | Self::TripleTapRight
            | Self::Hold
            | Self::HoldLeft
            | Self::HoldRight
            | Self::HoldCycle
            | Self::Swipe
            | Self::SwipeLeft
            | Self::SwipeRight
            | Self::PinchOnce
            | Self::PinchTwice
            | Self::PinchThreeTimes
            | Self::PinchHoldLeft
            | Self::PinchHoldRight => None,
        }
    }

    /// The tags its value has in a change, and in the answer.
    const fn tags(self) -> Tags {
        match self {
            // The answer of real earbuds has the first tag alone; Huawei's app writes both.
            Self::Swipe => Tags::Shared,
            Self::DoubleTap => Tags::Both(1, 2),
            Self::DoubleTapLeft
            | Self::TripleTapLeft
            | Self::Hold
            | Self::HoldLeft
            | Self::Steps
            | Self::StepsLeft
            | Self::SwipeLeft => Tags::One(1),
            Self::DoubleTapRight
            | Self::TripleTapRight
            | Self::HoldRight
            | Self::HoldCycle
            | Self::StepsRight
            | Self::SwipeRight => Tags::One(2),
            Self::PinchOnce | Self::PinchTwice | Self::PinchThreeTimes => Tags::Both(3, 4),
            Self::PinchHoldLeft => Tags::One(3),
            Self::PinchHoldRight => Tags::One(4),
        }
    }

    /// The meaning of a byte here, on any model.
    #[must_use]
    pub const fn meaning(self, byte: u8) -> GestureAction {
        use GestureAction as A;
        if byte == NONE {
            return A::Nothing;
        }
        if matches!(self, Self::HoldCycle) {
            return match byte {
                3 => A::CancellingOff,
                5 => A::AllModes,
                6 => A::CancellingAwareness,
                9 => A::OffAwareness,
                other => A::Unknown(other),
            };
        }
        match (self.ask(), byte) {
            (Ask::DoubleTap, 1) | (Ask::PinchOnce, 2) => A::PlayPause,
            (Ask::DoubleTap | Ask::TripleTap, 2) | (Ask::PinchTwice, 4) => A::Next,
            (Ask::DoubleTap | Ask::TripleTap, 7) | (Ask::PinchThreeTimes, 3) => A::Previous,
            (Ask::DoubleTap | Ask::Hold, 0) | (Ask::PinchHold, 5) => A::Assistant,
            (Ask::DoubleTap, 3) | (Ask::Hold, 3 | 10) | (Ask::PinchHold, 6) => A::NoiseControl,
            (Ask::Hold, 18) => A::VolumeUp,
            (Ask::Hold, 19) => A::VolumeDown,
            (Ask::Hold, 22) => A::GameMode,
            (Ask::Steps, 1) => A::CancellingOff,
            (Ask::Steps, 2) => A::AllModes,
            (Ask::Steps, 3) => A::CancellingAwareness,
            (Ask::Steps, 4) => A::OffAwareness,
            (Ask::Swipe, 0) => A::Volume,
            (Ask::Swipe, 1) => A::Track,
            (_, other) => A::Unknown(other),
        }
    }
}

/// Where a value is.
#[derive(Debug, Clone, Copy)]
enum Tags {
    /// One tag.
    One(u8),
    /// The same value in two tags; an answer without one of them says nothing.
    Both(u8, u8),
    /// Written in the first two tags; an answer may have the first alone.
    Shared,
}

/// The gesture and the scene of a pinch: 2 is while something plays, 0 is always.
const fn pinch(ask: Ask) -> Option<[u8; 2]> {
    match ask {
        Ask::PinchOnce => Some([0, 2]),
        Ask::PinchTwice => Some([1, 2]),
        Ask::PinchThreeTimes => Some([2, 2]),
        Ask::PinchHold => Some([3, 0]),
        Ask::DoubleTap | Ask::TripleTap | Ask::Hold | Ask::Steps | Ask::Swipe => None,
    }
}

impl Ask {
    /// The command of the question, which its answer repeats.
    #[must_use]
    pub const fn command(self) -> u16 {
        match self {
            Self::DoubleTap => DOUBLE_TAP,
            Self::TripleTap => TRIPLE_TAP,
            Self::Hold => HOLD,
            Self::Steps => HOLD_MODES,
            Self::Swipe => SWIPE,
            Self::PinchOnce | Self::PinchTwice | Self::PinchThreeTimes | Self::PinchHold => PINCH,
        }
    }

    /// The command of a change.
    #[must_use]
    pub const fn set_command(self) -> u16 {
        match self {
            Self::DoubleTap => DOUBLE_TAP_SET,
            Self::TripleTap => TRIPLE_TAP_SET,
            Self::Hold => HOLD_SET,
            Self::Steps => HOLD_MODES_SET,
            Self::Swipe => SWIPE_SET,
            Self::PinchOnce | Self::PinchTwice | Self::PinchThreeTimes | Self::PinchHold => {
                PINCH_SET
            }
        }
    }

    /// The fields of the question.
    pub(super) fn fields(self) -> Vec<u8> {
        match pinch(self) {
            Some([gesture, scene]) => vec![1, 1, gesture, 2, 1, scene],
            None => vec![1, 0, 2, 0],
        }
    }
}

/// What one answer says of one setting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    /// The setting.
    pub slot: Slot,
    /// Its value.
    pub action: GestureAction,
    /// The actions to choose from: the model's, and of these what the earbuds list, if they list any.
    pub offered: Vec<GestureAction>,
}

/// The gestures of the model of this name.
#[must_use]
pub fn of(model: &str) -> Option<&'static Row> {
    GESTURES.iter().find(|row| row.model == model)
}

impl Row {
    /// The settings, in the order of the page.
    pub fn slots(&self) -> impl Iterator<Item = Slot> + '_ {
        self.offers.iter().flat_map(|o| o.kind.slots()).copied()
    }

    /// The questions to ask, each once.
    #[must_use]
    pub fn asks(&self) -> Vec<Ask> {
        let mut asks = Vec::new();
        for ask in self.slots().map(Slot::ask) {
            if !asks.contains(&ask) {
                asks.push(ask);
            }
        }
        asks
    }

    /// Whether only what the earbuds list is offered for `ask`.
    #[must_use]
    pub fn listed_only(&self, ask: Ask) -> bool {
        let slots = |o: &Offer| o.listed_only && o.kind.slots().iter().any(|s| s.ask() == ask);
        self.offers.iter().any(slots)
    }

    /// The fields of the question: with the list of what they take, where that is all that is offered.
    pub(super) fn fields(&self, ask: Ask) -> Vec<u8> {
        let mut fields = ask.fields();
        if self.listed_only(ask) {
            fields.extend([3, 0]);
        }
        fields
    }

    /// What `slot` can do and the byte of each, in the order of the maker's list.
    #[must_use]
    pub fn actions(&self, slot: Slot) -> Vec<(GestureAction, u8)> {
        let Some(offer) = self.offers.iter().find(|o| o.kind.slots().contains(&slot)) else {
            return Vec::new();
        };
        let bytes = match slot {
            Slot::PinchOnce => &[2, NONE],
            Slot::PinchTwice => &[4, NONE],
            Slot::PinchThreeTimes => &[3, NONE],
            Slot::DoubleTap
            | Slot::DoubleTapLeft
            | Slot::DoubleTapRight
            | Slot::TripleTapLeft
            | Slot::TripleTapRight
            | Slot::Hold
            | Slot::HoldLeft
            | Slot::HoldRight
            | Slot::HoldCycle
            | Slot::Steps
            | Slot::StepsLeft
            | Slot::StepsRight
            | Slot::Swipe
            | Slot::SwipeLeft
            | Slot::SwipeRight
            | Slot::PinchHoldLeft
            | Slot::PinchHoldRight => offer.values,
        };
        bytes.iter().map(|b| (slot.meaning(*b), *b)).collect()
    }

    /// The action of a byte: unknown where the maker's list does not have it for this model.
    #[must_use]
    pub fn action(&self, slot: Slot, byte: u8) -> GestureAction {
        // A second number of the next and of the previous track: read, never sent.
        let byte = match (byte, slot.ask()) {
            (4, Ask::DoubleTap) if self.listed_only(slot.ask()) => 2,
            (8, Ask::DoubleTap) if self.listed_only(slot.ask()) => 7,
            _ => byte,
        };
        self.actions(slot)
            .into_iter()
            .find(|(_, b)| *b == byte)
            .map_or(GestureAction::Unknown(byte), |(action, _)| action)
    }

    /// The fields of a change, or `None` for an action the model does not have. Only the value asked for is in it: the other earbud's
    /// is not named, and so stays.
    pub(super) fn change(&self, slot: Slot, action: GestureAction) -> Option<Vec<u8>> {
        let (_, byte) = self.actions(slot).into_iter().find(|(a, _)| *a == action)?;
        let mut fields = pinch(slot.ask()).map_or_else(Vec::new, |[gesture, scene]| {
            vec![1, 1, gesture, 2, 1, scene]
        });
        match slot.tags() {
            Tags::One(tag) => fields.extend([tag, 1, byte]),
            Tags::Both(first, second) => fields.extend([first, 1, byte, second, 1, byte]),
            Tags::Shared => fields.extend([1, 1, byte, 2, 1, byte]),
        }
        Some(fields)
    }

    /// What an answer says, with the question it answers. `None` for any other frame. A setting that is not in the answer is not in
    /// the list.
    #[must_use]
    pub fn read(&self, frame: &Frame) -> Option<(Ask, Vec<Said>)> {
        let byte = |tag| match frame.field(tag) {
            Some([byte]) => Some(*byte),
            Some(_) | None => None,
        };
        let ask = self.asks().into_iter().find(|ask| {
            ask.command() == frame.command
                && pinch(*ask).is_none_or(|[gesture, scene]| {
                    byte(1) == Some(gesture) && byte(2) == Some(scene)
                })
        })?;
        // The pinches carry their values where the others have this list.
        let listed = frame.field(3).filter(|_| pinch(ask).is_none());
        let said = self.slots().filter(|slot| slot.ask() == ask);
        let said = said.filter_map(|slot| {
            let (left, right) = match slot.tags() {
                Tags::One(tag) => (byte(tag)?, None),
                Tags::Both(first, second) => (byte(first)?, Some(byte(second)?)),
                Tags::Shared => (byte(1)?, byte(2)),
            };
            let action = match right {
                Some(right) if right != left => GestureAction::Differs(left, right),
                Some(_) | None => self.action(slot, left),
            };
            let offered = self.actions(slot).into_iter();
            let offered = offered
                .filter(|(_, b)| match listed {
                    Some(list) if !list.is_empty() => list.contains(b),
                    Some(_) | None => !self.listed_only(ask),
                })
                .map(|(action, _)| action)
                .collect();
            Some(Said {
                slot,
                action,
                offered,
            })
        });
        Some((ask, said.collect()))
    }
}

impl HuaweiModel {
    /// Its gestures, if this app knows how it changes them.
    #[must_use]
    pub fn gestures(&self) -> Option<&'static Row> {
        of(self.name)
    }
}

#[cfg(test)]
mod tests;
