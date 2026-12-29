// Facts (switch ids, flags) from a private source, cited by key as `derived-private: PN-OPPO-<n>`;
// no code copied.

//! The confirmed rows' settings the source lists and this app leaves out on purpose: they read
//! "not supported yet", never "not on" the model: the model has them (since 2026-12-17). The
//! unconfirmed rows' lists are in [`super::unconfirmed`].

use super::{Feature, OppoModel, unconfirmed};

/// The switches a confirmed entry lists that its row leaves out on purpose.
/// - Game mode `06` with game sound, where it may be `28` (PN-OPPO-18, PN-OPPO-39): `OnePlus` Buds 3,
///   Buds Pro 3, Nord Buds 4 Pro, Nord Buds 4, Buds Pro 4; OPPO Enco Buds3 Pro, Air5 Pro, Air5, X4
///   (PN-OPPO-1, PN-OPPO-2, PN-OPPO-26, PN-OPPO-27, PN-OPPO-51, PN-OPPO-67, PN-OPPO-63, PN-OPPO-62,
///   PN-OPPO-70); and the Enco Buds, whose game-mode push has its state in byte 3 (PN-OPPO-64,
///   PN-OPPO-102).
/// - Wind noise reduction `1A` with `windMode` on the realme Buds Wireless 3 `050812`: below firmware
///   `1.1.0.100` the earbuds answer `1A=0` for any id, and this app does not gate a switch on the
///   firmware (PN-OPPO-147, PN-OPPO-149).
/// - The hearing profile, which the owner line names but whose entry does not ask `0B`, the only
///   way this app reads it (PN-OPPO-372, PN-OPPO-373): realme Buds Air 7, T200, T500 Pro, Buds
///   Wireless 3 (PN-OPPO-252, PN-OPPO-135, PN-OPPO-141, PN-OPPO-148). The two sources disagree on the
///   row, so it reads neither "not on" nor a value (`docs/oppo-id-audit.md`, "Hearing profile").
const SWITCHES: [(u32, Feature); 15] = [
    (0x06_3C14, Feature::GameMode),
    (0x06_4014, Feature::GameMode),
    (0x06_6814, Feature::GameMode),
    (0x06_7014, Feature::GameMode),
    (0x06_7814, Feature::GameMode),
    (0x06_A850, Feature::GameMode),
    (0x06_C410, Feature::GameMode),
    (0x06_D810, Feature::GameMode),
    (0x06_EC10, Feature::GameMode),
    (0x06_2410, Feature::GameMode),
    (0x05_0812, Feature::WindNoise),
    (0x06_4812, Feature::HearingProfile),
    (0x06_5452, Feature::HearingProfile),
    (0x06_6452, Feature::HearingProfile),
    (0x05_0812, Feature::HearingProfile),
];

impl OppoModel {
    /// Whether the source lists `feature` for this model but this app leaves it out on purpose, so
    /// it reads "not supported yet" rather than "not on" the model.
    #[must_use]
    pub fn switch_not_ported(&self, feature: Feature) -> bool {
        !self.has(feature)
            && (SWITCHES.contains(&(self.product_id, feature))
                || unconfirmed::switch_not_ported(self.product_id, feature))
    }
}

#[cfg(test)]
mod tests;
