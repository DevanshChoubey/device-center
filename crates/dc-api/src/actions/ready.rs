//! Choices a button of a mouse can have without making an action first: what the app can do by pressing keys or
//! clicking, on this system. Media and volume keys are not keys of a keyboard's table, so they are not among them.

use dc_core::input_keys::KeyStroke;
use dc_core::pointer::{ClickButton, PointerWork};
use dc_core::sequence::{Sequence, Step};

use super::Does;

const CTRL: u8 = 1;
const ALT: u8 = 4;
/// The Windows key; Command on a Mac.
const LOGO: u8 = 8;
const C: u8 = 0x06;
const V: u8 = 0x19;
const Z: u8 = 0x1D;
const TAB: u8 = 0x2B;
const LEFT_BRACKET: u8 = 0x2F;
const RIGHT_BRACKET: u8 = 0x30;
const RIGHT: u8 = 0x4F;
const LEFT: u8 = 0x50;
const UP: u8 = 0x52;

/// A ready choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ready {
    /// Back, as in a browser.
    Back,
    /// Forward, as in a browser.
    Forward,
    /// A click of the wheel.
    MiddleClick,
    /// Copy.
    Copy,
    /// Paste.
    Paste,
    /// Undo.
    Undo,
    /// All open windows at once.
    AllWindows,
    /// The desktop to the left.
    PreviousDesktop,
    /// The desktop to the right.
    NextDesktop,
}

impl Ready {
    /// All of them, as a page lists them.
    pub const ALL: [Self; 9] = [
        Self::Back,
        Self::Forward,
        Self::MiddleClick,
        Self::Copy,
        Self::Paste,
        Self::Undo,
        Self::AllWindows,
        Self::PreviousDesktop,
        Self::NextDesktop,
    ];

    /// What it is called.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Back => "Back",
            Self::Forward => "Forward",
            Self::MiddleClick => "Middle click",
            Self::Copy => "Copy",
            Self::Paste => "Paste",
            Self::Undo => "Undo",
            Self::AllWindows => "Show all windows",
            Self::PreviousDesktop => "Previous desktop",
            Self::NextDesktop => "Next desktop",
        }
    }

    /// How it is kept where actions are named. No action of a person can have such a name: it begins with a
    /// character that cannot be typed into one.
    #[must_use]
    pub fn id(self) -> String {
        format!("\u{1f}{}", self.label())
    }

    /// The choice of this id.
    #[must_use]
    pub fn of_id(id: &str) -> Option<Self> {
        let label = id.strip_prefix('\u{1f}')?;
        Self::ALL.into_iter().find(|r| r.label() == label)
    }

    /// What it does on this system; `None` where it is not known which keys do it. Desktops of Linux differ in the keys
    /// for all windows and for the desktops.
    #[must_use]
    pub fn does(self) -> Option<Does> {
        let mac = cfg!(target_os = "macos");
        let windows = cfg!(windows);
        let command = if mac { LOGO } else { CTRL };
        let (modifiers, key) = match self {
            Self::MiddleClick => {
                return Some(Does::Mouse(PointerWork::Click(ClickButton::Middle, 1)));
            }
            Self::Back if mac => (LOGO, LEFT_BRACKET),
            Self::Back => (ALT, LEFT),
            Self::Forward if mac => (LOGO, RIGHT_BRACKET),
            Self::Forward => (ALT, RIGHT),
            Self::Copy => (command, C),
            Self::Paste => (command, V),
            Self::Undo => (command, Z),
            Self::AllWindows if mac => (CTRL, UP),
            Self::AllWindows if windows => (LOGO, TAB),
            Self::PreviousDesktop if mac => (CTRL, LEFT),
            Self::PreviousDesktop if windows => (CTRL | LOGO, LEFT),
            Self::NextDesktop if mac => (CTRL, RIGHT),
            Self::NextDesktop if windows => (CTRL | LOGO, RIGHT),
            Self::AllWindows | Self::PreviousDesktop | Self::NextDesktop => return None,
        };
        Some(Does::Keys(Sequence {
            steps: vec![Step {
                key: KeyStroke::new(modifiers, key)?,
                wait_ms: 50,
            }],
            times: 1,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_choice_is_found_by_its_id_and_no_name_of_a_person_is_one() {
        for ready in Ready::ALL {
            assert_eq!(Ready::of_id(&ready.id()), Some(ready));
            assert!(!crate::actions::valid_name(&ready.id()));
        }
        assert_eq!(Ready::of_id("Back"), None);
        assert!(Ready::Copy.does().is_some());
    }
}
