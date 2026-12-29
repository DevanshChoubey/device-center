//! Tests of the confirmed realme rows. Every expected value is typed out from the private notes
//! (`derived-private: PN-OPPO-<n>`), never from our own output.

use super::super::{
    AncLevel, NoiseMode, NoiseReport, OppoEqPreset, OppoModel, all_models, model_by_label,
    model_by_product_id,
};
use super::REALME_MODELS;
use dc_core::Brand;

const AIR3_NEO: u32 = 0x06_1812;
const AIR3S: u32 = 0x06_1012;
const AIR5: u32 = 0x06_2012;
const AIR5_PRO: u32 = 0x06_1C12;
const AIR6: u32 = 0x06_3412;
const AIR6_PRO: u32 = 0x06_3012;
const AIR8_PRO: u32 = 0x06_6C12;
const CLIP: u32 = 0x06_5C12;
const T01: u32 = 0x06_4412;
const T100: u32 = 0x06_0020;
const T100_SECOND: u32 = 0x06_1412;
const T110: u32 = 0x06_2812;
const T200: u32 = 0x06_5452;
const T200X: u32 = 0x06_5852;
const T200_LITE: u32 = 0x06_5052;
const T300: u32 = 0x06_2412;
const T310: u32 = 0x06_3C12;
const T500: u32 = 0x06_7052;
const T500_PRO: u32 = 0x06_6452;
const WIRELESS3: u32 = 0x05_0812;
/// BudsLink's Buds Wireless 3 row, which has the same name.
const WIRELESS3_BUDSLINK: u32 = 0x20_0005;

fn model(id: u32) -> &'static OppoModel {
    model_by_product_id(id).unwrap()
}

fn ids(m: &OppoModel) -> Vec<u8> {
    m.features.iter().map(|f| f.id()).collect()
}

fn row(m: &OppoModel, mode: NoiseMode) -> (Vec<u8>, Vec<u8>) {
    let n = m.noise_of(mode).unwrap();
    (n.set.to_vec(), n.event.to_vec())
}

fn level(l: AncLevel) -> NoiseMode {
    NoiseMode::NoiseCancelling { level: Some(l) }
}

// derived-private: PN-OPPO-106 to PN-OPPO-123 and PN-OPPO-147 (`id` and `name` of each entry; the
// brand word `realme` is dropped); the product id is the 3-byte little-endian `0x8103` reply
// (PN-OPPO-11). The list is the confirmed realme models whose ids were not in the table (PN-OPPO-124
// to PN-OPPO-141, PN-OPPO-148), in the order of the confirmed list.
#[test]
fn realme_rows_are_the_confirmed_models_not_in_the_table_before() {
    let want = [
        (AIR3_NEO, "Buds Air 3 Neo"),
        (AIR3S, "Buds Air 3S"),
        (AIR5, "Buds Air 5"),
        (AIR5_PRO, "Buds Air 5 Pro"),
        (AIR6, "Buds Air6"),
        (AIR6_PRO, "Buds Air6 Pro"),
        (AIR8_PRO, "Buds Air8 Pro"),
        (CLIP, "Buds Clip"),
        (T01, "Buds T01"),
        (T100, "Buds T100"),
        (T110, "Buds T110"),
        (T200, "Buds T200"),
        (T200X, "Buds T200x"),
        (T200_LITE, "Buds T200 Lite"),
        (T300, "Buds T300"),
        (T310, "Buds T310"),
        (T500, "Buds T500"),
        (T500_PRO, "Buds T500 Pro"),
        (WIRELESS3, "Buds Wireless 3"),
    ];
    let got: Vec<(u32, &str)> = REALME_MODELS
        .iter()
        .map(|m| (m.product_id, m.name))
        .collect();
    assert_eq!(got, want);
    for (id, name) in want {
        let m = model(id);
        assert_eq!(m.brand, Brand::Realme);
        assert_eq!(m.label(), format!("Realme {name}"));
        // The Buds Wireless 3's name is also BudsLink's row's: it is found by id only.
        let by_name = (id != WIRELESS3).then_some(id);
        assert_eq!(
            model_by_label(Brand::Realme, name).map(|m| m.product_id),
            by_name
        );
        assert_eq!(all_models().filter(|o| o.product_id == id).count(), 1);
        // No entry has `oneButton` (PN-OPPO-106 to PN-OPPO-123, PN-OPPO-147, PN-OPPO-100); no owner
        // line names the bass level (PN-OPPO-124 to PN-OPPO-141, PN-OPPO-148).
        assert!(m.left_right_case, "{name}");
        assert_eq!(m.noise_report, NoiseReport::Value, "{name}");
    }
}

// derived-private: PN-OPPO-115 and PN-OPPO-146: the T100 has two ids with the same data. Both
// resolve to the one row, so the label the snapshot keeps finds that same row again.
#[test]
fn both_t100_ids_are_one_model() {
    let first = model(T100);
    let second = model(T100_SECOND);
    assert!(std::ptr::eq(first, second));
    assert_eq!(first.product_id, T100);
    assert!(std::ptr::eq(
        model_by_label(Brand::Realme, "Buds T100").unwrap(),
        first
    ));
    assert_eq!(all_models().filter(|m| m.name == "Buds T100").count(), 1);
    assert!(model_by_product_id(0x06_1413).is_none());
}

// derived-private: NR (5) slot 3 with Smart (7) slot 5, Deep (4) slot 3, Medium (8) slot 4, Light
// (3) slot 2; Off (1) slot 0; Transparency (2) slot 1 (PN-OPPO-108); no report children, so a report
// is the mode's own bit (PN-OPPO-13); a SET is the slot's bit (PN-OPPO-12). Light is Low, Deep is
// High, Smart is Auto: our names for the maker's levels.
fn assert_realme_levels(m: &OppoModel) {
    assert_eq!(m.noise.len(), 6, "{}", m.name);
    assert_eq!(row(m, NoiseMode::Off), (vec![0x01], vec![0x01]));
    assert_eq!(row(m, NoiseMode::Transparency), (vec![0x02], vec![0x02]));
    assert_eq!(row(m, level(AncLevel::Low)), (vec![0x04], vec![0x04]));
    assert_eq!(row(m, level(AncLevel::High)), (vec![0x08], vec![0x08]));
    assert_eq!(row(m, level(AncLevel::Mid)), (vec![0x10], vec![0x10]));
    assert_eq!(row(m, level(AncLevel::Auto)), (vec![0x20], vec![0x20]));
    assert!(m.noise_of(NoiseMode::Adaptive).is_none());
}

// derived-private: NR (5) slot 3 with no levels, Off (1) slot 0, Transparency (2) slot 1
// (PN-OPPO-117), PN-OPPO-12, PN-OPPO-13.
fn assert_realme_flat(m: &OppoModel) {
    let nc = NoiseMode::NoiseCancelling { level: None };
    assert_eq!(m.noise.len(), 3, "{}", m.name);
    assert_eq!(row(m, NoiseMode::Off), (vec![0x01], vec![0x01]));
    assert_eq!(row(m, NoiseMode::Transparency), (vec![0x02], vec![0x02]));
    assert_eq!(row(m, nc), (vec![0x08], vec![0x08]));
    assert!(m.noise_of(level(AncLevel::High)).is_none());
}

// derived-private: `eqPresets` 101/0, 102/1, 103/2, 104/3 (PN-OPPO-108). Modes 101 to 104 are realme
// Link's four presets, at the same slots on the realme rows BudsLink also has, where they are
// Balanced, Deep Bass, Vocal and Clear Bass (PN-OPPO-142).
fn assert_realme_presets(m: &OppoModel) {
    assert_eq!(
        m.eq_presets,
        &[
            (OppoEqPreset::Balanced, 0),
            (OppoEqPreset::DeepBass, 1),
            (OppoEqPreset::Vocal, 2),
            (OppoEqPreset::ClearBass, 3)
        ],
        "{}",
        m.name
    );
    assert_eq!(m.preset_of(4), OppoEqPreset::Unknown(4));
}

// The switch lists: the entry's `statusQuery` in its order, then the ids its flags add (`1A` for
// `windMode`, `09` for `voiceBoost`, `1D` for `bassBands` 3; PN-OPPO-143), once each; only the ids we
// handle. `0B` hearing profile is not one of ours.

// derived-private: PN-OPPO-106: no `statusQuery`, `ancModes`, `eqKind` or `eqPresets`. The default
// ask list is what to ask, not what the model has (PN-OPPO-143), so the row lists nothing.
#[test]
fn air3_neo_row() {
    let m = model(AIR3_NEO);
    assert_eq!(m.noise, []);
    assert_eq!(m.eq_presets, []);
    // derived-upstream: Omega-Destroyer/PairFree 629c134, `data/oneplus/realme.json` L11172-L11174
    // (`gameMode`): switch `06`; tried by an owner, in another public project.
    assert_eq!(ids(m), vec![0x06]);
}

// derived-private: PN-OPPO-107 (`statusQuery` "05 06"; no `ancModes`).
#[test]
fn air3s_row() {
    let m = model(AIR3S);
    assert_eq!(m.noise, []);
    assert_realme_presets(m);
    assert_eq!(ids(m), vec![0x06]);
}

// In this row and in the Air 5 Pro's, Air6's, Air6 Pro's, Air8 Pro's and T500 Pro's, auto answer `08` is from the
// maker's data (`Omega-Destroyer/PairFree` 629c134, `data/oneplus/realme.json` L1561, L1843, L2421, L2706, L3926 and
// L5304), and a real Buds Air 5 lists it in its answer: rorcoder999/budtune 3c1c12f, `docs/protocol.md` section 2.3.
// derived-private: PN-OPPO-108 (`statusQuery` "05 04 06 09"; `windMode`, `voiceBoost`).
#[test]
fn air5_row() {
    let m = model(AIR5);
    assert_realme_levels(m);
    assert_realme_presets(m);
    assert_eq!(ids(m), vec![0x04, 0x06, 0x09, 0x1a, 0x08, 0x1d]);
}

// derived-private: PN-OPPO-109 (`statusQuery` "05 06 09 0B 11 18 1B 04"; `windMode`).
#[test]
fn air5_pro_row() {
    let m = model(AIR5_PRO);
    assert_realme_levels(m);
    assert_realme_presets(m);
    assert_eq!(
        ids(m),
        vec![0x06, 0x09, 0x11, 0x18, 0x1b, 0x04, 0x1a, 0x08, 0x1d]
    );
}

// derived-private: PN-OPPO-110 (`statusQuery` "05 04 06 09 18"; `windMode`; no `hiRes`, so `18` is a
// switch, not a codec row, PN-OPPO-101).
#[test]
fn air6_row() {
    let m = model(AIR6);
    assert_realme_levels(m);
    assert_realme_presets(m);
    assert_eq!(ids(m), vec![0x04, 0x06, 0x09, 0x18, 0x1a, 0x08, 0x1d]);
}

// derived-private: PN-OPPO-111 (`statusQuery` "05 06 09 0B 11 18 1B 04"; `windMode`).
#[test]
fn air6_pro_row() {
    let m = model(AIR6_PRO);
    assert_realme_levels(m);
    assert_realme_presets(m);
    assert_eq!(
        ids(m),
        vec![0x06, 0x09, 0x11, 0x18, 0x1b, 0x04, 0x1a, 0x08, 0x1d]
    );
}

// derived-private: PN-OPPO-112 (`statusQuery` "05 04 06 09 0B 11 18 1B"; `windMode`, `bassBands` 3).
#[test]
fn air8_pro_row() {
    let m = model(AIR8_PRO);
    assert_realme_levels(m);
    assert_realme_presets(m);
    assert_eq!(
        ids(m),
        vec![0x04, 0x06, 0x09, 0x11, 0x18, 0x1b, 0x1a, 0x1d, 0x08]
    );
}

// derived-private: PN-OPPO-113 (`statusQuery` "05 06 11 1B"; `bassBands` 3; `virtualBass` `36` is
// not one of ours; no `ancModes`).
#[test]
fn clip_row() {
    let m = model(CLIP);
    assert_eq!(m.noise, []);
    assert_realme_presets(m);
    assert_eq!(ids(m), vec![0x06, 0x11, 0x1b, 0x1d]);
}

// derived-private: PN-OPPO-114 (`statusQuery` "05 06"; `eqPresets` 105/0, 11/1, 106/2): 11 is
// Balanced (PN-OPPO-95). provenance: derived-upstream: PairFree data/oneplus/realme.json gives 0
// Balanced, 1 Bass Boost+, 2 Bright. The two disagree and no reading settles it: no id is named.
#[test]
fn t01_row() {
    let m = model(T01);
    assert_eq!(m.noise, []);
    let unnamed = [0, 1, 2].map(|id| (OppoEqPreset::Unknown(id), id));
    assert_eq!(m.eq_presets, unnamed);
    assert_eq!(ids(m), vec![0x06]);
}

// derived-private: PN-OPPO-115 (`statusQuery` "05 06 09"; no `ancModes`, no `eqPresets`).
#[test]
fn t100_row() {
    let m = model(T100);
    assert_eq!(m.noise, []);
    assert_eq!(m.eq_presets, []);
    assert_eq!(ids(m), vec![0x06, 0x09]);
}

// derived-private: PN-OPPO-116 (`statusQuery` "05 06"; no `ancModes`, no `eqPresets`).
#[test]
fn t110_row() {
    let m = model(T110);
    assert_eq!(m.noise, []);
    assert_eq!(m.eq_presets, []);
    assert_eq!(ids(m), vec![0x06]);
}

// derived-private: PN-OPPO-117 (`statusQuery` "05 06 11 18 1B 1D"; `bassBands` 3).
#[test]
fn t200_row() {
    let m = model(T200);
    assert_realme_flat(m);
    assert_realme_presets(m);
    assert_eq!(ids(m), vec![0x06, 0x11, 0x18, 0x1b, 0x1d]);
}

// derived-private: PN-OPPO-118 (`statusQuery` "05 06 11").
#[test]
fn t200x_row() {
    let m = model(T200X);
    assert_realme_flat(m);
    assert_realme_presets(m);
    assert_eq!(ids(m), vec![0x06, 0x11]);
}

// derived-private: PN-OPPO-119 (`statusQuery` "05 06 11"; no `ancModes`).
#[test]
fn t200_lite_row() {
    let m = model(T200_LITE);
    assert_eq!(m.noise, []);
    assert_realme_presets(m);
    assert_eq!(ids(m), vec![0x06, 0x11]);
}

// derived-private: PN-OPPO-120 (`statusQuery` "05 06 1B").
#[test]
fn t300_row() {
    let m = model(T300);
    assert_realme_flat(m);
    assert_realme_presets(m);
    assert_eq!(ids(m), vec![0x06, 0x1b]);
}

// derived-private: PN-OPPO-121: the levels of PN-OPPO-108 without Smart (slot 5); `statusQuery`
// "05 06 09 11 1B 1D"; `windMode`, `bassBands` 3.
#[test]
fn t310_row() {
    let m = model(T310);
    assert_eq!(m.noise.len(), 5);
    assert_eq!(row(m, NoiseMode::Off), (vec![0x01], vec![0x01]));
    assert_eq!(row(m, NoiseMode::Transparency), (vec![0x02], vec![0x02]));
    assert_eq!(row(m, level(AncLevel::Low)), (vec![0x04], vec![0x04]));
    assert_eq!(row(m, level(AncLevel::High)), (vec![0x08], vec![0x08]));
    assert_eq!(row(m, level(AncLevel::Mid)), (vec![0x10], vec![0x10]));
    assert!(m.noise_of(level(AncLevel::Auto)).is_none());
    assert_eq!(m.mode_of_event(&[0x20]), None);
    assert_realme_presets(m);
    assert_eq!(ids(m), vec![0x06, 0x09, 0x11, 0x1b, 0x1d, 0x1a]);
}

// derived-private: PN-OPPO-122 (`statusQuery` "05 06 11 1B"; `bassBands` 3).
#[test]
fn t500_row() {
    let m = model(T500);
    assert_realme_flat(m);
    assert_realme_presets(m);
    assert_eq!(ids(m), vec![0x06, 0x11, 0x1b, 0x1d]);
}

// derived-private: PN-OPPO-123 (`statusQuery` "05 04 06 09 11 18 1B"; `windMode`, `bassBands` 3).
#[test]
fn t500_pro_row() {
    let m = model(T500_PRO);
    assert_realme_levels(m);
    assert_realme_presets(m);
    assert_eq!(
        ids(m),
        vec![0x04, 0x06, 0x09, 0x11, 0x18, 0x1b, 0x1a, 0x1d, 0x08]
    );
}

// derived-private: PN-OPPO-142: on the four realme rows BudsLink also has, the source's slots for
// modes 101 to 104 are BudsLink's Balanced, Deep Bass, Vocal and Clear Bass; the new rows use the
// same preset table.
#[test]
fn the_new_rows_use_the_presets_of_the_budslink_realme_rows() {
    for id in [0x05_1412, 0x06_4812, 0x06_4C12, 0x06_6812] {
        assert_realme_presets(model(id));
    }
}

// No new realme row has an equalizer whose presets are not ported: each lists realme Link's four,
// three presets with no name (T01), or no equalizer data at all (PN-OPPO-106, PN-OPPO-115, PN-OPPO-116).
#[test]
fn only_the_air3_neos_equalizer_is_unported() {
    for m in &REALME_MODELS {
        // Its presets: Omega-Destroyer/PairFree 629c134, `data/oneplus/realme.json` L11154-L11171.
        assert_eq!(m.eq_not_ported(), m.product_id == AIR3_NEO, "{}", m.name);
    }
}

// derived-private: PN-OPPO-147 (`statusQuery` "05 06 11 1B"; `windMode`, but with `windFirmware`
// `1.1.0.100`: older firmware answers `1A=0` for any id, PN-OPPO-149, and this app does not gate a
// switch on the firmware, so `1A` is left out; the flat tree; realme Link's four presets).
#[test]
fn wireless3_row() {
    let m = model(WIRELESS3);
    assert_realme_flat(m);
    assert_realme_presets(m);
    assert_eq!(ids(m), vec![0x06, 0x11, 0x1b, 0x1d]);
}

// The two Buds Wireless 3 rows: BudsLink's `200005` (one battery, `06 1B 1D`, the bass level;
// derived-upstream: deviceConfigs/RealmeBudsWireless3.js, c7d169b) and the private notes' `050812`
// (PN-OPPO-147). Each id finds its own row; the shared name finds neither.
#[test]
fn the_two_wireless3_ids_are_two_rows_and_the_name_finds_neither() {
    let ours = model(WIRELESS3);
    let budslink = model(WIRELESS3_BUDSLINK);
    assert!(!std::ptr::eq(ours, budslink));
    assert_eq!((ours.brand, ours.name), (budslink.brand, budslink.name));
    assert_eq!(
        (ours.product_id, budslink.product_id),
        (WIRELESS3, WIRELESS3_BUDSLINK)
    );
    assert!(ours.left_right_case && !budslink.left_right_case);
    assert_eq!(ids(budslink), vec![0x06, 0x1b, 0x1d]);
    assert!(model_by_label(Brand::Realme, "Buds Wireless 3").is_none());
    assert_eq!(
        all_models().filter(|m| m.name == "Buds Wireless 3").count(),
        2
    );
}

// derived-private: PN-OPPO-144 (`seqless` on the T100's two ids, the T110 and the T01), PN-OPPO-150.
#[test]
fn only_the_t100_t110_and_t01_answer_with_their_own_seq() {
    let own: Vec<u32> = all_models()
        .filter(|m| m.replies_with_own_seq())
        .map(|m| m.product_id)
        .collect();
    assert_eq!(own, vec![T01, T100, T110]);
    assert!(model(0x06_1412).replies_with_own_seq());
}

// derived-private: the Buds Wireless 3 `050812` is a realme neckband whose entry has no `oneButton`
// (PN-OPPO-147, PN-OPPO-100), so no private source gives its battery shape; its parts come from the
// battery reply (PN-OPPO-241). BudsLink's `200005` row of the same name keeps its one battery
// (derived-upstream: deviceConfigs/RealmeBudsWireless3.js `batteryLR: false`, c7d169b).
#[test]
fn the_wireless3_050812_takes_its_parts_from_the_reply() {
    assert!(model(WIRELESS3).parts_from_reply());
    assert!(!model(WIRELESS3_BUDSLINK).parts_from_reply());
}

// Every confirmed neckband (a `05xxxx` id, the family's neckband class, or "Wireless" in a realme
// name) that its row draws as two buds and a case takes its parts from the reply instead: no source
// gives such a row's shape (PN-OPPO-100). A confirmed row that is no neckband never does.
#[test]
fn every_confirmed_neckband_drawn_with_a_case_takes_its_parts_from_the_reply() {
    for m in all_models().filter(|m| !m.is_unconfirmed()) {
        let neckband =
            m.product_id >> 16 == 0x05 || (m.brand == Brand::Realme && m.name.contains("Wireless"));
        assert_eq!(
            m.parts_from_reply(),
            neckband && m.left_right_case,
            "{}",
            m.name
        );
    }
}
