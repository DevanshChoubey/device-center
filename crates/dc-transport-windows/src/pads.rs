//! Game controllers on Windows, the part that is plain data: what a path says, and what the ids of the devices above
//! a controller say. The calls are in `sys::pads`.
//!
//! A controller on Bluetooth keeps its devices in Windows' list while it is off, so what says that it is connected is a
//! property of its own ([`IS_CONNECTED`]).

use std::fmt;

use crate::hid::{HidCaps, HidIds};

/// The property in which Windows keeps the battery of a Bluetooth device, a percentage in one byte. Windows' own
/// settings show it.
///
/// derived-upstream (read 2026-12-28; it is in no header of Microsoft's): k0te1ch/powerpeek fb99df21
/// `src/battery/PnpBatteryProvider.cpp`, BigTiger12688/BatteryHub 7d0be89e `src/windows_devices/bluetooth.rs`, and
/// DillanCidral/Joule 0c6d1ffc `Providers/BluetoothPnpProvider.cs`.
pub const BATTERY: (u128, u32) = (0x104E_A319_6EE2_4701_BD47_8DDB_F425_BBE5, 2);
/// Whether a Bluetooth device is connected: a boolean, any value but 0 for yes. The same sources.
pub const IS_CONNECTED: (u128, u32) = (0x83DA_6326_97A6_4088_9453_A192_3F57_3B29, 15);

/// How a controller is connected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadLink {
    /// By a cable or a receiver on USB.
    Usb,
    /// By Bluetooth.
    Bluetooth,
}

/// A controller, or the control interface of a receiver, that Windows lists.
#[derive(Clone, PartialEq, Eq)]
pub struct RawPad {
    /// The path it is opened by.
    pub path: String,
    /// The USB ids of the device, and its interface.
    pub ids: HidIds,
    /// How it is connected.
    pub link: PadLink,
    /// What tells it from another of its model on every run: the instance id of its device. Personal data (rule D7).
    pub device: String,
    /// The Bluetooth address, for one that has one. Personal data.
    pub address: Option<[u8; 6]>,
    /// What Windows says about whether it is connected.
    pub connected: Option<bool>,
    /// The level that Windows keeps for it.
    pub battery: Option<u8>,
    /// What it declares.
    pub caps: HidCaps,
}

impl RawPad {
    /// Whether it is what games use: a joystick (0001:0004) or a gamepad (0001:0005).
    #[must_use]
    pub fn is_for_games(&self) -> bool {
        is_for_games(&self.caps)
    }
}

/// The usages of HID Usage Tables, "Generic Desktop Page": 04 joystick, 05 gamepad.
pub(crate) fn is_for_games(caps: &HidCaps) -> bool {
    caps.page == 0x01 && matches!(caps.usage, 0x04 | 0x05)
}

impl fmt::Debug for RawPad {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Without the path, the instance id and the address (rule D7).
        f.debug_struct("RawPad")
            .field("ids", &self.ids)
            .field("link", &self.link)
            .field("connected", &self.connected)
            .field("battery", &self.battery)
            .finish_non_exhaustive()
    }
}

/// A place of `XInput`: the ids of its controller, if Windows tells them, and its battery's type and level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slot {
    /// 0 to 3.
    pub place: u8,
    /// Vendor and product id.
    pub ids: Option<(u16, u16)>,
    /// `BatteryType`.
    pub kind: u8,
    /// `BatteryLevel`.
    pub level: u8,
}

/// How the path of a device on classic Bluetooth starts: the HID service, and who gave its vendor number.
const CLASSIC: &str = r"\\?\hid#{00001124-0000-1000-8000-00805f9b34fb}_vid&0002";

/// The ids and the link in the path of a HID collection, in any letter case.
///
/// USB and Bluetooth Low Energy as in [`HidIds::of_any_path`]. On classic Bluetooth the service is another one and
/// `dev_` is missing: `\\?\hid#{00001124-…}_vid&0002054c_pid&0ce6#…`. `0002` before the vendor says who gave the number,
/// the USB makers' body, as `02` does on Low Energy; no other is taken.
///
/// derived-upstream (read 2026-12-28): libsdl-org/SDL d5392244, `src/hidapi/windows/test/data/046D_B010_0002_0001.pp_data`,
/// the path of a real mouse, and `BigTiger12688/BatteryHub` 7d0be89e, `device-library/rules/sony.json`, `_VID&0002054C_`.
#[must_use]
pub fn ids_of(path: &str) -> Option<(HidIds, PadLink)> {
    if let Some(ids) = HidIds::of_any_path(path) {
        let link = if ids.bluetooth {
            PadLink::Bluetooth
        } else {
            PadLink::Usb
        };
        return Some((ids, link));
    }
    let path = path.to_ascii_lowercase();
    let device = path.strip_prefix(CLASSIC)?.split('#').next()?;
    let (vendor, rest) = device.split_once("_pid&")?;
    let hex4 = |text: &str| {
        let plain = text.len() == 4 && text.bytes().all(|b| b.is_ascii_hexdigit());
        plain.then(|| u16::from_str_radix(text, 16).ok()).flatten()
    };
    let ids = HidIds {
        vendor: hex4(vendor)?,
        product: hex4(rest.split(['_', '&']).next()?)?,
        interface: 0,
        bluetooth: true,
    };
    Some((ids, PadLink::Bluetooth))
}

/// The Bluetooth address in the instance ids of the devices above a collection, nearest first: `BTHLE\DEV_<address>\…`,
/// `BTHENUM\DEV_<address>\…`, or at the end of a classic service, `BTHENUM\{…}…\…&<address>_C00000000`.
#[must_use]
pub fn address_of(parents: &[String]) -> Option<[u8; 6]> {
    parents.iter().find_map(|id| {
        let id = id.to_ascii_uppercase();
        let device = ["BTHLE\\DEV_", "BTHENUM\\DEV_"]
            .iter()
            .find_map(|start| id.strip_prefix(start)?.get(..12).map(str::to_owned));
        let service = || {
            let last = id.strip_prefix("BTHENUM\\{")?.rsplit('&').next()?;
            Some(last.split_once("_C")?.0.to_owned())
        };
        address(&device.or_else(service)?)
    })
}

fn address(text: &str) -> Option<[u8; 6]> {
    if text.len() != 12 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let number = u64::from_str_radix(text, 16).ok()?;
    let [_, _, address @ ..] = number.to_be_bytes();
    // A device of a program's own making has none.
    (address != [0; 6]).then_some(address)
}

/// The instance id that stays the same for the device: the nearest one of a bus that devices are connected to.
#[must_use]
pub fn device_of(parents: &[String]) -> Option<String> {
    parents.iter().map(|p| p.to_ascii_uppercase()).find(|p| {
        ["USB\\VID_", "BTHENUM\\", "BTHLEDEVICE\\", "BTHLE\\"]
            .iter()
            .any(|bus| p.starts_with(bus))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(vendor: u16, product: u16, bluetooth: bool) -> HidIds {
        HidIds {
            vendor,
            product,
            interface: 0,
            bluetooth,
        }
    }

    // derived-upstream: the forms are those of the sources at `ids_of`; the instance numbers are made up (rule E8).
    #[test]
    fn a_path_tells_the_ids_and_the_link() {
        let class = "#{4d1e55b2-f16f-11cf-88cb-001111000030}";
        let classic = format!(
            r"\\?\HID#{{00001124-0000-1000-8000-00805F9B34FB}}_VID&0002054C_PID&0CE6#8&0&0&0000{class}"
        );
        assert_eq!(
            ids_of(&classic),
            Some((ids(0x054C, 0x0CE6, true), PadLink::Bluetooth))
        );
        let with_xinput = format!(
            r"\\?\hid#{{00001124-0000-1000-8000-00805f9b34fb}}_vid&0002045e_pid&02fd&ig_00#8&0&0&0000{class}"
        );
        assert_eq!(
            ids_of(&with_xinput),
            Some((ids(0x045E, 0x02FD, true), PadLink::Bluetooth))
        );
        let low_energy = format!(
            r"\\?\hid#{{00001812-0000-1000-8000-00805f9b34fb}}_dev_vid&02045e_pid&0b13_rev&0509_020000000001&ig_00#9&0&0&0000{class}"
        );
        assert_eq!(
            ids_of(&low_energy),
            Some((ids(0x045E, 0x0B13, true), PadLink::Bluetooth))
        );
        let usb = format!(r"\\?\hid#vid_054c&pid_0ce6&mi_03#8&0&0&0000{class}");
        let (found, link) = ids_of(&usb).unwrap();
        assert_eq!(
            (found.vendor, found.product, found.interface, link),
            (0x054C, 0x0CE6, 3, PadLink::Usb)
        );
    }

    #[test]
    fn a_number_of_another_body_and_other_paths_are_not_taken() {
        for path in [
            r"\\?\hid#{00001124-0000-1000-8000-00805f9b34fb}_vid&0001054c_pid&0ce6#1",
            r"\\?\hid#{00001124-0000-1000-8000-00805f9b34fb}_localmfg&0002#1",
            r"\\?\hid#{0000110b-0000-1000-8000-00805f9b34fb}_vid&0002054c_pid&0ce6#1",
            r"\\?\hid#virtualdevice#1",
            "",
        ] {
            assert_eq!(ids_of(path), None, "{path}");
        }
    }

    #[test]
    fn the_address_is_found_above_a_collection() {
        let of =
            |ids: &[&str]| address_of(&ids.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>());
        let made_up = Some([0x02, 0, 0, 0, 0, 0x01]);
        assert_eq!(
            of(&[
                r"BTHLEDEVICE\{00001812-0000-1000-8000-00805F9B34FB}_DEV_VID&02045E_PID&0B13\9&0&0&0001",
                r"BTHLE\Dev_020000000001\8&0&0&020000000001",
            ]),
            made_up
        );
        assert_eq!(
            of(&[
                r"BTHENUM\{00001124-0000-1000-8000-00805f9b34fb}_VID&0002054c_PID&0ce6\7&0&0&020000000001_C00000000"
            ]),
            made_up
        );
        assert_eq!(of(&[r"USB\VID_054C&PID_0CE6&MI_03\7&0&0&0003"]), None);
        assert_eq!(
            of(&[r"BTHENUM\{00001124-0000-1000-8000-00805f9b34fb}\7&0&0&000000000000_00000002"]),
            None
        );
    }

    #[test]
    fn nothing_personal_is_in_debug_output() {
        let pad = RawPad {
            path: "MADE-UP-PATH".to_owned(),
            ids: ids(0x045E, 0x0B13, true),
            link: PadLink::Bluetooth,
            device: "MADE-UP-DEVICE".to_owned(),
            address: Some([0x02, 0, 0, 0, 0, 0xAB]),
            connected: Some(true),
            battery: Some(50),
            caps: HidCaps::default(),
        };
        let text = format!("{pad:?}");
        assert!(!text.contains("MADE-UP") && !text.contains("171"), "{text}");
    }
}
