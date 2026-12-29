//! Typing for the app's actions: `CGEvent`, which macOS lets an app do once the person has allowed it under Accessibility.
//! The calls are in `src/sys/typing.rs`; not reached by tests (rule E5). Which event stands for a key or a letter is pure and
//! tested on every target.

/// `CGEventFlags` (`CoreGraphics` `CGEventTypes.h`): the keys that are held with an event.
pub const SHIFT: u64 = 0x0002_0000;
/// Control.
pub const CONTROL: u64 = 0x0004_0000;
/// Option.
pub const OPTION: u64 = 0x0008_0000;
/// Command.
pub const COMMAND: u64 = 0x0010_0000;

/// What one event does.
#[derive(Clone, PartialEq, Eq)]
pub struct Input {
    /// The key (`kVK_`).
    pub code: u16,
    /// What is held.
    pub flags: u64,
    /// The letter it types, whatever the layout; empty for a key by its place.
    pub units: Vec<u16>,
}

/// What a mouse does. The numbers are those of the system.
///
/// derived-doc: `CoreGraphics` `CGEventTypes.h` and <https://developer.apple.com/documentation/coregraphics/cgevent>, read 2026-12-29: `CGEventType` 1 to
/// 5, 25 and 26, `CGMouseButton` 0 to 2, and "positive values ... scroll up", "positive ... scroll left" of the two wheels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mouse {
    /// A button.
    Button(Button),
    /// The wheel by one line: up and to the left, or with a minus down and to the right.
    Wheel {
        /// Up.
        up: i32,
        /// To the left.
        left: i32,
    },
    /// A move of the pointer from where it is, to the right and down.
    Move(i16, i16),
}

/// A button of the mouse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    /// The left one.
    Left,
    /// The right one.
    Right,
    /// The wheel, pressed.
    Middle,
}

impl Button {
    /// Its number, and the kind of event in which it goes down and up.
    #[must_use]
    pub const fn numbers(self) -> (u32, [u32; 2]) {
        match self {
            Self::Left => (0, [1, 2]),
            Self::Right => (1, [3, 4]),
            Self::Middle => (2, [25, 26]),
        }
    }
}

/// No key of a Mac.
const NONE: u16 = 0xFFFF;

/// The `kVK_` codes of the keys from 04 on, by their numbers on the USB keyboard page.
///
/// derived-upstream: chromium/chromium 140.0.7339.80, `ui/events/keycodes/dom/dom_code_data.inc`, the column of the Mac (numbers
/// only), compared with this table on 2026-12-25. A Mac has no Print Screen, Scroll Lock and Pause; 32, which that file
/// leaves out, has the code of 31.
#[rustfmt::skip]
const CODES: [u16; 98] = [
    0x00, 0x0B, 0x08, 0x02, 0x0E, 0x03, 0x05, 0x04, 0x22, 0x26, 0x28, 0x25, 0x2E, 0x2D, 0x1F, 0x23, 0x0C, 0x0F, 0x01, 0x11,
    0x20, 0x09, 0x0D, 0x07, 0x10, 0x06, 0x12, 0x13, 0x14, 0x15, 0x17, 0x16, 0x1A, 0x1C, 0x19, 0x1D, 0x24, 0x35, 0x33, 0x30,
    0x31, 0x1B, 0x18, 0x21, 0x1E, 0x2A, 0x2A, 0x29, 0x27, 0x32, 0x2B, 0x2F, 0x2C, 0x39, 0x7A, 0x78, 0x63, 0x76, 0x60, 0x61,
    0x62, 0x64, 0x65, 0x6D, 0x67, 0x6F, NONE, NONE, NONE, 0x72, 0x73, 0x74, 0x75, 0x77, 0x79, 0x7C, 0x7B, 0x7D, 0x7E, 0x47,
    0x4B, 0x43, 0x4E, 0x45, 0x4C, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5B, 0x5C, 0x52, 0x41, 0x0A, 0x6E,
];
/// F13 to F20; there are no others.
const HIGH: [u16; 8] = [0x69, 0x6B, 0x71, 0x6A, 0x40, 0x4F, 0x50, 0x5A];
/// The left Ctrl, Shift, Option and Command, then the right ones: the key of each, and its flag.
const HELD: [(u16, u64); 8] = [
    (0x3B, CONTROL),
    (0x38, SHIFT),
    (0x3A, OPTION),
    (0x37, COMMAND),
    (0x3E, CONTROL),
    (0x3C, SHIFT),
    (0x3D, OPTION),
    (0x36, COMMAND),
];

/// The `kVK_F` code of F13 to F20.
#[must_use]
pub fn high_function_code(n: u8) -> Option<u32> {
    let index = usize::from(n.checked_sub(13)?);
    HIGH.get(index).map(|c| u32::from(*c))
}

fn code(usage: u8) -> Option<u16> {
    let at = |first: u8, codes: &[u16]| {
        let index = usage.checked_sub(first)?;
        codes.get(usize::from(index)).copied()
    };
    let code = match usage {
        0x68.. => at(0x68, &HIGH),
        _ => at(0x04, &CODES),
    };
    code.filter(|c| *c != NONE)
}

/// The event of a stroke: the bits of `held` (the left Ctrl, Shift, Option and Command, then the right ones), and the key with
/// this number on the USB keyboard page, or none for 0. `None` when there is no such key.
#[must_use]
pub fn of_key(held: u8, usage: u8) -> Option<Input> {
    let mut flags = 0;
    let mut last = None;
    for (bit, (key, flag)) in (0_u32..).zip(HELD) {
        if held & 1_u8.rotate_left(bit) != 0 {
            flags |= flag;
            last = Some(key);
        }
    }
    let code = if usage == 0 { last? } else { code(usage)? };
    Some(Input {
        code,
        flags,
        units: Vec::new(),
    })
}

/// The event of a letter. A new line is the Return key and a tab the Tab key.
#[must_use]
pub fn of_letter(letter: char) -> Input {
    let (code, units) = match letter {
        '\n' => (0x24, Vec::new()),
        '\t' => (0x30, Vec::new()),
        _ => {
            let mut units = [0_u16; 2];
            (0, letter.encode_utf16(&mut units).to_vec())
        }
    };
    Input {
        code,
        flags: 0,
        units,
    }
}

#[cfg(target_os = "macos")]
pub use crate::sys::typing::{ask, caps_lock, is_allowed, modifier_held, post, post_mouse};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hotkey::{digit_code, function_code, letter_code};

    #[test]
    fn the_codes_agree_with_those_of_the_hot_keys() {
        for (usage, letter) in (0x04..=0x1D).zip(b'A'..=b'Z') {
            assert_eq!(code(usage).map(u32::from), letter_code(letter));
        }
        for (usage, digit) in (0x1E..=0x26).zip(b'1'..=b'9').chain([(0x27, b'0')]) {
            assert_eq!(code(usage).map(u32::from), digit_code(digit));
        }
        for (usage, n) in (0x3A..=0x45).zip(1..=12) {
            assert_eq!(code(usage).map(u32::from), function_code(n));
        }
    }

    // derived-doc: HIToolbox `Events.h`: kVK_F13 = 0x69, kVK_F16 = 0x6A, kVK_F17 = 0x40, kVK_F20 = 0x5A.
    #[test]
    fn the_high_function_keys_end_at_twenty() {
        let all = [(13, 0x69), (16, 0x6A), (17, 0x40), (20, 0x5A)];
        assert!(
            all.iter()
                .all(|(n, code)| high_function_code(*n) == Some(*code))
        );
        assert_eq!(
            (high_function_code(12), high_function_code(21)),
            (None, None)
        );
        // F21, and Pause.
        assert_eq!((code(0x70), code(0x48)), (None, None));
    }

    #[test]
    fn a_stroke_has_its_flags_and_a_letter_is_itself() {
        let copy = of_key(0x08, 0x06).unwrap();
        assert_eq!((copy.code, copy.flags), (0x08, COMMAND));
        let alone = of_key(0x02, 0).unwrap();
        assert_eq!((alone.code, alone.flags), (0x38, SHIFT));
        assert_eq!(of_letter('é').units, [0xE9]);
        assert_eq!(of_letter('😀').units, [0xD83D, 0xDE00]);
        assert_eq!(of_letter('\n').code, 0x24);
    }
}
