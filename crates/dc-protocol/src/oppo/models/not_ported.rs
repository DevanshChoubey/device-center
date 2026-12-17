// Facts (switch ids, flags) from a private source, cited by key as `derived-private: PN-OPPO-<n>`;
// no code copied.

//! The confirmed rows' settings the source lists and this app leaves out on purpose: they read
//! "not ported yet", never "not on" the model (controller ruling, 2026-12-17). The unconfirmed
//! rows' lists are in [`super::unconfirmed`].

use super::{Feature, OppoModel, unconfirmed};

/// The switches a confirmed entry lists that its row leaves out on purpose.
/// - Game mode `06` with game sound, where it may be `28` (PN-OPPO-18, PN-OPPO-39): `OnePlus` Buds 3,
///   Buds Pro 3, Nord Buds 4 Pro, Nord Buds 4, Buds Pro 4; OPPO Enco Buds3 Pro, Air5 Pro, Air5, X4
///   (PN-OPPO-1, PN-OPPO-2, PN-OPPO-26, PN-OPPO-27, PN-OPPO-51, PN-OPPO-67, PN-OPPO-63, PN-OPPO-62,
///   PN-OPPO-70); and the Enco Buds, whose game-mode push has its state in byte 3 (PN-OPPO-64,
///   PN-OPPO-102).
/// - Auto answer with `autoAnswer`, a write-only row the buds never report (PN-OPPO-145): realme
///   Buds Air 5 Pro, Air 5, Air6 Pro, Air6, T500 Pro, Air8 Pro (PN-OPPO-109, PN-OPPO-108,
///   PN-OPPO-111, PN-OPPO-110, PN-OPPO-123, PN-OPPO-112).
/// - Wind noise reduction `1A` with `windMode` on the realme Buds Wireless 3 `050812`: below firmware
///   `1.1.0.100` the earbuds answer `1A=0` for any id, and this app does not gate a switch on the
///   firmware (PN-OPPO-147, PN-OPPO-149).
/// - The hearing profile, which the owner line names but whose entry does not ask `0B`, the only
///   way this app reads it (PN-OPPO-372, PN-OPPO-373): realme Buds Air 7, T200, T500 Pro, Buds
///   Wireless 3 (PN-OPPO-252, PN-OPPO-135, PN-OPPO-141, PN-OPPO-148), and BudsLink's Buds Wireless 3
///   row `200005`, the same name. The two sources disagree on the row, so it reads neither "not on"
///   nor a value (`docs/oppo-id-audit.md`, "Hearing profile").
const SWITCHES: [(u32, Feature); 22] = [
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
    (0x06_1C12, Feature::AutoAnswer),
    (0x06_2012, Feature::AutoAnswer),
    (0x06_3012, Feature::AutoAnswer),
    (0x06_3412, Feature::AutoAnswer),
    (0x06_6452, Feature::AutoAnswer),
    (0x06_6C12, Feature::AutoAnswer),
    (0x05_0812, Feature::WindNoise),
    (0x06_4812, Feature::HearingProfile),
    (0x06_5452, Feature::HearingProfile),
    (0x06_6452, Feature::HearingProfile),
    (0x05_0812, Feature::HearingProfile),
    (0x20_0005, Feature::HearingProfile),
];

/// The confirmed rows whose entry has `bassEngine`, the bass level's only source (PN-OPPO-244),
/// which no owner line or firmware note covers: realme Buds Wireless 3, Air 5 Pro, Air 5, Air6
/// Pro, Air6, T310, T200; `OnePlus` `BulletsWireless` Z2 ANC, Bullets Wireless Z3, Buds Pro 2, Nord
/// Buds 2, Buds Ace, Buds Pro 2R, Buds 3, Buds Pro 3, Nord Buds 3 Pro, Nord Buds 3, Nord Buds 4 Pro,
/// Nord Buds 4, Buds Pro 4; OPPO Enco Air5 Pro, X4 (PN-OPPO-147, PN-OPPO-109, PN-OPPO-108,
/// PN-OPPO-111, PN-OPPO-110, PN-OPPO-121, PN-OPPO-117, PN-OPPO-54, PN-OPPO-55, PN-OPPO-5,
/// PN-OPPO-56, PN-OPPO-49, PN-OPPO-52, PN-OPPO-1 to PN-OPPO-4, PN-OPPO-26, PN-OPPO-27, PN-OPPO-51,
/// PN-OPPO-63, PN-OPPO-70).
const BASS_LEVEL: [u32; 22] = [
    0x05_0812, 0x06_1C12, 0x06_2012, 0x06_3012, 0x06_3412, 0x06_3C12, 0x06_5452, 0x05_0C14,
    0x05_1014, 0x06_2014, 0x06_2414, 0x06_2814, 0x06_3414, 0x06_3C14, 0x06_4014, 0x06_4414,
    0x06_5014, 0x06_6814, 0x06_7014, 0x06_7814, 0x06_C410, 0x06_EC10,
];

impl OppoModel {
    /// Whether the source lists `feature` for this model but this app leaves it out on purpose, so
    /// it reads "not ported yet" rather than "not on" the model.
    #[must_use]
    pub fn switch_not_ported(&self, feature: Feature) -> bool {
        !self.has(feature)
            && (SWITCHES.contains(&(self.product_id, feature))
                || unconfirmed::switch_not_ported(self.product_id, feature))
    }

    /// Whether the source lists the bass level for this model but this app leaves it out on
    /// purpose, so it reads "not ported yet" rather than "not on" the model.
    #[must_use]
    pub fn bass_level_not_ported(&self) -> bool {
        !self.bass_level
            && (BASS_LEVEL.contains(&self.product_id)
                || unconfirmed::bass_level_not_ported(self.product_id))
    }
}

#[cfg(test)]
mod tests;
