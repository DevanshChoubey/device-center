//! IOBluetooth address strings: `xx-xx-xx-xx-xx-xx`.

/// Parses an address string of six hex pairs joined by `-` or `:` (one separator throughout,
/// either case). `None` for anything else.
#[must_use]
pub fn parse_address_string(text: &str) -> Option<[u8; 6]> {
    let sep = match text.as_bytes().get(2)? {
        b'-' => '-',
        b':' => ':',
        _ => return None,
    };
    let mut out = [0u8; 6];
    let mut parts = text.split(sep);
    for slot in &mut out {
        let part = parts.next()?;
        if part.len() != 2 || !part.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        *slot = u8::from_str_radix(part, 16).ok()?;
    }
    if parts.next().is_some() {
        return None;
    }
    Some(out)
}

/// The lower-case dash form, as `deviceWithAddressString` accepts.
#[must_use]
pub fn address_string(addr: [u8; 6]) -> String {
    let parts: Vec<String> = addr.iter().map(|b| format!("{b:02x}")).collect();
    parts.join("-")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn address_string_forms() {
        // derived-doc: IOBluetoothDevice addressString, https://developer.apple.com/documentation/iobluetooth/iobluetoothdevice/addressstring
        // (read 2026-11-30): dash-separated form. Test address from the local range (E8).
        assert_eq!(
            parse_address_string("02-00-00-00-0a-ff"),
            Some([2, 0, 0, 0, 0x0a, 0xff])
        );
        assert_eq!(
            parse_address_string("02:00:00:00:0A:FF"),
            Some([2, 0, 0, 0, 0x0a, 0xff])
        );
        for bad in [
            "",
            "02-00-00-00-00",
            "02-00-00-00-00-00-00",
            "02-00:00-00-00-01",
            "zz-00-00-00-00-01",
            "+2-00-00-00-00-01",
        ] {
            assert_eq!(parse_address_string(bad), None, "{bad:?}");
        }
        assert_eq!(
            address_string([2, 0, 0, 0, 0x0a, 0xff]),
            "02-00-00-00-0a-ff"
        );
    }
}
