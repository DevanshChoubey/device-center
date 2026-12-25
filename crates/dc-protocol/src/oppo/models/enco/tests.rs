//! Tests of the confirmed OPPO rows. Every expected value is typed out from the private notes
//! (`derived-private: PN-OPPO-<n>`), never from our own output.

use super::super::{
    AncLevel, Feature, NoiseMode, NoiseReport, OppoEqPreset, OppoModel, all_models, model_by_label,
    model_by_product_id,
};
use super::ENCO_MODELS;
use dc_core::Brand;

const AIR2_PRO: u32 = 0x06_3810;
const AIR3I: u32 = 0x06_7010;
const AIR3_PRO: u32 = 0x06_5C10;
const AIR5: u32 = 0x06_D810;
const AIR5_PRO: u32 = 0x06_C410;
const BUDS: u32 = 0x06_2410;
const BUDS2: u32 = 0x06_4810;
const BUDS2_PRO: u32 = 0x06_8010;
const BUDS3_PRO: u32 = 0x06_A850;
const FREE2: u32 = 0x06_2010;
const FREE3: u32 = 0x06_6010;
const X4: u32 = 0x06_EC10;
const X: u32 = 0x06_1410;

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

// derived-private: PN-OPPO-59 to PN-OPPO-71 (`id` and `name` of each entry; the brand word `OPPO`
// is dropped, PN-OPPO-48); the product id is the 3-byte little-endian `0x8103` reply (PN-OPPO-11).
// The list is the 13 confirmed OPPO models (PN-OPPO-82 to PN-OPPO-94).
#[test]
fn enco_rows_are_the_thirteen_confirmed_models() {
    let want = [
        (AIR2_PRO, "Enco Air2 Pro"),
        (AIR3I, "Enco Air3i"),
        (AIR3_PRO, "Enco Air3 Pro"),
        (AIR5, "Enco Air5"),
        (AIR5_PRO, "Enco Air5 Pro"),
        (BUDS, "Enco Buds"),
        (BUDS2, "Enco Buds2"),
        (BUDS2_PRO, "Enco Buds2 Pro"),
        (BUDS3_PRO, "Enco Buds3 Pro"),
        (FREE2, "Enco Free2"),
        (FREE3, "Enco Free3"),
        (X4, "Enco X4"),
        (X, "Enco X"),
    ];
    let got: Vec<(u32, &str)> = ENCO_MODELS.iter().map(|m| (m.product_id, m.name)).collect();
    assert_eq!(got, want);
    for (id, name) in want {
        let m = model(id);
        assert_eq!(m.brand, Brand::Oppo);
        assert_eq!(m.label(), format!("OPPO {name}"));
        assert_eq!(
            model_by_label(Brand::Oppo, name).map(|m| m.product_id),
            Some(id)
        );
        assert_eq!(all_models().filter(|o| o.product_id == id).count(), 1);
        // No entry has `oneButton` (PN-OPPO-59 to PN-OPPO-71, PN-OPPO-100); no owner line names
        // the bass level (PN-OPPO-82 to PN-OPPO-94).
        assert!(m.left_right_case && !m.bass_level, "{name}");
        assert_eq!(m.noise_report, NoiseReport::Value, "{name}");
    }
}

// derived-private: noise reduction (5) slot 0, Off (1) slot 1, Transparency (2) slot 2, and
// transparency with voice (6) slot 3, which is not a mode of ours (PN-OPPO-97) and is left out; no
// children, so a report is the mode's own bit (PN-OPPO-13). PN-OPPO-59, PN-OPPO-68.
fn assert_flat_tree_without_voice(m: &OppoModel) {
    let nc = NoiseMode::NoiseCancelling { level: None };
    assert_eq!(m.noise.len(), 3, "{}", m.name);
    assert_eq!(row(m, nc), (vec![0x01], vec![0x01]));
    assert_eq!(row(m, NoiseMode::Off), (vec![0x02], vec![0x02]));
    assert_eq!(row(m, NoiseMode::Transparency), (vec![0x04], vec![0x04]));
    assert_eq!(m.mode_of_event(&[0x08]), None);
}

// derived-private: the Buds 4 style tree (PN-OPPO-61 to PN-OPPO-63, PN-OPPO-69, PN-OPPO-70): noise
// reduction slot 1 with Smart (7) slot 7, Deep (4) slot 4, Medium (8) slot 5, Light (3) slot 6; Off
// slot 0 with report child slot 3; Transparency slot 2 with report child slot 8 (PN-OPPO-12,
// PN-OPPO-13, PN-OPPO-15).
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
    assert!(m.noise_of(NoiseMode::Adaptive).is_none());
    assert_eq!(m.mode_of_event(&[0x02]), None);
}

// derived-private: PN-OPPO-59 (`statusQuery` "05 04 06"; `eqKind` 2, `eqPresets` 1/0, 2/1, 3/2),
// PN-OPPO-95 (with `eqKind` 2, modes 1 and 2 are other names; 3 is Clear Vocals).
#[test]
fn air2_pro_row() {
    let m = model(AIR2_PRO);
    assert_flat_tree_without_voice(m);
    // derived-upstream: the maker's names and numbers in Omega-Destroyer/PairFree 629c134,
    // `data/oneplus/devices.json` L3435-L3452.
    assert_eq!(
        m.eq_presets,
        &[
            (OppoEqPreset::Balanced, 0),
            (OppoEqPreset::BassBoost, 1),
            (OppoEqPreset::Vocal, 2)
        ]
    );
    assert_eq!(ids(m), vec![0x04, 0x06]);
}

// derived-private: PN-OPPO-60 (`statusQuery` "05 06 1B"; no `ancModes`; `eqKind` 2, `eqPresets`
// 1/0, 2/1, 3/2), PN-OPPO-95.
#[test]
fn air3i_row() {
    let m = model(AIR3I);
    assert_eq!(m.noise, []);
    // derived-upstream: the maker's names and numbers in Omega-Destroyer/PairFree 629c134,
    // `data/oneplus/devices.json` L7949-L7966.
    assert_eq!(
        m.eq_presets,
        &[
            (OppoEqPreset::Balanced, 0),
            (OppoEqPreset::BassBoost, 1),
            (OppoEqPreset::Vocal, 2)
        ]
    );
    assert_eq!(ids(m), vec![0x06, 0x1b]);
}

// derived-private: PN-OPPO-61 (`statusQuery` "05 04 0B 0C 11 18 06 1B"; no `gameSoundFx`;
// `eqKind` 2, `eqPresets` 1/0, 2/1, 20/2: none is Balanced, Clear Vocals or Bass, PN-OPPO-95).
#[test]
fn air3_pro_row() {
    let m = model(AIR3_PRO);
    assert_buds4_style_tree(m);
    // derived-upstream: the maker's names and numbers in Omega-Destroyer/PairFree 629c134,
    // `data/oneplus/devices.json` L6508-L6525.
    assert_eq!(
        m.eq_presets,
        &[
            (OppoEqPreset::Balanced, 0),
            (OppoEqPreset::BassBoost, 1),
            (OppoEqPreset::NaturalInspiration, 2)
        ]
    );
    assert_eq!(ids(m), vec![0x04, 0x11, 0x18, 0x06, 0x1b]);
}

// derived-private: PN-OPPO-62 (`statusQuery` "05 04 0B 11 06 1B 1E 27 28 37"; `gameSoundFx`, so
// `06` is left out, PN-OPPO-18; `eqPresets` 26/0, 28/1, 29/2, none of ours, PN-OPPO-95). `28` and
// `37` are asked by the source and read and written on the buds (PN-OPPO-427), but this app has no
// setting for either, so the row lists none of them.
#[test]
fn air5_row() {
    let m = model(AIR5);
    assert_eq!(m.noise.len(), 6);
    // derived-upstream: the maker's names and numbers in Omega-Destroyer/PairFree 629c134,
    // `data/oneplus/devices.json` L13431-L13461.
    assert_eq!(
        m.eq_presets,
        &[
            (OppoEqPreset::UltimateSound, 0),
            (OppoEqPreset::Vocal, 1),
            (OppoEqPreset::ThunderingBass, 2)
        ]
    );
    assert_eq!(ids(m), vec![0x04, 0x11, 0x1b]);
}

// derived-private: PN-OPPO-426 (owner-tested on firmware `116.116.101`): SET and the `0x0204 03 01
// 01` push use the same one-byte mask: Off `01`, Transparency `04`, Deep `10`, Medium `20`, Light
// `40`, Smart `80`. The tree is the Buds 4 style tree (PN-OPPO-62), but the reports are not its
// report children (`08`, `00 01`): those bytes do not come back on these buds.
#[test]
fn air5_reports_each_mode_with_the_byte_it_was_set_with() {
    let m = model(AIR5);
    assert_eq!(row(m, NoiseMode::Off), (vec![0x01], vec![0x01]));
    assert_eq!(row(m, NoiseMode::Transparency), (vec![0x04], vec![0x04]));
    assert_eq!(row(m, level(AncLevel::High)), (vec![0x10], vec![0x10]));
    assert_eq!(row(m, level(AncLevel::Mid)), (vec![0x20], vec![0x20]));
    assert_eq!(row(m, level(AncLevel::Low)), (vec![0x40], vec![0x40]));
    assert_eq!(row(m, level(AncLevel::Auto)), (vec![0x80], vec![0x80]));
    assert!(m.noise_of(NoiseMode::Adaptive).is_none());
    assert_eq!(m.mode_of_event(&[0x01]), Some(NoiseMode::Off));
    assert_eq!(m.mode_of_event(&[0x04]), Some(NoiseMode::Transparency));
    assert_eq!(m.mode_of_event(&[0x10]), Some(level(AncLevel::High)));
    assert_eq!(m.mode_of_event(&[0x20]), Some(level(AncLevel::Mid)));
    assert_eq!(m.mode_of_event(&[0x40]), Some(level(AncLevel::Low)));
    assert_eq!(m.mode_of_event(&[0x80]), Some(level(AncLevel::Auto)));
    // The Buds 4's report bytes, and a byte that is no mode, are not read as one.
    assert_eq!(m.mode_of_event(&[0x08]), None);
    assert_eq!(m.mode_of_event(&[0x00, 0x01]), None);
    assert_eq!(m.mode_of_event(&[0x02]), None);
}

// The Enco Air3 Pro, Air5 Pro, Free3 and X4 keep the Buds 4 style bytes: no owner report says
// otherwise (PN-OPPO-61, PN-OPPO-63, PN-OPPO-69, PN-OPPO-70).
#[test]
fn the_other_buds_4_style_rows_keep_the_buds_4_report_bytes() {
    for id in [AIR3_PRO, AIR5_PRO, FREE3, X4] {
        assert_buds4_style_tree(model(id));
    }
}

// derived-private: PN-OPPO-63 (`statusQuery` "05 04 0B 11 18 06 1B 1D 27 28 37"; `gameSoundFx`;
// `eqPresets` 26/0, 28/2, 29/1, none of ours), PN-OPPO-95.
#[test]
fn air5_pro_row() {
    let m = model(AIR5_PRO);
    assert_buds4_style_tree(m);
    // derived-upstream: the maker's names and numbers in Omega-Destroyer/PairFree 629c134,
    // `data/oneplus/devices.json` L12905-L12935.
    assert_eq!(
        m.eq_presets,
        &[
            (OppoEqPreset::UltimateSound, 0),
            (OppoEqPreset::Vocal, 2),
            (OppoEqPreset::ThunderingBass, 1)
        ]
    );
    assert_eq!(ids(m), vec![0x04, 0x11, 0x18, 0x1b, 0x1d]);
}

// derived-private: PN-OPPO-64 (`statusQuery` "05 06"; no `ancModes`, no `eqPresets`). Game mode
// `06` is left out: on this product id the game-mode push has the state in byte 3 (PN-OPPO-102),
// and this app's push decoder reads byte 1, so a push would be shown as a wrong value.
#[test]
fn buds_row() {
    let m = model(BUDS);
    assert_eq!(m.noise, []);
    assert_eq!(m.eq_presets, []);
    assert_eq!(ids(m), Vec::<u8>::new());
}

// derived-private: PN-OPPO-65 (`statusQuery` "05 06"; `eqKind` 2, `eqPresets` 1/0, 2/1, 3/2),
// PN-OPPO-95.
#[test]
fn buds2_row() {
    let m = model(BUDS2);
    assert_eq!(m.noise, []);
    // derived-upstream: the maker's names and numbers in Omega-Destroyer/PairFree 629c134,
    // `data/oneplus/devices.json` L4847-L4864.
    assert_eq!(
        m.eq_presets,
        &[
            (OppoEqPreset::Balanced, 0),
            (OppoEqPreset::BassBoost, 1),
            (OppoEqPreset::Vocal, 2)
        ]
    );
    assert_eq!(ids(m), vec![0x06]);
}

// derived-private: PN-OPPO-66 (`statusQuery` "05 06"; `eqPresets` 11/0, 12/2, 13/1), PN-OPPO-95.
#[test]
fn buds2_pro_row() {
    let m = model(BUDS2_PRO);
    assert_eq!(m.noise, []);
    // derived-upstream: the maker's names and numbers in Omega-Destroyer/PairFree 629c134,
    // `data/oneplus/devices.json` L9592-L9609.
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

// derived-private: PN-OPPO-67 (`statusQuery` "05 11 06", `1B` hidden on purpose, PN-OPPO-99;
// `gameSoundFx`, so `06` is left out; `eqPresets` 22/0, 31/2, 32/1: 32 is Clear Vocals,
// PN-OPPO-95).
#[test]
fn buds3_pro_row() {
    let m = model(BUDS3_PRO);
    assert_eq!(m.noise, []);
    // derived-upstream: the maker's names and numbers in Omega-Destroyer/PairFree 629c134,
    // `data/oneplus/devices.json` L11362-L11388.
    assert_eq!(
        m.eq_presets,
        &[
            (OppoEqPreset::Balanced, 0),
            (OppoEqPreset::BassBoost, 2),
            (OppoEqPreset::Vocal, 1)
        ]
    );
    assert_eq!(ids(m), vec![0x11]);
    assert!(!m.has(Feature::SpatialAudio));
}

// derived-private: PN-OPPO-68 (`statusQuery` "05 04 0B 0C 11 06"; `eqKind` 1, `eqPresets` 1/0,
// 2/1, 3/2, 4/3: only 3 is Clear Vocals, PN-OPPO-95).
#[test]
fn free2_row() {
    let m = model(FREE2);
    assert_flat_tree_without_voice(m);
    // derived-upstream: the maker's names and numbers in Omega-Destroyer/PairFree 629c134,
    // `data/oneplus/devices.json` L1622-L1643.
    assert_eq!(
        m.eq_presets,
        &[
            (OppoEqPreset::Classic, 0),
            (OppoEqPreset::DynamicBass, 1),
            (OppoEqPreset::Vocal, 2),
            (OppoEqPreset::Clear, 3)
        ]
    );
    assert_eq!(ids(m), vec![0x04, 0x11, 0x06]);
}

// derived-private: PN-OPPO-69 (`statusQuery` "05 04 0B 0C 11 18 06 1B"; no `gameSoundFx`;
// `eqKind` 2, `eqPresets` 1/0, 2/1, 20/2, none of ours), PN-OPPO-95.
#[test]
fn free3_row() {
    let m = model(FREE3);
    assert_buds4_style_tree(m);
    // derived-upstream: the maker's names and numbers in Omega-Destroyer/PairFree 629c134,
    // `data/oneplus/devices.json` L6709-L6726.
    assert_eq!(
        m.eq_presets,
        &[
            (OppoEqPreset::Balanced, 0),
            (OppoEqPreset::BassBoost, 1),
            (OppoEqPreset::NaturalInspiration, 2)
        ]
    );
    assert_eq!(ids(m), vec![0x04, 0x11, 0x18, 0x06, 0x1b]);
}

// derived-private: PN-OPPO-70 (`statusQuery` as the Buds Pro 4; `gameSoundFx`; Adaptive (10)
// slot 11 with children of modes 11 to 13, left out, PN-OPPO-97; `eqPresets` 42/0, 43/7, 28/2,
// 46/1, 29/3, none of ours, PN-OPPO-95).
#[test]
fn x4_row() {
    let m = model(X4);
    assert_buds4_style_tree(m);
    // derived-upstream: the maker's names and numbers in Omega-Destroyer/PairFree 629c134,
    // `data/oneplus/devices.json` L14330-L14368.
    assert_eq!(
        m.eq_presets,
        &[
            (OppoEqPreset::DynaudioOriginal, 0),
            (OppoEqPreset::DynaudioHighRes, 7),
            (OppoEqPreset::Vocal, 2),
            (OppoEqPreset::CrispHighs, 1),
            (OppoEqPreset::ThunderingBass, 3)
        ]
    );
    assert_eq!(ids(m), vec![0x04, 0x11, 0x18, 0x1b, 0x1d]);
}

// derived-private: PN-OPPO-71: a flat level tree, Off (1) slot 0, Transparency (2) slot 1, Light
// (3) slot 2, Deep (4) slot 3 (PN-OPPO-97); `statusQuery` "05 04 0B 18"; `eqKind` 1, `eqPresets`
// 5/0, 6/1, 7/2, none of ours (PN-OPPO-95).
#[test]
fn x_row() {
    let m = model(X);
    assert_eq!(m.noise.len(), 4);
    assert_eq!(row(m, NoiseMode::Off), (vec![0x01], vec![0x01]));
    assert_eq!(row(m, NoiseMode::Transparency), (vec![0x02], vec![0x02]));
    assert_eq!(row(m, level(AncLevel::Low)), (vec![0x04], vec![0x04]));
    assert_eq!(row(m, level(AncLevel::High)), (vec![0x08], vec![0x08]));
    // derived-upstream: the maker's names and numbers in Omega-Destroyer/PairFree 629c134,
    // `data/oneplus/devices.json` L900-L917.
    assert_eq!(
        m.eq_presets,
        &[
            (OppoEqPreset::Default, 0),
            (OppoEqPreset::DynaudioSimpleClear, 1),
            (OppoEqPreset::DynaudioWarmSoft, 2)
        ]
    );
    assert_eq!(ids(m), vec![0x04, 0x18]);
}

// The rows that have an equalizer whose presets this app does not name. PN-OPPO-187 (Enco X2), PN-OPPO-210
// (X3s), PN-OPPO-211 (Free4（丹拿版）), PN-OPPO-214 (Air5s（星光版）), PN-OPPO-216 (Buds3s): each lists presets, none
// of ours (PN-OPPO-95; the firmware-gated ones left out, PN-OPPO-152). The realme Buds Air 3 and Air 3
// Neo: "Balanced", "Bass Boost+" and "Bright" (derived-upstream: Omega-Destroyer/PairFree 629c134,
// `data/oneplus/realme.json` L10861-L10878 and L11154-L11171). The Enco Buds entry has none
// (PN-OPPO-64, PN-OPPO-96).
#[test]
fn seven_rows_have_an_equalizer_whose_presets_are_not_ported() {
    let unported: Vec<&str> = super::super::all_models()
        .filter(|m| m.eq_not_ported())
        .map(|m| m.name)
        .collect();
    assert_eq!(
        unported,
        [
            "Buds Air 3 Neo",
            "Enco X2",
            "Enco X3s",
            "Enco Free4 Dynaudio",
            "Enco Air5s（星光版）",
            "Enco Buds3s",
            "Buds Air 3"
        ]
    );
    for m in super::super::all_models().filter(|m| m.eq_not_ported()) {
        assert_eq!(m.eq_presets, [], "{}", m.name);
    }
}
