//! `CGDisplayIsAsleep`, for [`crate::screen`].

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGMainDisplayID() -> u32;
    fn CGDisplayIsAsleep(display: u32) -> u32;
}

/// Whether the main screen is off, as when it saves power.
#[must_use]
pub fn is_off() -> bool {
    // SAFETY: no arguments; it returns a number.
    let main = unsafe { CGMainDisplayID() };
    // SAFETY: a plain number. For one that is no screen any more it answers that it is not asleep.
    unsafe { CGDisplayIsAsleep(main) != 0 }
}
