//! Tests of the added `OnePlus` rows. Every expected value is typed out from the private notes
//! (`derived-private: PN-OPPO-<n>`), never from our own output.

use super::super::{
    AncLevel, Feature, NoiseMode, NoiseReport, OppoEqPreset, OppoModel, all_models, model_by_label,
    model_by_product_id,
};
use super::ADDED_MODELS;
use dc_core::Brand;

const BUDS_PRO_2: u32 = 0x06_2014;
const BUDS_3: u32 = 0x06_3C14;
const BUDS_PRO_3: u32 = 0x06_4014;
const NORD_BUDS_3_PRO: u32 = 0x06_4414;
const NORD_BUDS_3: u32 = 0x06_5014;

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

// derived-private: PN-OPPO-1 to PN-OPPO-5 (`id` and `name` of each entry); the product id is the
// 3-byte little-endian `0x8103` reply (PN-OPPO-11). The names drop the brand word.
#[test]
fn added_rows_are_the_five_oneplus_models() {
    let want = [
        (BUDS_PRO_2, "Buds Pro 2"),
        (BUDS_3, "Buds 3"),
        (BUDS_PRO_3, "Buds Pro 3"),
        (NORD_BUDS_3_PRO, "Nord Buds 3 Pro"),
        (NORD_BUDS_3, "Nord Buds 3"),
    ];
    let got: Vec<(u32, &str)> = ADDED_MODELS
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
    }
}

// derived-private: PN-OPPO-1, PN-OPPO-2, PN-OPPO-3, PN-OPPO-5: the same `ancModes` tree on the four:
// noise reduction slot 1 with Smart 7, Deep 4, Medium 5, Light 6; Off slot 0 with report child
// slot 3; Transparency slot 2 with report child slot 8; no Adaptive. SET = the slot as one bit in
// `bit / 8 + 1` bytes (PN-OPPO-12); a report is a child's bit, read as one little-endian number
// (PN-OPPO-13, PN-OPPO-15).
fn assert_buds4_style_tree(m: &OppoModel) {
    assert_eq!(m.noise.len(), 6, "{}", m.name);
    assert_eq!(m.noise_report, NoiseReport::Value);
    assert_eq!(row(m, NoiseMode::Off), (vec![0x01], vec![0x08]));
    assert_eq!(
        row(m, NoiseMode::Transparency),
        (vec![0x04], vec![0x00, 0x01])
    );
    assert_eq!(row(m, level(AncLevel::High)), (vec![0x10], vec![0x10]));
    assert_eq!(row(m, level(AncLevel::Mid)), (vec![0x20], vec![0x20]));
    assert_eq!(row(m, level(AncLevel::Low)), (vec![0x40], vec![0x40]));
    assert_eq!(row(m, level(AncLevel::Auto)), (vec![0x80], vec![0x80]));
    assert!(m.noise_of(NoiseMode::Adaptive).is_none());
    assert_eq!(m.mode_of_event(&[0x08, 0x00]), Some(NoiseMode::Off));
    assert_eq!(
        m.mode_of_event(&[0x00, 0x01]),
        Some(NoiseMode::Transparency)
    );
    // A parent's slot names no mode here (local design, as on the Nord Buds 4 rows).
    assert_eq!(m.mode_of_event(&[0x02]), None);
}

// derived-private: PN-OPPO-5 (`eqPresets` 11/0, 13/3, 14/2, 12/1; `statusQuery`
// `05 04 0B 0C 0F 11 18 06 1D 1C`), PN-OPPO-17 (11 Balanced, 14 Clear Vocals, 12 Bass, 13 Bold).
// Ids we handle, in `statusQuery` order: `04 11 18 06 1D`. Bold (slot 3) and the firmware-gated
// slot 7 have no preset of ours and read as `Unknown`.
#[test]
fn buds_pro_2_row() {
    let m = model(BUDS_PRO_2);
    assert_buds4_style_tree(m);
    // derived-upstream: the maker's names and numbers in Omega-Destroyer/PairFree 629c134,
    // `data/oneplus/devices.json` L1803-L1833.
    assert_eq!(
        m.eq_presets,
        &[
            (OppoEqPreset::Balanced, 0),
            (OppoEqPreset::Bold, 3),
            (OppoEqPreset::Vocal, 2),
            (OppoEqPreset::Bass, 1)
        ]
    );
    assert_eq!(m.preset_of(7), OppoEqPreset::Unknown(7));
    assert_eq!(ids(m), vec![0x04, 0x11, 0x18, 0x06, 0x1d]);
    assert!(!m.has(Feature::SpatialAudio));
    assert!(m.left_right_case && !m.bass_level);
}

// derived-private: PN-OPPO-1 (`eqPresets` 11/0, 14/2, 12/1; `eqPresetsCompat` 13/3 from firmware
// 119; `statusQuery` `05 04 0B 11 18 06 1B 1D`; `gameSoundFx`), PN-OPPO-17. Game mode `06` is left
// out on a model with game sound: it may be `28` there (PN-OPPO-18).
#[test]
fn buds_3_row() {
    let m = model(BUDS_3);
    assert_buds4_style_tree(m);
    assert_eq!(
        m.eq_presets,
        &[
            (OppoEqPreset::Balanced, 0),
            (OppoEqPreset::Vocal, 2),
            (OppoEqPreset::Bass, 1)
        ]
    );
    assert_eq!(m.preset_of(3), OppoEqPreset::Unknown(3));
    assert_eq!(ids(m), vec![0x04, 0x11, 0x18, 0x1b, 0x1d]);
    assert!(!m.has(Feature::GameMode));
    assert!(m.left_right_case && !m.bass_level);
}

// derived-private: PN-OPPO-2 (`eqPresets` 11/0, 13/1, 14/2, 12/3, 30/7; `statusQuery`
// `05 04 0B 11 13 18 06 1D`, no `1B`; `gameSoundFx`), PN-OPPO-17, PN-OPPO-19 (its firmware has no
// `1B`), PN-OPPO-20 (3D audio goes through `0x0422`, which this app does not send).
#[test]
fn buds_pro_3_row() {
    let m = model(BUDS_PRO_3);
    assert_buds4_style_tree(m);
    // derived-upstream: the maker's names and numbers in Omega-Destroyer/PairFree 629c134,
    // `data/oneplus/devices.json` L4239-L4273.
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
    assert_eq!(ids(m), vec![0x04, 0x11, 0x18, 0x1d]);
    assert!(!m.has(Feature::SpatialAudio) && !m.has(Feature::GameMode));
    assert!(m.left_right_case && !m.bass_level);
}

// derived-private: PN-OPPO-3 (`eqPresets` 11/3, 14/4, 12/5; `statusQuery`
// `05 04 0B 0C 11 18 06 1B 1D`; no `gameSoundFx`), PN-OPPO-17, PN-OPPO-18 (`06` off the
// game-sound models).
#[test]
fn nord_buds_3_pro_row() {
    let m = model(NORD_BUDS_3_PRO);
    assert_buds4_style_tree(m);
    // provenance: observed by two owners, who call preset 4 Serenade (GazzasaurusRex/
    // oneplus-buds-omarchy b85229d) and Clear Vocals (S1M0N38/opnb3p c034d1b): no name here.
    assert_eq!(
        m.eq_presets,
        &[
            (OppoEqPreset::Balanced, 3),
            (OppoEqPreset::Unknown(4), 4),
            (OppoEqPreset::Bass, 5)
        ]
    );
    assert_eq!(m.preset_of(0), OppoEqPreset::Unknown(0));
    assert_eq!(ids(m), vec![0x04, 0x11, 0x18, 0x06, 0x1b, 0x1d]);
    assert!(m.left_right_case && !m.bass_level);
}

// derived-private: PN-OPPO-4: a flat tree, noise reduction slot 0, Off slot 1, Transparency slot 2,
// no levels and no report children; PN-OPPO-13 (a report is looked up parents first, so with no
// children the parent's slot is the report); PN-OPPO-14 (on this shape Buds 4's Off bit turns noise
// cancelling on). `eqPresets` 11/3, 14/4, 12/5; `statusQuery` `05 0B 11 06 1B 1D` (no `04`).
#[test]
fn nord_buds_3_row() {
    let m = model(NORD_BUDS_3);
    let nc = NoiseMode::NoiseCancelling { level: None };
    assert_eq!(m.noise.len(), 3);
    assert_eq!(m.noise_report, NoiseReport::Value);
    assert_eq!(row(m, nc), (vec![0x01], vec![0x01]));
    assert_eq!(row(m, NoiseMode::Off), (vec![0x02], vec![0x02]));
    assert_eq!(row(m, NoiseMode::Transparency), (vec![0x04], vec![0x04]));
    assert_eq!(m.mode_of_event(&[0x01, 0x00]), Some(nc));
    assert_eq!(m.mode_of_event(&[0x02]), Some(NoiseMode::Off));
    assert_eq!(m.mode_of_event(&[0x08]), None);
    assert!(m.noise_of(level(AncLevel::Auto)).is_none());
    assert_eq!(
        m.eq_presets,
        &[
            (OppoEqPreset::Balanced, 3),
            (OppoEqPreset::Vocal, 4),
            (OppoEqPreset::Bass, 5)
        ]
    );
    assert_eq!(ids(m), vec![0x11, 0x06, 0x1b, 0x1d]);
    assert!(!m.has(Feature::InEarDetection));
    assert!(m.left_right_case && !m.bass_level);
}
