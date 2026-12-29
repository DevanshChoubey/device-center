//! Which mice are known, and what each has.

use std::time::Duration;

use dc_core::input::InputField;

use super::super::{Channel, Family, Kind, Model, Plug};
use super::report::{LENGTH, REPORT};

const VENDOR: u16 = 0x3794;

/// A mouse, by its product id at its cable.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Mouse {
    pub(super) product: u16,
    /// How it names itself.
    pub(super) says: &'static str,
    pub(super) name: &'static str,
    /// The settings that somebody changed on a real one, and read back.
    pub(super) tried: &'static [InputField],
}

const EVERYTHING: &[InputField] = &[
    InputField::DpiStages,
    InputField::PollingRate,
    InputField::LiftOff,
    InputField::MotionSync,
    InputField::SleepAfter,
];

pub(super) const MICE: &[Mouse] = &[
    // `andrewandneil/glorious-model-o3-tools` `518282c7`, `README.md`, "Features": each on the author's mouse.
    Mouse {
        product: 0xA312,
        says: "MOUSE_O3_WIRELESS",
        name: "Glorious Model O 3 Wireless",
        tried: EVERYTHING,
    },
    // `Virel0/glorious-linux` `821955be`, `README.md`, "Supported devices": "Settings, live DPI, firmware update tested".
    Mouse {
        product: 0xA322,
        says: "MOUSE_D3_WIRELESS",
        name: "Glorious Model D 3 Wireless",
        tried: EVERYTHING,
    },
];

pub(super) fn by_cable(model: &Model) -> Option<&'static Mouse> {
    MICE.iter().find(|m| m.product == model.product)
}

/// The mouse with this name, as it says it itself: text with zeros behind it.
pub(super) fn that_says(name: &[u8]) -> Option<&'static Mouse> {
    let end = name.iter().position(|b| *b == 0).unwrap_or(name.len());
    let name = name.get(..end)?;
    MICE.iter().find(|m| m.says.as_bytes() == name)
}

const fn model(product: u16, plug: Plug, name: &'static str) -> Model {
    Model {
        vendor: VENDOR,
        product,
        maker: "Glorious",
        name,
        kind: Kind::Mouse,
        plug,
        family: Family::Glorious,
        // `Virel0/glorious-linux`, `packaging/70-glorious-linux.rules`: the settings are on interface 0, and interface 1 sends keystrokes.
        interface: 0,
        usage: (0xFF00, 1),
        channel: Channel::Numbered(&[(REPORT, LENGTH - 1)]),
        variant: 0,
        charging: true,
        wait: Duration::from_millis(100),
    }
}

/// Every mouse by its cable, and the receiver, which is the same for both.
pub const MODELS: &[Model] = &[
    model(0xA312, Plug::Cable, "Model O 3 Wireless"),
    model(0xA322, Plug::Cable, "Model D 3 Wireless"),
    model(0xA300, Plug::Receiver, "mouse receiver"),
];
