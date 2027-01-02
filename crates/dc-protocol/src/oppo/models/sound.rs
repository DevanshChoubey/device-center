// Facts (which entries list custom equalizer curves and which ask the hearing profile switch) from
// a private source, cited by key as `derived-private: PN-OPPO-<n>`; no code copied. Two more rows
// with custom curves from BudsLink (https://github.com/maniacx/BudsLink),
// opoBuds/deviceConfigs/RealmeBudsAir7.js:17 and RealmeBudsAir7Pro.js:17 (`customEqSupport`),
// commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. Copyright (C) maniacx and BudsLink
// contributors. GPL-3.0-or-later.

//! Which rows have custom equalizer curves and the hearing profile switch: two lists of product
//! ids, as data (rule A10).
//!
//! A row has custom curves where its entry has `customEq` (PN-OPPO-371), or where BudsLink's
//! config has `customEqSupport` (the realme Buds Air 7 and Air 7 Pro, which the private source's
//! entries leave out: a dispute on the row, not on a byte, settled by the earbuds' own bitmap on
//! the link; `docs/oppo-id-audit.md`, "Custom equalizer"). The source reads them only
//! where the command bitmap also lists them (bit 34, PN-OPPO-369, PN-OPPO-370), so a row on the list
//! still needs that bit on the link. A row has the hearing profile (`0B`) where its entry's
//! `statusQuery` asks it (PN-OPPO-373): the source shows the switch where the earbuds' answer has it
//! (PN-OPPO-370), and asks no switch that the entry's query leaves out. An entry with no
//! `statusQuery` has no switch here, as every other switch (`super::unconfirmed`).

use super::{Feature, OppoModel};

/// The rows with custom equalizer curves (`customEq`; derived-private: PN-OPPO-371), in the
/// source's order. `OnePlus` Bullets Wireless Z2 ANC, Buds Pro, realme Buds Air 3S, `OnePlus` Buds Z2,
/// Nord Buds, Buds N, Buds Pro 2, Nord Buds 2, Buds Ace, Nord Buds 2r, Buds Pro 2（轻享版）, Buds Pro
/// 2R, realme Buds T310, `OnePlus` Buds 3, Buds Pro 3, Nord Buds 3 Pro, Buds V, Buds Ace 2, Nord Buds 3,
/// Buds 4, realme Buds T200x, `OnePlus` Nord Buds 3r, Buds 3V, Buds Ace 3, realme Buds T500 Pro, Buds
/// Air8, `OnePlus` Nord Buds 4 Pro, Nord Buds 4, OPPO Enco X3, `OnePlus` Flow Buds, Buds Pro 4, OPPO Enco
/// Free4, Air4i, Buds3 Pro, R4, X3s, Free4（丹拿版）, Air5 Pro, Air5s, Air5, Air5s（星光版）, X4,
/// Buds3s. Then BudsLink's realme Buds Air 7 and Air 7 Pro. Then the 21 rows that realme Link 5.8.811's own configs give a
/// custom equalizer (`eq.custom`) and neither list has, as `Omega-Destroyer/PairFree` 67877f47 has them
/// (`data/oneplus/realme.json`): the realme `TechLife` Wireless Z3 and Z3ANC, Buds, Buds T500 and T500 Pro, Buds Air 5,
/// Air 5 Pro, Air6, Air6 Pro, Air8 Pro, Clip, T200, T200 Lite (and T02), T500 Pro HP Ed, T300, Wireless 3 Neo,
/// Wireless 3, Wireless 5 ANC, Wireless 6 Neo, N1 and N1 Pro.
pub const CUSTOM_EQ_MODELS: [u32; 66] = [
    0x05_0C14, 0x06_0C14, 0x06_1012, 0x06_1014, 0x06_1414, 0x06_1814, 0x06_2014, 0x06_2414,
    0x06_2814, 0x06_2C14, 0x06_3014, 0x06_3414, 0x06_3C12, 0x06_3C14, 0x06_4014, 0x06_4414,
    0x06_4814, 0x06_4C14, 0x06_5014, 0x06_5414, 0x06_5852, 0x06_5854, 0x06_6054, 0x06_6414,
    0x06_6452, 0x06_6812, 0x06_6814, 0x06_7014, 0x06_7410, 0x06_7414, 0x06_7814, 0x06_8C10,
    0x06_9850, 0x06_A850, 0x06_AC50, 0x06_BC10, 0x06_C010, 0x06_C410, 0x06_C810, 0x06_D810,
    0x06_E810, 0x06_EC10, 0x06_F450, 0x06_4812, 0x06_4C12, 0x05_1C52, 0x05_2052, 0x06_6012,
    0x06_7052, 0x06_7852, 0x06_2012, 0x06_1C12, 0x06_3412, 0x06_3012, 0x06_6C12, 0x06_5C12,
    0x06_5452, 0x06_5052, 0x06_7452, 0x06_2412, 0x05_0C12, 0x05_0812, 0x05_1412, 0x05_1812,
    0x06_4012, 0x06_3812,
];

/// The rows whose entry's `statusQuery` asks the hearing profile `0B` (derived-private:
/// PN-OPPO-373), in the source's order. `OnePlus` Buds Pro, OPPO Enco X, realme Buds Air 5 Pro, OPPO
/// Enco Free2, `OnePlus` Buds Pro 2, realme Buds Air6 Pro, `OnePlus` Buds Pro 2（轻享版）, Buds Pro 2R, OPPO
/// Enco X2, `OnePlus` Buds 3, Buds Pro 3, Nord Buds 3 Pro, realme Buds Air7 Pro, `OnePlus` Buds Ace 2,
/// Nord Buds 3, Buds 4, OPPO Enco Air3 Pro, Free3, `OnePlus` Buds Ace 3, OPPO Enco X3i, `OnePlus` Nord
/// Buds 4 Pro, realme Buds Air8 Pro, `OnePlus` Nord Buds 4, OPPO Enco X3, `OnePlus` Flow Buds, Buds Pro 4,
/// OPPO Enco Air4 Pro, Free4, Air4, R3 Pro, Buds3 Pro+, X3s, Free4（丹拿版）, Air5 Pro, Air5s, Air5,
/// Air5s（星光版）, X4, Air4s. Then the realme Buds Air 3, from the maker's data as
/// `Omega-Destroyer/PairFree` 629c134 has it (`data/oneplus/realme.json` L10882, switch 11).
pub const HEARING_PROFILE_MODELS: [u32; 40] = [
    0x06_0C14, 0x06_1410, 0x06_1C12, 0x06_2010, 0x06_2014, 0x06_3012, 0x06_3014, 0x06_3414,
    0x06_3C10, 0x06_3C14, 0x06_4014, 0x06_4414, 0x06_4C12, 0x06_4C14, 0x06_5014, 0x06_5414,
    0x06_5C10, 0x06_6010, 0x06_6414, 0x06_6810, 0x06_6814, 0x06_6C12, 0x06_7014, 0x06_7410,
    0x06_7414, 0x06_7814, 0x06_7C10, 0x06_8C10, 0x06_9010, 0x06_9C10, 0x06_A010, 0x06_BC10,
    0x06_C010, 0x06_C410, 0x06_C810, 0x06_D810, 0x06_E810, 0x06_EC10, 0x06_F010, 0x06_0812,
];

/// The one switch of the hearing profile's own read (`0x010D [01 0B]`): it is asked apart from the
/// row's other switches, so a row's query stays what it was.
pub static HEARING_PROFILE_QUERY: [Feature; 1] = [Feature::HearingProfile];

impl OppoModel {
    /// Whether the row has custom equalizer curves ([`CUSTOM_EQ_MODELS`]). The earbuds must also
    /// list them in the command bitmap read on the link (bit 34) before they are read.
    #[must_use]
    pub fn has_custom_eq(&self) -> bool {
        CUSTOM_EQ_MODELS.contains(&self.product_id)
    }

    /// Whether the row has the hearing profile switch ([`HEARING_PROFILE_MODELS`]).
    #[must_use]
    pub fn has_hearing_profile(&self) -> bool {
        HEARING_PROFILE_MODELS.contains(&self.product_id)
    }
}

#[cfg(test)]
mod tests;
