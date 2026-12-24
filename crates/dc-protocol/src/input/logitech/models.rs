//! The Logitech receivers and cabled devices that are known. From which sources: `docs/input-id-audit.md`.

use std::time::Duration;

use super::{LIMIT, REPORTS, VENDOR};
use crate::input::{Channel, Family, Kind, Model, Plug};

const fn model(product: u16, name: &'static str, kind: Kind, plug: Plug) -> Model {
    Model {
        vendor: VENDOR,
        product,
        maker: "Logitech",
        name,
        kind,
        plug,
        family: Family::Logitech,
        interface: 2,
        usage: (0xFF00, 0x0001),
        channel: Channel::Interrupt {
            reports: REPORTS,
            limit: LIMIT,
        },
        variant: 0,
        charging: true,
        wait: Duration::ZERO,
    }
}

const fn receiver(product: u16, name: &'static str) -> Model {
    model(product, name, Kind::Other, Plug::Receiver)
}

const fn mouse(product: u16, name: &'static str) -> Model {
    model(product, name, Kind::Mouse, Plug::Cable)
}

/// A mouse that answers on its second interface: the third is only on newer ones. Its first interface is the mouse itself;
/// the second also has the keys that its own buttons send.
const fn on_second(product: u16, name: &'static str) -> Model {
    let mut model = mouse(product, name);
    model.interface = 1;
    model
}

/// The mice that have only a cable.
const CABLED: [u16; 2] = [0xC08B, 0xC099];

/// Whether it has a battery, or can have a device with one.
pub(in crate::input) fn has_battery(model: &Model) -> bool {
    !CABLED.contains(&model.product)
}

/// Every known Logitech receiver and cabled device.
pub static MODELS: &[Model] = &[
    receiver(0xC52B, "Unifying receiver"),
    receiver(0xC532, "Unifying receiver"),
    receiver(0xC539, "Lightspeed receiver"),
    receiver(0xC53A, "Lightspeed receiver"),
    receiver(0xC53D, "Lightspeed receiver"),
    receiver(0xC53F, "Lightspeed receiver"),
    receiver(0xC541, "Lightspeed receiver"),
    receiver(0xC543, "Lightspeed receiver"),
    receiver(0xC545, "Lightspeed receiver"),
    receiver(0xC547, "Lightspeed receiver"),
    receiver(0xC54D, "Lightspeed receiver"),
    receiver(0xC548, "Bolt receiver"),
    mouse(0xC081, "G900"),
    mouse(0xC082, "G403 Wireless"),
    mouse(0xC086, "G903"),
    mouse(0xC087, "G703"),
    mouse(0xC088, "G Pro Wireless"),
    mouse(0xC08A, "MX Vertical"),
    on_second(0xC08B, "G502 Hero"),
    mouse(0xC08D, "G502 Lightspeed"),
    mouse(0xC090, "G703 Hero"),
    mouse(0xC091, "G903 Hero"),
    mouse(0xC094, "G Pro X Superlight"),
    on_second(0xC099, "G502 X"),
    model(0xC343, "G915 TKL", Kind::Keyboard, Plug::Cable),
];
