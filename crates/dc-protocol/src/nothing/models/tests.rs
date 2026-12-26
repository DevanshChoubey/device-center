//! Tests for the Nothing model table.

use super::upstream_rows::UPSTREAM;
use super::*;
use crate::nothing::guard::RESTS_ON;
use crate::nothing::message::kind;

fn sorted<T: Copy>(pairs: &[(u8, T)]) -> Vec<(u8, T)> {
    let mut v = pairs.to_vec();
    v.sort_by_key(|(b, _)| *b);
    v
}

fn model(id: u16) -> &'static NothingModel {
    model_by_id(id).expect("model in table")
}

#[test]
fn every_model_matches_upstream_caps() {
    for (row, m) in UPSTREAM.iter().zip(NOTHING_MODELS.iter()) {
        let at = row.file;
        assert_eq!(m.id, row.id, "{at}: id");
        assert_eq!(m.name, row.name, "{at}: name");
        let layout = if row.single {
            BatteryLayout::Single
        } else {
            BatteryLayout::Buds
        };
        assert_eq!(m.battery, layout, "{at}: battery");
        // The CMF Buds 2a, the first CMF Buds and the Neo are the noise tables we do not follow: see their own tests.
        if ![0xB185, 0xB168, 0xB193].contains(&m.id) {
            assert_eq!(sorted(m.noise.0), row.noise, "{at}: noise bytes");
        }
        let c = m.caps;
        // The CMF Headphone Pro is the one row we do not follow: see its own test.
        if m.id != 0xB175 {
            assert_eq!(sorted(m.eq.0), row.eq, "{at}: eq bytes");
            assert_eq!(
                c.eq_listening_mode_type, row.lmt,
                "{at}: eqListeningModeType"
            );
        }
        // Where we have a feature the file lacks, `guard::RESTS_ON` says what that rests on.
        let ours = |id| RESTS_ON.iter().any(|r| r.model == m.id && r.id == id);
        let bass = if ours(kind::BASS_SET) {
            Some(5)
        } else {
            row.bass
        };
        assert_eq!(c.enhanced_bass, bass, "{at}: bassEnhanceLevel");
        assert_eq!(c.personalized_anc, row.personalized, "{at}: personalizeAnc");
        assert_eq!(
            c.in_ear_detection,
            row.in_ear || ours(kind::IN_EAR_SET),
            "{at}: inEarDetection"
        );
        assert_eq!(c.low_latency, row.latency, "{at}: lowLatencyMode");
        assert_eq!(c.spatial_audio, row.spatial, "{at}: spatialAudioSwitch");
        assert_eq!(
            c.dual_connection,
            row.dual || ours(kind::DUAL_SET),
            "{at}: dualConnection"
        );
        assert_eq!(
            c.dual_connection_reboot, row.reboot,
            "{at}: dualConnectionReboot"
        );
        assert_eq!(c.no_utc_time_update, row.no_utc, "{at}: noUTCTimeUpdate");
    }
    assert_eq!(UPSTREAM.len(), NOTHING_MODELS.len());
}

// derived-upstream: nothingBuds/deviceConfigs/NothingEar.js, c7d169b (advance, bass 5, levels with
// adaptive, personalizeAnc, inEarDetection, lowLatencyMode, dualConnection without reboot).
#[test]
fn nothing_ear_entry_is_translated() {
    let m = model(0xB171);
    assert_eq!(m.name, "Nothing Ear");
    assert_eq!(m.battery, BatteryLayout::Buds);
    assert_eq!(m.eq.raw(EqPreset::Advanced), Some(0x06));
    assert_eq!(m.caps.enhanced_bass, Some(5));
    assert_eq!(m.noise.raw(NoiseMode::AncAdaptive), Some(0x04));
    assert!(m.caps.personalized_anc && m.caps.in_ear_detection && m.caps.low_latency);
    assert!(m.caps.dual_connection && !m.caps.dual_connection_reboot);
    assert!(!m.caps.spatial_audio && !m.caps.eq_listening_mode_type);
}

// derived-upstream: nothingBuds/deviceConfigs/CMFBudsPro2.js, c7d169b (eqListeningModeType with Dirac
// 0x00, bass, dualConnectionReboot true, spatialAudioSwitch).
#[test]
fn cmf_buds_pro_2_entry_is_translated() {
    let m = model(0xB172);
    assert_eq!(m.name, "CMF Buds Pro 2");
    assert!(m.caps.eq_listening_mode_type);
    assert_eq!(m.eq.raw(EqPreset::Dirac), Some(0x00));
    assert_eq!(m.caps.enhanced_bass, Some(5));
    assert!(m.caps.dual_connection_reboot && m.caps.spatial_audio);
}

// derived-upstream: nothingBuds/deviceConfigs/CMFBuds2Plus.js, CMFBuds2A.js, c7d169b (no Dirac on the
// Plus; Dirac at 0x07 on the 2a).
#[test]
fn dirac_position_follows_the_config() {
    assert_eq!(model(0xB184).eq.raw(EqPreset::Dirac), None);
    assert_eq!(model(0xB184).eq.raw(EqPreset::Rock), Some(0x01));
    assert_eq!(model(0xB185).eq.raw(EqPreset::Dirac), Some(0x07));
    assert_eq!(model(0xB185).eq.mode(0x00), None);
}

// derived-upstream: nothingBuds/nothingBudsConfig.js:26-49 and the config files' modelId and name, c7d169b
// (CMFBudsPro2.js and CMFBudspro2.js; NothingEarA.js and NothingEara.js; NothingHeadphonea.js and
// NothingHeadphoneA.js are the same model under two ids).
#[test]
fn duplicate_ids_share_caps() {
    for (a, b) in [(0xB172, 0xB187), (0xB162, 0xB183), (0xB198, 0xB186)] {
        let (a, b) = (model(a), model(b));
        assert_ne!(a.id, b.id);
        assert_eq!(a.name, b.name);
        assert_eq!(a.battery, b.battery);
        assert_eq!(a.noise, b.noise);
        assert_eq!(a.eq, b.eq);
        assert_eq!(a.caps, b.caps);
    }
}

// derived-upstream: nothingBuds/deviceConfigs/EarStick.js (noiseControl.off byte 0x01) and NothingEar.js
// (levels.high 0x01), c7d169b.
#[test]
fn ear_stick_off_is_0x01() {
    assert_eq!(model(0xB157).noise.mode(0x01), Some(NoiseMode::Off));
    assert_eq!(model(0xB171).noise.mode(0x01), Some(NoiseMode::AncHigh));
    assert_eq!(model(0xB157).noise.raw(NoiseMode::Off), Some(0x01));
    assert_eq!(model(0xB157).noise.raw(NoiseMode::Transparency), None);
}

// derived-upstream: nothingBuds/deviceConfigs/NothingEarOpen.js (no noiseControl), c7d169b.
#[test]
fn ear_open_has_no_noise_control() {
    assert!(model(0xB174).noise.is_empty());
    assert!(!model(0xB171).noise.is_empty());
}

// derived-upstream: nothingBuds/nothingBudsSocket.js:358-377 (id to model), c7d169b.
#[test]
fn model_by_id_table() {
    assert_eq!(model_by_id(0xB171).map(|m| m.name), Some("Nothing Ear"));
    assert_eq!(model_by_id(0xB999), None);
}

// derived-upstream: nothingBuds/nothingBudsSocket.js:335-356 (first model in list order whose
// pattern matches), deviceConfigs/*.js `pattern` (case-sensitive "ends with"), c7d169b. "Nothing Ear
// (3a)": upstream's pattern /^.*Nothing Ear (3a)$/ has an unescaped group, so it matches "Nothing Ear
// 3a" and never "Nothing Ear (3a)"; we match the literal name (plan call 7, a deviation).
#[test]
fn name_fallback_order() {
    let id = |name: &str| model_by_name(name).map(|m| m.id);
    assert_eq!(id("Pocket Nothing Ear (a)"), Some(0xB162));
    assert_eq!(id("CMF Buds Pro 2"), Some(0xB172));
    assert_eq!(id("CMF Buds 2"), Some(0xB179));
    assert_eq!(id("CMF Buds 2 Plus"), Some(0xB184));
    assert_eq!(id("Nothing Ear (3a)"), Some(0xB190));
    assert_eq!(id("Nothing Ear 3a"), None);
    assert_eq!(id("nothing ear (a)"), None);
    assert_eq!(id("Nothing Ear"), Some(0xB171));
    assert_eq!(id("Studio Cans"), None);
}

// Plan call 7: a name-only hint needs a brand word so "Pixel Buds Pro" never hints "Buds Pro".
#[test]
fn hint_needs_brand_word() {
    assert_eq!(hint_by_name("Pixel Buds Pro"), None);
    assert_eq!(hint_by_name("Buds Pro"), None);
    assert_eq!(hint_by_name("Nothing Buds Pro").map(|m| m.id), Some(0xB163));
    assert_eq!(hint_by_name("Ear (2)").map(|m| m.id), Some(0xB155));
    assert_eq!(hint_by_name("CMF Buds 2").map(|m| m.id), Some(0xB179));
}

// derived-upstream: nothingBuds/nothingBudsDevice.js:16-21 (the UUID and `uuids.includes`), c7d169b.
#[test]
fn uuid_detection() {
    assert_eq!(
        Uuid128::parse("aeac4a03-dff5-498f-843a-34487cf133eb"),
        Some(NOTHING_UUID)
    );
    assert!(is_nothing(&[NOTHING_UUID]));
    assert!(is_nothing(&[crate::model::SPP_UUID, NOTHING_UUID]));
    assert!(!is_nothing(&[crate::model::SPP_UUID]));
    assert!(!is_nothing(&[]));
}

// derived-upstream: nothingBuds/nothingBudsConfig.js:26-49, c7d169b (22 ids; 19 distinct names).
#[test]
fn table_has_22_ids_and_19_names() {
    let mut names: Vec<&str> = NOTHING_MODELS.iter().map(|m| m.name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(NOTHING_MODELS.len(), 22);
    assert_eq!(names.len(), 19);
}

// provenance: derived-doc: an owner of a CMF Headphone Pro reports that upstream's equalizer
// commands do nothing and that the listening-mode ones work, with Pop 3, Rock 1, Electronic 2,
// Vocals 4, Classical 5 and Custom 6 and no Dirac (Zyrecx/noctalia-plugins `nothing-ear/PROTOCOL.md`
// L377-384 and L408, commit 3018710, read 2026-12-21).
#[test]
fn headphone_pro_equalizer_follows_its_owner_not_upstream() {
    let m = model(0xB175);
    assert!(m.caps.eq_listening_mode_type);
    assert_eq!(
        sorted(m.eq.0),
        sorted(&[
            (0x01, EqPreset::Rock),
            (0x02, EqPreset::Electronic),
            (0x03, EqPreset::Pop),
            (0x04, EqPreset::EnhanceVocals),
            (0x05, EqPreset::Classical),
            (0x06, EqPreset::Custom),
        ])
    );
}

// provenance: derived-doc: on real CMF Buds 2a the buds' own gesture reports 01 for noise cancelling
// and 04 does not cancel noise (abhinavbahadursingh/cmfBuds2 `CLAUDE.md` L91-92, commit 9772e36,
// firmware 1.0.1.60, read 2026-12-21). A device left on 02, 03 or 04 by another app has no name here.
#[test]
fn buds_2a_noise_control_follows_its_owner_not_upstream() {
    let noise = model(0xB185).noise;
    assert_eq!(noise.raw(NoiseMode::NoiseCancelling), Some(0x01));
    assert_eq!(noise.raw(NoiseMode::Off), Some(0x05));
    assert_eq!(noise.raw(NoiseMode::Transparency), Some(0x07));
    for raw in [0x02, 0x03, 0x04] {
        assert_eq!(noise.mode(raw), None, "{raw:#04x}");
    }
}

// provenance: derived-doc: ear-web `res/js/control.js` L586, L618 (commit 108c854) and
// bestK1ngArthur/swift-nothing-ear `DeviceModel.swift` L174-214 (commit 24f3891), read 2026-12-21.
#[test]
fn newer_models_are_recognised() {
    for (id, name, layout) in [
        (0xB189, "CMF Clip Pro", BatteryLayout::Buds),
        (0xB192, "Nothing Headphone (1) Pro", BatteryLayout::Single),
    ] {
        let m = model_by_id(id).unwrap();
        assert_eq!((m.name, m.battery), (name, layout));
        assert_eq!(hint_by_name(name).map(|m| m.id), Some(id));
        assert!(NOTHING_MODELS.iter().all(|m| m.id != id && m.name != name));
    }
    // The older headphone keeps its own name.
    assert_eq!(
        model_by_name("Nothing Headphone (1)").map(|m| m.id),
        Some(0xB170)
    );
}
