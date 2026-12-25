//! The unconfirmed OPPO entries, typed out from the private notes in the source's own terms.

use super::super::OPPO_UNCONFIRMED;
use super::{Entry, check_table};

/// derived-private: one key per entry (PN-OPPO-172 to PN-OPPO-216), in the source's order.
const SOURCE: [Entry; 45] = [
    // PN-OPPO-172
    Entry {
        id: 0x05_0010,
        name: "OPPO Enco Quiet",
        status_query: "",
        flags: &[],
        anc: "",
        eq_kind: None,
        eq: "",
    },
    // PN-OPPO-173
    Entry {
        id: 0x05_0410,
        name: "OPPO Enco M31",
        status_query: "05",
        flags: &[],
        anc: "",
        eq_kind: None,
        eq: "",
    },
    // PN-OPPO-174
    Entry {
        id: 0x05_0810,
        name: "OPPO Enco M32",
        status_query: "",
        flags: &[],
        anc: "",
        eq_kind: None,
        eq: "",
    },
    // PN-OPPO-175
    Entry {
        id: 0x05_0C10,
        name: "OPPO Enco M33",
        status_query: "05 1D",
        flags: &["bassEngine"],
        anc: "5@0 1@1 2@2",
        eq_kind: Some(2),
        eq: "1@0 13@2 3@3 2@1",
    },
    // PN-OPPO-176
    Entry {
        id: 0x06_0410,
        name: "OPPO Enco Free",
        status_query: "05",
        flags: &[],
        anc: "",
        eq_kind: None,
        eq: "",
    },
    // PN-OPPO-177
    Entry {
        id: 0x06_0412,
        name: "OPPO O-Free",
        status_query: "",
        flags: &[],
        anc: "",
        eq_kind: None,
        eq: "",
    },
    // PN-OPPO-178
    Entry {
        id: 0x06_0810,
        name: "OPPO Enco W31",
        status_query: "05",
        flags: &[],
        anc: "",
        eq_kind: None,
        eq: "",
    },
    // PN-OPPO-179
    Entry {
        id: 0x06_0C10,
        name: "OPPO Enco W51",
        status_query: "05 04",
        flags: &[],
        anc: "",
        eq_kind: None,
        eq: "",
    },
    // PN-OPPO-180
    Entry {
        id: 0x06_1010,
        name: "OPPO Enco W11",
        status_query: "",
        flags: &[],
        anc: "",
        eq_kind: None,
        eq: "",
    },
    // PN-OPPO-181
    Entry {
        id: 0x06_1810,
        name: "OPPO Enco Air",
        status_query: "05",
        flags: &[],
        anc: "",
        eq_kind: None,
        eq: "",
    },
    // PN-OPPO-182
    Entry {
        id: 0x06_1C10,
        name: "OPPO Enco Play",
        status_query: "05 09",
        flags: &["voiceBoost"],
        anc: "",
        eq_kind: None,
        eq: "",
    },
    // PN-OPPO-183
    Entry {
        id: 0x06_2810,
        name: "OPPO Enco Air Lite",
        status_query: "05 06",
        flags: &[],
        anc: "",
        eq_kind: None,
        eq: "",
    },
    // PN-OPPO-184
    Entry {
        id: 0x06_2C10,
        name: "OPPO Enco W31 Lite",
        status_query: "",
        flags: &[],
        anc: "",
        eq_kind: None,
        eq: "",
    },
    // PN-OPPO-185
    Entry {
        id: 0x06_3010,
        name: "OPPO Enco R",
        status_query: "05 06",
        flags: &[],
        anc: "",
        eq_kind: Some(1),
        eq: "1@0 2@1 3@2 4@3",
    },
    // PN-OPPO-186
    Entry {
        id: 0x06_3410,
        name: "OPPO Enco Air2",
        status_query: "05 06",
        flags: &[],
        anc: "",
        eq_kind: Some(1),
        eq: "1@0 2@1 3@2",
    },
    // PN-OPPO-187
    Entry {
        id: 0x06_3C10,
        name: "OPPO Enco X2",
        status_query: "05 04 0B 0C 11 13 18 06",
        flags: &["hiRes"],
        anc: "5@1(7@7,4@4,8@5,3@6) 1@0(1@3) 2@2(2@8,6@9)",
        eq_kind: Some(1),
        eq: "10@3 9@0 6@1 8@2 +16@4>112",
    },
    // PN-OPPO-188
    Entry {
        id: 0x06_4010,
        name: "OPPO Enco Free2i",
        status_query: "05 04 0C 11 06",
        flags: &[],
        anc: "5@0 1@1 2@2 6@3",
        eq_kind: Some(1),
        eq: "1@0 2@1 3@2 4@3",
    },
    // PN-OPPO-189
    Entry {
        id: 0x06_4410,
        name: "OPPO Enco Air2i",
        status_query: "05 06",
        flags: &[],
        anc: "",
        eq_kind: Some(2),
        eq: "1@0 2@1 3@2",
    },
    // PN-OPPO-190
    Entry {
        id: 0x06_4C10,
        name: "OPPO Enco Air3",
        status_query: "05 11 06 1B",
        flags: &[],
        anc: "",
        eq_kind: Some(2),
        eq: "1@0 2@1 3@2",
    },
    // PN-OPPO-191
    Entry {
        id: 0x06_5010,
        name: "OPPO Enco R Pro",
        status_query: "05 04 06",
        flags: &[],
        anc: "5@0 1@1 2@2 6@3",
        eq_kind: Some(2),
        eq: "18@0 2@1 3@2",
    },
    // PN-OPPO-192
    Entry {
        id: 0x06_5810,
        name: "OPPO Enco R2",
        status_query: "05 11 06 1B",
        flags: &[],
        anc: "",
        eq_kind: Some(2),
        eq: "21@0 2@1 3@2",
    },
    // PN-OPPO-193
    Entry {
        id: 0x06_6810,
        name: "OPPO Enco X3i",
        status_query: "05 04 0B 11 18 16 06 1B 1D 1C",
        flags: &["bassEngine"],
        anc: "5@1(7@7,4@4,8@5,3@6) 1@0(1@3) 2@2(2@8)",
        eq_kind: Some(2),
        eq: "1@0 2@1 3@2 +13@3>119",
    },
    // PN-OPPO-194
    Entry {
        id: 0x06_6C10,
        name: "OPPO Enco Air2（新声版）",
        status_query: "05 06 1B",
        flags: &[],
        anc: "",
        eq_kind: Some(2),
        eq: "1@0 2@1 3@2",
    },
    // PN-OPPO-195
    Entry {
        id: 0x06_7410,
        name: "OPPO Enco X3",
        status_query: "05 04 0B 11 13 18 06 1B 1C",
        flags: &["gameSoundFx"],
        anc: "5@1(7@7,4@4,8@5,3@6) 1@0(1@3) 2@2(2@8,6@9)",
        eq_kind: Some(4),
        eq: "26@0 27@1 28@2 29@3 30@7",
    },
    // PN-OPPO-196
    Entry {
        id: 0x06_7810,
        name: "OPPO Enco Air3s",
        status_query: "05 11 06 1B",
        flags: &[],
        anc: "",
        eq_kind: Some(2),
        eq: "1@0 2@1 3@2",
    },
    // PN-OPPO-197
    Entry {
        id: 0x06_7C10,
        name: "OPPO Enco Air4 Pro",
        status_query: "05 04 0B 0C 11 18 06 1B",
        flags: &[],
        anc: "5@1(7@7,4@4,8@5,3@6) 1@0(1@3) 2@2(2@8)",
        eq_kind: Some(2),
        eq: "1@0 2@1 3@2",
    },
    // PN-OPPO-198
    Entry {
        id: 0x06_8410,
        name: "OPPO Enco R3",
        status_query: "05 06 1B",
        flags: &[],
        anc: "",
        eq_kind: Some(2),
        eq: "25@0 2@1 3@2",
    },
    // PN-OPPO-199
    Entry {
        id: 0x06_8810,
        name: "OPPO Enco Air 3i",
        status_query: "05 06",
        flags: &[],
        anc: "",
        eq_kind: Some(2),
        eq: "1@0 2@1 3@2",
    },
    // PN-OPPO-200
    Entry {
        id: 0x06_8C10,
        name: "OPPO Enco Free4",
        status_query: "05 04 0B 11 18 06 1B 1C",
        flags: &[],
        anc: "5@1(4@4,8@5,3@6,7@7) 10@11 2@2(2@8) 1@0(1@3)",
        eq_kind: Some(4),
        eq: "26@0 28@1 29@2 +34@7>118",
    },
    // PN-OPPO-201
    Entry {
        id: 0x06_9010,
        name: "OPPO Enco Air4",
        status_query: "05 0B 11 06 1B",
        flags: &[],
        anc: "5@0 1@1 2@2",
        eq_kind: Some(2),
        eq: "1@0 2@1 3@2",
    },
    // PN-OPPO-202
    Entry {
        id: 0x06_9850,
        name: "OPPO Enco Air4i",
        status_query: "05 11 06 1B",
        flags: &["gameSoundFx"],
        anc: "",
        eq_kind: Some(4),
        eq: "22@0 31@2 32@1",
    },
    // PN-OPPO-203
    Entry {
        id: 0x06_9C10,
        name: "OPPO Enco R3 Pro",
        status_query: "05 04 0B 0C 11 18 06 1B",
        flags: &[],
        anc: "5@1(7@7,4@4,8@5,3@6) 1@0(1@3) 2@2(2@8)",
        eq_kind: Some(2),
        eq: "33@0 2@1 3@2",
    },
    // PN-OPPO-204
    Entry {
        id: 0x06_A010,
        name: "OPPO Enco Buds3 Pro+",
        status_query: "05 0B 11 06 1B",
        flags: &[],
        anc: "5@0 1@1 2@2",
        eq_kind: Some(2),
        eq: "1@0 2@1 3@2",
    },
    // PN-OPPO-205
    Entry {
        id: 0x06_A450,
        name: "OPPO Enco Buds3",
        status_query: "05 11 06 1B",
        flags: &[],
        anc: "",
        eq_kind: Some(3),
        eq: "22@0 31@2 32@1",
    },
    // PN-OPPO-206
    Entry {
        id: 0x06_AC50,
        name: "OPPO Enco R4",
        status_query: "05 11 06 1B",
        flags: &["gameSoundFx"],
        anc: "",
        eq_kind: Some(4),
        eq: "22@0 31@2 32@1",
    },
    // PN-OPPO-207
    Entry {
        id: 0x06_B050,
        name: "OPPO Enco Air4（新声版）",
        status_query: "05 11 06 1B",
        flags: &[],
        anc: "",
        eq_kind: Some(3),
        eq: "22@0 31@2 32@1",
    },
    // PN-OPPO-208
    Entry {
        id: 0x06_B450,
        name: "OPPO Enco R5",
        status_query: "05 11 06 1B 1E",
        flags: &[],
        anc: "",
        eq_kind: Some(3),
        eq: "22@0 31@2 32@1",
    },
    // PN-OPPO-209
    Entry {
        id: 0x06_B810,
        name: "OPPO Enco Clip",
        status_query: "05 04 11 06 1B 1C 35",
        flags: &[],
        anc: "",
        eq_kind: Some(4),
        eq: "35@0 34@1 28@2 +12@3",
    },
    // PN-OPPO-210
    Entry {
        id: 0x06_BC10,
        name: "OPPO Enco X3s",
        status_query: "05 04 0B 11 18 06 1B 1C",
        flags: &[],
        anc: "5@1(4@4,8@5,3@6,7@7) 10@11 2@2(2@8) 1@0(1@3)",
        eq_kind: Some(4),
        eq: "26@0 28@1 29@2 30@3 +40@8>136",
    },
    // PN-OPPO-211
    Entry {
        id: 0x06_C010,
        name: "OPPO Enco Free4 Dynaudio",
        status_query: "05 04 0B 11 18 06 1B 1C",
        flags: &[],
        anc: "5@1(4@4,8@5,3@6,7@7) 10@11 2@2(2@8) 1@0(1@3)",
        eq_kind: Some(4),
        eq: "26@0 28@1 29@2 30@3 +40@8>136 +34@7>118",
    },
    // PN-OPPO-212
    Entry {
        id: 0x06_C810,
        name: "OPPO Enco Air5s",
        status_query: "05 04 0B 11 18 06 1B 1D 1E 27 28 37",
        flags: &["gameSoundFx", "bassEngine"],
        anc: "5@1(7@7,4@4,3@6) 1@0(1@3) 2@2(2@8)",
        eq_kind: Some(4),
        eq: "26@0 28@2 29@1",
    },
    // PN-OPPO-213
    Entry {
        id: 0x06_E010,
        name: "OPPO Enco Clip2",
        status_query: "05 04 11 18 16 06 1B 1C 1E 37",
        flags: &[],
        anc: "",
        eq_kind: Some(4),
        eq: "26@0 34@3 28@2 30@4",
    },
    // PN-OPPO-214
    Entry {
        id: 0x06_E810,
        name: "OPPO Enco Air5s（星光版）",
        status_query: "05 04 0B 11 18 06 1B 1D 1E 27 28 37",
        flags: &["gameSoundFx", "bassEngine"],
        anc: "5@1(7@7,4@4,3@6) 1@0(1@3) 2@2(2@8)",
        eq_kind: Some(4),
        eq: "26@0 28@2 29@1",
    },
    // PN-OPPO-215
    Entry {
        id: 0x06_F010,
        name: "OPPO Enco Air4s",
        status_query: "05 0B 11 06 1B",
        flags: &[],
        anc: "5@0 1@1 2@2",
        eq_kind: Some(2),
        eq: "1@0 2@1 3@2",
    },
    // PN-OPPO-216
    Entry {
        id: 0x06_F450,
        name: "OPPO Enco Buds3s",
        status_query: "05 11 06 1B 1E",
        flags: &[],
        anc: "",
        eq_kind: Some(4),
        eq: "26@0 28@2 29@1",
    },
];

// Each row against its entry: brand, name, battery, switches, noise bytes, presets, not-ported
// equalizer.
#[test]
fn oppo_rows_match_the_source() {
    check_table(&OPPO_UNCONFIRMED, &SOURCE);
}
