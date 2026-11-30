//! The BlueZ `Modalias` text for a `PnP` ID.

/// The `Modalias` string BlueZ builds from a `PnP` ID record (`bt_modalias`): `bluetooth:` for
/// vendor-ID source 1, `usb:` for 2, `None` for anything else.
#[cfg_attr(
    all(not(target_os = "linux"), not(target_os = "windows"), not(test)),
    expect(
        dead_code,
        reason = "used by the BlueZ backend; the IOBluetooth adapter calls it once written"
    )
)]
pub(crate) fn modalias_from_pnp(
    source: u16,
    vendor: u16,
    product: u16,
    version: u16,
) -> Option<String> {
    let prefix = match source {
        1 => "bluetooth",
        2 => "usb",
        _ => return None,
    };
    Some(format!(
        "{prefix}:v{vendor:04X}p{product:04X}d{version:04X}"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modalias_matches_bluez_bt_modalias() {
        // derived-doc: https://raw.githubusercontent.com/bluez/bluez/master/src/uuid-helper.c
        // `bt_modalias` (read 2026-11-30): source 1 -> "bluetooth:v%04Xp%04Xd%04X", 2 -> "usb:...",
        // anything else -> NULL. 0x054C/0x0D58 from BudsLink cfg/WH-1000XM4.js (c7d169b);
        // d0C00 is a test input.
        assert_eq!(
            modalias_from_pnp(1, 0x054C, 0x0D58, 0x0C00).as_deref(),
            Some("bluetooth:v054Cp0D58d0C00")
        );
        assert_eq!(
            modalias_from_pnp(2, 1, 2, 3).as_deref(),
            Some("usb:v0001p0002d0003")
        );
        assert_eq!(modalias_from_pnp(0, 1, 2, 3), None);
        assert_eq!(modalias_from_pnp(3, 1, 2, 3), None);
    }
}
