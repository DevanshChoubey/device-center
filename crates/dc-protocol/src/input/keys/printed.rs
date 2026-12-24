//! What is printed on a key, as a number of the USB HID usage tables.

/// The number of what is printed on a key, in the USB HID usage tables: what it types as long as nobody changed it.
pub(in crate::input) fn usage(name: &str) -> Option<u8> {
    // The second one of a keyboard that is split in the middle.
    let one = match name
        .strip_prefix("Right ")
        .filter(|n| *n == "B")
        .unwrap_or(name)
        .as_bytes()
    {
        [letter @ b'A'..=b'Z'] => letter.checked_sub(b'A')?.checked_add(0x04),
        [digit @ b'1'..=b'9'] => digit.checked_sub(b'1')?.checked_add(0x1E),
        [b'F', digits @ ..] => {
            let number: u8 = std::str::from_utf8(digits).ok()?.parse().ok()?;
            number
                .checked_add(0x39)
                .filter(|_| (1..=12).contains(&number))
        }
        _ => None,
    };
    one.or_else(|| other(name))
}

#[rustfmt::skip]
fn other(name: &str) -> Option<u8> {
    Some(match name {
        "0" => 0x27, "Enter" => 0x28, "Esc" => 0x29, "Backspace" => 0x2A, "Tab" => 0x2B, "Space" | "Right Space" => 0x2C,
        "-" => 0x2D, "=" => 0x2E, "[" => 0x2F, "]" => 0x30, "\\" => 0x31, "Key left of Enter" => 0x32,
        ";" => 0x33, "'" => 0x34, "`" => 0x35, "," => 0x36, "." => 0x37, "/" => 0x38, "Caps Lock" => 0x39,
        "Print Screen" => 0x46, "Insert" => 0x49, "Home" => 0x4A, "Page Up" => 0x4B, "Delete" => 0x4C,
        "End" => 0x4D, "Page Down" => 0x4E, "Right" => 0x4F, "Left" => 0x50, "Down" => 0x51, "Up" => 0x52,
        "Scroll Lock" => 0x47, "Pause" => 0x48, "Num Lock" => 0x53, "Num /" => 0x54, "Num *" => 0x55, "Num -" => 0x56,
        "Num +" => 0x57, "Num Enter" => 0x58, "Num 1" => 0x59, "Num 2" => 0x5A, "Num 3" => 0x5B, "Num 4" => 0x5C,
        "Num 5" => 0x5D, "Num 6" => 0x5E, "Num 7" => 0x5F, "Num 8" => 0x60, "Num 9" => 0x61, "Num 0" => 0x62,
        "Num ." => 0x63, "Key left of Z" => 0x64, "Menu" => 0x65,
        "Left Ctrl" => 0xE0, "Left Shift" => 0xE1, "Left Alt" => 0xE2, "Left Win" => 0xE3,
        "Right Ctrl" => 0xE4, "Right Shift" => 0xE5, "Right Alt" => 0xE6, "Right Win" => 0xE7,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // derived-doc: the USB HID usage tables, keyboard page.
    #[test]
    fn keys_have_the_numbers_of_the_usage_tables() {
        for (name, number) in [
            ("A", 0x04),
            ("Z", 0x1D),
            ("1", 0x1E),
            ("F1", 0x3A),
            ("F12", 0x45),
        ] {
            assert_eq!(usage(name), Some(number));
        }
        for name in ["", "a", "F0", "F13", "F999", "Fn", "Knob"] {
            assert_eq!(usage(name), None, "{name}");
        }
    }
}
