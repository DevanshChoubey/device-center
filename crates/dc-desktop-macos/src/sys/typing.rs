//! `CGEvent` and the Accessibility permission, for [`crate::typing`]. Each object that is made is released once.

use std::ffi::c_void;

use crate::typing::{COMMAND, CONTROL, Input, OPTION, SHIFT};

/// `kCGHIDEventTap`: where the events of real keyboards come in.
const HID_TAP: u32 = 0;
/// `kCGEventSourceStateHIDSystemState`: what the real keyboards say.
const HID_STATE: i32 = 1;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventCreateKeyboardEvent(source: *const c_void, code: u16, down: bool) -> *mut c_void;
    fn CGEventKeyboardSetUnicodeString(event: *mut c_void, length: usize, units: *const u16);
    fn CGEventSetFlags(event: *mut c_void, flags: u64);
    fn CGEventPost(tap: u32, event: *mut c_void);
    fn CGEventSourceFlagsState(state: i32) -> u64;
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> u8;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(object: *const c_void);
}

/// Whether the person has allowed this app under Accessibility. Asking shows nothing.
#[must_use]
pub fn is_allowed() -> bool {
    // SAFETY: no arguments; it reads whether this process is trusted.
    unsafe { AXIsProcessTrusted() != 0 }
}

/// Opens the page of the system settings where the person allows it.
pub fn ask() {
    let page = "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility";
    let mut open = std::process::Command::new("/usr/bin/open");
    // The page also tells of a failure: the permission is still missing then.
    let _ended = open.arg(page).status();
}

/// Whether Shift, Control, Option or Command is down now. No other key is looked at.
#[must_use]
pub fn modifier_held() -> bool {
    // SAFETY: a plain number; it reads the flags of the keyboards.
    let flags = unsafe { CGEventSourceFlagsState(HID_STATE) };
    flags & (SHIFT | CONTROL | OPTION | COMMAND) != 0
}

/// Hands one event to macOS. Whether it could be made; what a program makes of it is not known.
#[must_use]
pub fn post(input: &Input, down: bool) -> bool {
    // SAFETY: no source is allowed, and the others are plain values.
    let event = unsafe { CGEventCreateKeyboardEvent(std::ptr::null(), input.code, down) };
    if event.is_null() {
        return false;
    }
    if !input.units.is_empty() {
        // SAFETY: `event` is a live event; the pointer and the length are those of one slice, which is copied.
        unsafe { CGEventKeyboardSetUnicodeString(event, input.units.len(), input.units.as_ptr()) };
    }
    // Always set: an event has the keys the person holds otherwise.
    // SAFETY: `event` is a live event.
    unsafe { CGEventSetFlags(event, input.flags) };
    // SAFETY: `event` is a live event.
    unsafe { CGEventPost(HID_TAP, event) };
    // SAFETY: made above, and not used after this.
    unsafe { CFRelease(event) };
    true
}
