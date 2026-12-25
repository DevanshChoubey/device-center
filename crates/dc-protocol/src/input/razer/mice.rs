//! Razer's wireless mice.

use std::time::Duration;

use crate::input::Plug::{Cable, Receiver};
use crate::input::{Channel, Family, Kind, Model, Plug};

use super::{REPORT, VENDOR};

/// A mouse on its receiver or cable, asked on interface 0, mouse usage. `transaction` and `wait_ms` differ by
/// model.
const fn mouse(
    product: u16,
    name: &'static str,
    plug: Plug,
    transaction: u8,
    wait_ms: u64,
) -> Model {
    Model {
        vendor: VENDOR,
        product,
        maker: "Razer",
        name,
        kind: Kind::Mouse,
        plug,
        family: Family::Razer,
        interface: 0,
        usage: (0x0001, 0x0002),
        channel: Channel::Feature(REPORT),
        variant: transaction,
        charging: true,
        wait: Duration::from_millis(wait_ms),
    }
}

/// The same, for one whose report is on another interface or in another collection.
const fn elsewhere(mut model: Model, interface: u8, usage: (u16, u16)) -> Model {
    model.interface = interface;
    model.usage = usage;
    model
}

/// The same, for one that cannot say whether it charges.
const fn no_charging(mut model: Model) -> Model {
    model.charging = false;
    model
}

/// Every known one, by cable and by receiver. Sources: `docs/input-id-audit.md`.
pub static MODELS: &[Model] = &[
    mouse(0x001F, "Naga Epic", Cable, 0xFF, 1),
    mouse(0x0024, "Mamba 2012", Cable, 0xFF, 1),
    mouse(0x0025, "Mamba 2012", Receiver, 0xFF, 1),
    mouse(0x0032, "Ouroboros", Cable, 0xFF, 1),
    mouse(0x003E, "Naga Epic Chroma", Cable, 0xFF, 1),
    mouse(0x003F, "Naga Epic Chroma", Receiver, 0xFF, 1),
    mouse(0x0044, "Mamba Chroma", Cable, 0xFF, 1),
    mouse(0x0045, "Mamba Chroma", Receiver, 0xFF, 1),
    mouse(0x0059, "Lancehead", Cable, 0x3F, 1),
    mouse(0x005A, "Lancehead", Receiver, 0x3F, 1),
    no_charging(mouse(0x0062, "Atheris", Receiver, 0x1F, 400)),
    mouse(0x006F, "Lancehead Wireless", Receiver, 0x1F, 31),
    mouse(0x0070, "Lancehead Wireless", Cable, 0x1F, 31),
    mouse(0x0072, "Mamba Wireless", Receiver, 0x3F, 31),
    mouse(0x0073, "Mamba Wireless", Cable, 0x3F, 31),
    mouse(0x0077, "Pro Click", Receiver, 0x1F, 31),
    mouse(0x007A, "Viper Ultimate", Cable, 0x3F, 60),
    mouse(0x007B, "Viper Ultimate", Receiver, 0x3F, 60),
    mouse(0x007C, "DeathAdder V2 Pro", Cable, 0x3F, 60),
    mouse(0x007D, "DeathAdder V2 Pro", Receiver, 0x3F, 60),
    mouse(0x0080, "Pro Click", Cable, 0x1F, 31),
    no_charging(mouse(0x0083, "Basilisk X HyperSpeed", Receiver, 0xFF, 31)),
    mouse(0x0086, "Basilisk Ultimate", Cable, 0x1F, 31),
    mouse(0x0088, "Basilisk Ultimate", Receiver, 0x1F, 31),
    mouse(0x008F, "Naga Pro", Cable, 0x1F, 1),
    mouse(0x0090, "Naga Pro", Receiver, 0x1F, 31),
    no_charging(mouse(0x0094, "Orochi V2", Receiver, 0x1F, 400)),
    mouse(0x009A, "Pro Click Mini", Receiver, 0x1F, 31),
    no_charging(mouse(
        0x009C,
        "DeathAdder V2 X HyperSpeed",
        Receiver,
        0x1F,
        31,
    )),
    mouse(0x009E, "Viper Mini SE", Cable, 0x1F, 60),
    mouse(0x009F, "Viper Mini SE", Receiver, 0x1F, 60),
    mouse(0x00A5, "Viper V2 Pro", Cable, 0x1F, 31),
    mouse(0x00A6, "Viper V2 Pro", Receiver, 0x1F, 31),
    mouse(0x00A7, "Naga V2 Pro", Cable, 0x1F, 31),
    mouse(0x00A8, "Naga V2 Pro", Receiver, 0x1F, 31),
    mouse(0x00AA, "Basilisk V3 Pro", Cable, 0x1F, 31),
    mouse(0x00AB, "Basilisk V3 Pro", Receiver, 0x1F, 31),
    mouse(0x00AF, "Cobra Pro", Cable, 0x1F, 31),
    mouse(0x00B0, "Cobra Pro", Receiver, 0x1F, 31),
    mouse(0x00B3, "HyperPolling Wireless Dongle", Receiver, 0x1F, 60),
    no_charging(mouse(0x00B4, "Naga V2 HyperSpeed", Receiver, 0x1F, 31)),
    mouse(0x00B6, "DeathAdder V3 Pro", Cable, 0x1F, 31),
    mouse(0x00B7, "DeathAdder V3 Pro", Receiver, 0x1F, 31),
    no_charging(mouse(0x00B8, "Viper V3 HyperSpeed", Receiver, 0x1F, 60)),
    no_charging(mouse(
        0x00B9,
        "Basilisk V3 X HyperSpeed",
        Receiver,
        0x1F,
        31,
    )),
    mouse(0x00BE, "DeathAdder V4 Pro", Cable, 0x1F, 31),
    mouse(0x00BF, "DeathAdder V4 Pro", Receiver, 0x1F, 31),
    mouse(0x00C0, "Viper V3 Pro", Cable, 0x1F, 31),
    mouse(0x00C1, "Viper V3 Pro", Receiver, 0x1F, 60),
    mouse(0x00C2, "DeathAdder V3 Pro", Cable, 0x1F, 31),
    mouse(0x00C3, "DeathAdder V3 Pro", Receiver, 0x1F, 31),
    mouse(0x00C4, "DeathAdder V3 HyperSpeed", Cable, 0x1F, 31),
    mouse(0x00C5, "DeathAdder V3 HyperSpeed", Receiver, 0x1F, 31),
    mouse(0x00C7, "Pro Click V2 Vertical Edition", Cable, 0x1F, 31),
    mouse(0x00C8, "Pro Click V2 Vertical Edition", Receiver, 0x1F, 31),
    mouse(0x00CC, "Basilisk V3 Pro 35K", Cable, 0x1F, 31),
    mouse(0x00CD, "Basilisk V3 Pro 35K", Receiver, 0x1F, 31),
    mouse(0x00D0, "Pro Click V2", Cable, 0x1F, 31),
    mouse(0x00D1, "Pro Click V2", Receiver, 0x1F, 31),
    no_charging(mouse(0x00D3, "Basilisk Mobile", Cable, 0x1F, 31)),
    no_charging(mouse(0x00D4, "Basilisk Mobile", Receiver, 0x1F, 31)),
    mouse(
        0x00D6,
        "Basilisk V3 Pro 35K Phantom Green Edition",
        Cable,
        0x1F,
        31,
    ),
    mouse(
        0x00D7,
        "Basilisk V3 Pro 35K Phantom Green Edition",
        Receiver,
        0x1F,
        31,
    ),
    mouse(0x00DA, "Cobra HyperSpeed", Cable, 0x1F, 31),
    mouse(0x00DB, "Cobra HyperSpeed", Receiver, 0x1F, 31),
    mouse(0x00DE, "Viper V3 Pro SE", Cable, 0x1F, 31),
    mouse(0x00DF, "Viper V3 Pro SE", Receiver, 0x1F, 60),
    no_charging(mouse(0x00E0, "Orochi V2 2026", Receiver, 0x1F, 400)),
    elsewhere(
        mouse(0x00E2, "Basilisk V4 Pro", Cable, 0x1F, 60),
        3,
        (0x000C, 0x0001),
    ),
    elsewhere(
        mouse(0x00E3, "Basilisk V4 Pro", Receiver, 0x1F, 60),
        3,
        (0x000C, 0x0001),
    ),
    elsewhere(
        mouse(0x00E5, "Viper V4 Pro", Cable, 0x1F, 60),
        3,
        (0x000C, 0x0001),
    ),
    elsewhere(
        mouse(0x00E6, "Viper V4 Pro", Receiver, 0x1F, 60),
        3,
        (0x000C, 0x0001),
    ),
    elsewhere(
        mouse(0x00E7, "Naga V3 Pro", Cable, 0x1F, 31),
        0,
        (0x0001, 0x0003),
    ),
    elsewhere(
        mouse(0x00E8, "Naga V3 Pro", Receiver, 0x1F, 100),
        3,
        (0x0001, 0x0003),
    ),
    elsewhere(
        mouse(0x00EA, "Basilisk V4 HyperSpeed", Receiver, 0x1F, 31),
        3,
        (0x0001, 0x0003),
    ),
    elsewhere(
        mouse(0x00EB, "Basilisk V4 HyperSpeed", Cable, 0x1F, 31),
        3,
        (0x000C, 0x0001),
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Cable id and receiver id of one mouse.
    const PAIRS: &[(u16, u16)] = &[
        (0x0024, 0x0025),
        (0x003E, 0x003F),
        (0x0044, 0x0045),
        (0x0059, 0x005A),
        (0x0070, 0x006F),
        (0x0073, 0x0072),
        (0x0080, 0x0077),
        (0x007A, 0x007B),
        (0x007C, 0x007D),
        (0x0086, 0x0088),
        (0x008F, 0x0090),
        (0x009E, 0x009F),
        (0x00A5, 0x00A6),
        (0x00A7, 0x00A8),
        (0x00AA, 0x00AB),
        (0x00AF, 0x00B0),
        (0x00B6, 0x00B7),
        (0x00BE, 0x00BF),
        (0x00C0, 0x00C1),
        (0x00C2, 0x00C3),
        (0x00C4, 0x00C5),
        (0x00C7, 0x00C8),
        (0x00CC, 0x00CD),
        (0x00D0, 0x00D1),
        (0x00D3, 0x00D4),
        (0x00D6, 0x00D7),
        (0x00DA, 0x00DB),
        (0x00DE, 0x00DF),
        (0x00E2, 0x00E3),
        (0x00E5, 0x00E6),
        (0x00E7, 0x00E8),
        (0x00EB, 0x00EA),
    ];

    fn entry(product: u16) -> &'static Model {
        let found = MODELS.iter().find(|m| m.product == product);
        assert!(found.is_some(), "{product:04X} is not listed");
        found.unwrap()
    }

    #[test]
    fn every_entry_is_a_razer_mouse_that_can_be_asked() {
        for model in MODELS {
            let id = model.product;
            assert!([0x1F, 0x3F, 0xFF].contains(&model.variant), "{id:04X}");
            assert!(model.wait >= Duration::from_millis(1), "{id:04X}");
            assert_eq!(model.kind, Kind::Mouse, "{id:04X}");
            assert_eq!(model.family, Family::Razer, "{id:04X}");
            assert_eq!(model.vendor, VENDOR, "{id:04X}");
            assert!(!model.name.is_empty(), "{id:04X}");
        }
    }

    #[test]
    fn the_cable_and_the_receiver_of_one_mouse_share_a_name() {
        for &(cable, receiver) in PAIRS {
            let (c, r) = (entry(cable), entry(receiver));
            assert_eq!(
                (c.plug, r.plug),
                (Plug::Cable, Plug::Receiver),
                "{cable:04X}"
            );
            assert_eq!(c.name, r.name, "{cable:04X}");
        }
    }
}
