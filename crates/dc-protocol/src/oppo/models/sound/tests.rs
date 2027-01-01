//! Tests of the custom equalizer and hearing profile lists.

use super::*;
use crate::oppo::models::{all_models, model_by_product_id};

// derived-private: PN-OPPO-371 (`customEq` 1 on these 43 entries, in the source's order), typed out
// from the source's lines, not from the list.
const CUSTOM_EQ: [u32; 43] = [
    0x05_0C14, 0x06_0C14, 0x06_1012, 0x06_1014, 0x06_1414, 0x06_1814, 0x06_2014, 0x06_2414,
    0x06_2814, 0x06_2C14, 0x06_3014, 0x06_3414, 0x06_3C12, 0x06_3C14, 0x06_4014, 0x06_4414,
    0x06_4814, 0x06_4C14, 0x06_5014, 0x06_5414, 0x06_5852, 0x06_5854, 0x06_6054, 0x06_6414,
    0x06_6452, 0x06_6812, 0x06_6814, 0x06_7014, 0x06_7410, 0x06_7414, 0x06_7814, 0x06_8C10,
    0x06_9850, 0x06_A850, 0x06_AC50, 0x06_BC10, 0x06_C010, 0x06_C410, 0x06_C810, 0x06_D810,
    0x06_E810, 0x06_EC10, 0x06_F450,
];

// derived-private: PN-OPPO-373 (`statusQuery` lists `0B` on these 39 entries).
const HEARING: [u32; 39] = [
    0x06_0C14, 0x06_1410, 0x06_1C12, 0x06_2010, 0x06_2014, 0x06_3012, 0x06_3014, 0x06_3414,
    0x06_3C10, 0x06_3C14, 0x06_4014, 0x06_4414, 0x06_4C12, 0x06_4C14, 0x06_5014, 0x06_5414,
    0x06_5C10, 0x06_6010, 0x06_6414, 0x06_6810, 0x06_6814, 0x06_6C12, 0x06_7014, 0x06_7410,
    0x06_7414, 0x06_7814, 0x06_7C10, 0x06_8C10, 0x06_9010, 0x06_9C10, 0x06_A010, 0x06_BC10,
    0x06_C010, 0x06_C410, 0x06_C810, 0x06_D810, 0x06_E810, 0x06_EC10, 0x06_F010,
];

// derived-upstream: Omega-Destroyer/PairFree 629c134, `data/oneplus/realme.json` L10879-L10885: the realme
// Buds Air 3's switches are 4, 8, 11, 17 and 26.
const PUBLIC_HEARING: [u32; 1] = [0x06_0812];

// BudsLink, opoBuds/deviceConfigs (`customEqSupport: true`), c7d169b: Buds 4 (OnePlusBuds4.js:16),
// Buds Air 7 (RealmeBudsAir7.js:17), Air 7 Pro (RealmeBudsAir7Pro.js:17), Air 8
// (RealmeBudsAir8.js:17).
const BUDSLINK_CUSTOM_EQ: [u32; 4] = [0x06_5414, 0x06_4812, 0x06_4C12, 0x06_6812];

/// The rows realme Link 5.8.811 gives a custom equalizer that the two lists above leave out, typed out.
const REALME_LINK_CUSTOM_EQ: [u32; 21] = [
    0x05_1C52, 0x05_2052, 0x06_6012, 0x06_7052, 0x06_7852, 0x06_2012, 0x06_1C12, 0x06_3412,
    0x06_3012, 0x06_6C12, 0x06_5C12, 0x06_5452, 0x06_5052, 0x06_7452, 0x06_2412, 0x05_0C12,
    0x05_0812, 0x05_1412, 0x05_1812, 0x06_4012, 0x06_3812,
];

#[test]
fn the_lists_are_the_sources() {
    // The private source's entries, then BudsLink's two it leaves out.
    assert_eq!(CUSTOM_EQ_MODELS[..43], CUSTOM_EQ);
    assert_eq!(CUSTOM_EQ_MODELS[43..45], [0x06_4812, 0x06_4C12]);
    // Then realme Link's own (PairFree 67877f47 `data/oneplus/realme.json`, `eq.custom`).
    assert_eq!(CUSTOM_EQ_MODELS[45..], REALME_LINK_CUSTOM_EQ);
    assert!(
        BUDSLINK_CUSTOM_EQ
            .iter()
            .all(|id| CUSTOM_EQ_MODELS.contains(id))
    );
    assert_eq!(HEARING_PROFILE_MODELS[..39], HEARING);
    assert_eq!(HEARING_PROFILE_MODELS[39..], PUBLIC_HEARING);
    // Every id is a row of the table.
    for id in CUSTOM_EQ.iter().chain(&HEARING) {
        assert!(model_by_product_id(*id).is_some(), "{id:#08x}");
    }
}

#[test]
fn a_row_has_them_by_its_lists_only() {
    for m in all_models() {
        assert_eq!(
            m.has_custom_eq(),
            CUSTOM_EQ.contains(&m.product_id)
                || BUDSLINK_CUSTOM_EQ.contains(&m.product_id)
                || REALME_LINK_CUSTOM_EQ.contains(&m.product_id),
            "{}",
            m.name
        );
        assert_eq!(
            m.has(Feature::HearingProfile),
            HEARING.contains(&m.product_id) || PUBLIC_HEARING.contains(&m.product_id),
            "{}",
            m.name
        );
        // The hearing profile is never one of a row's own switches, so a row's `0x010D` query is
        // what it was.
        assert!(!m.features.contains(&Feature::HearingProfile), "{}", m.name);
    }
    // The realme Buds T500 Pro's line names a hearing profile, but its entry does not ask `0B` and
    // its buds do not answer the tones (PN-OPPO-372, PN-OPPO-373); it has custom curves (PN-OPPO-371).
    let t500 = model_by_product_id(0x06_6452).unwrap();
    assert!(!t500.has(Feature::HearingProfile) && t500.has_custom_eq());
    assert_eq!(HEARING_PROFILE_QUERY, [Feature::HearingProfile]);
    assert_eq!(Feature::from_id(0x0B), Some(Feature::HearingProfile));
}
