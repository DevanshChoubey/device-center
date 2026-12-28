//! The Logitech receivers, cabled devices and devices on Bluetooth that are known. From which sources:
//! `docs/input-id-audit.md`.

use std::time::Duration;

use super::{LIMIT, LIMIT_BLUETOOTH, REPORTS, REPORTS_BLUETOOTH, VENDOR};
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
const CABLED: [u16; 4] = [0xC08B, 0xC092, 0xC099, 0xC332];

/// Whether it has a battery, or can have a device with one.
pub(in crate::input) fn has_battery(model: &Model) -> bool {
    !CABLED.contains(&model.product)
}

/// A device on Bluetooth Low Energy, by the id it has there. It takes long reports only, in a collection of its own
/// (`OpenLogi` 7e4aa67d, `crates/openlogi-hid/src/transport.rs` L239-L279; `docs/input-id-audit.md`).
const fn bluetooth(product: u16, name: &'static str, kind: Kind) -> Model {
    Model {
        interface: 0,
        usage: (0xFF43, 0x0202),
        channel: Channel::Interrupt {
            reports: REPORTS_BLUETOOTH,
            limit: LIMIT_BLUETOOTH,
        },
        ..model(product, name, kind, Plug::Bluetooth)
    }
}

/// Every known Logitech receiver, cabled device and device on Bluetooth.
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
    // Two mice have this id.
    on_second(0xC092, "G102/G203 Lightsync"),
    mouse(0xC094, "G Pro X Superlight"),
    on_second(0xC099, "G502 X"),
    on_second(0xC332, "G502 Proteus Spectrum"),
    model(0xC343, "G915 TKL", Kind::Keyboard, Plug::Cable),
    bluetooth(0xB012, "MX Master", Kind::Mouse),
    bluetooth(0xB013, "MX Anywhere 2", Kind::Mouse),
    bluetooth(0xB015, "M720 Triathlon", Kind::Mouse),
    bluetooth(0xB017, "MX Master", Kind::Mouse),
    bluetooth(0xB018, "MX Anywhere 2", Kind::Mouse),
    bluetooth(0xB019, "MX Master 2S", Kind::Mouse),
    bluetooth(0xB01A, "MX Anywhere 2S", Kind::Mouse),
    bluetooth(0xB01B, "M585/M590", Kind::Mouse),
    bluetooth(0xB01D, "MX Ergo", Kind::Mouse),
    bluetooth(0xB01E, "MX Master", Kind::Mouse),
    bluetooth(0xB01F, "MX Anywhere 2", Kind::Mouse),
    bluetooth(0xB020, "MX Vertical", Kind::Mouse),
    bluetooth(0xB021, "Pebble M350", Kind::Mouse),
    bluetooth(0xB023, "MX Master 3", Kind::Mouse),
    bluetooth(0xB025, "MX Anywhere 3", Kind::Mouse),
    bluetooth(0xB027, "Ergo M575", Kind::Mouse),
    bluetooth(0xB028, "MX Master 3 for Business", Kind::Mouse),
    bluetooth(0xB02A, "Signature M650", Kind::Mouse),
    bluetooth(0xB02B, "Signature M550", Kind::Mouse),
    bluetooth(0xB02C, "Signature M750", Kind::Mouse),
    bluetooth(0xB02D, "MX Anywhere 3 for Business", Kind::Mouse),
    bluetooth(0xB031, "Lift", Kind::Mouse),
    bluetooth(0xB032, "Signature M650 for Business", Kind::Mouse),
    bluetooth(0xB033, "Lift for Business", Kind::Mouse),
    bluetooth(0xB034, "MX Master 3S", Kind::Mouse),
    bluetooth(0xB035, "MX Master 3S for Business", Kind::Mouse),
    bluetooth(0xB037, "MX Anywhere 3S", Kind::Mouse),
    bluetooth(0xB038, "MX Anywhere 3S for Business", Kind::Mouse),
    bluetooth(0xB042, "MX Master 4", Kind::Mouse),
    bluetooth(0xB33B, "K780", Kind::Keyboard),
    bluetooth(0xB34D, "K850", Kind::Keyboard),
    bluetooth(0xB350, "Craft", Kind::Keyboard),
    bluetooth(0xB353, "K600 TV", Kind::Keyboard),
    bluetooth(0xB35B, "MX Keys", Kind::Keyboard),
    bluetooth(0xB363, "MX Keys for Business", Kind::Keyboard),
    bluetooth(0xB365, "POP Keys", Kind::Keyboard),
    bluetooth(0xB366, "MX Mechanical", Kind::Keyboard),
    bluetooth(0xB367, "MX Mechanical Mini", Kind::Keyboard),
    bluetooth(0xB369, "MX Keys Mini", Kind::Keyboard),
    bluetooth(0xB36F, "Signature K650", Kind::Keyboard),
    bluetooth(0xB370, "Signature K650 for Business", Kind::Keyboard),
    bluetooth(0xB377, "Pebble Keys 2 K380s", Kind::Keyboard),
    bluetooth(0xB378, "MX Keys S", Kind::Keyboard),
    bluetooth(0xB383, "Wave Keys", Kind::Keyboard),
    bluetooth(0xB391, "Slim Solar+ K980", Kind::Keyboard),
];
