//! WinRT Bluetooth addresses: a `u64` holding the six bytes, first byte most significant.

/// The six address bytes as WinRT's `BluetoothAddress` integer, first byte in bits 40-47.
#[must_use]
pub fn addr_to_u64(addr: [u8; 6]) -> u64 {
    addr.iter().fold(0u64, |acc, &b| (acc << 8) | u64::from(b))
}

/// The six address bytes of a WinRT `BluetoothAddress`, or `None` when bits 48-63 are set (it is
/// not a 48-bit address).
#[must_use]
pub fn addr_from_u64(raw: u64) -> Option<[u8; 6]> {
    if raw >> 48 != 0 {
        return None;
    }
    let b = raw.to_be_bytes();
    Some([
        *b.get(2)?,
        *b.get(3)?,
        *b.get(4)?,
        *b.get(5)?,
        *b.get(6)?,
        *b.get(7)?,
    ])
}

/// The device's address in a Bluetooth `DeviceInformation.Id`, whose last 17 characters are the
/// address (`Bluetooth#Bluetooth<adapter address>-<device address>`). Used only when Windows will
/// not open the device. The form is not documented, so anything else is `None`, never a guess.
#[must_use]
pub fn addr_from_id(id: &str) -> Option<[u8; 6]> {
    let (_, text) = id.rsplit_once('-')?;
    let mut addr = [0u8; 6];
    let mut pairs = text.split(':');
    for byte in &mut addr {
        let pair = pairs.next().filter(|p| p.len() == 2)?;
        if !pair.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        *byte = u8::from_str_radix(pair, 16).ok()?;
    }
    pairs.next().is_none().then_some(addr)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addr_round_trips_msb_first() {
        // pending (Calls made, item 10): byte order not documented by Microsoft; checked on hardware (W-2).
        assert_eq!(addr_to_u64([2, 0, 0, 0, 0, 1]), 0x0000_0200_0000_0001);
        assert_eq!(
            addr_from_u64(0x0000_0200_0000_0001),
            Some([2, 0, 0, 0, 0, 1])
        );
        assert_eq!(addr_from_u64(0x0001_0000_0000_0000), None);
    }

    #[test]
    fn addr_is_read_from_a_device_id() {
        // The form other clients show in their logs; made-up addresses.
        let id = "Bluetooth#Bluetooth02:00:00:00:00:09-02:00:00:00:00:a1";
        assert_eq!(addr_from_id(id), Some([2, 0, 0, 0, 0, 0xA1]));
        for other in [
            "",
            "Bluetooth#Bluetooth02:00:00:00:00:09",
            "x-02:00:00:00:00",
            "x-02:00:00:00:00:a1:01",
            "x-02:00:00:00:00:+1",
        ] {
            assert_eq!(addr_from_id(other), None, "{other}");
        }
    }
}
