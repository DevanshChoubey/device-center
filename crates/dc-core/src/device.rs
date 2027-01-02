//! Device identity and classification.

use std::fmt::{self, Write as _};

/// What kind of device it is.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum DeviceClass {
    /// Over-ear or on-ear headphones.
    Headphones,
    /// True wireless earbuds.
    Earbuds,
    /// Smart watch.
    Watch,
    /// Fitness band.
    Band,
    /// Smart ring.
    Ring,
    /// Microphone.
    Mic,
    /// Anything else.
    Other,
}

/// The maker's protocol family.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Brand {
    /// Sony.
    Sony,
    /// Samsung (Galaxy Buds).
    Samsung,
    /// Google (Pixel Buds).
    Google,
    /// Nothing (Nothing and CMF).
    Nothing,
    /// Soundcore (Anker).
    Soundcore,
    /// Bose.
    Bose,
    /// `OnePlus` (earbuds that speak the OPPO-family protocol).
    OnePlus,
    /// `Realme` (earbuds that speak the OPPO-family protocol).
    Realme,
    /// Cambridge Audio.
    CambridgeAudio,
    /// Xiaomi, and its Redmi earbuds.
    Xiaomi,
    /// Sennheiser.
    Sennheiser,
    /// Apple, and its Beats.
    Apple,
    /// Edifier.
    Edifier,
    /// OPPO (earbuds that speak the OPPO-family protocol).
    Oppo,
    /// DIZO (earbuds that speak the OPPO-family protocol).
    Dizo,
    /// vivo.
    Vivo,
    /// iQOO, vivo's second brand (the same protocol).
    Iqoo,
    /// JBL.
    Jbl,
    /// Huawei (`FreeBuds`, `FreeClip` and `FreeLace`).
    Huawei,
    /// Honor.
    Honor,
    /// Jabra.
    Jabra,
    /// SOUNDPEATS.
    Soundpeats,
    /// TRUEFREE, SOUNDPEATS' second brand (the same protocol).
    Truefree,
    /// `EarFun`.
    Earfun,
    /// 1MORE.
    OneMore,
    /// Technics.
    Technics,
    /// Moondrop.
    Moondrop,
    /// Motorola.
    Motorola,
    /// Baseus.
    Baseus,
    /// Haylou.
    Haylou,
    /// QCY.
    Qcy,
    /// TOZO.
    Tozo,
    /// Shokz.
    Shokz,
    /// Skullcandy.
    Skullcandy,
}

/// A stable 16-byte device identifier.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct DeviceId([u8; 16]);

impl DeviceId {
    /// Wraps the 16 identifier bytes.
    pub fn from_bytes(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }

    /// The first 4 bytes as 8 lowercase hex characters, for short display.
    pub fn short(&self) -> String {
        let mut out = String::with_capacity(8);
        for b in self.0.iter().take(4) {
            out.extend(hex_digits(*b));
        }
        out
    }
}

/// The two lowercase hex digits of a byte.
fn hex_digits(b: u8) -> impl Iterator<Item = char> {
    [b >> 4, b & 0x0f]
        .into_iter()
        .filter_map(|n| char::from_digit(u32::from(n), 16))
}

impl fmt::Display for DeviceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0
            .iter()
            .flat_map(|b| hex_digits(*b))
            .try_for_each(|c| f.write_char(c))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // derived-doc: docs/superpowers/plans/2026-11-30-brand-bose.md Task 1 (the derive order;
    // new brands append).
    #[test]
    fn brand_order_is_stable() {
        assert!(Brand::Sony < Brand::Samsung);
        assert!(Brand::Samsung < Brand::Bose);
    }

    #[test]
    fn device_id_short_is_8_hex() {
        assert_eq!(DeviceId::from_bytes([0xab; 16]).short(), "abababab");
    }

    #[test]
    fn device_id_display_is_32_hex() {
        let mut b = [0u8; 16];
        b[0] = 0x01;
        b[15] = 0xff;
        assert_eq!(
            DeviceId::from_bytes(b).to_string(),
            "010000000000000000000000000000ff"
        );
    }
}
