//! `CGEvent` and the Accessibility permission, for [`crate::typing`]. Each object that is made is released once.

use std::ffi::c_void;

use crate::typing::{COMMAND, CONTROL, Input, Mouse, OPTION, SHIFT};

/// `kCGHIDEventTap`: where the events of real keyboards come in.
const HID_TAP: u32 = 0;
/// `kCGEventSourceStateHIDSystemState`: what the real keyboards say.
const HID_STATE: i32 = 1;
/// `kCGEventMouseMoved`.
const MOVED: u32 = 5;
/// `kCGMouseEventClickState`: which click it is, 2 for the second of a double click.
const CLICK_STATE: u32 = 1;
/// `kCGScrollEventUnitLine`.
const LINES: u32 = 1;

/// `CGPoint`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Point {
    x: f64,
    y: f64,
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventCreateKeyboardEvent(source: *const c_void, code: u16, down: bool) -> *mut c_void;
    fn CGEventKeyboardSetUnicodeString(event: *mut c_void, length: usize, units: *const u16);
    fn CGEventSetFlags(event: *mut c_void, flags: u64);
    fn CGEventPost(tap: u32, event: *mut c_void);
    fn CGEventSourceFlagsState(state: i32) -> u64;
    fn CGEventCreate(source: *const c_void) -> *mut c_void;
    fn CGEventGetLocation(event: *mut c_void) -> Point;
    fn CGEventCreateMouseEvent(
        source: *const c_void,
        kind: u32,
        at: Point,
        button: u32,
    ) -> *mut c_void;
    fn CGEventCreateScrollWheelEvent2(
        source: *const c_void,
        units: u32,
        wheels: u32,
        up: i32,
        left: i32,
        third: i32,
    ) -> *mut c_void;
    fn CGEventSetIntegerValueField(event: *mut c_void, field: u32, value: i64);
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

/// `kCGEventFlagMaskAlphaShift`: Caps Lock is on.
const CAPS_LOCK: u64 = 0x0001_0000;

/// Whether Caps Lock is on. No key is looked at.
#[must_use]
pub fn caps_lock() -> bool {
    // SAFETY: a plain number; it reads the flags of the keyboards.
    let flags = unsafe { CGEventSourceFlagsState(HID_STATE) };
    flags & CAPS_LOCK != 0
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

/// Where the pointer is.
fn pointer() -> Option<Point> {
    // SAFETY: no source is allowed.
    let event = unsafe { CGEventCreate(std::ptr::null()) };
    if event.is_null() {
        return None;
    }
    // SAFETY: `event` is a live event.
    let at = unsafe { CGEventGetLocation(event) };
    // SAFETY: made above, and not used after this.
    unsafe { CFRelease(event) };
    Some(at)
}

/// Hands one event of a mouse to macOS; `nth` is which click it is, from 1. Whether it could be made.
#[must_use]
pub fn post_mouse(mouse: Mouse, down: bool, nth: u8) -> bool {
    let event = match mouse {
        Mouse::Wheel { up, left } => {
            // SAFETY: no source is allowed, and the others are plain values: two wheels, and nothing for a third.
            unsafe { CGEventCreateScrollWheelEvent2(std::ptr::null(), LINES, 2, up, left, 0) }
        }
        Mouse::Button(button) => {
            let Some(at) = pointer() else { return false };
            let (number, [press, release]) = button.numbers();
            let kind = if down { press } else { release };
            // SAFETY: no source is allowed, and the others are plain values.
            unsafe { CGEventCreateMouseEvent(std::ptr::null(), kind, at, number) }
        }
        Mouse::Move(right, below) => {
            let Some(at) = pointer() else { return false };
            #[expect(
                clippy::float_arithmetic,
                reason = "places on the screen are such numbers"
            )]
            let to = Point {
                x: at.x + f64::from(right),
                y: at.y + f64::from(below),
            };
            // SAFETY: no source is allowed, and the others are plain values.
            unsafe { CGEventCreateMouseEvent(std::ptr::null(), MOVED, to, 0) }
        }
    };
    if event.is_null() {
        return false;
    }
    if matches!(mouse, Mouse::Button(_)) {
        // SAFETY: `event` is a live event, and this field is a whole number.
        unsafe { CGEventSetIntegerValueField(event, CLICK_STATE, nth.into()) };
    }
    // SAFETY: `event` is a live event.
    unsafe { CGEventSetFlags(event, 0) };
    // SAFETY: `event` is a live event.
    unsafe { CGEventPost(HID_TAP, event) };
    // SAFETY: made above, and not used after this.
    unsafe { CFRelease(event) };
    true
}
