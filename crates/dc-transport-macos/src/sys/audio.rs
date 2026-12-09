//! The Core Audio reading the audio rule (`audio_rule.rs`) needs: every audio device, whether it
//! is a Bluetooth one, and its unique id, which begins with a Bluetooth device's address.
//!
//! The declarations are from `AudioHardware.h`, `AudioHardwareBase.h` and `CFString.h`, as
//! `dc-desktop-macos` (`src/sys/ffi.rs`) declares them; the transport keeps its own copy, as the
//! Windows transport keeps its own Core Audio calls (`dc-transport-windows/src/sys/ks.rs`). Not
//! reached by tests (rule E5); the owner's checklist covers it (row M-22 of
//! `docs/m3-hardware-checklist.md`).
//!
//! A unique id holds a Bluetooth address: it is never logged (rule D7).

use crate::audio_rule::audio_addresses;
use std::collections::BTreeSet;
use std::ffi::{CStr, c_char, c_void};
use std::mem::size_of;

/// `AudioObjectPropertyAddress`.
#[repr(C)]
struct PropertyAddress {
    selector: u32,
    scope: u32,
    element: u32,
}

#[link(name = "CoreAudio", kind = "framework")]
unsafe extern "C" {
    fn AudioObjectGetPropertyDataSize(
        object: u32,
        address: *const PropertyAddress,
        qualifier_size: u32,
        qualifier: *const c_void,
        data_size: *mut u32,
    ) -> i32;
    fn AudioObjectGetPropertyData(
        object: u32,
        address: *const PropertyAddress,
        qualifier_size: u32,
        qualifier: *const c_void,
        data_size: *mut u32,
        data: *mut c_void,
    ) -> i32;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFStringGetCString(
        string: *const c_void,
        buffer: *mut c_char,
        buffer_size: isize,
        encoding: u32,
    ) -> u8;
    fn CFRelease(object: *const c_void);
}

/// `kCFStringEncodingUTF8`.
const UTF8: u32 = 0x0800_0100;

/// A four-character code, as Core Audio writes its constants.
const fn fourcc(code: [u8; 4]) -> u32 {
    u32::from_be_bytes(code)
}

/// `kAudioObjectSystemObject`.
const SYSTEM: u32 = 1;
/// `kAudioObjectPropertyElementMain`.
const MAIN: u32 = 0;
/// `kAudioObjectPropertyScopeGlobal`.
const GLOBAL: u32 = fourcc(*b"glob");
/// `kAudioHardwarePropertyDevices`.
const DEVICES: u32 = fourcc(*b"dev#");
/// `kAudioDevicePropertyDeviceUID`.
const UID: u32 = fourcc(*b"uid ");
/// `kAudioDevicePropertyTransportType`.
const TRANSPORT: u32 = fourcc(*b"tran");
/// `kAudioDeviceTransportTypeBluetooth`.
const BLUETOOTH: u32 = fourcc(*b"blue");
/// `kAudioDeviceTransportTypeBluetoothLE`.
const BLUETOOTH_LE: u32 = fourcc(*b"blea");
/// Longer unique ids are not read.
const UID_MAX: usize = 512;

fn global(selector: u32) -> PropertyAddress {
    PropertyAddress {
        selector,
        scope: GLOBAL,
        element: MAIN,
    }
}

/// Every audio device id; `None` when the list cannot be read.
fn device_ids() -> Option<Vec<u32>> {
    let at = global(DEVICES);
    let mut size = 0u32;
    // SAFETY: `at` and `size` are live locals; no qualifier.
    let status = unsafe {
        AudioObjectGetPropertyDataSize(SYSTEM, &raw const at, 0, std::ptr::null(), &raw mut size)
    };
    if status != 0 {
        return None;
    }
    let count = usize::try_from(size).ok()?.checked_div(size_of::<u32>())?;
    let mut ids = vec![0u32; count];
    let mut size = u32::try_from(count.checked_mul(size_of::<u32>())?).ok()?;
    // SAFETY: `ids` holds `count` u32s, exactly `size` bytes; Core Audio writes at most `size`
    // bytes and sets `size` to what it wrote.
    let status = unsafe {
        AudioObjectGetPropertyData(
            SYSTEM,
            &raw const at,
            0,
            std::ptr::null(),
            &raw mut size,
            ids.as_mut_ptr().cast::<c_void>(),
        )
    };
    if status != 0 {
        return None;
    }
    ids.truncate(usize::try_from(size).ok()?.checked_div(size_of::<u32>())?);
    Some(ids)
}

/// Whether the device is a Bluetooth one; `None` when its transport cannot be read.
fn is_bluetooth(object: u32) -> Option<bool> {
    let at = global(TRANSPORT);
    let mut value = 0u32;
    let mut size = u32::try_from(size_of::<u32>()).ok()?;
    // SAFETY: `at` and `size` are live locals, and `value` is a writable u32 of exactly `size`
    // bytes; Core Audio writes at most `size` bytes.
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            &raw const at,
            0,
            std::ptr::null(),
            &raw mut size,
            (&raw mut value).cast::<c_void>(),
        )
    };
    (status == 0).then_some(value == BLUETOOTH || value == BLUETOOTH_LE)
}

/// A Core Foundation string, released when this drops.
struct CfString(*const c_void);

impl Drop for CfString {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: the string was returned by a Core Audio "copy" property, so this owns one
            // reference, released once.
            unsafe { CFRelease(self.0) };
        }
    }
}

/// The device's unique id, if it can be read.
fn uid(object: u32) -> Option<String> {
    let at = global(UID);
    let mut string: *const c_void = std::ptr::null();
    let mut size = u32::try_from(size_of::<*const c_void>()).ok()?;
    // SAFETY: `string` is a writable pointer of exactly `size` bytes; Core Audio stores a
    // CFStringRef the caller owns, which `CfString` releases.
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            &raw const at,
            0,
            std::ptr::null(),
            &raw mut size,
            (&raw mut string).cast::<c_void>(),
        )
    };
    let owned = CfString(string);
    if status != 0 || owned.0.is_null() {
        return None;
    }
    let mut buffer = vec![0 as c_char; UID_MAX];
    // SAFETY: `owned.0` is a live CFString, and `buffer` has `UID_MAX` bytes, the size given.
    let copied = unsafe {
        CFStringGetCString(
            owned.0,
            buffer.as_mut_ptr(),
            isize::try_from(UID_MAX).ok()?,
            UTF8,
        )
    };
    if copied == 0 {
        return None;
    }
    // SAFETY: `CFStringGetCString` succeeded, so `buffer` holds a NUL-terminated string within
    // its length.
    let text = unsafe { CStr::from_ptr(buffer.as_ptr()) };
    text.to_str().ok().map(str::to_owned)
}

/// The addresses of the Bluetooth devices that have an audio device now, input or output. `None`
/// when the list, or a device's transport, cannot be read, or a Bluetooth device names no address
/// (`audio_addresses`): such a reading is no evidence that any audio is missing (rule A1).
pub(super) fn bluetooth_audio() -> Option<BTreeSet<[u8; 6]>> {
    let mut devices = Vec::new();
    for id in device_ids()? {
        let bluetooth = is_bluetooth(id)?;
        devices.push((bluetooth, if bluetooth { uid(id) } else { None }));
    }
    audio_addresses(devices)
}
