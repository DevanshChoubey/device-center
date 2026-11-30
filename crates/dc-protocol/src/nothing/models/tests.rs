//! Tests for the Nothing model table.

use super::*;

/// One upstream config file, flattened. Every row below was written by a script that imported
/// `deviceConfigs/<file>` at BudsLink c7d169b and printed its fields (an independent reading of
/// the files, not our table).
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag per upstream capability, as the config files list them"
)]
struct Row {
    file: &'static str,
    id: u16,
    name: &'static str,
    single: bool,
    noise: &'static [(u8, NoiseMode)],
    eq: &'static [(u8, EqPreset)],
    lmt: bool,
    bass: Option<u8>,
    personalized: bool,
    in_ear: bool,
    latency: bool,
    spatial: bool,
    dual: bool,
    reboot: bool,
    no_utc: bool,
}

// derived-upstream: nothingBuds/deviceConfigs/*.js (file named per row), c7d169b, rows printed by an
// independent script from the config modules, in nothingBudsConfig.js:26-49 order.
const UPSTREAM: [Row; 22] = [
    Row {
        file: "CMFBuds2Plus.js",
        id: 0xB184,
        name: "CMF Buds 2 Plus",
        single: false,
        noise: &[
            (0x01, NoiseMode::AncHigh),
            (0x02, NoiseMode::AncMid),
            (0x03, NoiseMode::AncLow),
            (0x04, NoiseMode::AncAdaptive),
            (0x05, NoiseMode::Off),
            (0x07, NoiseMode::Transparency),
        ],
        eq: &[
            (0x01, EqPreset::Rock),
            (0x02, EqPreset::Electronic),
            (0x03, EqPreset::Pop),
            (0x04, EqPreset::EnhanceVocals),
            (0x05, EqPreset::Classical),
            (0x06, EqPreset::Custom),
        ],
        lmt: true,
        bass: Some(5),
        personalized: false,
        in_ear: true,
        latency: true,
        spatial: true,
        dual: true,
        reboot: false,
        no_utc: false,
    },
    Row {
        file: "CMFBudsPro2.js",
        id: 0xB172,
        name: "CMF Buds Pro 2",
        single: false,
        noise: &[
            (0x01, NoiseMode::AncHigh),
            (0x02, NoiseMode::AncMid),
            (0x03, NoiseMode::AncLow),
            (0x04, NoiseMode::AncAdaptive),
            (0x05, NoiseMode::Off),
            (0x07, NoiseMode::Transparency),
        ],
        eq: &[
            (0x00, EqPreset::Dirac),
            (0x01, EqPreset::Rock),
            (0x02, EqPreset::Electronic),
            (0x03, EqPreset::Pop),
            (0x04, EqPreset::EnhanceVocals),
            (0x05, EqPreset::Classical),
            (0x06, EqPreset::Custom),
        ],
        lmt: true,
        bass: Some(5),
        personalized: false,
        in_ear: true,
        latency: true,
        spatial: true,
        dual: true,
        reboot: true,
        no_utc: false,
    },
    Row {
        file: "CMFBudspro2.js",
        id: 0xB187,
        name: "CMF Buds Pro 2",
        single: false,
        noise: &[
            (0x01, NoiseMode::AncHigh),
            (0x02, NoiseMode::AncMid),
            (0x03, NoiseMode::AncLow),
            (0x04, NoiseMode::AncAdaptive),
            (0x05, NoiseMode::Off),
            (0x07, NoiseMode::Transparency),
        ],
        eq: &[
            (0x00, EqPreset::Dirac),
            (0x01, EqPreset::Rock),
            (0x02, EqPreset::Electronic),
            (0x03, EqPreset::Pop),
            (0x04, EqPreset::EnhanceVocals),
            (0x05, EqPreset::Classical),
            (0x06, EqPreset::Custom),
        ],
        lmt: true,
        bass: Some(5),
        personalized: false,
        in_ear: true,
        latency: true,
        spatial: true,
        dual: true,
        reboot: true,
        no_utc: false,
    },
    Row {
        file: "CMFBuds2A.js",
        id: 0xB185,
        name: "CMF Buds 2a",
        single: false,
        noise: &[
            (0x04, NoiseMode::NoiseCancelling),
            (0x05, NoiseMode::Off),
            (0x07, NoiseMode::Transparency),
        ],
        eq: &[
            (0x01, EqPreset::Rock),
            (0x02, EqPreset::Electronic),
            (0x03, EqPreset::Pop),
            (0x04, EqPreset::EnhanceVocals),
            (0x05, EqPreset::Classical),
            (0x06, EqPreset::Custom),
            (0x07, EqPreset::Dirac),
        ],
        lmt: true,
        bass: Some(5),
        personalized: false,
        in_ear: false,
        latency: true,
        spatial: false,
        dual: true,
        reboot: false,
        no_utc: false,
    },
    Row {
        file: "CMFBuds2.js",
        id: 0xB179,
        name: "CMF Buds 2",
        single: false,
        noise: &[
            (0x01, NoiseMode::AncHigh),
            (0x02, NoiseMode::AncMid),
            (0x03, NoiseMode::AncLow),
            (0x04, NoiseMode::AncAdaptive),
            (0x05, NoiseMode::Off),
            (0x07, NoiseMode::Transparency),
        ],
        eq: &[
            (0x00, EqPreset::Dirac),
            (0x01, EqPreset::Rock),
            (0x02, EqPreset::Electronic),
            (0x03, EqPreset::Pop),
            (0x04, EqPreset::EnhanceVocals),
            (0x05, EqPreset::Classical),
            (0x06, EqPreset::Custom),
        ],
        lmt: true,
        bass: Some(5),
        personalized: false,
        in_ear: false,
        latency: true,
        spatial: true,
        dual: true,
        reboot: false,
        no_utc: false,
    },
    Row {
        file: "BudsPro.js",
        id: 0xB163,
        name: "Buds Pro",
        single: false,
        noise: &[
            (0x01, NoiseMode::AncHigh),
            (0x02, NoiseMode::AncMid),
            (0x03, NoiseMode::AncLow),
            (0x05, NoiseMode::Off),
            (0x07, NoiseMode::Transparency),
        ],
        eq: &[
            (0x00, EqPreset::Balanced),
            (0x01, EqPreset::Voice),
            (0x02, EqPreset::MoreTreble),
            (0x03, EqPreset::MoreBass),
            (0x05, EqPreset::Custom),
        ],
        lmt: false,
        bass: None,
        personalized: false,
        in_ear: true,
        latency: true,
        spatial: false,
        dual: false,
        reboot: false,
        no_utc: false,
    },
    Row {
        file: "CMFBuds.js",
        id: 0xB168,
        name: "CMF Buds",
        single: false,
        noise: &[
            (0x04, NoiseMode::NoiseCancelling),
            (0x05, NoiseMode::Off),
            (0x07, NoiseMode::Transparency),
        ],
        eq: &[
            (0x00, EqPreset::Dirac),
            (0x01, EqPreset::Rock),
            (0x02, EqPreset::Electronic),
            (0x03, EqPreset::Pop),
            (0x04, EqPreset::EnhanceVocals),
            (0x05, EqPreset::Classical),
            (0x06, EqPreset::Custom),
        ],
        lmt: true,
        bass: Some(5),
        personalized: false,
        in_ear: true,
        latency: true,
        spatial: false,
        dual: true,
        reboot: true,
        no_utc: false,
    },
    Row {
        file: "CMFBudsNeo.js",
        id: 0xB193,
        name: "CMF Buds Neo",
        single: false,
        noise: &[
            (0x04, NoiseMode::NoiseCancelling),
            (0x05, NoiseMode::Off),
            (0x07, NoiseMode::Transparency),
        ],
        eq: &[
            (0x00, EqPreset::Dirac),
            (0x01, EqPreset::Rock),
            (0x02, EqPreset::Electronic),
            (0x03, EqPreset::Pop),
            (0x04, EqPreset::EnhanceVocals),
            (0x05, EqPreset::Classical),
            (0x06, EqPreset::Custom),
        ],
        lmt: true,
        bass: Some(5),
        personalized: false,
        in_ear: false,
        latency: true,
        spatial: true,
        dual: true,
        reboot: false,
        no_utc: false,
    },
    Row {
        file: "CMFHeadphonePro.js",
        id: 0xB175,
        name: "CMF Headphone Pro",
        single: true,
        noise: &[
            (0x01, NoiseMode::AncHigh),
            (0x02, NoiseMode::AncMid),
            (0x03, NoiseMode::AncLow),
            (0x04, NoiseMode::AncAdaptive),
            (0x05, NoiseMode::Off),
            (0x07, NoiseMode::Transparency),
        ],
        eq: &[
            (0x00, EqPreset::Balanced),
            (0x01, EqPreset::Voice),
            (0x02, EqPreset::MoreTreble),
            (0x03, EqPreset::MoreBass),
            (0x05, EqPreset::Custom),
        ],
        lmt: false,
        bass: Some(5),
        personalized: false,
        in_ear: true,
        latency: true,
        spatial: false,
        dual: true,
        reboot: false,
        no_utc: false,
    },
    Row {
        file: "NeckbandPro.js",
        id: 0xB164,
        name: "Neckband Pro",
        single: true,
        noise: &[
            (0x01, NoiseMode::AncHigh),
            (0x02, NoiseMode::AncMid),
            (0x03, NoiseMode::AncLow),
            (0x04, NoiseMode::AncAdaptive),
            (0x05, NoiseMode::Off),
            (0x07, NoiseMode::Transparency),
        ],
        eq: &[
            (0x00, EqPreset::Balanced),
            (0x01, EqPreset::Voice),
            (0x02, EqPreset::MoreTreble),
            (0x03, EqPreset::MoreBass),
            (0x05, EqPreset::Custom),
        ],
        lmt: false,
        bass: Some(5),
        personalized: false,
        in_ear: false,
        latency: true,
        spatial: true,
        dual: true,
        reboot: true,
        no_utc: false,
    },
    Row {
        file: "NothingHeadphone1.js",
        id: 0xB170,
        name: "Nothing Headphone (1)",
        single: true,
        noise: &[
            (0x01, NoiseMode::AncHigh),
            (0x02, NoiseMode::AncMid),
            (0x03, NoiseMode::AncLow),
            (0x04, NoiseMode::AncAdaptive),
            (0x05, NoiseMode::Off),
            (0x07, NoiseMode::Transparency),
        ],
        eq: &[
            (0x00, EqPreset::Balanced),
            (0x01, EqPreset::Voice),
            (0x02, EqPreset::MoreTreble),
            (0x03, EqPreset::MoreBass),
            (0x05, EqPreset::Custom),
            (0x06, EqPreset::Advanced),
        ],
        lmt: false,
        bass: Some(5),
        personalized: false,
        in_ear: true,
        latency: true,
        spatial: false,
        dual: true,
        reboot: false,
        no_utc: false,
    },
    Row {
        file: "NothingEarA.js",
        id: 0xB162,
        name: "Nothing Ear (a)",
        single: false,
        noise: &[
            (0x01, NoiseMode::AncHigh),
            (0x02, NoiseMode::AncMid),
            (0x03, NoiseMode::AncLow),
            (0x04, NoiseMode::AncAdaptive),
            (0x05, NoiseMode::Off),
            (0x07, NoiseMode::Transparency),
        ],
        eq: &[
            (0x00, EqPreset::Balanced),
            (0x01, EqPreset::Voice),
            (0x02, EqPreset::MoreTreble),
            (0x03, EqPreset::MoreBass),
            (0x05, EqPreset::Custom),
        ],
        lmt: false,
        bass: Some(5),
        personalized: false,
        in_ear: true,
        latency: true,
        spatial: false,
        dual: true,
        reboot: false,
        no_utc: false,
    },
    Row {
        file: "NothingEara.js",
        id: 0xB183,
        name: "Nothing Ear (a)",
        single: false,
        noise: &[
            (0x01, NoiseMode::AncHigh),
            (0x02, NoiseMode::AncMid),
            (0x03, NoiseMode::AncLow),
            (0x04, NoiseMode::AncAdaptive),
            (0x05, NoiseMode::Off),
            (0x07, NoiseMode::Transparency),
        ],
        eq: &[
            (0x00, EqPreset::Balanced),
            (0x01, EqPreset::Voice),
            (0x02, EqPreset::MoreTreble),
            (0x03, EqPreset::MoreBass),
            (0x05, EqPreset::Custom),
        ],
        lmt: false,
        bass: Some(5),
        personalized: false,
        in_ear: true,
        latency: true,
        spatial: false,
        dual: true,
        reboot: false,
        no_utc: false,
    },
    Row {
        file: "NothingEarOpen.js",
        id: 0xB174,
        name: "Nothing Ear (open)",
        single: false,
        noise: &[],
        eq: &[
            (0x00, EqPreset::Balanced),
            (0x01, EqPreset::Voice),
            (0x02, EqPreset::MoreTreble),
            (0x03, EqPreset::MoreBass),
            (0x05, EqPreset::Custom),
        ],
        lmt: false,
        bass: None,
        personalized: false,
        in_ear: false,
        latency: true,
        spatial: false,
        dual: false,
        reboot: false,
        no_utc: false,
    },
    Row {
        file: "NothingEar3a.js",
        id: 0xB190,
        name: "Nothing Ear (3a)",
        single: false,
        noise: &[
            (0x01, NoiseMode::AncHigh),
            (0x02, NoiseMode::AncMid),
            (0x03, NoiseMode::AncLow),
            (0x04, NoiseMode::AncAdaptive),
            (0x05, NoiseMode::Off),
            (0x07, NoiseMode::Transparency),
        ],
        eq: &[
            (0x00, EqPreset::Balanced),
            (0x01, EqPreset::Voice),
            (0x02, EqPreset::MoreTreble),
            (0x03, EqPreset::MoreBass),
            (0x05, EqPreset::Custom),
            (0x06, EqPreset::Advanced),
        ],
        lmt: false,
        bass: None,
        personalized: false,
        in_ear: true,
        latency: true,
        spatial: true,
        dual: true,
        reboot: true,
        no_utc: false,
    },
    Row {
        file: "NothingEar3.js",
        id: 0xB173,
        name: "Nothing Ear (3)",
        single: false,
        noise: &[
            (0x01, NoiseMode::AncHigh),
            (0x02, NoiseMode::AncMid),
            (0x03, NoiseMode::AncLow),
            (0x04, NoiseMode::AncAdaptive),
            (0x05, NoiseMode::Off),
            (0x07, NoiseMode::Transparency),
        ],
        eq: &[
            (0x00, EqPreset::Balanced),
            (0x01, EqPreset::Voice),
            (0x02, EqPreset::MoreTreble),
            (0x03, EqPreset::MoreBass),
            (0x05, EqPreset::Custom),
            (0x06, EqPreset::Advanced),
        ],
        lmt: false,
        bass: None,
        personalized: true,
        in_ear: true,
        latency: true,
        spatial: true,
        dual: true,
        reboot: false,
        no_utc: false,
    },
    Row {
        file: "Ear2.js",
        id: 0xB155,
        name: "Ear (2)",
        single: false,
        noise: &[
            (0x01, NoiseMode::AncHigh),
            (0x02, NoiseMode::AncMid),
            (0x03, NoiseMode::AncLow),
            (0x04, NoiseMode::AncAdaptive),
            (0x05, NoiseMode::Off),
            (0x07, NoiseMode::Transparency),
        ],
        eq: &[
            (0x00, EqPreset::Balanced),
            (0x01, EqPreset::Voice),
            (0x02, EqPreset::MoreTreble),
            (0x03, EqPreset::MoreBass),
            (0x05, EqPreset::Custom),
            (0x06, EqPreset::Advanced),
        ],
        lmt: false,
        bass: None,
        personalized: true,
        in_ear: true,
        latency: true,
        spatial: false,
        dual: true,
        reboot: true,
        no_utc: false,
    },
    Row {
        file: "NothingEar1.js",
        id: 0xB181,
        name: "Nothing ear (1)",
        single: false,
        noise: &[
            (0x01, NoiseMode::AncHigh),
            (0x03, NoiseMode::AncLow),
            (0x05, NoiseMode::Off),
            (0x07, NoiseMode::Transparency),
        ],
        eq: &[
            (0x00, EqPreset::Balanced),
            (0x01, EqPreset::Voice),
            (0x02, EqPreset::MoreTreble),
            (0x03, EqPreset::MoreBass),
        ],
        lmt: false,
        bass: None,
        personalized: false,
        in_ear: false,
        latency: true,
        spatial: false,
        dual: false,
        reboot: false,
        no_utc: true,
    },
    Row {
        file: "EarStick.js",
        id: 0xB157,
        name: "Ear (Stick)",
        single: false,
        noise: &[(0x01, NoiseMode::Off), (0x04, NoiseMode::NoiseCancelling)],
        eq: &[
            (0x00, EqPreset::Balanced),
            (0x01, EqPreset::Voice),
            (0x02, EqPreset::MoreTreble),
            (0x03, EqPreset::MoreBass),
            (0x05, EqPreset::Custom),
            (0x06, EqPreset::Advanced),
        ],
        lmt: false,
        bass: None,
        personalized: false,
        in_ear: true,
        latency: true,
        spatial: false,
        dual: false,
        reboot: false,
        no_utc: false,
    },
    Row {
        file: "NothingEar.js",
        id: 0xB171,
        name: "Nothing Ear",
        single: false,
        noise: &[
            (0x01, NoiseMode::AncHigh),
            (0x02, NoiseMode::AncMid),
            (0x03, NoiseMode::AncLow),
            (0x04, NoiseMode::AncAdaptive),
            (0x05, NoiseMode::Off),
            (0x07, NoiseMode::Transparency),
        ],
        eq: &[
            (0x00, EqPreset::Balanced),
            (0x01, EqPreset::Voice),
            (0x02, EqPreset::MoreTreble),
            (0x03, EqPreset::MoreBass),
            (0x05, EqPreset::Custom),
            (0x06, EqPreset::Advanced),
        ],
        lmt: false,
        bass: Some(5),
        personalized: true,
        in_ear: true,
        latency: true,
        spatial: false,
        dual: true,
        reboot: false,
        no_utc: false,
    },
    Row {
        file: "NothingHeadphonea.js",
        id: 0xB198,
        name: "Nothing Headphone (a)",
        single: true,
        noise: &[
            (0x01, NoiseMode::AncHigh),
            (0x02, NoiseMode::AncMid),
            (0x03, NoiseMode::AncLow),
            (0x04, NoiseMode::AncAdaptive),
            (0x05, NoiseMode::Off),
            (0x07, NoiseMode::Transparency),
        ],
        eq: &[
            (0x00, EqPreset::Balanced),
            (0x01, EqPreset::Voice),
            (0x02, EqPreset::MoreTreble),
            (0x03, EqPreset::MoreBass),
            (0x05, EqPreset::Custom),
            (0x06, EqPreset::Advanced),
        ],
        lmt: false,
        bass: Some(3),
        personalized: false,
        in_ear: false,
        latency: true,
        spatial: false,
        dual: true,
        reboot: false,
        no_utc: false,
    },
    Row {
        file: "NothingHeadphoneA.js",
        id: 0xB186,
        name: "Nothing Headphone (a)",
        single: true,
        noise: &[
            (0x01, NoiseMode::AncHigh),
            (0x02, NoiseMode::AncMid),
            (0x03, NoiseMode::AncLow),
            (0x04, NoiseMode::AncAdaptive),
            (0x05, NoiseMode::Off),
            (0x07, NoiseMode::Transparency),
        ],
        eq: &[
            (0x00, EqPreset::Balanced),
            (0x01, EqPreset::Voice),
            (0x02, EqPreset::MoreTreble),
            (0x03, EqPreset::MoreBass),
            (0x05, EqPreset::Custom),
            (0x06, EqPreset::Advanced),
        ],
        lmt: false,
        bass: Some(3),
        personalized: false,
        in_ear: false,
        latency: true,
        spatial: false,
        dual: true,
        reboot: false,
        no_utc: false,
    },
];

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
        assert_eq!(sorted(m.noise.0), row.noise, "{at}: noise bytes");
        assert_eq!(sorted(m.eq.0), row.eq, "{at}: eq bytes");
        let c = m.caps;
        assert_eq!(
            c.eq_listening_mode_type, row.lmt,
            "{at}: eqListeningModeType"
        );
        assert_eq!(c.enhanced_bass, row.bass, "{at}: bassEnhanceLevel");
        assert_eq!(c.personalized_anc, row.personalized, "{at}: personalizeAnc");
        assert_eq!(c.in_ear_detection, row.in_ear, "{at}: inEarDetection");
        assert_eq!(c.low_latency, row.latency, "{at}: lowLatencyMode");
        assert_eq!(c.spatial_audio, row.spatial, "{at}: spatialAudioSwitch");
        assert_eq!(c.dual_connection, row.dual, "{at}: dualConnection");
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
