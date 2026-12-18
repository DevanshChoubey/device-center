//! The unconfirmed `OnePlus` entries, typed out from the private notes in the source's own terms.

use super::super::ONEPLUS_UNCONFIRMED;
use super::{Entry, check_table};

/// derived-private: one key per entry (PN-OPPO-156 to PN-OPPO-171), in the source's order.
const SOURCE: [Entry; 16] = [
    // PN-OPPO-156
    Entry {
        id: 0x05_0414,
        name: "OnePlus Bullets Wireless Z2",
        status_query: "",
        flags: &[],
        anc: "",
        eq_kind: None,
        eq: "",
    },
    // PN-OPPO-157
    Entry {
        id: 0x06_0414,
        name: "OnePlus Buds",
        status_query: "05",
        flags: &[],
        anc: "",
        eq_kind: None,
        eq: "",
    },
    // PN-OPPO-158
    Entry {
        id: 0x06_0814,
        name: "OnePlus Buds Z",
        status_query: "05",
        flags: &[],
        anc: "",
        eq_kind: None,
        eq: "",
    },
    // PN-OPPO-159
    Entry {
        id: 0x06_0C14,
        name: "OnePlus Buds Pro",
        status_query: "05 04 0B 0F 11",
        flags: &[],
        anc: "7@4 4@3 3@2 1@0 2@1",
        eq_kind: None,
        eq: "11@0 13@3 14@2 12@1",
    },
    // PN-OPPO-160
    Entry {
        id: 0x06_1414,
        name: "OnePlus Nord Buds",
        status_query: "05 06",
        flags: &[],
        anc: "",
        eq_kind: Some(4),
        eq: "11@0 13@3 14@2 12@1",
    },
    // PN-OPPO-161
    Entry {
        id: 0x06_1814,
        name: "OnePlus Buds N",
        status_query: "05 06",
        flags: &[],
        anc: "",
        eq_kind: Some(4),
        eq: "11@0 13@3 14@2 12@1",
    },
    // PN-OPPO-162
    Entry {
        id: 0x06_1C14,
        name: "OnePlus Nord Buds CE",
        status_query: "05 06",
        flags: &[],
        anc: "",
        eq_kind: Some(4),
        eq: "12@1 17@0 14@2 15@3",
    },
    // PN-OPPO-163
    Entry {
        id: 0x06_3014,
        name: "OnePlus Buds Pro 2（轻享版）",
        status_query: "05 04 0B 0C 0F 11 18 06 1D 1C",
        flags: &["bassEngine"],
        anc: "5@1(7@7,4@4,8@5,3@6) 1@0(1@3) 2@2(2@8)",
        eq_kind: Some(4),
        eq: "11@0 13@3 14@2 12@1 +19@7>165",
    },
    // PN-OPPO-164
    Entry {
        id: 0x06_4814,
        name: "OnePlus Buds V",
        status_query: "05 06",
        flags: &[],
        anc: "",
        eq_kind: Some(4),
        eq: "11@0 12@2 13@1",
    },
    // PN-OPPO-165
    Entry {
        id: 0x06_4C14,
        name: "OnePlus Buds Ace 2",
        status_query: "05 0B 11 06 1B 1D",
        flags: &["bassEngine"],
        anc: "5@0 1@1 2@2",
        eq_kind: Some(4),
        eq: "11@3 14@4 12@5",
    },
    // PN-OPPO-166
    Entry {
        id: 0x06_5C14,
        name: "OnePlus Open Buds",
        status_query: "",
        flags: &[],
        anc: "",
        eq_kind: Some(4),
        eq: "35@0 34@1 28@2 +12@3",
    },
    // PN-OPPO-167
    Entry {
        id: 0x06_6054,
        name: "OnePlus Buds 3V",
        status_query: "05 11 06 1B 1E",
        flags: &["gameSoundFx"],
        anc: "",
        eq_kind: Some(4),
        eq: "11@0 14@2 12@1",
    },
    // PN-OPPO-168
    Entry {
        id: 0x06_6414,
        name: "OnePlus Buds Ace 3",
        status_query: "05 04 0B 11 18 06 1B 1D 27 28 37",
        flags: &["gameSoundFx", "bassEngine"],
        anc: "5@1(7@7,4@4,8@5,3@6) 1@0(1@3) 2@2(2@8)",
        eq_kind: Some(4),
        eq: "11@0 14@2 12@1",
    },
    // PN-OPPO-169
    Entry {
        id: 0x06_7414,
        name: "OnePlus Flow Buds",
        status_query: "05 04 0B 11 18 06 1B 1D 1E 27 28 37",
        flags: &["gameSoundFx", "bassEngine"],
        anc: "5@1(7@7,4@4,3@6) 1@0(1@3) 2@2(2@8)",
        eq_kind: Some(4),
        eq: "11@0 14@2 12@1",
    },
    // PN-OPPO-170
    Entry {
        id: 0x06_8414,
        name: "OnePlus Buds",
        status_query: "05",
        flags: &[],
        anc: "",
        eq_kind: None,
        eq: "",
    },
    // PN-OPPO-171
    Entry {
        id: 0x06_8814,
        name: "OnePlus Buds Z",
        status_query: "05",
        flags: &[],
        anc: "",
        eq_kind: None,
        eq: "",
    },
];

// Each row against its entry: brand, name, battery, switches, noise bytes, presets, not-ported
// equalizer; the Buds and Buds Z second ids find their rows (PN-OPPO-146).
#[test]
fn oneplus_rows_match_the_source() {
    check_table(&ONEPLUS_UNCONFIRMED, &SOURCE);
}
