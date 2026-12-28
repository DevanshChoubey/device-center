//! Which mice are known, and what each has.

use std::time::Duration;

use dc_core::input::InputField;

use super::super::{Channel, Family, Kind, Model, Plug};
use super::report::{LENGTH, REPORT};

/// `PixArt`, whose number other makers use, too.
const VENDOR: u16 = 0x093A;

/// A mouse, by its product id at its cable.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Mouse {
    pub(super) product: u16,
    pub(super) name: &'static str,
    /// Whether the resolution stands there as it is, and not in steps of 50. (`ClickSync` `3a945428`, `protocol_api_ninjutso.js` 485-486 and 687-692;
    /// `OpenMouse` `ef29e64d`, `src/ninjutso/index.ts`, `ninjutsoDecodeDpi`; and that the two are not the same: `ninjutso-battery-tray`
    /// `4c11f581`, `docs/hid-protocol.md`, "DPI".)
    pub(super) plain_dpi: bool,
    /// The highest resolution. That of the Sora V3 is the one that both sources have: `OpenMouse` offers up to 45000.
    pub(super) most_dpi: u16,
    /// What it has, and what a change of each rests on. One that is not here is not shown.
    pub(super) settings: &'static [(InputField, Rests)],
}

/// What the change of a setting rests on, on this very model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Rests {
    /// Somebody changed it on a real one and read it back. That is no second source: `ninjutso-rs` has its numbers from `OpenMouse`.
    Tried(&'static str),
    /// Two projects that do not have it from each other.
    Twice([&'static str; 2]),
    /// One source alone: it is shown, and not changed.
    One(&'static str),
}

impl Rests {
    pub(super) fn may_change(self) -> bool {
        match self {
            Self::Tried(_) | Self::Twice(_) => true,
            Self::One(_) => false,
        }
    }
}

impl Mouse {
    pub(super) fn rests(&self, field: InputField) -> Option<Rests> {
        let mut all = self.settings.iter();
        all.find(|s| s.0 == field).map(|s| s.1)
    }
}

macro_rules! ten {
    ($line:literal) => {
        concat!("https://github.com/Turducken1984/ninjutso-rs/blob/3865bc40f4ac0689d755853b1dcd099b682d9ea0/README.md#", $line)
    };
}
macro_rules! openmouse {
    ($at:literal) => {
        concat!("https://github.com/OpenMouse-Project/mouse-protocol/blob/ef29e64d2cacd845c9a312715c67a10ecea59a43/src/", $at)
    };
}
macro_rules! clicksync {
    ($line:literal) => {
        concat!(
            "https://github.com/Nuitfanee/ClickSync/blob/3a945428b25bf6b2db0e8750f819666caff9cda5/src/protocols/protocol_api_ninjutso.js#",
            $line
        )
    };
}

/// The list of `OpenMouse` that has the TEN AIR (`EA01`). `ninjutso-rs` has that id, too, from there, and no such mouse.
const LISTED: Rests = Rests::One(openmouse!("ninjutso/index.ts#L32"));

pub(super) const MICE: &[Mouse] = &[
    Mouse {
        product: 0xE020,
        name: "Ninjutso TEN",
        plain_dpi: false,
        most_dpi: 30_000,
        settings: &[
            (InputField::DpiStages, Rests::Tried(ten!("L18"))),
            (InputField::PollingRate, Rests::Tried(ten!("L19"))),
            (InputField::LiftOff, Rests::Tried(ten!("L20"))),
            (InputField::MotionSync, Rests::Tried(ten!("L21"))),
            // Not among what was tried.
            (
                InputField::SleepAfter,
                Rests::One(openmouse!("drivers/ninjutso/hid.ts#L216")),
            ),
        ],
    },
    Mouse {
        product: 0xEA01,
        name: "Ninjutso TEN AIR",
        plain_dpi: false,
        most_dpi: 30_000,
        settings: &[
            (InputField::DpiStages, LISTED),
            (InputField::PollingRate, LISTED),
            (InputField::LiftOff, LISTED),
            (InputField::MotionSync, LISTED),
            (InputField::SleepAfter, LISTED),
        ],
    },
    // Without motion sync: only `OpenMouse` has it, and says that some do not answer. And without the height: its middle number is "medium" there
    // (`drivers/ninjutso/hid.ts` 35) and "low" in `ClickSync` (616-621).
    Mouse {
        product: 0xE010,
        name: "Ninjutso Sora V3",
        plain_dpi: true,
        most_dpi: 26_000,
        settings: &[
            (
                InputField::DpiStages,
                Rests::Twice([
                    clicksync!("L684-L693"),
                    openmouse!("ninjutso/index.ts#L134"),
                ]),
            ),
            (
                InputField::PollingRate,
                Rests::Twice([clicksync!("L599-L614"), openmouse!("ninjutso/index.ts#L70")]),
            ),
            (
                InputField::SleepAfter,
                Rests::Twice([
                    clicksync!("L662-L676"),
                    openmouse!("drivers/ninjutso/hid.ts#L216"),
                ]),
            ),
        ],
    },
];

/// The mouse with this product id by its cable, as a receiver says it.
pub(super) fn that_is(product: u16) -> Option<&'static Mouse> {
    MICE.iter().find(|m| m.product == product)
}

const fn model(product: u16, plug: Plug, name: &'static str) -> Model {
    Model {
        vendor: VENDOR,
        product,
        maker: "Ninjutso",
        name,
        kind: Kind::Mouse,
        plug,
        family: Family::Ninjutso,
        // `ninjutso-battery-tray`, `docs/hid-protocol.md`: `mi_02` of the receiver and of the mouse; `SoraV3Battery`, `protocol.py` 13.
        interface: 2,
        usage: (0xFF01, 1),
        channel: Channel::Numbered(&[(REPORT, LENGTH - 1)]),
        variant: 0,
        charging: true,
        wait: Duration::from_millis(30),
    }
}

/// Every mouse by its cable, and every receiver.
pub const MODELS: &[Model] = &[
    model(0xE020, Plug::Cable, "TEN"),
    model(0xEA01, Plug::Cable, "TEN AIR"),
    model(0xE010, Plug::Cable, "Sora V3"),
    model(0xEB01, Plug::Receiver, "TEN receiver"),
    model(0xEB02, Plug::Receiver, "Sora V3 receiver"),
];

/// Each receiver, and what shows that it is a mouse's own and not one that keyboards use, too (`dc-mouse-helper`).
pub const RECEIVERS: &[(u16, u16, &str)] = &[
    (
        VENDOR,
        0xEB01,
        "a TEN used behind it: `Turducken1984/ninjutso-rs` `3865bc40`, `README.md`; `DrStopor/ninjutso-battery-tray` `4c11f581`",
    ),
    (
        VENDOR,
        0xEB02,
        "a Sora V3 used behind it: `luxiaosaki-alt/SoraV3Battery` `dd67cfdc`, `README.md`; `Nuitfanee/ClickSync` `3a945428`",
    ),
];
