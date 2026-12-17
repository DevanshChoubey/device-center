//! The unconfirmed DIZO entries, typed out from the private notes in the source's own terms.

use super::super::DIZO_UNCONFIRMED;
use super::{Entry, check_table};

/// derived-private: one key per entry (PN-OPPO-239, PN-OPPO-240; the DIZO Wireless, PN-OPPO-238, has
/// no row), in the source's order; the
/// notes' model page lists them under realme (PN-OPPO-151), their names start with `DIZO`
/// (PN-OPPO-155).
const SOURCE: [Entry; 2] = [
    // PN-OPPO-239
    Entry {
        id: 0xC7_0A6F,
        name: "DIZO GoPods D",
        status_query: "",
        flags: &[],
        anc: "",
        eq_kind: None,
        eq: "",
    },
    // PN-OPPO-240
    Entry {
        id: 0xC7_0A70,
        name: "DIZO GoPods",
        status_query: "",
        flags: &[],
        anc: "",
        eq_kind: None,
        eq: "",
    },
];

// Each row against its entry: brand DIZO, name, two buds and a case, and nothing else to read.
#[test]
fn dizo_rows_match_the_source() {
    check_table(&DIZO_UNCONFIRMED, &SOURCE);
}
