//! The MCHOSE mice and receivers, with where their ids come from.
//!
//! derived-upstream: alexfrih/mchose-linux `9d6ee203` `src/device.rs` (L7, G3, V3) and
//! OpenMouse-Project/mouse-protocol `da38edb5` `src/mchose/index.ts` and `v3.ts` (the models' table).

use std::time::Duration;

use super::super::{ANY_INTERFACE, Channel, Family, Kind, Model, Plug};
use super::{G3, HUB, V3, g3, hub, v3};

const fn model(
    vendor: u16,
    product: u16,
    name: &'static str,
    plug: Plug,
    variant: u8,
    interface: u8,
) -> Model {
    let channel = match variant {
        HUB => Channel::Numbered(hub::REPORTS),
        G3 => Channel::Interrupt {
            reports: g3::REPORTS,
            limit: g3::LIMIT,
        },
        _ => Channel::Interrupt {
            reports: v3::REPORTS,
            limit: v3::LIMIT,
        },
    };
    Model {
        vendor,
        product,
        maker: "MCHOSE",
        name,
        kind: Kind::Mouse,
        plug,
        family: Family::Mchose,
        interface,
        usage: (0xFF01, 0x0001),
        channel,
        variant,
        charging: true,
        wait: match variant {
            HUB => hub::WAIT,
            _ => Duration::ZERO,
        },
    }
}

/// An L7 Pro and its receiver were seen with this interface.
const THIRD: u8 = 2;
/// Of the others no source says which interface has the maker's collection: it is found by its descriptor.
const SOME: u8 = ANY_INTERFACE;

const fn cable(vendor: u16, product: u16, name: &'static str, interface: u8) -> Model {
    model(vendor, product, name, Plug::Cable, HUB, interface)
}
const fn receiver(vendor: u16, product: u16, name: &'static str, interface: u8) -> Model {
    model(vendor, product, name, Plug::Receiver, HUB, interface)
}
const fn third(product: u16, name: &'static str) -> Model {
    model(0x3837, product, name, Plug::Cable, V3, SOME)
}
const fn third_receiver(product: u16) -> Model {
    model(0x3837, product, "V3 receiver", Plug::Receiver, V3, SOME)
}

/// Every mouse and receiver.
pub const MODELS: &[Model] = &[
    cable(0x5253, 0x00B0, "L7 Pro", THIRD),
    cable(0x3837, 0x4015, "L7 Pro+", SOME),
    cable(0x5253, 0x00B1, "L7 Ultra", SOME),
    cable(0x3837, 0x4016, "L7 Ultra+", SOME),
    cable(0x3837, 0x4018, "A7 V2 Pro", SOME),
    cable(0x3837, 0x4023, "A7 V2 Pro+", SOME),
    cable(0x3837, 0x4019, "A7 V2 Ultra", SOME),
    cable(0x3837, 0x4021, "A7 V2 Ultra+", SOME),
    cable(0x5253, 0x0011, "A7 Ultra", SOME),
    cable(0x5253, 0x1011, "A7 Ultra", SOME),
    receiver(0x5253, 0x1020, "8K receiver", THIRD),
    receiver(0x3837, 0x100B, "2.4G receiver", SOME),
    model(0x3837, 0x418C, "G3 V2", Plug::Cable, G3, SOME),
    model(0x3837, 0x4245, "G3 V2", Plug::Receiver, G3, SOME),
    third_receiver(0x1014),
    third_receiver(0x1016),
    third_receiver(0x1018),
    third(0x4026, "A5 V3 Ultra+"),
    third(0x4027, "K7 V2 Pro+"),
    third(0x4028, "K7 V2 Ultra+"),
    third(0x4029, "G3 V3"),
    third(0x402A, "V7"),
    third(0x4030, "A7 V3"),
    third(0x4031, "A7 V3 Pro"),
    third(0x4032, "A7 V3 Pro+"),
    third(0x4033, "A7 V3 Ultra+"),
    third(0x4034, "A5 V3 Ultra+"),
    third(0x4035, "A5 V3 Pro"),
    third(0x4036, "R7 Ultra"),
    third(0x4037, "K5 Pro"),
    third(0x4038, "K5 Ultra"),
];

/// Whether `product`, as a mouse says it of itself, is of the L7 family.
#[must_use]
pub(super) fn is_l7(product: u16) -> bool {
    matches!(product, 0x00B0 | 0x00B1 | 0x4015 | 0x4016)
}

/// Whether the mouse is one whose resolutions the maker's driver writes another way: they are only shown.
#[must_use]
pub(super) fn is_ultra(product: u16) -> bool {
    matches!(product, 0x00B1 | 0x4016 | 0x4019 | 0x4021 | 0x0011 | 0x1011)
}

/// The highest resolution of the L7 and A7 V2 mouse `product`; `None` for one that is not listed.
#[must_use]
pub(super) fn most_dpi(product: u16) -> Option<u16> {
    match product {
        0x00B0 | 0x4015 | 0x4018 | 0x4023 => Some(26000),
        0x00B1 | 0x4016 | 0x4019 | 0x4021 | 0x0011 | 0x1011 => Some(42000),
        _ => None,
    }
}

/// The name of the mouse that says it is `product`, for a receiver.
#[must_use]
pub(super) fn name_of(product: u16) -> Option<&'static str> {
    most_dpi(product)?;
    MODELS
        .iter()
        .find(|m| m.product == product && m.plug == Plug::Cable)
        .map(|m| m.name)
}
