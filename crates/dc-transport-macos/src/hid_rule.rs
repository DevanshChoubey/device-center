//! Pure decisions about USB HID devices (mice and keyboards) on macOS: what may be opened, what may be listened
//! to, and what a failure means. The calls themselves are in `sys::hid`.
//!
//! When macOS asks for the "Input Monitoring" permission. derived-doc, read 2026-12-23, Apple's published source:
//!
//! - `apple-oss-distributions/IOHIDFamily` 777ccd96, `IOHIDFamily/IOHIDDevice.cpp` L527-L531: the kernel marks a
//!   device that has a keyboard, mouse or touchpad collection with `RequiresTCCAuthorization`.
//! - The same, `IOHIDLib/IOHIDDeviceClass.m` L495-L536: opening a marked device (and reading its elements) calls
//!   `IOHIDRequestAccess`, which shows the question if it was never answered, and fails with
//!   `kIOReturnNotPermitted` without the permission. It does not matter which reports are wanted afterwards.
//! - `apple-oss-distributions/IOKitUser` 323ead89, `hidsystem.subproj/IOHIDLib.c` L117-L180: `IOHIDCheckAccess` only
//!   looks; `IOHIDRequestAccess` asks, and waits for the answer.
//!
//! So a marked device is opened only after `IOHIDCheckAccess` said that the permission is there: opening then
//! asks nothing. Properties are read from the IO registry, which needs no permission.

use std::collections::VecDeque;
use std::fmt;
use std::time::Duration;

/// How long one call to a device may take before its caller gets [`HidFailure::TimedOut`]. Behaviour defined here.
pub const HID_CALL_TIMEOUT: Duration = Duration::from_secs(3);
/// The longest input report that is taken.
pub const HID_REPORT_MAX: usize = 4096;
/// Input reports that may wait to be read. More are dropped.
const WAITING: usize = 64;
/// From here on a usage page is the maker's own.
const OWN_PAGES: u32 = 0xFF00;
/// Keyboard, mouse and touchpad: page and usage (module docs).
const PROTECTED: [(u32, u32); 3] = [(0x01, 0x06), (0x01, 0x02), (0x0D, 0x05)];

/// A HID device as the IO registry describes it. On USB there is one for each interface.
#[derive(Clone, PartialEq, Eq)]
pub struct RawHid {
    /// Its registry entry. Another one after it was plugged in again; never used twice while the Mac runs.
    pub entry: u64,
    /// Vendor id.
    pub vendor: u16,
    /// Product id.
    pub product: u16,
    /// Whether it is on USB.
    pub usb: bool,
    /// The number of its USB interface.
    pub interface: Option<u8>,
    /// Where it is plugged in (`LocationID`): the same for the same port.
    pub location: Option<u32>,
    /// Its serial number. Personal data (rule D7).
    pub serial: Option<String>,
    /// Its version, on USB the `bcdDevice` (`VersionNumber`). derived-doc: `apple-oss-distributions/IOHIDFamily` 777ccd96,
    /// `IOHIDFamily/IOHIDKeys.h`, `kIOHIDVersionNumberKey`.
    pub version: Option<u16>,
    /// Its report descriptor.
    pub descriptor: Vec<u8>,
    /// Page and usage of its collections (`DeviceUsagePairs`).
    pub usages: Vec<(u32, u32)>,
}

impl fmt::Debug for RawHid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Without the serial number and the place (rule D7).
        f.debug_struct("RawHid")
            .field("vendor", &self.vendor)
            .field("product", &self.product)
            .field("interface", &self.interface)
            .finish_non_exhaustive()
    }
}

/// Where the "Input Monitoring" permission of this program stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputAccess {
    /// It was given.
    Granted,
    /// It was refused, or taken back.
    Denied,
    /// Nobody was asked yet.
    NotAsked,
}

/// What an open device is used for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HidUse {
    /// Its feature reports. No input report is received.
    Features,
    /// Output reports and the input reports that answer them. Only for a device whose every collection is the
    /// maker's own.
    Reports,
    /// The same, for a device that the caller knows by name and whose descriptor it has read: its only collection is 0001:0000, "undefined", and nothing
    /// in it is typed or moved.
    UndefinedReports,
}

/// Why a HID device could not be listed, opened or used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum HidFailure {
    /// It has a mouse, keyboard or touchpad collection, and this program has no "Input Monitoring" permission.
    #[error("macOS needs the Input Monitoring permission for this device")]
    NeedsPermission,
    /// It is not there any more.
    #[error("the device was unplugged")]
    Gone,
    /// Another program has it for itself.
    #[error("another program keeps this device for itself")]
    InUse,
    /// It also carries what is typed or moved, so its input reports are not received.
    #[error("this device also carries what is typed or moved")]
    CarriesInput,
    /// macOS or the device did not answer in time.
    #[error("the device did not answer in time")]
    TimedOut,
    /// The thread of the device could not start, or ended.
    #[error("the thread of the device stopped")]
    Stopped,
    /// An `IOReturn` that has no meaning of its own here.
    #[error("macOS error 0x{0:08X}")]
    IoReturn(u32),
}

/// Whether macOS wants the "Input Monitoring" permission before the device is opened: `marked` is the kernel's own
/// word. The usages are looked at as well, and a device without any counts as one that needs it: being wrong here
/// would show the question to somebody who did nothing.
#[must_use]
pub fn needs_input_monitoring(marked: bool, usages: &[(u32, u32)]) -> bool {
    marked || usages.is_empty() || usages.iter().any(|u| PROTECTED.contains(u))
}

/// Whether the device may be opened now for `purpose`, without macOS asking anything.
///
/// # Errors
/// [`HidFailure::CarriesInput`] and [`HidFailure::NeedsPermission`].
pub fn may_open(
    purpose: HidUse,
    needs_permission: bool,
    usages: &[(u32, u32)],
    access: InputAccess,
) -> Result<(), HidFailure> {
    let own = !usages.is_empty() && usages.iter().all(|(page, _)| *page >= OWN_PAGES);
    match (purpose, access) {
        (HidUse::Reports, _) if !own => Err(HidFailure::CarriesInput),
        (HidUse::UndefinedReports, _) if usages != [(0x01, 0x00)] => Err(HidFailure::CarriesInput),
        (_, InputAccess::Denied | InputAccess::NotAsked) if needs_permission => {
            Err(HidFailure::NeedsPermission)
        }
        (HidUse::Features | HidUse::Reports | HidUse::UndefinedReports, _) => Ok(()),
    }
}

/// What an `IOReturn` means; `None` is success. `there` is whether the device is still in the registry, and
/// `needs_permission` as [`needs_input_monitoring`] said.
///
/// derived-doc: `apple-oss-distributions/xnu`, `iokit/IOKit/IOReturn.h` (as in `error.rs`). What each code means
/// for a HID device: `IOHIDFamily` 777ccd96, `IOHIDLibUserClient.cpp` L700-L727 and L1994-L1998.
#[must_use]
pub fn hid_failure(code: i32, there: bool, needs_permission: bool) -> Option<HidFailure> {
    match code.cast_unsigned() {
        0 => None,
        _ if !there => Some(HidFailure::Gone),
        0xE000_02C0 | 0xE000_02D7 | 0xE000_02D9 => Some(HidFailure::Gone),
        0xE000_02C5 => Some(HidFailure::InUse),
        0xE000_02D6 => Some(HidFailure::TimedOut),
        // Without the mark it is another refusal, such as for a person who is not at the screen: the permission
        // would not help, so it is not named.
        0xE000_02E2 if needs_permission => Some(HidFailure::NeedsPermission),
        other => Some(HidFailure::IoReturn(other)),
    }
}

/// The number and the bytes `IOHIDDeviceSetReport` takes for an output report that starts with its number: macOS
/// wants the number in front only where the device numbers its reports. `None` for an empty one.
#[must_use]
pub fn outgoing(report: &[u8]) -> Option<(u8, &[u8])> {
    match report.split_first() {
        Some((0, rest)) => Some((0, rest)),
        Some((number, _)) => Some((*number, report)),
        None => None,
    }
}

/// Input reports that came and were not read yet.
#[derive(Debug, Default)]
pub struct WaitingReports(VecDeque<Vec<u8>>);

impl WaitingReports {
    /// One came. It is dropped when too many wait or it is too long.
    pub fn push(&mut self, report: &[u8]) {
        if self.0.len() < WAITING && report.len() <= HID_REPORT_MAX {
            self.0.push_back(report.to_vec());
        }
    }

    /// The oldest.
    pub fn pop(&mut self) -> Option<Vec<u8>> {
        self.0.pop_front()
    }

    /// Forgets them all, and overwrites them: they can say what somebody else asked the device.
    pub fn clear(&mut self) {
        for mut report in self.0.drain(..) {
            overwrite(&mut report);
        }
    }
}

impl Drop for WaitingReports {
    fn drop(&mut self) {
        self.clear();
    }
}

/// Puts zeros into `bytes`, also where nobody reads them afterwards.
pub fn overwrite(bytes: &mut [u8]) {
    bytes.fill(0);
    std::hint::black_box(bytes);
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOUSE: (u32, u32) = (1, 2);
    const VENDOR: (u32, u32) = (0xFFFF, 2);

    // derived-doc: IOHIDDevice.cpp L527-L531 (module docs).
    #[test]
    fn a_mouse_keyboard_or_touchpad_needs_the_permission() {
        for usage in [MOUSE, (1, 6), (0x0D, 5)] {
            assert!(needs_input_monitoring(false, &[VENDOR, usage]));
        }
        assert!(!needs_input_monitoring(false, &[VENDOR, (0x0C, 1)]));
        assert!(needs_input_monitoring(true, &[VENDOR]));
        assert!(needs_input_monitoring(false, &[]));
    }

    #[test]
    fn nothing_that_macos_would_ask_about_is_opened() {
        let open = |needs, access| may_open(HidUse::Features, needs, &[MOUSE], access);
        for access in [InputAccess::Denied, InputAccess::NotAsked] {
            assert_eq!(open(true, access), Err(HidFailure::NeedsPermission));
            assert_eq!(open(false, access), Ok(()));
        }
        assert_eq!(open(true, InputAccess::Granted), Ok(()));
    }

    #[test]
    fn what_is_typed_or_moved_is_not_received_even_with_the_permission() {
        let listen = |usages: &[_]| may_open(HidUse::Reports, false, usages, InputAccess::Granted);
        assert_eq!(listen(&[VENDOR]), Ok(()));
        for usages in [&[VENDOR, MOUSE][..], &[VENDOR, (0x0C, 1)], &[]] {
            assert_eq!(listen(usages), Err(HidFailure::CarriesInput));
        }
        assert_eq!(listen(&[(1, 0)]), Err(HidFailure::CarriesInput));
        let named = |usages: &[_]| {
            let access = InputAccess::Granted;
            may_open(HidUse::UndefinedReports, false, usages, access)
        };
        assert_eq!(named(&[(1, 0)]), Ok(()));
        for usages in [
            &[VENDOR][..],
            &[MOUSE],
            &[(1, 0), (1, 6)],
            &[(1, 0), VENDOR],
            &[],
        ] {
            assert_eq!(named(usages), Err(HidFailure::CarriesInput));
        }
    }

    // derived-doc: IOReturn.h.
    #[test]
    fn the_failures_are_told_apart() {
        let code = |low: u32| (0xE000_0000 | low).cast_signed();
        assert_eq!(hid_failure(0, false, true), None);
        for low in [0x2C0, 0x2D7, 0x2D9] {
            assert_eq!(hid_failure(code(low), true, true), Some(HidFailure::Gone));
        }
        // Whatever it says, a device that is not there was unplugged.
        assert_eq!(
            hid_failure(code(0x2E2), false, true),
            Some(HidFailure::Gone)
        );
        let there = |low, needs| hid_failure(code(low), true, needs);
        assert_eq!(there(0x2E2, true), Some(HidFailure::NeedsPermission));
        assert_eq!(there(0x2E2, false), Some(HidFailure::IoReturn(0xE000_02E2)));
        assert_eq!(there(0x2C5, true), Some(HidFailure::InUse));
        assert_eq!(there(0x2D6, true), Some(HidFailure::TimedOut));
        assert_eq!(there(0x2BC, true), Some(HidFailure::IoReturn(0xE000_02BC)));
    }

    #[test]
    fn a_report_without_number_is_sent_without_it() {
        assert_eq!(outgoing(&[0, 7, 8]), Some((0, &[7, 8][..])));
        assert_eq!(outgoing(&[5, 7, 8]), Some((5, &[5, 7, 8][..])));
        assert_eq!(outgoing(&[]), None);
    }

    #[test]
    fn reports_that_wait_are_bounded_and_in_order() {
        let mut waiting = WaitingReports::default();
        waiting.push(&[0; HID_REPORT_MAX + 1]);
        for n in 0..=u8::MAX {
            waiting.push(&[n]);
        }
        assert_eq!(waiting.pop(), Some(vec![0]));
        assert_eq!(waiting.pop(), Some(vec![1]));
        assert_eq!(std::iter::from_fn(|| waiting.pop()).count(), WAITING - 2);
        waiting.push(&[1]);
        waiting.clear();
        assert_eq!(waiting.pop(), None);
    }

    #[test]
    fn a_device_is_printed_without_its_serial_number_and_place() {
        let device = RawHid {
            entry: 1,
            vendor: 0x1532,
            product: 0xAB,
            usb: true,
            interface: Some(0),
            location: Some(0x0142_0000),
            serial: Some("MADE-UP".to_owned()),
            version: None,
            descriptor: Vec::new(),
            usages: vec![MOUSE],
        };
        let text = format!("{device:?}");
        assert!(!text.contains("MADE-UP") && !text.contains(&0x0142_0000.to_string()));
    }
}
