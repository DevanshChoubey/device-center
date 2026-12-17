//! Tests of the confirmed rows' "not ported yet" settings. Every expected value is typed out from
//! the private notes (`derived-private: PN-OPPO-<n>`), never from our own output.

use super::super::{Feature, all_models, model_by_product_id};

// derived-private: each entry lists game mode `06` in its `statusQuery`, and either has game sound,
// where game mode may be `28` (PN-OPPO-18, PN-OPPO-39), or is the Enco Buds, whose game-mode push
// has its state in byte 3 (PN-OPPO-102). The rows leave game mode out on purpose.
const GAME_MODE: [(u32, &str); 10] = [
    (0x06_2410, "PN-OPPO-64, PN-OPPO-102: OPPO Enco Buds"),
    (0x06_3C14, "PN-OPPO-1: OnePlus Buds 3"),
    (0x06_4014, "PN-OPPO-2: OnePlus Buds Pro 3"),
    (0x06_6814, "PN-OPPO-26: OnePlus Nord Buds 4 Pro"),
    (0x06_7014, "PN-OPPO-27: OnePlus Nord Buds 4"),
    (0x06_7814, "PN-OPPO-51: OnePlus Buds Pro 4"),
    (0x06_A850, "PN-OPPO-67: OPPO Enco Buds3 Pro"),
    (0x06_C410, "PN-OPPO-63: OPPO Enco Air5 Pro"),
    (0x06_D810, "PN-OPPO-62: OPPO Enco Air5"),
    (0x06_EC10, "PN-OPPO-70: OPPO Enco X4"),
];

// derived-private: each entry has `autoAnswer`, a write-only row the buds never report
// (PN-OPPO-145).
const AUTO_ANSWER: [(u32, &str); 6] = [
    (0x06_1C12, "PN-OPPO-109: realme Buds Air 5 Pro"),
    (0x06_2012, "PN-OPPO-108: realme Buds Air 5"),
    (0x06_3012, "PN-OPPO-111: realme Buds Air6 Pro"),
    (0x06_3412, "PN-OPPO-110: realme Buds Air6"),
    (0x06_6452, "PN-OPPO-123: realme Buds T500 Pro"),
    (0x06_6C12, "PN-OPPO-112: realme Buds Air8 Pro"),
];

// derived-private: the entry has `windMode`, but below firmware `1.1.0.100` the earbuds answer `1A=0`
// for any id (PN-OPPO-149); this app does not gate a switch on the firmware, so the row leaves wind
// noise reduction out on purpose.
const WIND_NOISE: [(u32, &str); 1] = [(
    0x05_0812,
    "PN-OPPO-147, PN-OPPO-149: realme Buds Wireless 3",
)];

// derived-private: each entry has `bassEngine`, the bass level's only source (`0x041B`,
// PN-OPPO-244); no owner line or firmware note covers it, so the rows leave it out.
const BASS_LEVEL: [(u32, &str); 22] = [
    (0x05_0812, "PN-OPPO-147: realme Buds Wireless 3"),
    (0x05_0C14, "PN-OPPO-54: OnePlus BulletsWireless Z2 ANC"),
    (0x05_1014, "PN-OPPO-55: OnePlus Bullets Wireless Z3"),
    (0x06_1C12, "PN-OPPO-109: realme Buds Air 5 Pro"),
    (0x06_2012, "PN-OPPO-108: realme Buds Air 5"),
    (0x06_2014, "PN-OPPO-5: OnePlus Buds Pro 2"),
    (0x06_2414, "PN-OPPO-56: OnePlus Nord Buds 2"),
    (0x06_2814, "PN-OPPO-49: OnePlus Buds Ace"),
    (0x06_3012, "PN-OPPO-111: realme Buds Air6 Pro"),
    (0x06_3412, "PN-OPPO-110: realme Buds Air6"),
    (0x06_3414, "PN-OPPO-52: OnePlus Buds Pro 2R"),
    (0x06_3C12, "PN-OPPO-121: realme Buds T310"),
    (0x06_3C14, "PN-OPPO-1: OnePlus Buds 3"),
    (0x06_4014, "PN-OPPO-2: OnePlus Buds Pro 3"),
    (0x06_4414, "PN-OPPO-3: OnePlus Nord Buds 3 Pro"),
    (0x06_5014, "PN-OPPO-4: OnePlus Nord Buds 3"),
    (0x06_5452, "PN-OPPO-117: realme Buds T200"),
    (0x06_6814, "PN-OPPO-26: OnePlus Nord Buds 4 Pro"),
    (0x06_7014, "PN-OPPO-27: OnePlus Nord Buds 4"),
    (0x06_7814, "PN-OPPO-51: OnePlus Buds Pro 4"),
    (0x06_C410, "PN-OPPO-63: OPPO Enco Air5 Pro"),
    (0x06_EC10, "PN-OPPO-70: OPPO Enco X4"),
];

// derived-private: each owner line names the hearing profile, and the entry's `statusQuery` does
// not ask `0B` (PN-OPPO-373), the only way this app reads it (PN-OPPO-372). BudsLink's Buds Wireless 3
// row (`200005`, deviceConfigs/RealmeBudsWireless3.js, c7d169b) has the same name and no `0B`.
const HEARING: [(u32, &str); 5] = [
    (0x06_4812, "PN-OPPO-252: realme Buds Air 7"),
    (0x06_5452, "PN-OPPO-135: realme Buds T200"),
    (0x06_6452, "PN-OPPO-141: realme Buds T500 Pro"),
    (0x05_0812, "PN-OPPO-148: realme Buds Wireless 3"),
    (
        0x20_0005,
        "PN-OPPO-148: realme Buds Wireless 3, BudsLink's row",
    ),
];

fn listed(list: &[(u32, &str)], id: u32) -> bool {
    list.iter().any(|(i, _)| *i == id)
}

// Exactly the listed confirmed rows read "not ported yet" for each setting; every other confirmed
// row keeps "not on" for what it lacks, and no row is both "has" and "not ported".
#[test]
fn the_confirmed_rows_say_not_ported_for_what_their_entries_list() {
    for (id, key) in GAME_MODE
        .iter()
        .chain(&AUTO_ANSWER)
        .chain(&WIND_NOISE)
        .chain(&BASS_LEVEL)
        .chain(&HEARING)
    {
        assert!(model_by_product_id(*id).is_some(), "{key}");
    }
    for m in all_models().filter(|m| !m.is_unconfirmed()) {
        let id = m.product_id;
        assert_eq!(
            m.switch_not_ported(Feature::GameMode),
            listed(&GAME_MODE, id),
            "{}",
            m.name
        );
        assert_eq!(
            m.switch_not_ported(Feature::AutoAnswer),
            listed(&AUTO_ANSWER, id),
            "{}",
            m.name
        );
        assert_eq!(
            m.switch_not_ported(Feature::WindNoise),
            listed(&WIND_NOISE, id),
            "{}",
            m.name
        );
        assert_eq!(
            m.switch_not_ported(Feature::HearingProfile),
            listed(&HEARING, id),
            "{}",
            m.name
        );
        assert_eq!(
            m.bass_level_not_ported(),
            listed(&BASS_LEVEL, id),
            "{}",
            m.name
        );
        for f in Feature::ALL {
            if ![
                Feature::GameMode,
                Feature::AutoAnswer,
                Feature::WindNoise,
                Feature::HearingProfile,
            ]
            .contains(&f)
            {
                assert!(!m.switch_not_ported(f), "{} {f:?}", m.name);
            }
            assert!(!(m.switch_not_ported(f) && m.has(f)), "{} {f:?}", m.name);
        }
        assert!(!(m.bass_level_not_ported() && m.bass_level), "{}", m.name);
    }
}
