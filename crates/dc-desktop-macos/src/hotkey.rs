//! Global hot keys through Carbon (`RegisterEventHotKey`, `HIToolbox` `CarbonEvents.h`), the
//! public way to have them without the Accessibility permission. Carbon delivers them to the
//! application's event target, which the main thread's run loop dispatches: [`HotKeys`] must be
//! made, used and dropped on the main thread (it is not `Send`). macOS does not say whether
//! another app holds the keys, only that it did not accept them. The calls are in
//! `src/sys/hotkey.rs`; the key codes are pure and tested on every target.

#[cfg(target_os = "macos")]
use std::collections::BTreeMap;

#[cfg(target_os = "macos")]
use crate::AudioError;

/// Called on the main thread with the number of the hot key pressed. Must not block.
pub type OnPress = Box<dyn Fn(u32)>;

/// `cmdKey`, `shiftKey`, `optionKey` and `controlKey` (`HIToolbox` `Events.h`).
pub const COMMAND: u32 = 1 << 8;
/// `shiftKey`.
pub const SHIFT: u32 = 1 << 9;
/// `optionKey`.
pub const OPTION: u32 = 1 << 11;
/// `controlKey`.
pub const CONTROL: u32 = 1 << 12;

/// The `kVK_ANSI_` code of a letter (`b'A'` to `b'Z'`), `HIToolbox` `Events.h`.
#[must_use]
pub fn letter_code(letter: u8) -> Option<u32> {
    const CODES: [u32; 26] = [
        0x00, 0x0B, 0x08, 0x02, 0x0E, 0x03, 0x05, 0x04, 0x22, 0x26, 0x28, 0x25, 0x2E, 0x2D, 0x1F,
        0x23, 0x0C, 0x0F, 0x01, 0x11, 0x20, 0x09, 0x0D, 0x07, 0x10, 0x06,
    ];
    let index = usize::from(letter.checked_sub(b'A')?);
    CODES.get(index).copied()
}

/// The `kVK_ANSI_` code of a digit (`b'0'` to `b'9'`).
#[must_use]
pub fn digit_code(digit: u8) -> Option<u32> {
    const CODES: [u32; 10] = [0x1D, 0x12, 0x13, 0x14, 0x15, 0x17, 0x16, 0x1A, 0x1C, 0x19];
    CODES.get(usize::from(digit.checked_sub(b'0')?)).copied()
}

/// The `kVK_F` code of F1 to F12.
#[must_use]
pub fn function_code(n: u8) -> Option<u32> {
    const CODES: [u32; 12] = [
        0x7A, 0x78, 0x63, 0x76, 0x60, 0x61, 0x62, 0x64, 0x65, 0x6D, 0x67, 0x6F,
    ];
    CODES.get(usize::from(n.checked_sub(1)?)).copied()
}

/// This app's hot keys, on the main thread.
#[cfg(target_os = "macos")]
pub struct HotKeys {
    // Dropped before the handler: the keys first, then what reports them.
    keys: BTreeMap<u32, crate::sys::hotkey::HotKey>,
    _handler: crate::sys::hotkey::Handler,
}

#[cfg(target_os = "macos")]
impl HotKeys {
    /// Installs the handler; each press goes to `on_press` with its number.
    ///
    /// # Errors
    /// When Carbon refuses the handler.
    pub fn start(on_press: OnPress) -> Result<Self, AudioError> {
        Ok(Self {
            keys: BTreeMap::new(),
            _handler: crate::sys::hotkey::install(on_press)?,
        })
    }

    /// Registers `key_code` with `modifiers` under `number`, in place of what it had.
    ///
    /// # Errors
    /// When the system does not accept the keys.
    pub fn register(
        &mut self,
        number: u32,
        key_code: u32,
        modifiers: u32,
    ) -> Result<(), AudioError> {
        self.keys.remove(&number);
        let key = crate::sys::hotkey::register(number, key_code, modifiers)?;
        self.keys.insert(number, key);
        Ok(())
    }

    /// Takes away what is registered under `number`.
    pub fn unregister(&mut self, number: u32) {
        self.keys.remove(&number);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // derived-doc: HIToolbox Events.h, `kVK_ANSI_A = 0x00`, `kVK_ANSI_M = 0x2E`,
    // `kVK_ANSI_N = 0x2D`, `kVK_ANSI_H = 0x04`, `kVK_ANSI_0 = 0x1D`, `kVK_ANSI_5 = 0x17`,
    // `kVK_F1 = 0x7A`, `kVK_F12 = 0x6F`, `cmdKey = 1 << 8`, `controlKey = 1 << 12`
    // (MacOSX15 SDK, read 2026-12-06).
    #[test]
    fn key_codes_follow_events_h() {
        assert_eq!(letter_code(b'A'), Some(0x00));
        assert_eq!(letter_code(b'M'), Some(0x2E));
        assert_eq!(letter_code(b'N'), Some(0x2D));
        assert_eq!(letter_code(b'H'), Some(0x04));
        assert_eq!(letter_code(b'Z'), Some(0x06));
        assert_eq!(digit_code(b'0'), Some(0x1D));
        assert_eq!(digit_code(b'5'), Some(0x17));
        assert_eq!(function_code(1), Some(0x7A));
        assert_eq!(function_code(12), Some(0x6F));
        assert_eq!((COMMAND, CONTROL), (0x100, 0x1000));
        for none in [
            letter_code(b'a'),
            letter_code(b'['),
            digit_code(b'A'),
            function_code(0),
            function_code(13),
        ] {
            assert_eq!(none, None);
        }
    }
}
