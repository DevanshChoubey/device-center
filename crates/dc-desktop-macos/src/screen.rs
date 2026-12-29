//! Whether the main screen is off (`CGDisplayIsAsleep`). It needs no leave.

#[cfg(target_os = "macos")]
pub use crate::sys::screen::is_off;
