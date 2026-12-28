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
    /// Whether motion sync is offered: on the Sora V3 only one source has it, and says that some do not answer.
    pub(super) motion_sync: bool,
    /// The settings that somebody changed on a real one, and read back.
    pub(super) tried: &'static [InputField],
}

/// `Turducken1984/ninjutso-rs` `3865bc40`, `README.md`, "Status", behind its receiver on Linux.
const TEN: &[InputField] = &[
    InputField::DpiStages,
    InputField::PollingRate,
    InputField::LiftOff,
    InputField::MotionSync,
];

pub(super) const MICE: &[Mouse] = &[
    Mouse {
        product: 0xE020,
        name: "Ninjutso TEN",
        plain_dpi: false,
        most_dpi: 30_000,
        motion_sync: true,
        tried: TEN,
    },
    Mouse {
        product: 0xEA01,
        name: "Ninjutso TEN AIR",
        plain_dpi: false,
        most_dpi: 30_000,
        motion_sync: true,
        tried: &[],
    },
    Mouse {
        product: 0xE010,
        name: "Ninjutso Sora V3",
        plain_dpi: true,
        most_dpi: 26_000,
        motion_sync: false,
        tried: &[],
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
