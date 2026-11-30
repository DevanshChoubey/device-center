//! Bluetooth UUID expansion.

/// The Bluetooth base UUID, `00000000-0000-1000-8000-00805F9B34FB`.
///
/// derived-doc: Core 5.4 Vol 3 Part B section 2.5.1 (read 2026-11-30).
const BASE: [u8; 16] = [
    0, 0, 0, 0, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0x80, 0x5F, 0x9B, 0x34, 0xFB,
];

/// Expands a 2-, 4- or 16-byte UUID (big-endian) to 16 bytes with the Bluetooth base UUID.
/// Any other length gives `None`.
#[must_use]
pub fn expand_uuid(bytes: &[u8]) -> Option<[u8; 16]> {
    let mut out = BASE;
    match bytes.len() {
        2 => out.get_mut(2..4)?.copy_from_slice(bytes),
        4 => out.get_mut(..4)?.copy_from_slice(bytes),
        16 => out.copy_from_slice(bytes),
        _ => return None,
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_uuids_expand_with_the_base_uuid() {
        // derived-doc: Core 5.4 Vol 3 Part B §2.5.1 (URL in W2), read 2026-11-30.
        let base = |v: u32| {
            let mut u = [
                0, 0, 0, 0, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0x80, 0x5F, 0x9B, 0x34, 0xFB,
            ];
            u[..4].copy_from_slice(&v.to_be_bytes());
            u
        };
        assert_eq!(expand_uuid(&[0x12, 0x00]), Some(base(0x1200)));
        assert_eq!(expand_uuid(&[0, 0, 0x12, 0x00]), Some(base(0x1200)));
        assert_eq!(expand_uuid(&[0xAB; 16]), Some([0xAB; 16]));
        assert_eq!(expand_uuid(&[1, 2, 3]), None);
    }
}
