// Facts (product ids, names) from a private source, cited by key as `derived-private: PN-OPPO-<n>`;
// no code copied.

//! The realme speakers of this family: recognised by the product id they report, and not supported.
//!
//! They are not rows of the model table on purpose. Every row is read as earbuds, and no source
//! shows what a speaker's battery reply holds (`docs/oppo-id-audit.md`, "The realme speakers"), so
//! nothing of a speaker's battery or settings is asked for: there is only a name to show.

use dc_core::Brand;

/// A speaker this app knows by name and reads nothing else of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Speaker {
    /// The product id it reports.
    pub product_id: u32,
    /// The brand.
    pub brand: Brand,
    /// The name, without the brand.
    pub name: &'static str,
    /// The brand and the name, as [`super::OppoModel::label`] writes them.
    pub label: &'static str,
}

const fn realme(product_id: u32, name: &'static str, label: &'static str) -> Speaker {
    Speaker {
        product_id,
        brand: Brand::Realme,
        name,
        label,
    }
}

/// The speakers (derived-private: PN-OPPO-153).
pub const SPEAKERS: [Speaker; 3] = [
    realme(0x49_074B, "Cobble Speaker", "Realme Cobble Speaker"),
    realme(0xA5_FD66, "Brick Speaker", "Realme Brick Speaker"),
    realme(0xC7_0A75, "Pocket Speaker", "Realme Pocket Speaker"),
];

/// Why nothing of a speaker is read or changed: no source shows what its battery reports.
pub const SPEAKER_NOT_SUPPORTED: &str = "this speaker is recognised, but its battery is not confirmed yet, so Device Center does not show it";

/// The speaker with this product id.
#[must_use]
pub fn speaker_by_product_id(id: u32) -> Option<&'static Speaker> {
    SPEAKERS.iter().find(|s| s.product_id == id)
}

/// The speaker with this brand and name (the snapshot's `brand` and `model`).
#[must_use]
pub fn speaker_by_label(brand: Brand, name: &str) -> Option<&'static Speaker> {
    SPEAKERS.iter().find(|s| s.brand == brand && s.name == name)
}
