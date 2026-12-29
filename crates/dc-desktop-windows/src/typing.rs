//! Typing for the app's actions: `SendInput`. The calls are in `src/sys/typing.rs`; not reached by tests (rule E5). Which
//! input stands for a key or a letter is pure and tested on every target.
//!
//! A key is sent by its place (a scan code), a letter as itself (`KEYEVENTF_UNICODE`), which no keyboard layout changes.
//! Windows does not hand input to a program that runs as administrator, and gives no sign of that.

/// One key, part of a letter, or part of what a mouse does, as `SendInput` takes it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Input {
    /// A key by its place. `extended`: one of those that send E0 first.
    Key {
        /// The scan code (set 1).
        scan: u16,
        /// Whether E0 comes before it.
        extended: bool,
    },
    /// A UTF-16 unit of a letter.
    Unit(u16),
    /// A button of the mouse.
    Button(Button),
    /// The wheel, in parts of [`NOTCH`]: up, or down with a minus.
    Wheel(i32),
    /// The same to the right, or to the left with a minus.
    SideWheel(i32),
    /// A move of the pointer to the right and down.
    Move(i32, i32),
}

/// One step of the wheel (`WHEEL_DELTA`).
///
/// derived-doc: <https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-mouseinput>, read 2026-12-29.
pub const NOTCH: i32 = 120;

/// A button of the mouse, by its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    /// The left one.
    Left,
    /// The wheel, pressed.
    Middle,
    /// The right one.
    Right,
}

impl Button {
    /// The place that does what this one is for: `SendInput` presses a button by its place, and a person can have the left and right one changed
    /// (`MOUSEINPUT`, "`SwapMouseButton`").
    #[must_use]
    pub fn when_swapped(self, swapped: bool) -> Self {
        match self {
            Self::Left if swapped => Self::Right,
            Self::Right if swapped => Self::Left,
            Self::Left | Self::Middle | Self::Right => self,
        }
    }
}

impl Input {
    /// Whether it is down until it is let go. The wheel and a move are over at once.
    #[must_use]
    pub fn is_held(&self) -> bool {
        match self {
            Self::Key { .. } | Self::Unit(_) | Self::Button(_) => true,
            Self::Wheel(_) | Self::SideWheel(_) | Self::Move(..) => false,
        }
    }
}

/// The scan codes of the keys from 04 on, by their numbers on the USB keyboard page; 0xE0 in the high byte for an extended
/// one.
///
/// derived-upstream: chromium/chromium 140.0.7339.80, `ui/events/keycodes/dom/dom_code_data.inc`, the column of Windows
/// (numbers only), compared with this table on 2026-12-25; 32, which it leaves out, has the code of 31, as in Linux.
#[rustfmt::skip]
const SCANS: [u16; 98] = [
    0x1E, 0x30, 0x2E, 0x20, 0x12, 0x21, 0x22, 0x23, 0x17, 0x24, 0x25, 0x26, 0x32, 0x31, 0x18, 0x19, 0x10, 0x13, 0x1F, 0x14,
    0x16, 0x2F, 0x11, 0x2D, 0x15, 0x2C, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x1C, 0x01, 0x0E, 0x0F,
    0x39, 0x0C, 0x0D, 0x1A, 0x1B, 0x2B, 0x2B, 0x27, 0x28, 0x29, 0x33, 0x34, 0x35, 0x3A, 0x3B, 0x3C, 0x3D, 0x3E, 0x3F, 0x40,
    0x41, 0x42, 0x43, 0x44, 0x57, 0x58, 0xE037, 0x46, 0x45, 0xE052, 0xE047, 0xE049, 0xE053, 0xE04F, 0xE051, 0xE04D, 0xE04B,
    0xE050, 0xE048, 0xE045, 0xE035, 0x37, 0x4A, 0x4E, 0xE01C, 0x4F, 0x50, 0x51, 0x4B, 0x4C, 0x4D, 0x47, 0x48, 0x49, 0x52, 0x53,
    0x56, 0xE05D,
];
/// F13 to F24.
#[rustfmt::skip]
const HIGH: [u16; 12] = [0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6A, 0x6B, 0x6C, 0x6D, 0x6E, 0x76];
/// Left Ctrl, Shift, Alt and Win, then the right ones.
const HELD: [u16; 8] = [0x1D, 0x2A, 0x38, 0xE05B, 0xE01D, 0x36, 0xE038, 0xE05C];

fn key(code: u16) -> Input {
    Input::Key {
        scan: code & 0xFF,
        extended: code > 0xFF,
    }
}

fn scan(usage: u8) -> Option<u16> {
    let at = |first: u8, codes: &[u16]| {
        let index = usage.checked_sub(first)?;
        codes.get(usize::from(index)).copied()
    };
    at(0x68, &HIGH).or_else(|| at(0x04, &SCANS))
}

/// The keys of a stroke, in the order they are pressed: the bits of `held` (the left Ctrl, Shift, Alt and Win, then the right
/// ones), then the key with this number on the USB keyboard page, or none for 0. `None` when there is no such key.
#[must_use]
pub fn of_key(held: u8, usage: u8) -> Option<Vec<Input>> {
    let bits = HELD.iter().enumerate();
    let held = bits.filter(|(bit, _)| {
        let mask = u32::try_from(*bit).map_or(0, |bit| 1_u8.rotate_left(bit));
        held & mask != 0
    });
    let mut all: Vec<Input> = held.map(|(_, code)| key(*code)).collect();
    if usage != 0 {
        all.push(key(scan(usage)?));
    }
    Some(all)
}

/// The input of a letter. A new line is the Enter key and a tab the Tab key.
#[must_use]
pub fn of_letter(letter: char) -> Vec<Input> {
    match letter {
        '\n' => vec![key(0x1C)],
        '\t' => vec![key(0x0F)],
        _ => {
            let mut units = [0_u16; 2];
            let units = letter.encode_utf16(&mut units);
            units.iter().map(|u| Input::Unit(*u)).collect()
        }
    }
}

#[cfg(windows)]
pub use crate::sys::typing::{as_set, modifier_held, send};

#[cfg(test)]
mod tests {
    use super::*;

    // derived-upstream: torvalds/linux v6.12, drivers/hid/hid-input.c lines 27 to 44 (`hid_keyboard`): Linux numbers the
    // keys up to 58 (hex) by their scan codes of set 1. 2026-12-25.
    #[rustfmt::skip]
    const LINUX: [u8; 98] = [
        30, 48, 46, 32, 18, 33, 34, 35, 23, 36, 37, 38, 50, 49, 24, 25, 16, 19, 31, 20, 22, 47, 17, 45, 21, 44,
        2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 28, 1, 14, 15, 57, 12, 13, 26, 27, 43, 43, 39, 40, 41, 51, 52, 53, 58,
        59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 87, 88, 99, 70, 119, 110, 102, 104, 111, 107, 109, 106, 105, 108, 103,
        69, 98, 55, 74, 78, 96, 79, 80, 81, 75, 76, 77, 71, 72, 73, 82, 83, 86, 127,
    ];

    #[test]
    fn the_scan_codes_agree_with_linux_where_both_have_the_same_numbers() {
        for (ours, linux) in SCANS.iter().zip(LINUX) {
            match linux {
                // Num Lock and Pause share a code, and the one with E0 is Num Lock.
                69 => assert_eq!(*ours, 0xE045),
                119 => assert_eq!(*ours, 0x45),
                0..=0x58 => assert_eq!(*ours, u16::from(linux)),
                _ => assert!(*ours > 0xFF, "{linux}"),
            }
        }
    }

    #[test]
    fn a_stroke_holds_first_and_presses_last() {
        let named = |scan, extended| Input::Key { scan, extended };
        assert!(of_key(0b0000_0001, 0x06) == Some(vec![named(0x1D, false), named(0x2E, false)]));
        assert!(of_key(0b1000_0000, 0) == Some(vec![named(0x5C, true)]));
        assert!(of_key(0, 0x52) == Some(vec![named(0x48, true)]));
        assert!(of_key(0, 0x73) == Some(vec![named(0x76, false)]));
        assert!(of_key(0, 0x48) == Some(vec![named(0x45, false)]));
        assert!(of_key(0, 0x74).is_none());
    }

    #[test]
    fn the_left_button_is_the_one_that_is_used_as_such() {
        assert_eq!(Button::Left.when_swapped(true), Button::Right);
        assert_eq!(Button::Right.when_swapped(true), Button::Left);
        for button in [Button::Left, Button::Middle, Button::Right] {
            assert_eq!(button.when_swapped(false), button);
        }
        assert_eq!(Button::Middle.when_swapped(true), Button::Middle);
        assert!(Input::Button(Button::Left).is_held() && !Input::Wheel(NOTCH).is_held());
        assert!(!Input::Move(1, 0).is_held());
    }

    #[test]
    fn a_letter_is_itself_and_a_new_line_is_enter() {
        assert!(of_letter('é') == [Input::Unit(0xE9)]);
        assert!(of_letter('😀') == [Input::Unit(0xD83D), Input::Unit(0xDE00)]);
        assert!(of_letter('\n') == of_key(0, 0x28).unwrap());
        assert!(of_letter('\t') == of_key(0, 0x2B).unwrap());
    }
}
