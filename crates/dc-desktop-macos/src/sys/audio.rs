//! The input devices: list them, read and set the default input, mute one.

use std::ffi::{CStr, c_char, c_void};
use std::mem::size_of;

use super::ffi::{
    AudioObjectGetPropertyData, AudioObjectGetPropertyDataSize, AudioObjectHasProperty,
    AudioObjectSetPropertyData, CFRelease, CFStringGetCString, PropertyAddress, UTF8,
};
use crate::{AudioError, InputDevice, Transport, fourcc};

const SYSTEM: u32 = 1;
const MAIN: u32 = 0;
const GLOBAL: u32 = fourcc(b"glob");
const INPUT: u32 = fourcc(b"inpt");
const DEVICES: u32 = fourcc(b"dev#");
const DEFAULT_INPUT: u32 = fourcc(b"dIn ");
const UID: u32 = fourcc(b"uid ");
const TRANSPORT: u32 = fourcc(b"tran");
const STREAMS: u32 = fourcc(b"stm#");
const MUTE: u32 = fourcc(b"mute");
const RUNNING_SOMEWHERE: u32 = fourcc(b"gone");
const BLUETOOTH: u32 = fourcc(b"blue");
const BLUETOOTH_LE: u32 = fourcc(b"blea");
const BUILT_IN: u32 = fourcc(b"bltn");
// `kAudioDeviceTransportTypeVirtual`, `…Aggregate` and `…AutoAggregate` (AudioHardwareBase.h).
const VIRTUAL: u32 = fourcc(b"virt");
const AGGREGATE: u32 = fourcc(b"grup");
const AUTO_AGGREGATE: u32 = fourcc(b"fgrp");
/// Longer unique ids are not read.
const UID_MAX: usize = 512;

fn address(selector: u32, scope: u32) -> PropertyAddress {
    PropertyAddress {
        selector,
        scope,
        element: MAIN,
    }
}

fn check(call: &'static str, status: i32) -> Result<(), AudioError> {
    if status == 0 {
        Ok(())
    } else {
        Err(AudioError::new(call, status))
    }
}

/// A `u32` property of `object`.
fn read_u32(call: &'static str, object: u32, at: &PropertyAddress) -> Result<u32, AudioError> {
    let mut value = 0u32;
    let mut size = u32::try_from(size_of::<u32>()).unwrap_or(4);
    // SAFETY: `at` and `size` are live locals, and `value` is a writable u32 of exactly `size`
    // bytes; Core Audio writes at most `size` bytes.
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            at,
            0,
            std::ptr::null(),
            &raw mut size,
            (&raw mut value).cast::<c_void>(),
        )
    };
    check(call, status).map(|()| value)
}

/// Every audio device id.
fn device_ids() -> Result<Vec<u32>, AudioError> {
    let at = address(DEVICES, GLOBAL);
    let mut size = 0u32;
    // SAFETY: `at` and `size` are live locals; no qualifier.
    let status = unsafe {
        AudioObjectGetPropertyDataSize(SYSTEM, &raw const at, 0, std::ptr::null(), &raw mut size)
    };
    check("AudioObjectGetPropertyDataSize(devices)", status)?;
    let count = usize::try_from(size)
        .unwrap_or(0)
        .checked_div(size_of::<u32>())
        .unwrap_or(0);
    let mut ids = vec![0u32; count];
    let mut size = u32::try_from(count.saturating_mul(size_of::<u32>())).unwrap_or(0);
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
    check("AudioObjectGetPropertyData(devices)", status)?;
    ids.truncate(
        usize::try_from(size)
            .unwrap_or(0)
            .checked_div(size_of::<u32>())
            .unwrap_or(0),
    );
    Ok(ids)
}

/// Whether `object` has this property.
fn has(object: u32, at: &PropertyAddress) -> bool {
    // SAFETY: `at` is a live local.
    (unsafe { AudioObjectHasProperty(object, at) }) != 0
}

/// Whether the device has an input stream.
fn has_input(object: u32) -> bool {
    let at = address(STREAMS, INPUT);
    let mut size = 0u32;
    // SAFETY: `at` and `size` are live locals; no qualifier.
    let status = unsafe {
        AudioObjectGetPropertyDataSize(object, &raw const at, 0, std::ptr::null(), &raw mut size)
    };
    status == 0 && size > 0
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

/// The device's unique id.
fn uid(object: u32) -> Option<String> {
    let at = address(UID, GLOBAL);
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

fn transport(object: u32) -> Transport {
    match read_u32("transport", object, &address(TRANSPORT, GLOBAL)) {
        Ok(BLUETOOTH | BLUETOOTH_LE) => Transport::Bluetooth,
        Ok(BUILT_IN) => Transport::BuiltIn,
        Ok(VIRTUAL | AGGREGATE | AUTO_AGGREGATE) => Transport::Virtual,
        Ok(_) | Err(_) => Transport::Other,
    }
}

fn muted(object: u32) -> Option<bool> {
    let at = address(MUTE, INPUT);
    if !has(object, &at) {
        return None;
    }
    read_u32("mute", object, &at).ok().map(|m| m != 0)
}

/// Every device with an input whose unique id can be read; one that cannot is left out.
///
/// # Errors
/// When the device list cannot be read.
pub fn input_devices() -> Result<Vec<InputDevice>, AudioError> {
    Ok(device_ids()?
        .into_iter()
        .filter(|&id| has_input(id))
        .filter_map(|id| {
            Some(InputDevice {
                id,
                uid: uid(id)?,
                transport: transport(id),
                muted: muted(id),
                // A failed read is not known, never "not running" (rule A1).
                running: read_u32("running", id, &address(RUNNING_SOMEWHERE, GLOBAL))
                    .ok()
                    .map(|r| r != 0),
            })
        })
        .collect())
}

/// The default input device.
///
/// # Errors
/// When it cannot be read.
pub fn default_input() -> Result<u32, AudioError> {
    read_u32(
        "AudioObjectGetPropertyData(default input)",
        SYSTEM,
        &address(DEFAULT_INPUT, GLOBAL),
    )
}

/// Writes a `u32` property. The caller reads it back to confirm.
fn write_u32(
    call: &'static str,
    object: u32,
    at: &PropertyAddress,
    value: u32,
) -> Result<(), AudioError> {
    let size = u32::try_from(size_of::<u32>()).unwrap_or(4);
    // SAFETY: `at` and `value` are live locals, and `size` is the size of `value`.
    let status = unsafe {
        AudioObjectSetPropertyData(
            object,
            at,
            0,
            std::ptr::null(),
            size,
            (&raw const value).cast::<c_void>(),
        )
    };
    check(call, status)
}

/// Makes `device` the default input.
///
/// # Errors
/// When Core Audio refuses it.
pub fn set_default_input(device: u32) -> Result<(), AudioError> {
    write_u32(
        "AudioObjectSetPropertyData(default input)",
        SYSTEM,
        &address(DEFAULT_INPUT, GLOBAL),
        device,
    )
}

/// Mutes or unmutes the input of `device`.
///
/// # Errors
/// When Core Audio refuses it.
pub fn set_mute(device: u32, mute: bool) -> Result<(), AudioError> {
    write_u32(
        "AudioObjectSetPropertyData(mute)",
        device,
        &address(MUTE, INPUT),
        u32::from(mute),
    )
}
