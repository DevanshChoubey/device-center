// Facts (product ids, noise bits, preset ids, switch ids) from a private source, cited by key as
// `derived-private: PN-OPPO-<n>`; no code copied.

//! The unconfirmed DIZO models (PN-OPPO-151): rows as data (rule A10), read only. Their entries
//! have no switch list, noise or preset data, so only the battery is read; none has `oneButton`,
//! so each reads two buds and a case (PN-OPPO-100), except the DIZO Wireless neckband, whose parts
//! come from its battery reply (`OppoModel::parts_from_reply`).

use dc_core::Brand::Dizo;

use super::{OppoModel, row};

/// The models, in the order of the source's list (PN-OPPO-238 to PN-OPPO-240).
pub const DIZO_UNCONFIRMED: [OppoModel; 3] = [
    // PN-OPPO-238.
    row(0xC7_0A6E, Dizo, "Wireless", true, &[], &[], &[]),
    // PN-OPPO-239.
    row(0xC7_0A6F, Dizo, "GoPods D", true, &[], &[], &[]),
    // PN-OPPO-240.
    row(0xC7_0A70, Dizo, "GoPods", true, &[], &[], &[]),
];
