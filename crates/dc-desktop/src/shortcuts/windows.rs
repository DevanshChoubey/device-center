//! Windows' hot keys (`RegisterHotKey`, through `dc-desktop-windows`), as [`NativeHotKeys`].

use dc_desktop_windows::hotkey::{HotKeyError, HotKeyMods, HotKeys, VK_F1};

use super::own::{NativeHotKeys, PressFn};
use super::{Key, Keys, ShortcutError};
use crate::DesktopError;

/// The hot-key thread, started on the first [`NativeHotKeys::start`].
#[derive(Debug, Default)]
pub(super) struct WindowsHotKeys {
    keys: Option<HotKeys>,
}

impl NativeHotKeys for WindowsHotKeys {
    fn start(&mut self, on_press: PressFn) -> Result<(), ShortcutError> {
        let keys = HotKeys::start(Box::new(move |number| on_press(number))).map_err(error_of)?;
        self.keys = Some(keys);
        Ok(())
    }

    fn register(&mut self, number: u32, keys: Keys) -> Result<(), ShortcutError> {
        let hot_keys = self
            .keys
            .as_ref()
            .ok_or(ShortcutError::Desktop(DesktopError::NotOnThisSystem))?;
        let mods = HotKeyMods {
            ctrl: keys.mods.ctrl,
            alt: keys.mods.alt,
            shift: keys.mods.shift,
            win: keys.mods.logo,
        };
        hot_keys
            .register(number, mods, virtual_key(keys.key))
            .map_err(error_of)
    }

    fn unregister(&mut self, number: u32) {
        if let Some(keys) = &self.keys {
            keys.unregister(number);
        }
    }

    fn stop(&mut self) {
        // Dropping the thread's handle ends its loop, which takes every key away.
        self.keys = None;
    }
}

fn error_of(error: HotKeyError) -> ShortcutError {
    match error {
        HotKeyError::InUse => ShortcutError::Used,
        HotKeyError::Refused(_) => ShortcutError::NotAccepted,
        HotKeyError::NoThread => DesktopError::Refused(error.to_string()).into(),
    }
}

/// The `VK_` code of a key: letters and digits are their ASCII capitals, F1 to F12 follow
/// `VK_F1` (WinUser.h, "Virtual-Key Codes").
pub(super) fn virtual_key(key: Key) -> u32 {
    match key {
        Key::Letter(c) | Key::Digit(c) => u32::from(c),
        Key::Function(n) => VK_F1.saturating_add(u32::from(n)).saturating_sub(1),
    }
}
