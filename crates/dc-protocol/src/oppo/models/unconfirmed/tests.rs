//! Tests of the unconfirmed rows. Each brand's file types out the source's entries in the source's
//! own terms (`derived-private: PN-OPPO-<n>`, one key per entry); the functions here apply the
//! mapping rules to those values, written out again here, and compare the result with the table.
//! No expected value comes from our own output or from the code that wrote the rows.

use super::super::{
    AncLevel, Feature, NoiseMode, NoiseReport, OppoEqPreset, OppoModel, all_models, model_by_label,
    model_by_product_id,
};
use super::unconfirmed_models;
use dc_core::Brand;

mod dizo;
mod oneplus;
mod oppo;
mod realme;

/// One entry of the source's model list, as the source writes it.
pub(super) struct Entry {
    /// `id`, six hex digits.
    pub id: u32,
    /// `name`, with the brand word.
    pub name: &'static str,
    /// `statusQuery`; empty when the entry has none.
    pub status_query: &'static str,
    /// The flags the mapping reads, by their keys: `windMode`, `voiceBoost`, `gameSoundFx`, `hiRes`,
    /// `oneButton`, `autoAnswer`, `bassEngine`, and `bassBands3` for `bassBands` 3.
    pub flags: &'static [&'static str],
    /// `ancModes` as `mode@slot`, with the variants in brackets: `5@1(7@7,4@4) 1@0(1@3) 2@2`.
    pub anc: &'static str,
    /// `eqKind`; `None` when it is null or missing.
    pub eq_kind: Option<u8>,
    /// `eqPresets` as `mode@slot`, then `eqPresetsByFirmware` and `eqPresetsCompat` marked `+`, with
    /// `>n` for a `minFirmware` of n.
    pub eq: &'static str,
}

/// The product ids whose game-mode push has the state in byte 3 (derived-private: PN-OPPO-102).
const STATE_IN_BYTE_3: [u32; 4] = [0x06_2410, 0x06_2810, 0x06_3010, 0x06_3410];

impl Entry {
    fn has(&self, flag: &str) -> bool {
        self.flags.contains(&flag)
    }

    /// A neckband whose battery shape no source gives: a `05xxxx` id (the family's neckband class;
    /// every confirmed `05xxxx` row is one) or "Wireless" in a realme or DIZO name, without
    /// `oneButton`, the one mark of a neckband's single battery (PN-OPPO-100).
    fn neckband_without_one_button(&self) -> bool {
        let neckband = self.id >> 16 == 0x05
            || ((self.name.starts_with("realme ") || self.name.starts_with("DIZO "))
                && self.name.contains("Wireless"));
        neckband && !self.has("oneButton")
    }

    /// The brand word and the rest of the name (PN-OPPO-48, PN-OPPO-155: `OPPO` and `DIZO` are
    /// written in capitals; the realme rows' brand is `Realme`).
    fn brand_and_name(&self) -> (Brand, &'static str) {
        let (word, rest) = self.name.split_once(' ').unwrap();
        let brand = match word {
            "OnePlus" => Brand::OnePlus,
            "OPPO" => Brand::Oppo,
            "realme" => Brand::Realme,
            "DIZO" => Brand::Dizo,
            other => panic!("brand word {other}"),
        };
        (brand, rest)
    }

    /// The switch ids: `statusQuery`, then `1A`, `09`, `1D` and `08` from the flags (PN-OPPO-143), once each,
    /// only the ids handled; `06` out with game sound (PN-OPPO-18) or the byte-3 push
    /// (PN-OPPO-102), `18` out with `hiRes` (PN-OPPO-101).
    fn switch_ids(&self) -> Vec<u8> {
        let mut asked: Vec<u8> = self
            .status_query
            .split_whitespace()
            .map(|h| u8::from_str_radix(h, 16).unwrap())
            .collect();
        for (flag, id) in [
            ("windMode", 0x1A),
            ("voiceBoost", 0x09),
            ("bassBands3", 0x1D),
            ("autoAnswer", 0x08),
            ("bassEngine", 0x1D),
        ] {
            if self.has(flag) {
                asked.push(id);
            }
        }
        let mut ids = Vec::new();
        for id in asked {
            let handled = [0x04, 0x06, 0x08, 0x09, 0x11, 0x18, 0x1A, 0x1B, 0x1D].contains(&id);
            let game_out =
                id == 0x06 && (self.has("gameSoundFx") || STATE_IN_BYTE_3.contains(&self.id));
            let codec_row = id == 0x18 && self.has("hiRes");
            if handled && !game_out && !codec_row && !ids.contains(&id) {
                ids.push(id);
            }
        }
        ids
    }

    /// The switches the entry lists that the mapping leaves out on purpose, so they read "not supported
    /// yet": game mode `06` in `statusQuery` with game sound (PN-OPPO-18) or the byte-3 push
    /// (PN-OPPO-102), and high-res `18` in `statusQuery` with `hiRes` (PN-OPPO-101).
    fn switches_not_ported(&self) -> Vec<Feature> {
        let asked = |id: &str| self.status_query.split_whitespace().any(|h| h == id);
        let mut out = Vec::new();
        if asked("06") && (self.has("gameSoundFx") || STATE_IN_BYTE_3.contains(&self.id)) {
            out.push(Feature::GameMode);
        }
        if asked("18") && self.has("hiRes") {
            out.push(Feature::HighRes);
        }
        out
    }

    /// The noise rows: (mode, SET bytes, report bytes) (PN-OPPO-12, PN-OPPO-13, PN-OPPO-97).
    fn noise(&self) -> Vec<(NoiseMode, Vec<u8>, Vec<u8>)> {
        let mut out = Vec::new();
        for item in self.anc.split_whitespace() {
            let (head, variants) = match item.split_once('(') {
                Some((head, rest)) => (head, rest.trim_end_matches(')').split(',').collect()),
                None => (item, Vec::new()),
            };
            let (mode, slot) = mode_slot(head);
            let children: Vec<(u8, u8)> = variants.into_iter().map(mode_slot).collect();
            match mode {
                // Off and Transparency: a variant of the same mode is the report bit.
                1 | 2 => {
                    let report = children.iter().find(|(m, _)| *m == mode).map(|(_, s)| *s);
                    out.push((anc_mode(mode), bit(slot), bit(report.unwrap_or(slot))));
                }
                5 if !children.is_empty() => {
                    for (m, s) in children {
                        out.push((anc_mode(m), bit(s), bit(s)));
                    }
                }
                // Transparency with voice has no mode of ours.
                6 => {}
                _ => {
                    assert!(children.is_empty(), "{item}");
                    out.push((anc_mode(mode), bit(slot), bit(slot)));
                }
            }
        }
        out
    }

    /// The presets of ours, by slot, and whether the equalizer is not ported (PN-OPPO-95,
    /// PN-OPPO-142, PN-OPPO-152, PN-OPPO-96).
    fn presets(&self) -> (Vec<(OppoEqPreset, u8)>, bool) {
        if self.eq_kind.is_none() {
            return (Vec::new(), false);
        }
        let kept: Vec<(u8, u8)> = self
            .eq
            .split_whitespace()
            .filter(|t| !t.contains('>'))
            .map(|t| mode_slot(t.trim_start_matches('+')))
            .collect();
        let mut ours: Vec<(OppoEqPreset, u8)> = kept
            .iter()
            .filter_map(|(mode, slot)| preset(*mode).map(|p| (p, *slot)))
            .collect();
        ours.sort_by_key(|(_, slot)| *slot);
        let not_ported = !kept.is_empty() && ours.is_empty();
        (ours, not_ported)
    }
}

fn mode_slot(text: &str) -> (u8, u8) {
    let (mode, slot) = text.split_once('@').unwrap();
    (mode.parse().unwrap(), slot.parse().unwrap())
}

/// A slot as one bit in `slot / 8 + 1` bytes, low byte first (PN-OPPO-12).
fn bit(slot: u8) -> Vec<u8> {
    let mut bytes = vec![0; usize::from(slot / 8) + 1];
    bytes[usize::from(slot / 8)] = 1 << (slot % 8);
    bytes
}

/// ANC mode ids (PN-OPPO-97): 1 Off, 2 Transparency, 5 noise reduction, 3 Light (our Low), 8 Medium,
/// 4 Deep (our High), 7 Smart (our Auto), 10 Adaptive.
fn anc_mode(mode: u8) -> NoiseMode {
    let level = |l| NoiseMode::NoiseCancelling { level: Some(l) };
    match mode {
        1 => NoiseMode::Off,
        2 => NoiseMode::Transparency,
        5 => NoiseMode::NoiseCancelling { level: None },
        3 => level(AncLevel::Low),
        8 => level(AncLevel::Mid),
        4 => level(AncLevel::High),
        7 => level(AncLevel::Auto),
        10 => NoiseMode::Adaptive,
        other => panic!("ANC mode {other}"),
    }
}

/// Preset names (PN-OPPO-95, PN-OPPO-142).
fn preset(mode: u8) -> Option<OppoEqPreset> {
    match mode {
        11 | 17 | 101 => Some(OppoEqPreset::Balanced),
        3 | 14 | 32 | 103 => Some(OppoEqPreset::Vocal),
        12 => Some(OppoEqPreset::Bass),
        102 => Some(OppoEqPreset::DeepBass),
        104 => Some(OppoEqPreset::ClearBass),
        _ => None,
    }
}

fn ids(m: &OppoModel) -> Vec<u8> {
    m.features.iter().map(|f| f.id()).collect()
}

/// The presets of the row of `e`, and whether it has an equalizer that is not ported: the entry's, but for the rows
/// whose names are from public sources.
fn presets_of(m: &OppoModel, e: &Entry) -> (Vec<(OppoEqPreset, u8)>, bool) {
    match m.product_id {
        // observed, second hand: these two were read back on real pairs, and their names are the maker's
        // (`guard::PRESETS_READ_BACK`), where the notes have no name of ours.
        0x06_0C14 => (
            vec![
                (OppoEqPreset::Balanced, 0),
                (OppoEqPreset::Bass, 1),
                (OppoEqPreset::Vocal, 2),
                (OppoEqPreset::Bold, 3),
            ],
            false,
        ),
        0x06_7410 => (
            vec![
                (OppoEqPreset::UltimateSound, 0),
                (OppoEqPreset::HdClarity, 1),
                (OppoEqPreset::Vocal, 2),
                (OppoEqPreset::ThunderingBass, 3),
                (OppoEqPreset::Dynaudio, 7),
            ],
            false,
        ),
        // Two public sources each (`guard::TWO_SOURCES`); the names are the maker's, typed out from
        // Omega-Destroyer/PairFree 629c134 `data/oneplus/devices.json` L10142-L10168, L13166-L13196 and
        // L13647-L13668.
        0x06_8C10 => (
            vec![
                (OppoEqPreset::UltimateSound, 0),
                (OppoEqPreset::Vocal, 1),
                (OppoEqPreset::ThunderingBass, 2),
            ],
            false,
        ),
        0x06_C810 => (
            vec![
                (OppoEqPreset::UltimateSound, 0),
                (OppoEqPreset::ThunderingBass, 1),
                (OppoEqPreset::Vocal, 2),
            ],
            false,
        ),
        0x06_E010 => (
            vec![
                (OppoEqPreset::UltimateSound, 0),
                (OppoEqPreset::Vocal, 2),
                (OppoEqPreset::Vibrant, 3),
                (OppoEqPreset::Dynaudio, 4),
            ],
            false,
        ),
        // The Open Buds and Enco Clip also read Bass 3, of the entry's list by version.
        id @ (0x06_5C14 | 0x06_B810) => {
            let mut all = makers(id);
            all.push((OppoEqPreset::Bass, 3));
            (all, false)
        }
        // The maker's own list (`guard::official`), typed out in its tests, where the notes lack names. It
        // must have what the notes have.
        id if !makers(id).is_empty() => {
            let (ours, _) = e.presets();
            assert!(ours.iter().all(|p| makers(id).contains(p)), "{}", m.name);
            (makers(id), false)
        }
        _ => e.presets(),
    }
}

fn makers(id: u32) -> Vec<(OppoEqPreset, u8)> {
    let listed = crate::oppo::guard::makers_presets(id).iter();
    listed.map(|(id, preset)| (*preset, *id)).collect()
}

/// The row of one entry matches the entry, field by field.
fn check_row(m: &OppoModel, e: &Entry) {
    let (brand, name) = e.brand_and_name();
    assert_eq!((m.product_id, m.brand, m.name), (e.id, brand, name));
    assert_eq!(m.left_right_case, !e.has("oneButton"), "{name}");
    assert_eq!(
        m.parts_from_reply(),
        e.neckband_without_one_button(),
        "{name}"
    );
    assert_eq!(ids(m), e.switch_ids(), "{name}");
    let want = e.noise();
    assert_eq!(m.noise.len(), want.len(), "{name}");
    for (mode, set, event) in want {
        let n = m
            .noise_of(mode)
            .unwrap_or_else(|| panic!("{name} {mode:?}"));
        // observed, second hand: on a real Enco X3 the mode's own bit gave another transparency, and the bit of its report child this one
        // (JonathanChan-geek/EncoX3-Mac docs/evidence/anc-first-cycle.md:14 and 2026-09-23-anc-verified.md:10, 1aec5e6)
        let set = if m.product_id == 0x06_7410 && mode == NoiseMode::Transparency {
            assert_eq!(set, [0x04]);
            vec![0x00, 0x01]
        } else {
            set
        };
        assert_eq!((n.set.to_vec(), n.event.to_vec()), (set, event), "{name}");
    }
    let (presets, not_ported) = presets_of(m, e);
    let mut got = m.eq_presets.to_vec();
    got.sort_by_key(|(_, slot)| *slot);
    assert_eq!(got, presets.clone(), "{name}");
    assert_eq!(m.eq_not_ported(), not_ported, "{name}");
    assert_eq!(m.noise_report, NoiseReport::Value, "{name}");
    // A setting the entry lists and the mapping leaves out reads "not supported yet", never "not on"
    // the model: the switches above.
    let switches_out = e.switches_not_ported();
    // The bass: one level with `bassEngine`, three with `bassBands` 3 (PN-OPPO-244), as the makers' lists have it.
    let bass = match (e.has("bassEngine"), e.has("bassBands3")) {
        (true, _) => Some(super::super::Bass::Level),
        (false, true) => Some(super::super::Bass::Tones),
        (false, false) => None,
    };
    assert_eq!(m.bass(), bass, "{name}");
    for f in Feature::ALL {
        assert_eq!(
            m.switch_not_ported(f),
            switches_out.contains(&f),
            "{name} {f:?}"
        );
        assert!(!(m.switch_not_ported(f) && m.has(f)), "{name} {f:?}");
    }
    assert!(m.is_unconfirmed(), "{name}");
    // Nothing to read but the battery: no switch, noise or preset the source gives maps to ours.
    let nothing =
        e.switch_ids().is_empty() && e.noise().is_empty() && presets.is_empty() && !not_ported;
    assert_eq!(m.has_no_data(), nothing, "{name}");
    // No entry here has `seqless` (PN-OPPO-144).
    assert!(!m.replies_with_own_seq(), "{name}");
}

/// The table is the source's entries in order, one row per model (rows are compared by value: a
/// `const` table is a new copy at each use): an entry whose brand and name an
/// earlier one has is that model's second id, with the same data (PN-OPPO-146).
pub(super) fn check_table(table: &[OppoModel], source: &[Entry]) {
    let mut rows = table.iter();
    let mut seen: Vec<&Entry> = Vec::new();
    for e in source {
        let row = model_by_product_id(e.id).unwrap_or_else(|| panic!("{:#08x}", e.id));
        if let Some(first) = seen.iter().find(|f| f.name == e.name) {
            assert_eq!(row, model_by_product_id(first.id).unwrap(), "{}", e.name);
            assert_eq!(
                (e.status_query, e.flags, e.anc, e.eq_kind, e.eq),
                (
                    first.status_query,
                    first.flags,
                    first.anc,
                    first.eq_kind,
                    first.eq
                )
            );
            continue;
        }
        let m = rows
            .next()
            .unwrap_or_else(|| panic!("no row for {}", e.name));
        assert_eq!(row, m, "{}", e.name);
        // The Buds Air 3's row is from public data: `the_buds_air_3_row_is_from_public_data`.
        if e.id != 0x06_0812 {
            check_row(m, e);
        }
        // The name finds this row and no other.
        let (brand, name) = e.brand_and_name();
        assert_eq!(model_by_label(brand, name), Some(m), "{name}");
        seen.push(e);
    }
    assert!(rows.next().is_none(), "a row with no entry");
}

// The tier: every unconfirmed row says so, and no other row does (PN-OPPO-151).
#[test]
fn only_the_unconfirmed_rows_are_unconfirmed() {
    let unconfirmed: Vec<u32> = all_models()
        .filter(|m| m.is_unconfirmed())
        .map(|m| m.product_id)
        .collect();
    let rows: Vec<u32> = unconfirmed_models().map(|m| m.product_id).collect();
    assert_eq!(unconfirmed, rows);
    assert!(!model_by_product_id(0x06_5414).unwrap().is_unconfirmed());
    assert!(!model_by_product_id(0x20_0005).unwrap().is_unconfirmed());
}

// The unconfirmed rows whose data in realme Link lists switch 8 (`Omega-Destroyer/PairFree` 629c134,
// `data/oneplus/realme.json` L46, L275, L1252, L5613, L7586, L8085, L8586, L10879). The private notes called it a row the
// buds never report (PN-OPPO-145); a real Buds Air 5 does (rorcoder999/budtune 3c1c12f, `docs/protocol.md` section 2.3).
// The Buds Wireless 2S has it too, and nothing else is known of that model: it stays a row that reads the battery.
#[test]
fn auto_answer_is_on_the_rows_the_makers_data_names() {
    let mut found: Vec<u32> = unconfirmed_models()
        .filter(|m| m.has(Feature::AutoAnswer))
        .map(|m| m.product_id)
        .collect();
    found.sort_unstable();
    let named = [
        0x05_0C12, 0x05_1812, 0x05_1C52, 0x05_2052, 0x06_0812, 0x06_3812, 0x06_7452, 0x06_7852,
    ];
    assert_eq!(found, named);
}

// derived-private: PN-OPPO-151: the notes' page lists 14 `OnePlus`, 44 OPPO and 26 realme models as
// not confirmed (DIZO under realme); the model list also has the Enco Air 3i, which neither list
// names. Less the realme Brick and Pocket speakers (PN-OPPO-153): 14 + 45 + 21 + 3 = 83 rows, for
// 85 ids (the `OnePlus` Buds and Buds Z have two, PN-OPPO-146). The ten neckbands without a battery
// shape are rows again: their parts come from the reply (below).
#[test]
fn every_unconfirmed_model_has_one_row() {
    let per_brand = |b| unconfirmed_models().filter(|m| m.brand == b).count();
    assert_eq!(per_brand(Brand::OnePlus), 14);
    assert_eq!(per_brand(Brand::Oppo), 45);
    assert_eq!(per_brand(Brand::Realme), 21);
    assert_eq!(per_brand(Brand::Dizo), 3);
    assert_eq!(unconfirmed_models().count(), 83);
    let second = [0x06_8414, 0x06_8814];
    for id in second {
        assert!(model_by_product_id(id).is_some_and(|m| m.product_id != id));
    }
}

// derived-private: the neckbands whose battery shape no source gives (PN-OPPO-156, PN-OPPO-172 to
// PN-OPPO-175, PN-OPPO-217, PN-OPPO-234 to PN-OPPO-236, PN-OPPO-238). The facts source marks a
// neckband's one battery only with `oneButton` (PN-OPPO-100), which these lack. They were left out
// while the battery parts came from the row, as no part list could be honest; now the parts come
// from what the battery reply carries (PN-OPPO-241), so each has its row again and draws only the
// parts its reply names.
#[test]
fn the_neckbands_without_a_battery_shape_take_their_parts_from_the_reply() {
    let neckbands = [
        0x05_0414, // OnePlus Bullets Wireless Z2
        0x05_0010, // OPPO Enco Quiet
        0x05_0410, // OPPO Enco M31
        0x05_0810, // OPPO Enco M32
        0x05_0C10, // OPPO Enco M33
        0x05_0412, // realme Buds Wireless 2S
        0xC1_E2B1, // realme Buds Wireless 2
        0xC7_0A6D, // realme Buds Wireless 2 Neo
        0xE3_009F, // realme Buds Wireless Pro
        0xC7_0A6E, // DIZO Wireless
    ];
    for id in neckbands {
        let m = model_by_product_id(id).unwrap_or_else(|| panic!("{id:#08x}"));
        assert!(m.is_unconfirmed() && m.parts_from_reply(), "{id:#08x}");
    }
    let from_reply: Vec<u32> = unconfirmed_models()
        .filter(|m| m.parts_from_reply())
        .map(|m| m.product_id)
        .collect();
    assert_eq!(from_reply.len(), neckbands.len());
}

// The rows with no data: nineteen whose entries carry none (eight of them neckbands), seven whose
// data maps to nothing of ours (the Enco M31's `statusQuery` is `05` alone, PN-OPPO-173).
#[test]
fn twenty_six_rows_have_no_data() {
    let mut names: Vec<_> = unconfirmed_models()
        .filter(|m| m.has_no_data())
        .map(|m| m.name)
        .collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "Buds",
            "Buds Air",
            "Buds Air 2",
            "Buds Air 2 Neo",
            "Buds Air Neo",
            "Buds Q2",
            "Buds Q2s",
            "Buds Wireless 2",
            "Buds Wireless 2 Neo",
            "Buds Wireless 2S",
            "Buds Wireless Pro",
            "Buds Z",
            "Bullets Wireless Z2",
            "Enco Air",
            "Enco Air Lite",
            "Enco Free",
            "Enco M31",
            "Enco M32",
            "Enco Quiet",
            "Enco W11",
            "Enco W31",
            "Enco W31 Lite",
            "GoPods",
            "GoPods D",
            "O-Free",
            "Wireless",
        ]
    );
    assert!(
        all_models()
            .filter(|m| !m.is_unconfirmed())
            .all(|m| !m.has_no_data())
    );
}

// derived-upstream: Omega-Destroyer/PairFree 629c134, `data/oneplus/realme.json` L10825-L10889, the
// maker's data for the Buds Air 3, whose entry in the notes is empty (PN-OPPO-222): noise strong 3, light
// 2, off 0, transparency 1; presets this app does not name; switches 4, 8, 11, 17 and 26, and game mode.
// Auto answer (8) is not reported by such earbuds (PN-OPPO-145), so it is "not supported yet".
#[test]
fn the_buds_air_3_row_is_from_public_data() {
    let m = model_by_product_id(0x06_0812).unwrap();
    assert!(m.is_unconfirmed() && m.eq_not_ported() && !m.has_no_data());
    let level = |l| NoiseMode::NoiseCancelling { level: Some(l) };
    assert_eq!(m.noise.len(), 4);
    for (mode, bit) in [
        (NoiseMode::Off, 0x01),
        (NoiseMode::Transparency, 0x02),
        (level(AncLevel::Low), 0x04),
        (level(AncLevel::High), 0x08),
    ] {
        assert_eq!(m.noise_of(mode).unwrap().set, [bit]);
        assert_eq!(m.mode_of_event(&[bit]), Some(mode));
    }
    let ids: Vec<u8> = m.features.iter().map(|f| f.id()).collect();
    assert_eq!(ids, [4, 17, 6, 26, 8]);
    assert!(m.has(Feature::HearingProfile) && !m.switch_not_ported(Feature::AutoAnswer));
}
