//! Masking Bluetooth addresses in text (rule D7).

/// Whether `window` is an address `XX?XX?XX?XX?XX?XX` with `?` one of `:`, `_` or `-` throughout.
#[cfg_attr(
    all(not(target_os = "linux"), not(test)),
    expect(
        dead_code,
        reason = "used by the BlueZ backend; the WinRT and IOBluetooth adapters call it once written"
    )
)]
fn is_address(window: &[u8]) -> bool {
    let Some(&sep) = window.get(2) else {
        return false;
    };
    window.len() == 17
        && (sep == b':' || sep == b'_' || sep == b'-')
        && window.iter().enumerate().all(|(i, &b)| {
            if i % 3 == 2 {
                b == sep
            } else {
                b.is_ascii_hexdigit()
            }
        })
}

/// Replaces every Bluetooth address in `message` (`AA:BB:..`, the D-Bus path form
/// `AA_BB_..` or the IOBluetooth form `AA-BB-..`) with `**:**:..` / `**_**_..` / `**-**-..`, so errors can be shown and logged (rule D7).
#[cfg_attr(
    all(not(target_os = "linux"), not(test)),
    expect(
        dead_code,
        reason = "used by the BlueZ backend; the WinRT and IOBluetooth adapters call it once written"
    )
)]
pub(crate) fn sanitize(message: &str) -> String {
    let bytes = message.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while let Some(&b) = bytes.get(i) {
        let end = i.saturating_add(17);
        let window = bytes.get(i..end).unwrap_or_default();
        let before_ok = i
            .checked_sub(1)
            .and_then(|p| bytes.get(p))
            .is_none_or(|c| !c.is_ascii_alphanumeric());
        let after_ok = bytes.get(end).is_none_or(|c| !c.is_ascii_alphanumeric());
        if before_ok && after_ok && is_address(window) {
            let sep = window.get(2).copied().unwrap_or(b':');
            for part in 0..6 {
                if part > 0 {
                    out.push(sep);
                }
                out.extend_from_slice(b"**");
            }
            i = end;
        } else {
            out.push(b);
            i = i.saturating_add(1);
        }
    }
    // Only ASCII ranges were replaced, so the bytes are still UTF-8.
    String::from_utf8(out).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_masks_both_address_forms() {
        assert_eq!(
            sanitize("/org/bluez/hci0/dev_02_00_00_00_0A_ff/x and 02:00:00:00:0a:FF."),
            "/org/bluez/hci0/dev_**_**_**_**_**_**/x and **:**:**:**:**:**."
        );
        // Not addresses: too short, mixed separators, part of a longer hex run.
        for keep in [
            "02:00:00:00:00",
            "02:00_00:00:00:01",
            "002:00:00:00:00:01x",
            "ab",
        ] {
            assert_eq!(sanitize(keep), keep);
        }
    }

    #[test]
    fn sanitize_masks_dash_form() {
        // derived-doc: IOBluetoothDevice addressString, https://developer.apple.com/documentation/iobluetooth/iobluetoothdevice/addressstring
        // (read 2026-11-30): dash-separated form. Test address from the local range (E8).
        assert_eq!(
            sanitize("dev 02-00-00-00-0a-FF gone"),
            "dev **-**-**-**-**-** gone"
        );
        assert_eq!(sanitize("02-00-00-00-00"), "02-00-00-00-00");
        assert_eq!(sanitize("02-00:00-00-00-01"), "02-00:00-00-00-01");
    }
}
