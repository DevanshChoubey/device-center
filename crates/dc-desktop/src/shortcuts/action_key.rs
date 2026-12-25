//! The keys of actions: ones that usual keyboards do not have. A device stores one for a button, the system gives it to
//! this app alone, and the app does the action when it comes. Nothing else that is typed is heard.
//!
//! Which are free differs by system, so [`ActionKey::here`] lists them, those that are free on every system first:
//!
//! - Linux: a keyboard layout names F13 `XF86Tools`, F20 `XF86AudioMicMute`, F21 and F22 the touchpad's keys, and Shift F24
//!   too; GNOME uses all of these. F23 is what newer laptops send for their assistant key. Seen with xkeyboard-config 2.48 and
//!   GNOME 51 of Ubuntu 26.10, 2026-12-25.
//! - macOS: its key codes end at F20 (`HIToolbox` `Events.h`), and F14 and F15 change the brightness.
//! - Windows: `VK_F13` to `VK_F24` (WinUser.h); F23 is left out as on Linux.
//!
//! At most one key is held with it: some keyboards store no more than one.

use dc_core::input_keys::KeyStroke;

/// The number of F13 on the keyboard page (07) of the USB HID usage tables; the others follow.
const USAGE_F13: u8 = 0x68;
/// The bits of `KeyStroke` for the left Ctrl and Shift.
const CTRL: u8 = 0x01;
const SHIFT: u8 = 0x02;

/// What is held with the key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Held {
    /// Nothing.
    Nothing,
    /// Shift.
    Shift,
    /// Control.
    Ctrl,
}

impl Held {
    const ALL: [Self; 3] = [Self::Nothing, Self::Shift, Self::Ctrl];

    fn bits(self) -> u8 {
        match self {
            Self::Nothing => 0,
            Self::Shift => SHIFT,
            Self::Ctrl => CTRL,
        }
    }

    fn word(self) -> &'static str {
        match self {
            Self::Nothing => "",
            Self::Shift => "shift+",
            Self::Ctrl => "ctrl+",
        }
    }
}

/// F13 to F24, alone or with one key held.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ActionKey {
    held: Held,
    number: u8,
}

#[cfg(target_os = "macos")]
const NUMBERS: &[u8] = &[16, 17, 18, 19, 13, 20];
#[cfg(windows)]
const NUMBERS: &[u8] = &[16, 17, 18, 19, 14, 15, 20, 21, 22, 24, 13];
#[cfg(not(any(windows, target_os = "macos")))]
const NUMBERS: &[u8] = &[16, 17, 18, 19, 14, 15, 24];

impl ActionKey {
    /// The key, when it is one of F13 to F24.
    #[must_use]
    pub fn new(held: Held, number: u8) -> Option<Self> {
        (13..=24).contains(&number).then_some(Self { held, number })
    }

    /// Those an action can have on this system, the best first.
    #[must_use]
    pub fn here() -> Vec<Self> {
        let all = Held::ALL.into_iter().flat_map(|held| {
            let keys = NUMBERS.iter().map(move |n| Self { held, number: *n });
            keys.filter(|k| !k.is_taken_on_linux())
        });
        all.collect()
    }

    /// Shift F24 is `XF86TouchpadToggle` in the usual layouts.
    fn is_taken_on_linux(self) -> bool {
        cfg!(target_os = "linux") && self.held == Held::Shift && self.number == 24
    }

    /// What is held with it.
    #[must_use]
    pub fn held(self) -> Held {
        self.held
    }

    /// Its number, 13 to 24.
    #[must_use]
    pub fn number(self) -> u8 {
        self.number
    }

    /// The same as a device stores it.
    #[must_use]
    pub fn stroke(self) -> Option<KeyStroke> {
        let usage = self.number.checked_sub(13)?.checked_add(USAGE_F13)?;
        KeyStroke::new(self.held.bits(), usage)
    }

    /// The key a device stores, when it is one of these.
    #[must_use]
    pub fn of_stroke(stroke: KeyStroke) -> Option<Self> {
        let held = Held::ALL
            .into_iter()
            .find(|h| h.bits() == stroke.modifiers())?;
        let number = stroke.usage().checked_sub(USAGE_F13)?.checked_add(13)?;
        Self::new(held, number)
    }

    /// It in the settings, and as its id at the desktop: `f16`, `shift+f16`.
    #[must_use]
    pub fn to_text(self) -> String {
        format!("{}f{}", self.held.word(), self.number)
    }

    /// Reads [`Self::to_text`]; anything else is `None`.
    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        let known = Held::ALL
            .into_iter()
            .flat_map(|held| (13..=24).filter_map(move |number| Self::new(held, number)));
        known.into_iter().find(|k| k.to_text() == text)
    }

    /// It on the page: `F16`, `Shift F16`.
    #[must_use]
    pub fn label(self) -> String {
        let held = match self.held {
            Held::Nothing => "",
            Held::Shift => "Shift ",
            Held::Ctrl => "Ctrl ",
        };
        format!("{held}F{}", self.number)
    }

    /// The number a hot key of it is registered under. Those of [`super::Action`] are below 100.
    #[must_use]
    pub fn hot_key(self) -> u32 {
        let held: u32 = match self.held {
            Held::Nothing => 100,
            Held::Shift => 200,
            Held::Ctrl => 300,
        };
        held.saturating_add(self.number.into())
    }

    /// The key registered under `number`.
    #[must_use]
    pub fn of_hot_key(number: u32) -> Option<Self> {
        let mut all = Held::ALL
            .into_iter()
            .flat_map(|held| (13..=24).filter_map(move |number| Self::new(held, number)));
        all.find(|k| k.hot_key() == number)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shortcuts::Action;

    #[test]
    fn every_key_is_read_back_from_its_text_its_number_and_a_device() {
        for key in ActionKey::here() {
            assert_eq!(ActionKey::from_text(&key.to_text()), Some(key));
            assert_eq!(ActionKey::of_hot_key(key.hot_key()), Some(key));
            assert_eq!(ActionKey::of_stroke(key.stroke().unwrap()), Some(key));
            assert_eq!(Action::from_number(key.hot_key()), None);
            assert_eq!(Action::from_id(&key.to_text()), None);
        }
        for wrong in ["f12", "f25", "F16", "alt+f16", "shift+ctrl+f16", "f016", ""] {
            assert_eq!(ActionKey::from_text(wrong), None, "{wrong}");
        }
    }

    // derived-doc: the keyboard page of the USB HID usage tables, F13 is 68 and F24 is 73, as in the names of
    // `dc_core::input_keys`; https://crates.io/crates/hut/0.6.0, 2026-12-23.
    #[test]
    fn the_keys_have_their_numbers_of_the_usage_tables() {
        for (held, number, modifiers, usage) in [
            (Held::Nothing, 13, 0, 0x68),
            (Held::Shift, 16, 0x02, 0x6B),
            (Held::Ctrl, 24, 0x01, 0x73),
        ] {
            let stroke = ActionKey::new(held, number).unwrap().stroke().unwrap();
            assert_eq!((stroke.modifiers(), stroke.usage()), (modifiers, usage));
        }
        // An ordinary key, and one with another key held.
        for (modifiers, usage) in [(0, 0x04), (0, 0x45), (0x03, 0x6B), (0x20, 0x6B)] {
            let stroke = KeyStroke::new(modifiers, usage).unwrap();
            assert_eq!(ActionKey::of_stroke(stroke), None);
        }
    }

    // observed: GNOME Shell 51.0 with xkeyboard-config 2.48 (Ubuntu 26.10), 2026-12-25: these keys are the desktop's.
    #[cfg(target_os = "linux")]
    #[test]
    fn keys_the_desktop_uses_are_not_offered() {
        let here = ActionKey::here();
        for taken in ["f13", "f20", "f21", "f22", "f23", "shift+f24", "ctrl+f13"] {
            let key = ActionKey::from_text(taken).unwrap();
            assert!(!here.contains(&key), "{taken}");
        }
        assert_eq!(here.len(), 20);
        assert_eq!(here.first().map(|k| k.label()), Some("F16".to_owned()));
    }
}
