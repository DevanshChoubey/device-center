//! The Mac's hot keys (Carbon, through `dc-desktop-macos`), as [`MainHotKeys`]: made and used on
//! the main thread only, by [`super::MainKeys`].

use dc_desktop_macos::hotkey::{
    COMMAND, CONTROL, HotKeys, OPTION, SHIFT, digit_code, function_code, letter_code,
};
use dc_desktop_macos::typing::high_function_code;

use super::main_thread::MainHotKeys;
use super::own::PressFn;
use super::{Key, Keys, ShortcutError};
use crate::DesktopError;

/// Carbon's hot keys, made on the first start.
#[derive(Default)]
pub(super) struct CarbonHotKeys {
    keys: Option<HotKeys>,
}

impl MainHotKeys for CarbonHotKeys {
    fn start(&mut self, on_press: PressFn) -> Result<(), ShortcutError> {
        if self.keys.is_none() {
            let keys = HotKeys::start(Box::new(move |number| on_press(number)))
                .map_err(|e| DesktopError::Refused(e.to_string()))?;
            self.keys = Some(keys);
        }
        Ok(())
    }

    fn register(&mut self, number: u32, keys: Keys) -> Result<(), ShortcutError> {
        let hot_keys = self
            .keys
            .as_mut()
            .ok_or(ShortcutError::Desktop(DesktopError::NotOnThisSystem))?;
        let code = match keys.key {
            Key::Letter(c) => letter_code(c),
            Key::Digit(c) => digit_code(c),
            Key::Function(n) => function_code(n).or_else(|| high_function_code(n)),
        }
        .ok_or(ShortcutError::NotAccepted)?;
        let mut modifiers = 0;
        for (on, flag) in [
            (keys.mods.ctrl, CONTROL),
            (keys.mods.alt, OPTION),
            (keys.mods.shift, SHIFT),
            (keys.mods.logo, COMMAND),
        ] {
            if on {
                modifiers |= flag;
            }
        }
        // macOS does not say whether another app holds the keys: only that it refused them.
        hot_keys
            .register(number, code, modifiers)
            .map_err(|_| ShortcutError::NotAccepted)
    }

    fn unregister(&mut self, number: u32) {
        if let Some(keys) = self.keys.as_mut() {
            keys.unregister(number);
        }
    }

    fn stop(&mut self) {
        self.keys = None;
    }
}
