//! Whether Windows turned the screen off (`GUID_CONSOLE_DISPLAY_STATE`). The calls are in `src/sys/screen.rs`; not reached by tests (rule E5).

/// What the state is while Windows has not said it.
pub const NOT_SAID: u8 = u8::MAX;

/// Whether this state is "off".
///
/// derived-doc: <https://learn.microsoft.com/en-us/windows/win32/power/power-setting-guids>: 0 off, 1 on, 2 dimmed. Read 2026-12-29.
#[must_use]
pub const fn is_off(state: u8) -> bool {
    state == 0
}

#[cfg(windows)]
pub use crate::sys::screen::Watch;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dimmed_screen_is_not_off() {
        assert!(is_off(0));
        assert!(!is_off(1) && !is_off(2) && !is_off(NOT_SAID));
    }
}
