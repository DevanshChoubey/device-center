//! HID devices on USB and on Bluetooth Low Energy on Windows, the part that is plain data: what a path says, what an error code means, and how
//! long a report must be. The calls are in `sys::hid`.
//!
//! Windows shows every top-level collection of a HID device as a device of its own, with its own path. Mice and
//! keyboards it keeps for itself: they cannot be opened for reading or writing, but a handle without either right
//! can still be had, and feature reports go through it.
//!
//! derived-doc (all read 2026-12-23, from the pages' sources in `MicrosoftDocs` on GitHub):
//! - windows-driver-docs c779498a, `hid/hid-architecture.md`, "HID clients supported in Windows": mouse and keyboard
//!   collections are opened exclusively; others can open them "without requesting read and write permissions".
//! - windows-driver-docs c779498a, `kernel/defining-i-o-control-codes.md`: a request defined with `FILE_ANY_ACCESS`
//!   is passed on whatever rights the handle has. [`GET_FEATURE`] and [`SET_FEATURE`] are.
//!
//! derived-upstream: libusb/hidapi 2df47a9c `windows/hid.c` (`hid_open_path`) and chromium/chromium a20ff08b47
//! `services/device/hid/hid_service_win.cc` both fall back to such a handle for mice and keyboards and exchange
//! feature reports through it.

use std::fmt;
use std::time::Duration;

/// `IOCTL_HID_SET_FEATURE`: device type 0x0B, function 100, `METHOD_IN_DIRECT`, `FILE_ANY_ACCESS`.
pub const SET_FEATURE: u32 = control_code(100, 1);
/// `IOCTL_HID_GET_FEATURE`: device type 0x0B, function 100, `METHOD_OUT_DIRECT`, `FILE_ANY_ACCESS`.
pub const GET_FEATURE: u32 = control_code(100, 2);
/// `IOCTL_HID_GET_INPUT_REPORT`: function 104, `METHOD_OUT_DIRECT`, `FILE_ANY_ACCESS`.
pub const GET_INPUT: u32 = control_code(104, 2);
/// `IOCTL_HID_SET_OUTPUT_REPORT`: function 101, `METHOD_IN_DIRECT`, `FILE_ANY_ACCESS`.
pub const SET_OUTPUT: u32 = control_code(101, 1);

/// `CTL_CODE(FILE_DEVICE_KEYBOARD, function, method, FILE_ANY_ACCESS)`; the access bits, 14 and 15, stay 0.
const fn control_code(function: u32, method: u32) -> u32 {
    (0x0B << 16) | (function << 2) | method
}

/// From here on a usage page is the maker's own.
const OWN_PAGES: u16 = 0xFF00;

/// Why a HID device could not be listed, opened or used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum HidFailure {
    /// Windows, or a program that holds the device for itself, does not let it be opened.
    #[error("Windows does not let this program open the device")]
    AccessDenied,
    /// It is no longer there.
    #[error("the device was unplugged")]
    Unplugged,
    /// What was opened is not the collection that was listed.
    #[error("the device is not the one that was found")]
    Changed,
    /// It is not a collection of the maker's own, so its input reports are never asked for.
    #[error("input reports are read only from a maker's own collection")]
    NotTheMakersOwn,
    /// The device did not finish a transfer in time.
    #[error("the device did not take or give the report in time")]
    TimedOut,
    /// A report does not fit what the collection declares.
    #[error("the report does not fit the device")]
    WrongLength,
    /// A Win32 error we do not map specially.
    #[error("Windows error {0}")]
    Win32(u32),
    /// A configuration manager error (`CONFIGRET`).
    #[error("Windows device list error {0}")]
    List(u32),
}

/// What a Win32 error code of an open or a transfer means.
///
/// derived-doc: MicrosoftDocs/win32, `Debug/system-error-codes--0-499-.md` and `--1000-1299-.md` (read 2026-12-23):
/// 2 and 3 file and path not found, 5 access denied, 32 used by another process, 55 the device is no longer
/// available, 1167 not connected. 433 (`ERROR_NO_SUCH_DEVICE`) and 1617 (`ERROR_DEVICE_REMOVED`): `windows` 0.62.2,
/// `Win32/Foundation/mod.rs`. Code 31 (`ERROR_GEN_FAILURE`) is not among them: a device that refuses a report gives
/// it too ([`settle`]).
#[must_use]
pub fn from_win32(code: u32) -> HidFailure {
    match code {
        5 | 32 => HidFailure::AccessDenied,
        2 | 3 | 55 | 433 | 1167 | 1617 => HidFailure::Unplugged,
        other => HidFailure::Win32(other),
    }
}

/// The failure of a transfer, once it is known whether the device is still listed: a transfer that was under way
/// when the device was pulled out can fail with a code that does not say so.
#[must_use]
pub fn settle(failure: HidFailure, still_listed: bool) -> HidFailure {
    match failure {
        HidFailure::Win32(_) | HidFailure::TimedOut if !still_listed => HidFailure::Unplugged,
        HidFailure::AccessDenied
        | HidFailure::Unplugged
        | HidFailure::Changed
        | HidFailure::NotTheMakersOwn
        | HidFailure::TimedOut
        | HidFailure::WrongLength
        | HidFailure::Win32(_)
        | HidFailure::List(_) => failure,
    }
}

/// The ids of a HID interface, on USB or on Bluetooth Low Energy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HidIds {
    /// USB vendor id.
    pub vendor: u16,
    /// USB product id.
    pub product: u16,
    /// The number of the USB interface; 0 on Bluetooth, which has none.
    pub interface: u8,
    /// Whether it is on Bluetooth Low Energy: then the ids are those the device has there.
    pub bluetooth: bool,
}

/// The HID service of Bluetooth Low Energy, as Windows puts it into names.
const HID_SERVICE: &str = "{00001812-0000-1000-8000-00805f9b34fb}";

impl HidIds {
    /// Reads them from a collection's path, `\\?\hid#vid_1532&pid_00ab&mi_00&col01#…#{…}`, in any letter case.
    /// `None` for a device that is not named that way, such as one on Bluetooth.
    ///
    /// derived-doc: windows-driver-docs c779498a, `hid/hidclass-hardware-ids-for-top-level-collections.md` (read
    /// 2026-12-23): `MI_` is there only when the device has several interfaces, `Col` only when the interface has
    /// several collections. A device with one interface numbers it 0 (USB 2.0, section 9.6.5: from zero).
    #[must_use]
    pub fn of_path(path: &str) -> Option<Self> {
        let path = path.to_ascii_lowercase();
        let mut parts = path.strip_prefix(r"\\?\hid#")?.split('#');
        let mut words = parts.next()?.split('&');
        let vendor = hex4(words.next()?.strip_prefix("vid_")?)?;
        let product = hex4(words.next()?.strip_prefix("pid_")?)?;
        let mut interface = None;
        for word in words {
            if let Some(number) = word.strip_prefix("mi_") {
                if number.len() != 2 || interface.is_some() {
                    return None;
                }
                interface = Some(u8::from_str_radix(number, 16).ok()?);
            }
        }
        Some(Self {
            vendor,
            product,
            interface: interface.unwrap_or(0),
            bluetooth: false,
        })
    }

    /// The same for a device on Bluetooth Low Energy, `\\?\hid#{00001812-…}_dev_vid&02046d_pid&b01d_rev&0016_…&col02#…`.
    /// The two digits before the vendor say who gave the number: 02, the USB makers' body. No other is taken.
    ///
    /// derived-doc (read 2026-12-24): sorrynofocus/MxErgoProbe `docs/start-chat-with-chat-gippity.md`, the paths of a
    /// real MX Ergo; `MertBak/battray` `src/providers/logitech.rs`, those of a Signature M650.
    #[must_use]
    pub fn of_bluetooth_path(path: &str) -> Option<Self> {
        let path = path.to_ascii_lowercase();
        let device = path.strip_prefix(r"\\?\hid#")?.split('#').next()?;
        let named = device.strip_prefix(HID_SERVICE)?;
        let ids = named.strip_prefix("_dev_vid&02")?;
        let (vendor, rest) = ids.split_once("_pid&")?;
        let product = rest.split(['_', '&']).next()?;
        Some(Self {
            vendor: hex4(vendor)?,
            product: hex4(product)?,
            interface: 0,
            bluetooth: true,
        })
    }

    /// Those of either kind of path.
    #[must_use]
    pub fn of_any_path(path: &str) -> Option<Self> {
        Self::of_path(path).or_else(|| Self::of_bluetooth_path(path))
    }
}

fn hex4(text: &str) -> Option<u16> {
    let plain = text.len() == 4 && text.bytes().all(|b| b.is_ascii_hexdigit());
    plain.then(|| u16::from_str_radix(text, 16).ok()).flatten()
}

/// The instance id of the USB device itself, in capitals, among the ids of a collection's parents (nearest first).
/// `None` when it does not hang on a USB device with these ids: a program can add HID devices that are none.
///
/// It tells the device from another of the same model on every run: Windows keeps an instance id over restarts, and
/// builds it from the serial number or, without one, from where the device is plugged in (derived-doc:
/// windows-driver-docs c779498a, `install/instance-ids.md`, read 2026-12-23).
#[must_use]
pub fn device(parents: &[String], ids: HidIds) -> Option<String> {
    if ids.bluetooth {
        bluetooth_device(parents, ids)
    } else {
        usb_device(parents, ids)
    }
}

/// [`device`] on Bluetooth Low Energy: the HID service of the device, whose instance id has its address.
fn bluetooth_device(parents: &[String], ids: HidIds) -> Option<String> {
    let service = HID_SERVICE.to_ascii_uppercase();
    let name = format!(
        r"BTHLEDEVICE\{service}_DEV_VID&02{:04X}_PID&{:04X}",
        ids.vendor, ids.product
    );
    parents.iter().map(|p| p.to_ascii_uppercase()).find(|p| {
        p.strip_prefix(&name)
            .is_some_and(|own| own.starts_with('_'))
    })
}

/// [`device`] on USB.
fn usb_device(parents: &[String], ids: HidIds) -> Option<String> {
    let device = format!(r"USB\VID_{:04X}&PID_{:04X}\", ids.vendor, ids.product);
    parents
        .iter()
        .map(|p| p.to_ascii_uppercase())
        .find(|p| p.strip_prefix(&device).is_some_and(|own| !own.is_empty()))
}

/// What a collection's preparsed data say of it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HidCaps {
    /// Its usage page.
    pub page: u16,
    /// Its usage.
    pub usage: u16,
    /// The length of its longest input report, with the byte for the number; 0 when it has none.
    pub input: usize,
    /// The same for output reports.
    pub output: usize,
    /// The same for feature reports.
    pub feature: usize,
    /// The numbers of the output reports, as far as Windows names them; only 0 when they have none.
    pub output_numbers: Vec<u8>,
    /// The same for feature reports. A report of constant bits only may be missing.
    pub feature_numbers: Vec<u8>,
    /// What is in its reports, in, out and feature: usage page, and the first and last usage. The two are the same for one usage.
    pub usages: Vec<(u16, u16, u16)>,
    /// The version of the device, on USB its `bcdDevice`. derived-doc: MicrosoftDocs/windows-driver-docs-ddi, `hidsdi/ns-hidsdi-_hidd_attributes.md`:
    /// `VersionNumber` "specifies the manufacturer's revision number for a `HIDClass` device".
    pub version: Option<u16>,
}

impl HidCaps {
    /// Whether it is a collection of the maker's own: nothing that is typed or moved goes through it.
    #[must_use]
    pub fn is_the_makers_own(&self) -> bool {
        self.page >= OWN_PAGES
    }

    /// Whether its feature reports have no numbers and `length` bytes.
    #[must_use]
    pub fn has_plain_feature(&self, length: usize) -> bool {
        length.checked_add(1) == Some(self.feature) && self.feature_numbers.iter().all(|n| *n == 0)
    }

    /// Whether it has each of the numbered feature `reports` (number, length without it). Windows tells the length
    /// of the longest one only.
    #[must_use]
    pub fn has_numbered_features(&self, reports: &[(u8, usize)]) -> bool {
        let longest = reports.iter().map(|r| r.1).max();
        longest.is_some_and(|l| l.checked_add(1).is_some_and(|l| l <= self.feature))
            && reports.iter().all(|r| self.feature_numbers.contains(&r.0))
    }

    /// Whether it takes output report `number` (0: its reports have no numbers).
    #[must_use]
    pub fn takes_output(&self, number: u8) -> bool {
        self.output > 1 && self.output_numbers.contains(&number)
    }
}

/// A collection that is plugged in.
#[derive(Clone, PartialEq, Eq)]
pub struct HidCollection {
    /// The path it is opened by.
    pub path: String,
    /// The ids of the device and its interface.
    pub ids: HidIds,
    /// [`device`]. Personal data: it can be the serial number or the Bluetooth address.
    pub usb: String,
    /// What it declares.
    pub caps: HidCaps,
}

impl fmt::Debug for HidCollection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Without the path and the instance id: both tell this very device from others (rule D7).
        f.debug_struct("HidCollection")
            .field("ids", &self.ids)
            .field("caps", &self.caps)
            .finish_non_exhaustive()
    }
}

/// `report`, which starts with its number, filled up with zeros to the `declared` length: Windows takes a report
/// only in the length of the collection's longest one. `None` when it is empty or too long.
///
/// derived-upstream: libusb/hidapi 2df47a9c `windows/hid.c` (`hid_write`, `hid_send_feature_report`).
#[must_use]
pub fn padded(report: &[u8], declared: usize) -> Option<Vec<u8>> {
    if report.is_empty() || report.len() > declared {
        return None;
    }
    let mut out = report.to_vec();
    out.resize(declared, 0);
    Some(out)
}

/// The data of a feature report without number, from the `buffer` Windows filled: its first byte stands for the
/// number, and is not in the `count` of bytes that came (derived-upstream: libusb/hidapi 2df47a9c `windows/hid.c`
/// `hid_get_report`; chromium/chromium a20ff08b47 `services/device/hid/hid_connection_win.cc`
/// `OnReadFeatureComplete`). What did not come is not made up.
#[must_use]
pub fn feature_data(buffer: &[u8], count: usize) -> Vec<u8> {
    buffer.iter().skip(1).take(count).copied().collect()
}

/// `limit` in whole milliseconds for a wait of Windows, rounded up. Never `INFINITE` (`u32::MAX`).
#[must_use]
pub fn wait_ms(limit: Duration) -> u32 {
    let ms = limit.as_nanos().div_ceil(1_000_000);
    u32::try_from(ms).unwrap_or(u32::MAX).min(u32::MAX - 1)
}

/// The strings of a list in which each ends with a zero, and the list with one more.
#[must_use]
pub fn strings(list: &[u16]) -> Vec<String> {
    list.split(|c| *c == 0)
        .take_while(|s| !s.is_empty())
        .filter_map(|s| String::from_utf16(s).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const HID: &str = "{4d1e55b2-f16f-11cf-88cb-001111000030}";

    fn ids(vendor: u16, product: u16, interface: u8) -> HidIds {
        HidIds {
            vendor,
            product,
            interface,
            bluetooth: false,
        }
    }

    // derived-doc: windows-driver-docs c779498a hid/hidclass-hardware-ids-for-top-level-collections.md, cases 1 to
    // 4 (read 2026-12-23). The instance parts are made up.
    #[test]
    fn a_path_names_the_device_and_the_interface() {
        for (device, expected) in [
            ("VID_1532&PID_00AB", ids(0x1532, 0x00AB, 0)),
            ("VID_1532&PID_00AB&Col02", ids(0x1532, 0x00AB, 0)),
            ("vid_1532&pid_00ab&mi_02", ids(0x1532, 0x00AB, 2)),
            ("VID_3151&PID_5038&MI_1F&Col05", ids(0x3151, 0x5038, 0x1F)),
        ] {
            let path = format!(r"\\?\HID#{device}#8&0&0&0000#{HID}");
            assert_eq!(HidIds::of_path(&path), Some(expected), "{device}");
        }
    }

    #[test]
    fn another_path_is_not_read_as_a_usb_device() {
        for path in [
            "",
            r"\\?\hid",
            r"\\?\usb#vid_1532&pid_00ab#1#{}",
            // Bluetooth, classic and Low Energy, and a touchpad on I2C.
            r"\\?\hid#{00001124-0000-1000-8000-00805f9b34fb}_vid&00021532_pid&00ab#8&0&0&0000#{}",
            r"\\?\hid#{00001812-0000-1000-8000-00805f9b34fb}&dev_vid&021532_pid&00ab#8&0&0&0000#{}",
            r"\\?\hid#elan0001&col01#5&0&0&0000#{}",
            r"\\?\hid#vid_1532#1#{}",
            r"\\?\hid#vid_+532&pid_00ab#1#{}",
            r"\\?\hid#vid_01532&pid_00ab#1#{}",
            r"\\?\hid#vid_1532&pid_00ab&mi_zz#1#{}",
            r"\\?\hid#vid_1532&pid_00ab&mi_00&mi_01#1#{}",
        ] {
            assert_eq!(HidIds::of_path(path), None, "{path}");
        }
    }

    // derived-doc: see `of_bluetooth_path` (read 2026-12-24). The addresses and instance parts are made up.
    #[test]
    fn a_device_on_bluetooth_low_energy_is_named_by_its_service() {
        let service = "{00001812-0000-1000-8000-00805f9b34fb}";
        let on_bluetooth = |product| HidIds {
            bluetooth: true,
            ..ids(0x046D, product, 0)
        };
        for (device, product) in [
            (
                "_dev_vid&02046d_pid&b01d_rev&0016_020000000001&col02",
                0xB01D,
            ),
            ("_Dev_VID&02046d_PID&b02a", 0xB02A),
        ] {
            let path = format!(r"\\?\HID#{service}{device}#9&0&0&0001#{HID}");
            assert_eq!(
                HidIds::of_bluetooth_path(&path),
                Some(on_bluetooth(product))
            );
            assert_eq!(HidIds::of_any_path(&path), Some(on_bluetooth(product)));
            assert_eq!(HidIds::of_path(&path), None);
        }
        for path in [
            // USB; a number of the Bluetooth body; classic Bluetooth; cut off.
            r"\\?\hid#vid_046d&pid_b01d#1#{}".to_owned(),
            format!(r"\\?\hid#{service}_dev_vid&01046d_pid&b01d#1#{HID}"),
            r"\\?\hid#{00001124-0000-1000-8000-00805f9b34fb}_vid&0002046d_pid&b342#1#{}".to_owned(),
            format!(r"\\?\hid#{service}_dev_vid&02046d"),
        ] {
            assert_eq!(HidIds::of_bluetooth_path(&path), None, "{path}");
        }
        let parents = [
            r"BTHLEDEVICE\{00001812-0000-1000-8000-00805F9B34FB}_DEV_VID&02046D_PID&B034_REV&0012_020000000001\8&0&0&0015"
                .to_owned(),
            r"BTHLE\DEV_020000000001\7&0&0&020000000001".to_owned(),
        ];
        assert_eq!(
            super::device(&parents, on_bluetooth(0xB034)).as_ref(),
            parents.first()
        );
        assert_eq!(super::device(&parents, on_bluetooth(0xB033)), None);
        assert_eq!(super::device(&parents, ids(0x046D, 0xB034, 0)), None);
    }

    // derived-doc: windows-driver-docs c779498a install/standard-usb-identifiers.md (read 2026-12-23): an interface
    // of a device with several has `&MI_xx`, the device has not. The instance ids are made up.
    #[test]
    fn the_usb_device_is_found_above_its_interface() {
        let parents = [
            r"USB\VID_1532&PID_00AB&MI_00\6&0&0&0000".to_owned(),
            r"USB\VID_1532&PID_00ab\5&made&up&4".to_owned(),
            r"USB\ROOT_HUB30\4&0&0&0".to_owned(),
        ];
        let found = usb_device(&parents, ids(0x1532, 0x00AB, 0));
        assert_eq!(found.as_deref(), Some(r"USB\VID_1532&PID_00AB\5&MADE&UP&4"));
        assert_eq!(usb_device(&parents, ids(0x1532, 0x00AA, 0)), None);
        assert_eq!(usb_device(&parents[..1], ids(0x1532, 0x00AB, 0)), None);
        let made = [r"ROOT\VIRTUALHID\0000".to_owned()];
        assert_eq!(usb_device(&made, ids(0x1532, 0x00AB, 0)), None);
    }

    // derived-doc: hidclass.h as documented (functions 100, METHOD_IN_DIRECT 1, METHOD_OUT_DIRECT 2,
    // FILE_ANY_ACCESS 0) and libusb/hidapi 2df47a9c windows/hidapi_hidclass.h lines 45 to 51.
    #[test]
    fn feature_requests_need_no_access_right() {
        assert_eq!((SET_FEATURE, GET_FEATURE), (0x000B_0191, 0x000B_0192));
        // IOCTL_HID_GET_INPUT_REPORT is HID_OUT_CTL_CODE(104) there (lines 45 to 51 of the same header).
        assert_eq!(GET_INPUT, 0x000B_01A2);
        // IOCTL_HID_SET_OUTPUT_REPORT is HID_IN_CTL_CODE(101).
        assert_eq!(SET_OUTPUT, 0x000B_0195);
        for code in [SET_FEATURE, GET_FEATURE, SET_OUTPUT] {
            assert_eq!((code >> 14) & 3, 0);
        }
    }

    // derived-doc: see `from_win32`.
    #[test]
    fn denied_unplugged_and_other_errors_are_told_apart() {
        for code in [5, 32] {
            assert_eq!(from_win32(code), HidFailure::AccessDenied);
        }
        for code in [2, 3, 55, 433, 1167, 1617] {
            assert_eq!(from_win32(code), HidFailure::Unplugged);
        }
        for code in [1, 31, 87, 121, 995] {
            assert_eq!(from_win32(code), HidFailure::Win32(code));
        }
    }

    #[test]
    fn a_failed_transfer_of_a_device_that_is_gone_is_unplugged() {
        for failure in [HidFailure::Win32(31), HidFailure::TimedOut] {
            assert_eq!(settle(failure, true), failure);
            assert_eq!(settle(failure, false), HidFailure::Unplugged);
        }
        for failure in [HidFailure::AccessDenied, HidFailure::WrongLength] {
            assert_eq!(settle(failure, false), failure);
        }
    }

    #[test]
    fn a_plain_feature_report_has_the_exact_length_and_no_number() {
        let caps = |feature, numbers: &[u8]| HidCaps {
            feature,
            feature_numbers: numbers.to_vec(),
            ..HidCaps::default()
        };
        // A report of constant bits only: Windows may name no number.
        assert!(caps(91, &[]).has_plain_feature(90));
        assert!(caps(91, &[0]).has_plain_feature(90));
        assert!(!caps(91, &[4]).has_plain_feature(90));
        assert!(!caps(90, &[0]).has_plain_feature(90));
        assert!(!caps(0, &[]).has_plain_feature(usize::MAX));
    }

    #[test]
    fn a_report_is_filled_up_and_never_cut() {
        assert_eq!(padded(&[1, 2], 4), Some(vec![1, 2, 0, 0]));
        assert_eq!(padded(&[1, 2], 2), Some(vec![1, 2]));
        assert_eq!(padded(&[1, 2, 3], 2), None);
        assert_eq!(padded(&[], 2), None);
    }

    #[test]
    fn a_feature_report_has_only_what_came() {
        let buffer = [0, 1, 2, 3];
        assert_eq!(feature_data(&buffer, 3), [1, 2, 3]);
        assert_eq!(feature_data(&buffer, 2), [1, 2]);
        assert_eq!(feature_data(&buffer, 9), [1, 2, 3]);
        assert_eq!(feature_data(&buffer, 0), [0u8; 0]);
        assert_eq!(feature_data(&[], 1), [0u8; 0]);
    }

    #[test]
    fn a_wait_ends() {
        assert_eq!(wait_ms(Duration::ZERO), 0);
        assert_eq!(wait_ms(Duration::from_micros(1)), 1);
        assert_eq!(wait_ms(Duration::from_millis(250)), 250);
        assert_eq!(wait_ms(Duration::MAX), u32::MAX - 1);
    }

    #[test]
    fn a_list_of_strings_ends_at_the_empty_one() {
        let list: Vec<u16> = "a\0bc\0\0x\0".encode_utf16().collect();
        assert_eq!(strings(&list), ["a", "bc"]);
        assert_eq!(strings(&[0]), [""; 0]);
        assert_eq!(strings(&[]), [""; 0]);
    }

    #[test]
    fn what_tells_a_device_from_others_is_not_in_debug_output() {
        let collection = HidCollection {
            path: "made-up-path".to_owned(),
            ids: ids(0x1532, 0x00AB, 0),
            usb: "made-up-serial".to_owned(),
            caps: HidCaps::default(),
        };
        assert!(!format!("{collection:?}").contains("made-up"));
    }
}
