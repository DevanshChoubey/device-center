//! Razer's mice and keyboards that have no battery: they are listed for their settings.
//!
//! The ids and interfaces: `docs/input-id-audit.md`, "Without a battery".

use std::time::Duration;

use crate::input::{Channel, Family, Kind, Model, Plug};

use super::{REPORT, VENDOR};

/// Which interface and top-level usage carry the report.
#[derive(Debug, Clone, Copy)]
enum At {
    /// Interface 0, the mouse.
    First,
    /// Interface 2, the one that is also a mouse on a keyboard.
    Third,
    /// Interface 3, the one with the media keys.
    Fourth,
}

const fn device(product: u16, name: &'static str, kind: Kind, at: At) -> Model {
    let (interface, usage) = match at {
        At::First => (0, (0x0001, 0x0002)),
        At::Third => (2, (0x0001, 0x0002)),
        At::Fourth => (3, (0x000C, 0x0001)),
    };
    Model {
        vendor: VENDOR,
        product,
        maker: "Razer",
        name,
        kind,
        plug: Plug::Cable,
        family: Family::Razer,
        interface,
        usage,
        channel: Channel::Feature(REPORT),
        variant: 0x1F,
        charging: false,
        wait: Duration::from_millis(1),
    }
}

const fn mouse(product: u16, name: &'static str) -> Model {
    device(product, name, Kind::Mouse, At::First)
}

/// Every known one.
#[rustfmt::skip]
pub static MODELS: &[Model] = &[
    mouse(0x0034, "Taipan"),
    mouse(0x0039, "Orochi 2013"),
    mouse(0x0040, "Naga 2014"),
    mouse(0x0043, "DeathAdder Chroma"),
    mouse(0x0046, "Mamba Tournament Edition"),
    mouse(0x004C, "Diamondback Chroma"),
    mouse(0x004F, "DeathAdder 2000"),
    mouse(0x0050, "Naga Hex V2"),
    mouse(0x0053, "Naga Chroma"),
    mouse(0x005C, "DeathAdder Elite"),
    mouse(0x0060, "Lancehead Tournament Edition"),
    mouse(0x0064, "Basilisk"),
    mouse(0x0065, "Basilisk Essential"),
    mouse(0x0067, "Naga Trinity"),
    mouse(0x006B, "Abyssus Essential"),
    mouse(0x006C, "Mamba Elite"),
    mouse(0x006E, "DeathAdder Essential (2018)"),
    mouse(0x0071, "DeathAdder Essential White Edition"),
    mouse(0x0078, "Viper"),
    mouse(0x0084, "DeathAdder V2"),
    mouse(0x0085, "Basilisk V2"),
    mouse(0x008A, "Viper Mini"),
    mouse(0x008C, "DeathAdder V2 Mini"),
    mouse(0x008D, "Naga Left Handed Edition"),
    mouse(0x0091, "Viper 8KHz"),
    mouse(0x0098, "DeathAdder Essential"),
    device(0x0099, "Basilisk V3", Kind::Mouse, At::Fourth),
    mouse(0x00A3, "Cobra"),
    mouse(0x00B2, "DeathAdder V3"),
    device(0x00CB, "Basilisk V3 35K", Kind::Mouse, At::Fourth),
    device(0x022A, "Cynosa Chroma", Kind::Keyboard, At::Third),
    device(0x023F, "Cynosa Lite", Kind::Keyboard, At::Third),
    device(0x0244, "Tartarus Pro", Kind::Keyboard, At::Third),
    device(0x0257, "Huntsman Mini", Kind::Keyboard, At::Third),
    device(0x026C, "Huntsman V2", Kind::Keyboard, At::Fourth),
    device(0x028F, "Ornata V3", Kind::Keyboard, At::Third),
    device(0x02A1, "Ornata V3", Kind::Keyboard, At::Third),
    device(0x02A2, "Ornata V3 X", Kind::Keyboard, At::Third),
    device(0x02A3, "Ornata V3 Tenkeyless", Kind::Keyboard, At::Third),
    device(0x02B3, "BlackWidow V4 Pro 75%", Kind::Keyboard, At::Fourth),
];

/// Whether `model` is one of these.
pub(super) fn is(model: &Model) -> bool {
    MODELS.iter().any(|m| m.product == model.product)
}
