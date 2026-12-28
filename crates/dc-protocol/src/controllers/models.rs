//! The controllers that are read by this app itself, and how each is told from others.

use super::ask::Question;

/// A published text that a fact rests on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Basis {
    /// Whether it is the maker's own. `false`: an ordinary project.
    pub official: bool,
    /// Where, with the commit.
    pub link: &'static str,
    /// The function or table in it.
    pub place: &'static str,
}

/// Which reports a controller sends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reports {
    /// `DualShock` 4.
    DualShock4,
    /// The USB adapter of the `DualShock` 4, which also says whether its controller is on.
    DualShock4Adapter,
    /// `DualSense` and `DualSense` Edge.
    DualSense,
    /// 8BitDo models whose usual reports have the battery.
    EightBitDo,
    /// 8BitDo models that have it only in the reports a program asked for.
    EightBitDoFull,
}

/// How the battery is come by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// One report that the controller sends anyway. Nothing is sent.
    Listen(Reports),
    /// One question on the control interface of its receiver.
    Ask(Question),
    /// Not read, because other makers' controllers have the same id.
    Shared,
}

/// A controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Model {
    /// The USB vendor id.
    pub vendor: u16,
    /// The product ids.
    pub products: &'static [u16],
    /// Maker and model.
    pub name: &'static str,
    /// How its battery is come by.
    pub way: Way,
    /// Where this is from.
    pub basis: &'static [Basis],
}

const SONY: Basis = Basis {
    official: true,
    link: "https://github.com/torvalds/linux/blob/ec4bfec84a86f7dc056c3d44d7bf27e394e2c2d7/drivers/hid/hid-playstation.c",
    place: "Sony's own driver: dualshock4_parse_report, dualshock4_dongle_parse_report, dualsense_parse_report, ps_devices",
};
/// The commits e18c6bd2 and efa0e2d5 of the account "8BitDo" brought this file and its battery to SDL.
const EIGHTBITDO: Basis = Basis {
    official: true,
    link: "https://github.com/libsdl-org/SDL/blob/d5392244d7c6948fb7a867d46a1bb900315b804b/src/joystick/hidapi/SDL_hidapi_8bitdo.c",
    place: "HIDAPI_Driver8BitDo_InitDevice and HIDAPI_Driver8BitDo_HandleStatePacket",
};
const FLYDIGI: Basis = Basis {
    official: false,
    link: "https://github.com/libsdl-org/SDL/blob/d5392244d7c6948fb7a867d46a1bb900315b804b/src/joystick/hidapi/SDL_hidapi_flydigi.c",
    place: "SDL_HIDAPI_Flydigi_SendInfoRequest and HIDAPI_DriverFlydigi_HandleInfoResponse",
};
const FLYDIGI_RULES: Basis = Basis {
    official: false,
    link: "https://github.com/BigTiger12688/BatteryHub/blob/7d0be89ef53b10234480de351bff4dbaa986423c/device-library/rules/",
    place: "37D7-2401.json, 37D7-2501.json, 37D7-2502.json",
};
const GAMESIR: Basis = Basis {
    official: false,
    link: "https://github.com/WWWyyy452/GamesirBatteryTray/blob/bab189d29a7b60305ce57552067f0eeb5c713aa7/GamesirBatteryTray/GameSirDevice.cs",
    place: "TryRead; its README: compared with GameSir Connect on a real Nova 2",
};
const SWITCH: Basis = Basis {
    official: false,
    link: "https://github.com/libsdl-org/SDL/blob/d5392244d7c6948fb7a867d46a1bb900315b804b/src/joystick/hidapi/SDL_hidapi_switch.c",
    place: "HandleFullControllerState: an 8BitDo Pro 2 with the ids of Nintendo's controller",
};

const EIGHTBITDO_VENDOR: u16 = 0x2DC8;

/// Every controller that this app looks at itself.
#[rustfmt::skip]
pub static MODELS: &[Model] = &[
    Model { vendor: 0x054C, products: &[0x05C4, 0x09CC], name: "Sony DualShock 4", way: Way::Listen(Reports::DualShock4), basis: &[SONY] },
    Model { vendor: 0x054C, products: &[0x0BA0], name: "Sony DualShock 4 (USB adapter)", way: Way::Listen(Reports::DualShock4Adapter), basis: &[SONY] },
    Model { vendor: 0x054C, products: &[0x0CE6], name: "Sony DualSense", way: Way::Listen(Reports::DualSense), basis: &[SONY] },
    Model { vendor: 0x054C, products: &[0x0DF2], name: "Sony DualSense Edge", way: Way::Listen(Reports::DualSense), basis: &[SONY] },
    Model { vendor: EIGHTBITDO_VENDOR, products: &[0x6011, 0x6012], name: "8BitDo Ultimate 2", way: Way::Listen(Reports::EightBitDo), basis: &[EIGHTBITDO] },
    Model { vendor: EIGHTBITDO_VENDOR, products: &[0x202F], name: "8BitDo Ultimate 3", way: Way::Listen(Reports::EightBitDo), basis: &[EIGHTBITDO] },
    Model { vendor: EIGHTBITDO_VENDOR, products: &[0x6000, 0x6100], name: "8BitDo SF30 Pro", way: Way::Listen(Reports::EightBitDoFull), basis: &[EIGHTBITDO] },
    Model { vendor: EIGHTBITDO_VENDOR, products: &[0x6001, 0x6101], name: "8BitDo SN30 Pro", way: Way::Listen(Reports::EightBitDoFull), basis: &[EIGHTBITDO] },
    Model { vendor: EIGHTBITDO_VENDOR, products: &[0x6003, 0x6006], name: "8BitDo Pro 2", way: Way::Listen(Reports::EightBitDoFull), basis: &[EIGHTBITDO] },
    Model { vendor: EIGHTBITDO_VENDOR, products: &[0x6009], name: "8BitDo Pro 3", way: Way::Listen(Reports::EightBitDoFull), basis: &[EIGHTBITDO] },
    Model { vendor: 0x3537, products: &[0x1098], name: "GameSir Nova 2", way: Way::Ask(Question::GameSirNova2), basis: &[GAMESIR] },
    Model { vendor: 0x37D7, products: &[0x2401], name: "Flydigi Vader 5 Pro", way: Way::Ask(Question::FlydigiVader5), basis: &[FLYDIGI, FLYDIGI_RULES] },
    Model { vendor: 0x37D7, products: &[0x2501], name: "Flydigi Apex 5", way: Way::Ask(Question::FlydigiApex5), basis: &[FLYDIGI, FLYDIGI_RULES] },
    Model { vendor: 0x37D7, products: &[0x2502], name: "Flydigi Apex 6", way: Way::Ask(Question::FlydigiApex6), basis: &[FLYDIGI, FLYDIGI_RULES] },
    Model { vendor: 0x057E, products: &[0x2009], name: "Nintendo Switch Pro Controller", way: Way::Shared, basis: &[SWITCH] },
];

/// The model with these ids.
#[must_use]
pub fn find(vendor: u16, product: u16) -> Option<&'static Model> {
    MODELS
        .iter()
        .find(|m| m.vendor == vendor && m.products.contains(&product))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    // Rule H2: every entry names its source, at a commit, and the place in it.
    #[test]
    fn every_model_has_a_source_at_a_commit() {
        for m in MODELS {
            assert!(!m.basis.is_empty(), "{}", m.name);
            for b in m.basis {
                let commit = b
                    .link
                    .split('/')
                    .any(|part| part.len() == 40 && part.bytes().all(|c| c.is_ascii_hexdigit()));
                assert!(commit && !b.place.is_empty(), "{}", m.name);
            }
        }
    }

    #[test]
    fn no_id_is_listed_twice() {
        let mut seen = BTreeSet::new();
        for m in MODELS {
            for p in m.products {
                assert!(seen.insert((m.vendor, *p)), "{:04X}:{p:04X}", m.vendor);
            }
        }
    }

    // The 8BitDo Ultimate 2C tells no battery without changed firmware, which is never used: it is not a model here.
    #[test]
    fn the_ultimate_2c_is_not_read() {
        for product in [0x301B, 0x301C, 0x301D, 0x310A] {
            assert_eq!(find(0x2DC8, product), None);
        }
    }

    #[test]
    fn a_maker_alone_is_not_a_model() {
        assert_eq!(find(0x054C, 0x0268), None);
        assert_eq!(find(0x37D7, 0x0001), None);
    }
}
