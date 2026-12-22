//! The unconfirmed realme entries, typed out from the private notes in the source's own terms.

use super::super::super::{
    SPEAKERS, all_models, model_by_label, model_by_product_id, speaker_by_label,
    speaker_by_product_id,
};
use super::super::REALME_UNCONFIRMED;
use super::{Entry, check_table};
use dc_core::Brand;

/// derived-private: one key per entry (PN-OPPO-217 to PN-OPPO-237), in the source's order.
const SOURCE: [Entry; 21] = [
    // PN-OPPO-217
    Entry {
        id: 0x05_0412,
        name: "realme Buds Wireless 2S",
        status_query: "",
        flags: &[],
        anc: "",
        eq_kind: None,
        eq: "",
    },
    // PN-OPPO-218
    Entry {
        id: 0x05_0C12,
        name: "realme Buds Wireless 3 Neo",
        status_query: "05 06 11",
        flags: &["oneButton", "autoAnswer", "bassEngine"],
        anc: "",
        eq_kind: Some(1),
        eq: "103@2 101@0 104@3 102@1",
    },
    // PN-OPPO-219
    Entry {
        id: 0x05_1812,
        name: "realme Buds Wireless 6 Neo",
        status_query: "05 06 11 1B",
        flags: &["oneButton", "bassBands3", "autoAnswer"],
        anc: "",
        eq_kind: Some(1),
        eq: "103@2 101@0 104@3 102@1",
    },
    // PN-OPPO-220
    Entry {
        id: 0x05_1C52,
        name: "realme Buds Wireless 6",
        status_query: "05 06 11 1B",
        flags: &["oneButton", "bassBands3", "autoAnswer"],
        anc: "",
        eq_kind: Some(1),
        eq: "103@2 101@0 104@3 102@1",
    },
    // PN-OPPO-221
    Entry {
        id: 0x05_2052,
        name: "realme Buds Wireless 6 ANC",
        status_query: "05 06 09 11 1B",
        flags: &[
            "windMode",
            "voiceBoost",
            "oneButton",
            "bassBands3",
            "autoAnswer",
        ],
        anc: "5@3(7@5,4@3,8@4,3@2) 1@0 2@1",
        eq_kind: Some(1),
        eq: "103@2 101@0 104@3 102@1",
    },
    // PN-OPPO-222
    Entry {
        id: 0x06_0812,
        name: "realme Buds Air 3",
        status_query: "",
        flags: &[],
        anc: "",
        eq_kind: None,
        eq: "",
    },
    // PN-OPPO-223
    Entry {
        id: 0x06_0C12,
        name: "realme Buds Q2s",
        status_query: "",
        flags: &[],
        anc: "",
        eq_kind: None,
        eq: "",
    },
    // PN-OPPO-224
    Entry {
        id: 0x06_3812,
        name: "realme Buds N1 Pro",
        status_query: "05 04 06 09 18",
        flags: &["windMode", "voiceBoost", "autoAnswer", "bassEngine"],
        anc: "5@3(7@5,4@3,8@4,3@2) 1@0 2@1",
        eq_kind: Some(1),
        eq: "103@2 101@0 104@3 102@1",
    },
    // PN-OPPO-225
    Entry {
        id: 0x06_4012,
        name: "realme Buds N1",
        status_query: "05 06 09 11 1B",
        flags: &["windMode", "voiceBoost", "bassBands3"],
        anc: "5@3(4@3,8@4,3@2) 1@0 2@1",
        eq_kind: Some(1),
        eq: "103@2 101@0 104@3 102@1",
    },
    // PN-OPPO-226
    Entry {
        id: 0x06_6012,
        name: "realme TechLife Buds",
        status_query: "05 06 11 1B",
        flags: &[],
        anc: "",
        eq_kind: Some(1),
        eq: "103@2 101@0 104@3 102@1",
    },
    // PN-OPPO-227
    Entry {
        id: 0x06_7452,
        name: "realme Buds T500 Pro Harry Potter Edition",
        status_query: "05 04 06 09 11 18 1B",
        flags: &["windMode", "voiceBoost", "bassBands3", "autoAnswer"],
        anc: "5@3(7@5,4@3,8@4,3@2) 1@0 2@1",
        eq_kind: Some(1),
        eq: "103@2 101@0 104@3 102@1",
    },
    // PN-OPPO-228
    Entry {
        id: 0x06_7852,
        name: "realme TechLife Buds T500 Pro",
        status_query: "05 04 06 09 11 18 1B",
        flags: &["windMode", "voiceBoost", "bassBands3", "autoAnswer"],
        anc: "5@3(7@5,4@3,8@4,3@2) 1@0 2@1",
        eq_kind: Some(1),
        eq: "103@2 101@0 104@3 102@1",
    },
    // PN-OPPO-229
    Entry {
        id: 0x1B_5374,
        name: "realme Buds Air 2 Neo",
        status_query: "",
        flags: &[],
        anc: "",
        eq_kind: None,
        eq: "",
    },
    // PN-OPPO-230
    Entry {
        id: 0x3D_59CF,
        name: "realme Buds Air",
        status_query: "",
        flags: &[],
        anc: "",
        eq_kind: None,
        eq: "",
    },
    // PN-OPPO-231
    Entry {
        id: 0x69_3878,
        name: "realme Buds Q2",
        status_query: "",
        flags: &[],
        anc: "",
        eq_kind: None,
        eq: "",
    },
    // PN-OPPO-232
    Entry {
        id: 0x20_0006,
        name: "realme Buds Air Pro",
        status_query: "05 04 06",
        flags: &[],
        anc: "5@3 1@0 2@1",
        eq_kind: None,
        eq: "",
    },
    // PN-OPPO-233
    Entry {
        id: 0xBA_5D56,
        name: "realme Buds Air 2",
        status_query: "",
        flags: &[],
        anc: "",
        eq_kind: None,
        eq: "",
    },
    // PN-OPPO-234
    Entry {
        id: 0xC1_E2B1,
        name: "realme Buds Wireless 2",
        status_query: "",
        flags: &[],
        anc: "",
        eq_kind: None,
        eq: "",
    },
    // PN-OPPO-235
    Entry {
        id: 0xC7_0A6D,
        name: "realme Buds Wireless 2 Neo",
        status_query: "",
        flags: &[],
        anc: "",
        eq_kind: None,
        eq: "",
    },
    // PN-OPPO-236
    Entry {
        id: 0xE3_009F,
        name: "realme Buds Wireless Pro",
        status_query: "",
        flags: &[],
        anc: "",
        eq_kind: None,
        eq: "",
    },
    // PN-OPPO-237
    Entry {
        id: 0xF8_5450,
        name: "realme Buds Air Neo",
        status_query: "",
        flags: &[],
        anc: "",
        eq_kind: None,
        eq: "",
    },
];

// Each row against its entry: brand, name, battery (one on the four with `oneButton`), switches,
// noise bytes, presets.
#[test]
fn realme_rows_match_the_source() {
    check_table(&REALME_UNCONFIRMED, &SOURCE);
}

// derived-private: PN-OPPO-153 (realme Cobble Speaker `49074B`, Brick Speaker `A5FD66`, Pocket
// Speaker `C70A75`): speakers, and no source gives their battery shape, so they have no row
// (every row is read as earbuds). They are recognised by name only, below.
#[test]
fn the_speakers_have_no_row() {
    for id in [0xA5_FD66, 0xC7_0A75, 0x49_074B] {
        assert!(model_by_product_id(id).is_none(), "{id:#08x}");
    }
}

// derived-private: PN-OPPO-153 (the ids and names, without the brand word). Known by name and nothing
// else: no speaker's id or name finds a row, so no session asks for a battery or a setting.
#[test]
fn the_speakers_are_recognised_by_name_only() {
    let want = [
        (0x49_074B, "Cobble Speaker", "Realme Cobble Speaker"),
        (0xA5_FD66, "Brick Speaker", "Realme Brick Speaker"),
        (0xC7_0A75, "Pocket Speaker", "Realme Pocket Speaker"),
    ];
    assert_eq!(SPEAKERS.len(), want.len());
    for (id, name, label) in want {
        let speaker = speaker_by_product_id(id).unwrap();
        assert_eq!((speaker.brand, speaker.name), (Brand::Realme, name));
        assert_eq!(speaker.label, label);
        assert_eq!(speaker_by_label(Brand::Realme, name), Some(speaker));
        assert!(model_by_label(Brand::Realme, name).is_none(), "{name}");
    }
    for m in all_models() {
        assert!(speaker_by_product_id(m.product_id).is_none(), "{}", m.name);
        assert!(speaker_by_label(m.brand, m.name).is_none(), "{}", m.name);
    }
}
