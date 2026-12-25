//! Tests of the remaining confirmed `OnePlus` rows. Every expected value is typed out from the
//! private notes (`derived-private: PN-OPPO-<n>`), never from our own output.

use super::super::{
    AncLevel, Feature, NoiseMode, NoiseReport, OppoEqPreset, OppoModel, all_models, model_by_label,
    model_by_product_id,
};
use super::ONEPLUS_MODELS;
use dc_core::Brand;

const BUDS_ACE: u32 = 0x06_2814;
const BUDS_CLIP: u32 = 0x06_E410;
const BUDS_PRO_4: u32 = 0x06_7814;
const BUDS_PRO_2R: u32 = 0x06_3414;
const BUDS_Z2: u32 = 0x06_1014;
const BULLETS_Z2_ANC: u32 = 0x05_0C14;
const BULLETS_Z3: u32 = 0x05_1014;
const NORD_BUDS_2: u32 = 0x06_2414;
const NORD_BUDS_2R: u32 = 0x06_2C14;
const NORD_BUDS_3R: u32 = 0x06_5854;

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

// derived-private: PN-OPPO-49 to PN-OPPO-58 (`id` and `name` of each entry; the brand word is
// dropped); the product id is the 3-byte little-endian `0x8103` reply (PN-OPPO-11). The list is
// the confirmed `OnePlus` models (PN-OPPO-72 to PN-OPPO-81) that no other table has.
#[test]
fn oneplus_rows_are_the_ten_confirmed_models() {
    let want = [
        (BUDS_ACE, "Buds Ace"),
        (BUDS_CLIP, "Buds Clip"),
        (BUDS_PRO_4, "Buds Pro 4"),
        (BUDS_PRO_2R, "Buds Pro 2R"),
        (BUDS_Z2, "Buds Z2"),
        (BULLETS_Z2_ANC, "BulletsWireless Z2 ANC"),
        (BULLETS_Z3, "Bullets Wireless Z3"),
        (NORD_BUDS_2, "Nord Buds 2"),
        (NORD_BUDS_2R, "Nord Buds 2r"),
        (NORD_BUDS_3R, "Nord Buds 3r"),
    ];
    let got: Vec<(u32, &str)> = ONEPLUS_MODELS
        .iter()
        .map(|m| (m.product_id, m.name))
        .collect();
    assert_eq!(got, want);
    for (id, name) in want {
        let m = model(id);
        assert_eq!(m.brand, Brand::OnePlus);
        assert_eq!(m.label(), format!("OnePlus {name}"));
        assert_eq!(
            model_by_label(Brand::OnePlus, name).map(|m| m.product_id),
            Some(id)
        );
        // No id is in another table.
        assert_eq!(all_models().filter(|o| o.product_id == id).count(), 1);
        // No entry has `oneButton` (PN-OPPO-49 to PN-OPPO-58, PN-OPPO-100); the bass level is
        // left out: no owner line names it (PN-OPPO-72 to PN-OPPO-81).
        assert!(m.left_right_case && !m.bass_level, "{name}");
        assert_eq!(m.noise_report, NoiseReport::Value, "{name}");
    }
}

// derived-private: the flat tree noise reduction (5) slot 0, Off (1) slot 1, Transparency (2)
// slot 2, no levels and no report children (PN-OPPO-49, PN-OPPO-54, PN-OPPO-56); a SET is the slot
// as one bit (PN-OPPO-12) and with no children the report is the parent's own bit (PN-OPPO-13).
fn assert_flat_tree(m: &OppoModel) {
    let nc = NoiseMode::NoiseCancelling { level: None };
    assert_eq!(m.noise.len(), 3, "{}", m.name);
    assert_eq!(row(m, nc), (vec![0x01], vec![0x01]));
    assert_eq!(row(m, NoiseMode::Off), (vec![0x02], vec![0x02]));
    assert_eq!(row(m, NoiseMode::Transparency), (vec![0x04], vec![0x04]));
    assert_eq!(m.mode_of_event(&[0x02, 0x00]), Some(NoiseMode::Off));
    assert!(m.noise_of(level(AncLevel::Auto)).is_none());
}

// derived-private: the Buds 4 style tree (PN-OPPO-51, PN-OPPO-52): noise reduction slot 1 with
// Smart (7) slot 7, Deep (4) slot 4, Medium (8) slot 5, Light (3) slot 6; Off slot 0 with report
// child slot 3; Transparency slot 2 with report child slot 8. A report is a child's bit, one
// little-endian number (PN-OPPO-13, PN-OPPO-15).
fn assert_buds4_style_tree(m: &OppoModel) {
    assert_eq!(m.noise.len(), 6, "{}", m.name);
    assert_eq!(row(m, NoiseMode::Off), (vec![0x01], vec![0x08]));
    assert_eq!(
        row(m, NoiseMode::Transparency),
        (vec![0x04], vec![0x00, 0x01])
    );
    assert_eq!(row(m, level(AncLevel::Auto)), (vec![0x80], vec![0x80]));
    assert_eq!(row(m, level(AncLevel::High)), (vec![0x10], vec![0x10]));
    assert_eq!(row(m, level(AncLevel::Mid)), (vec![0x20], vec![0x20]));
    assert_eq!(row(m, level(AncLevel::Low)), (vec![0x40], vec![0x40]));
    // A parent's slot names no mode (local design, as on the Nord Buds 4 rows).
    assert_eq!(m.mode_of_event(&[0x02]), None);
}

// derived-private: PN-OPPO-49 (`statusQuery` "05 06 1D"; flat tree; `eqPresets` 11/0, 13/2, 12/1;
// no `gameSoundFx`), PN-OPPO-95 (11 Balanced, 12 Bass), 13 Bold: `named`.
#[test]
fn buds_ace_row() {
    let m = model(BUDS_ACE);
    assert_flat_tree(m);
    assert_eq!(
        m.eq_presets,
        &[
            (OppoEqPreset::Balanced, 0),
            (OppoEqPreset::Bass, 1),
            (OppoEqPreset::Bold, 2),
        ]
    );
    assert_eq!(ids(m), vec![0x06, 0x1d]);
}

// derived-private: PN-OPPO-50 (`statusQuery` "05 04 11 18 16 06 1B 1C 1E 37"; no `ancModes`;
// `eqPresets` 11/0, 34/3, 14/2, 30/4; `eqPresetsByFirmware` 41/1; no `gameSoundFx`, no
// `spatialModes`), PN-OPPO-95.
#[test]
fn buds_clip_row() {
    let m = model(BUDS_CLIP);
    assert_eq!(m.noise, []);
    assert_eq!(
        m.eq_presets,
        &[
            (OppoEqPreset::Balanced, 0),
            (OppoEqPreset::Vibrant, 3),
            (OppoEqPreset::Vocal, 2),
            (OppoEqPreset::Dynaudio, 4),
        ]
    );
    assert_eq!(m.preset_of(1), OppoEqPreset::Unknown(1));
    assert_eq!(ids(m), vec![0x04, 0x11, 0x18, 0x06, 0x1b]);
}

// derived-private: PN-OPPO-51 (`statusQuery` "05 04 0B 0F 11 13 18 06 1B 1D 1C 1E 27 28 32 37 3B
// 3A"; `gameSoundFx`, so `06` is left out as it may be `28` (PN-OPPO-18); Adaptive (10) slot 11
// with report children slots 12 to 14 of modes 11 to 13, which no mode of ours names (PN-OPPO-97),
// so Adaptive is left out; `eqPresets` 11/0, 13/1, 14/2, 12/3, 30/7), PN-OPPO-95.
#[test]
fn buds_pro_4_row() {
    let m = model(BUDS_PRO_4);
    assert_buds4_style_tree(m);
    assert!(m.noise_of(NoiseMode::Adaptive).is_none());
    assert_eq!(m.mode_of_event(&[0x00, 0x10]), None);
    // derived-upstream: the maker's names and numbers in Omega-Destroyer/PairFree 629c134,
    // `data/oneplus/devices.json` L9092-L9130.
    assert_eq!(
        m.eq_presets,
        &[
            (OppoEqPreset::Balanced, 0),
            (OppoEqPreset::Bold, 1),
            (OppoEqPreset::Vocal, 2),
            (OppoEqPreset::Bass, 3),
            (OppoEqPreset::Dynaudio, 7)
        ]
    );
    assert_eq!(ids(m), vec![0x04, 0x11, 0x18, 0x1b, 0x1d]);
    assert!(!m.has(Feature::GameMode));
}

// derived-private: PN-OPPO-52 (`statusQuery` "05 04 0B 0C 0F 11 18 06 1D 1C", as the Buds Pro 2;
// Buds 4 style tree; `eqPresets` 11/0, 13/3, 14/2, 12/1; `eqPresetsCompat` 19/7; no
// `gameSoundFx`), PN-OPPO-95.
#[test]
fn buds_pro_2r_row() {
    let m = model(BUDS_PRO_2R);
    assert_buds4_style_tree(m);
    // derived-upstream: the maker's names and numbers in Omega-Destroyer/PairFree 629c134,
    // `data/oneplus/devices.json` L3238-L3268.
    assert_eq!(
        m.eq_presets,
        &[
            (OppoEqPreset::Balanced, 0),
            (OppoEqPreset::Bold, 3),
            (OppoEqPreset::Vocal, 2),
            (OppoEqPreset::Bass, 1)
        ]
    );
    assert_eq!(ids(m), vec![0x04, 0x11, 0x18, 0x06, 0x1d]);
}

// derived-private: PN-OPPO-53: a flat level tree, Off (1) slot 0, Transparency (2) slot 1, Light
// (3) slot 2, Deep (4) slot 3, no children, so a report is the mode's own bit (PN-OPPO-13); Light
// is our Low and Deep our High (PN-OPPO-97). `statusQuery` "05 04" (no `06`). `eqKind` null: no
// built-in preset row (PN-OPPO-96), so no preset is listed.
#[test]
fn buds_z2_row() {
    let m = model(BUDS_Z2);
    assert_eq!(m.noise.len(), 4);
    assert_eq!(row(m, NoiseMode::Off), (vec![0x01], vec![0x01]));
    assert_eq!(row(m, NoiseMode::Transparency), (vec![0x02], vec![0x02]));
    assert_eq!(row(m, level(AncLevel::Low)), (vec![0x04], vec![0x04]));
    assert_eq!(row(m, level(AncLevel::High)), (vec![0x08], vec![0x08]));
    assert!(
        m.noise_of(NoiseMode::NoiseCancelling { level: None })
            .is_none()
    );
    assert_eq!(m.mode_of_event(&[0x08, 0x00]), Some(level(AncLevel::High)));
    assert_eq!(m.eq_presets, []);
    assert_eq!(ids(m), vec![0x04]);
}

// derived-private: PN-OPPO-54 (`statusQuery` "05 1D"; flat tree; `eqPresets` 11/0, 13/2, 14/3,
// 12/1), PN-OPPO-95.
#[test]
fn bullets_z2_anc_row() {
    let m = model(BULLETS_Z2_ANC);
    assert_flat_tree(m);
    // derived-upstream: the maker's names and numbers in Omega-Destroyer/PairFree 629c134,
    // `data/oneplus/devices.json` L146-L176.
    assert_eq!(
        m.eq_presets,
        &[
            (OppoEqPreset::Balanced, 0),
            (OppoEqPreset::Bold, 2),
            (OppoEqPreset::Vocal, 3),
            (OppoEqPreset::Bass, 1)
        ]
    );
    assert_eq!(ids(m), vec![0x1d]);
}

// derived-private: PN-OPPO-55 (`statusQuery` "05 1B 1D"; no `ancModes`; `eqPresets` 11/0, 14/3,
// 12/1, 13/2; no `spatialModes`), PN-OPPO-95.
#[test]
fn bullets_z3_row() {
    let m = model(BULLETS_Z3);
    assert_eq!(m.noise, []);
    // derived-upstream: the maker's names and numbers in Omega-Destroyer/PairFree 629c134,
    // `data/oneplus/devices.json` L246-L267.
    assert_eq!(
        m.eq_presets,
        &[
            (OppoEqPreset::Balanced, 0),
            (OppoEqPreset::Bold, 2),
            (OppoEqPreset::Vocal, 3),
            (OppoEqPreset::Bass, 1)
        ]
    );
    assert_eq!(ids(m), vec![0x1b, 0x1d]);
}

// derived-private: PN-OPPO-56 (`statusQuery` "05 06 1D", no `04`; flat tree; `eqPresets` 11/0,
// 13/2, 14/3, 12/1; no `gameSoundFx`), PN-OPPO-95.
#[test]
fn nord_buds_2_row() {
    let m = model(NORD_BUDS_2);
    // The sources swap Off and noise cancelling, so neither has a name here.
    let named: Vec<_> = m.noise.iter().map(|n| (n.mode, n.event)).collect();
    assert_eq!(named, [(NoiseMode::Transparency, &[0x04][..])]);
    // derived-upstream: the maker's names and numbers in Omega-Destroyer/PairFree 629c134,
    // `data/oneplus/devices.json` L2100-L2130.
    assert_eq!(
        m.eq_presets,
        &[
            (OppoEqPreset::Balanced, 0),
            (OppoEqPreset::Bold, 2),
            (OppoEqPreset::Vocal, 3),
            (OppoEqPreset::Bass, 1)
        ]
    );
    assert_eq!(ids(m), vec![0x06, 0x1d]);
    assert!(!m.has(Feature::InEarDetection));
}

// derived-private: PN-OPPO-57 (`statusQuery` "05 06"; no `ancModes`; `eqPresets` 11/0, 12/2,
// 13/1), PN-OPPO-95.
#[test]
fn nord_buds_2r_row() {
    let m = model(NORD_BUDS_2R);
    assert_eq!(m.noise, []);
    // derived-upstream: the maker's names and numbers in Omega-Destroyer/PairFree 629c134,
    // `data/oneplus/devices.json` L2576-L2602.
    assert_eq!(
        m.eq_presets,
        &[
            (OppoEqPreset::Balanced, 0),
            (OppoEqPreset::Bold, 1),
            (OppoEqPreset::Bass, 2)
        ]
    );
    assert_eq!(ids(m), vec![0x06]);
}

// derived-private: PN-OPPO-58 (`statusQuery` "05 11 06 1B 1E"; no `ancModes`; `eqPresets` 11/0,
// 14/2, 12/1; no `gameSoundFx`), PN-OPPO-95.
#[test]
fn nord_buds_3r_row() {
    let m = model(NORD_BUDS_3R);
    assert_eq!(m.noise, []);
    assert_eq!(
        m.eq_presets,
        &[
            (OppoEqPreset::Balanced, 0),
            (OppoEqPreset::Vocal, 2),
            (OppoEqPreset::Bass, 1)
        ]
    );
    assert_eq!(ids(m), vec![0x11, 0x06, 0x1b]);
}

// derived-private: the Bullets Wireless Z2 ANC and Z3 are neckbands (product ids `05xxxx`) and
// neither entry has `oneButton`, the only mark of a neckband's one battery (PN-OPPO-54,
// PN-OPPO-55, PN-OPPO-100); no source gives what their battery reply carries. Their parts come from
// the reply (`00 <count> <part> <raw>...`, part 1 left, 2 right, 3 case; PN-OPPO-241). Every other
// confirmed `OnePlus` row keeps its two buds and case.
#[test]
fn the_bullets_take_their_battery_parts_from_the_reply() {
    for id in [BULLETS_Z2_ANC, BULLETS_Z3] {
        assert!(model(id).parts_from_reply(), "{id:#08x}");
    }
    for m in ONEPLUS_MODELS
        .iter()
        .filter(|m| ![BULLETS_Z2_ANC, BULLETS_Z3].contains(&m.product_id))
    {
        assert!(!m.parts_from_reply(), "{}", m.name);
    }
}
