// Facts (product ids, noise bits, preset ids, switch ids) from a private source, cited by key as
// `derived-private: PN-OPPO-<n>`; no code copied.

//! The unconfirmed DIZO models (PN-OPPO-151): rows as data (rule A10), read only. Their entries
//! have no switch list, noise or preset data, so only the battery is read: two buds and a case
//! (PN-OPPO-100). The DIZO Wireless (PN-OPPO-238), a neckband whose battery shape no source gives,
//! has no row.

use dc_core::Brand::Dizo;

use super::{OppoModel, row};

/// The models, in the order of the source's list (PN-OPPO-239, PN-OPPO-240).
pub const DIZO_UNCONFIRMED: [OppoModel; 2] = [
    // PN-OPPO-239.
    row(0xC7_0A6F, Dizo, "GoPods D", true, &[], &[], &[]),
    // PN-OPPO-240.
    row(0xC7_0A70, Dizo, "GoPods", true, &[], &[], &[]),
];
