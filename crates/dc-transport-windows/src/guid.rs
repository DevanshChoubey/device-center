//! GUIDs in text order, as `windows_core::GUID::from_u128` and `to_u128` use them.

/// The 16 UUID bytes (text order, big-endian) as the `u128` for `GUID::from_u128`.
#[must_use]
pub fn guid_u128(uuid: [u8; 16]) -> u128 {
    u128::from_be_bytes(uuid)
}

/// The 16 UUID bytes (text order) of the `u128` from `GUID::to_u128`.
#[must_use]
pub fn uuid_from_guid_u128(raw: u128) -> [u8; 16] {
    raw.to_be_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guid_matches_uuid_text_order() {
        // derived-doc: windows-core 0.62.2 src/guid.rs `GUID::from_u128` (the crate in use; read
        // 2026-11-30): the u128 is the GUID in its text order. Sony v1 UUID from BudsLink sonyDevice.js (c7d169b).
        // 96cc203e-5068-46ad-b32d-e316f5e069ba as bytes, in text order
        let v1 = [
            0x96, 0xcc, 0x20, 0x3e, 0x50, 0x68, 0x46, 0xad, 0xb3, 0x2d, 0xe3, 0x16, 0xf5, 0xe0,
            0x69, 0xba,
        ];
        assert_eq!(guid_u128(v1), 0x96cc203e_5068_46ad_b32d_e316f5e069ba);
        assert_eq!(
            uuid_from_guid_u128(0x96cc203e_5068_46ad_b32d_e316f5e069ba),
            v1
        );
    }
}
