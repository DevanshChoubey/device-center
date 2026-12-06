//! The default output device: its unique id and how it is connected.

use std::ffi::{CStr, c_char, c_void};
use std::mem::size_of;

use super::ffi::{
    AudioObjectGetPropertyData, CFRelease, CFStringGetCString, PropertyAddress, UTF8,
};
use crate::output::OutputDevice;
use crate::{AudioError, Transport, fourcc};

const SYSTEM: u32 = 1;
const GLOBAL: u32 = fourcc(b"glob");
const DEFAULT_OUTPUT: u32 = fourcc(b"dOut");
const UID: u32 = fourcc(b"uid ");
const TRANSPORT: u32 = fourcc(b"tran");
const BLUETOOTH: u32 = fourcc(b"blue");
const BLUETOOTH_LE: u32 = fourcc(b"blea");
const BUILT_IN: u32 = fourcc(b"bltn");
/// `kAudioObjectUnknown`: no device.
const UNKNOWN: u32 = 0;
const UID_MAX: usize = 512;

fn address(selector: u32) -> PropertyAddress {
    PropertyAddress {
        selector,
        scope: GLOBAL,
        element: 0,
    }
}

fn read_u32(call: &'static str, object: u32, selector: u32) -> Result<u32, AudioError> {
    let at = address(selector);
    let mut value = 0u32;
    let mut size = u32::try_from(size_of::<u32>()).unwrap_or(4);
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
    if status == 0 {
        Ok(value)
    } else {
        Err(AudioError::new(call, status))
    }
}

/// A Core Foundation string, released when this drops.
struct CfString(*const c_void);

impl Drop for CfString {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: the string came from a Core Audio "copy" property: this owns one
            // reference, released once.
            unsafe { CFRelease(self.0) };
        }
    }
}

fn uid(object: u32) -> Option<String> {
    let at = address(UID);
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

/// The default output device; `None` when there is none.
///
/// # Errors
/// When it cannot be read.
pub fn default_output() -> Result<Option<OutputDevice>, AudioError> {
    let device = read_u32(
        "AudioObjectGetPropertyData(default output)",
        SYSTEM,
        DEFAULT_OUTPUT,
    )?;
    if device == UNKNOWN {
        return Ok(None);
    }
    let transport = match read_u32("transport", device, TRANSPORT) {
        Ok(BLUETOOTH | BLUETOOTH_LE) => Transport::Bluetooth,
        Ok(BUILT_IN) => Transport::BuiltIn,
        Ok(_) | Err(_) => Transport::Other,
    };
    Ok(Some(OutputDevice {
        uid: uid(device),
        transport,
    }))
}
