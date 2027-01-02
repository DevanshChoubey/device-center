//! The lists and every frame the guard can encode, against the published frames.

use super::super::evidence::{AGREED, What};
use super::super::frame::tests::hex;
use super::super::messages::{
    AwarenessTime, EqPreset, HoldAction, HoldModes, NOISE_OLD, TapAction,
};
use super::super::models::{HONOR_WEAR, HUAWEI_MODELS, model_by_name};
use super::*;

fn model(name: &str) -> &'static HuaweiModel {
    model_by_name(name).unwrap()
}

fn noise(mode: NoiseMode, level: Option<u8>) -> Request {
    Request::SetNoise { mode, level }
}

/// Every request with every value.
fn every_request() -> Vec<Request> {
    let mut out = vec![
        Request::Info,
        Request::Battery,
        Request::Noise,
        Request::WearDetection,
        Request::LowLatency,
        Request::Equalizer,
        Request::AiAwareness,
        Request::AwarenessTime,
        Request::DoubleTap,
        Request::Hold,
        Request::HoldModes,
    ];
    for on in [false, true] {
        out.extend([
            Request::SetWearDetection(on),
            Request::SetLowLatency(on),
            Request::SetAiAwareness(on),
        ]);
    }
    out.extend(
        [
            CancellingLevel::Dynamic,
            CancellingLevel::Intelligent,
            CancellingLevel::Cozy,
            CancellingLevel::General,
            CancellingLevel::Moderate,
            CancellingLevel::Ultra,
        ]
        .map(Request::SetLevel),
    );
    for level in 0..=255u8 {
        out.extend([
            Request::SetLevel(CancellingLevel::Unknown(level)),
            Request::SetAwarenessTime(AwarenessTime::from_byte(level)),
            Request::SetDoubleTap(Side::Left, TapAction::from_byte(level)),
            Request::SetDoubleTap(Side::Right, TapAction::from_byte(level)),
            Request::SetHold(HoldAction::from_byte(level)),
            Request::SetHoldModes(HoldModes::from_byte(level)),
        ]);
        for mode in [
            NoiseMode::Off,
            NoiseMode::NoiseCancelling,
            NoiseMode::Awareness,
        ] {
            out.extend([noise(mode, Some(level)), noise(mode, None)]);
        }
        out.push(Request::SetEqualizer(EqPreset::Unknown(level)));
    }
    out.extend(
        [
            EqPreset::Default,
            EqPreset::Bass,
            EqPreset::Treble,
            EqPreset::Voice,
            EqPreset::Sport,
            EqPreset::Movie,
            EqPreset::Game,
            EqPreset::Podcast,
            EqPreset::Adaptive,
        ]
        .map(Request::SetEqualizer),
    );
    out
}

// Rule H2: two sources each.
#[test]
fn every_sent_command_has_two_sources_that_agree() {
    for s in SENT_HUAWEI.iter().chain(SENT_HONOR) {
        for source in s.sources {
            assert!(source.agrees_id(s.command), "{:04X}", s.command);
        }
        assert_ne!(s.sources[0], s.sources[1]);
        assert!(!never_sent(s.command), "{:04X}", s.command);
    }
}

// Honor has its own list. A longer list needs its own evidence.
#[test]
fn honor_earbuds_take_these_changes() {
    let changes: Vec<u16> = SENT_HONOR
        .iter()
        .filter(|s| s.changes)
        .map(|s| s.command)
        .collect();
    assert_eq!(
        changes,
        [
            NOISE_SET,
            WEAR_SET,
            AI_AWARENESS_SET,
            AWARENESS_TIME_SET,
            DOUBLE_TAP_SET,
            HOLD_SET,
            HOLD_MODES_SET
        ]
    );
    // What only the Earbuds 3 Pro were seen with goes to no other Honor earbuds.
    for name in ["HONOR CHOICE Earbuds X5 Pro", "HONOR Earbuds 4"] {
        for request in every_request() {
            let Ok(bytes) = encode(model(name), request) else {
                continue;
            };
            let command = u16::from_be_bytes([bytes[4], bytes[5]]);
            assert!([INFO, BATTERY, NOISE, NOISE_SET, WEAR].contains(&command));
        }
    }
    for command in [LATENCY, EQ, EQ_SET] {
        assert!(!SENT_HONOR.iter().any(|s| s.command == command));
    }
}

// Whatever is asked of whatever model, only its maker's commands come out, and a change only
// with the evidence the table asks for.
#[test]
fn nothing_off_the_list_is_ever_built() {
    for m in HUAWEI_MODELS {
        for request in every_request() {
            let Ok(bytes) = encode(m, request) else {
                continue;
            };
            assert_eq!(m.nothing_sent(), None, "{}", m.name);
            let command = u16::from_be_bytes([bytes[4], bytes[5]]);
            assert!(!never_sent(command));
            // The one official command, on the models with the oldest noise control alone.
            let old = command == NOISE_OLD
                && ["HUAWEI FreeBuds 3", "HUAWEI FreeLace Pro"].contains(&m.name);
            assert!(old || sent(m.maker).iter().any(|s| s.command == command));
        }
    }
}

// provenance: observed by others. Requests: MFBuds e5aaee3
// docs/probe-results/2026-11-02-1.1.64.2.md (TX lines; the info request also in OpenFreebuds
// d2b4905 handler/device_info.py:26). Changes: HuaweiPods bb3ffac HuaweiAncPacketsTest.kt,
// HuaweiWearDetectionControllerTest.kt:28-36, HuaweiLowLatencyControllerTest.kt:25-29,
// HuaweiEqualizerCodecTest.kt:58-87, and OpenFreebuds d2b4905 test_buds_se4.py:60-62
#[expect(clippy::too_many_lines, reason = "one row per captured frame")]
#[test]
fn requests_match_captured_frames() {
    let (off, cancelling, awareness) = (
        NoiseMode::Off,
        NoiseMode::NoiseCancelling,
        NoiseMode::Awareness,
    );
    for (name, request, bytes) in [
        (
            "HUAWEI FreeBuds 5",
            Request::Info,
            "5a 00 43 00 01 07 00 00 01 00 02 00 03 00 04 00 05 00 06 00 07 00 08 00 09 00 0a 00 \
             0b 00 0c 00 0d 00 0e 00 0f 00 10 00 11 00 12 00 13 00 14 00 15 00 16 00 17 00 18 00 \
             19 00 1a 00 1b 00 1c 00 1d 00 1e 00 1f 00 8b e9",
        ),
        (
            "HUAWEI FreeBuds 5",
            Request::Battery,
            "5a 00 09 00 01 08 01 00 02 00 03 00 fb b9",
        ),
        (
            "HUAWEI FreeBuds 5",
            Request::Noise,
            "5a 00 05 00 2b 2a 01 00 42 7e",
        ),
        (
            "HUAWEI FreeBuds 5",
            Request::WearDetection,
            "5a 00 05 00 2b 11 01 00 77 2a",
        ),
        (
            "HUAWEI FreeBuds 5",
            Request::LowLatency,
            "5a 00 05 00 2b 6c 02 00 b8 20",
        ),
        (
            "HUAWEI FreeBuds 5",
            Request::Equalizer,
            "5a 00 05 00 2b 4a 02 00 8c 46",
        ),
        (
            "HUAWEI FreeBuds 5",
            noise(off, Some(3)),
            "5a 00 07 00 2b 04 01 02 00 00 d2 2d",
        ),
        (
            "HUAWEI FreeBuds 5",
            noise(cancelling, Some(3)),
            "5a 00 07 00 2b 04 01 02 01 ff ff ec",
        ),
        (
            "HUAWEI FreeBuds SE 4 ANC",
            noise(awareness, None),
            "5a 00 07 00 2b 04 01 02 02 ff aa bf",
        ),
        (
            "HUAWEI FreeBuds SE 4 ANC",
            noise(cancelling, Some(3)),
            "5a 00 07 00 2b 04 01 02 01 03 d1 7f",
        ),
        (
            "HUAWEI FreeBuds SE 4 ANC",
            noise(cancelling, None),
            "5a 00 07 00 2b 04 01 02 01 01 f1 3d",
        ),
        (
            "HUAWEI FreeBuds Pro 2",
            noise(awareness, Some(1)),
            "5a 00 07 00 2b 04 01 02 02 02 94 0d",
        ),
        (
            "HUAWEI FreeBuds 6i",
            Request::SetLevel(CancellingLevel::Ultra),
            "5a 00 07 00 2b 04 01 02 01 02 c1 5e",
        ),
        (
            "HUAWEI FreeBuds 5",
            Request::SetWearDetection(true),
            "5a 00 06 00 2b 10 01 01 01 a9 56",
        ),
        (
            "HUAWEI FreeBuds 5",
            Request::SetWearDetection(false),
            "5a 00 06 00 2b 10 01 01 00 b9 77",
        ),
        (
            "HUAWEI FreeBuds 5",
            Request::SetLowLatency(true),
            "5a 00 06 00 2b 6c 01 01 01 a4 11",
        ),
        (
            "HUAWEI FreeBuds 5",
            Request::SetLowLatency(false),
            "5a 00 06 00 2b 6c 01 01 00 b4 30",
        ),
        (
            "HUAWEI FreeBuds 5",
            Request::SetEqualizer(EqPreset::Voice),
            "5a 00 06 00 2b 49 01 01 09 ae 12",
        ),
        (
            "HUAWEI FreeBuds 7",
            Request::SetEqualizer(EqPreset::Default),
            "5a 00 06 00 2b 49 01 01 05 6f 9e",
        ),
        (
            "HUAWEI FreeClip 2",
            Request::SetEqualizer(EqPreset::Sport),
            "5a 00 06 00 2b 49 01 01 0a 9e 71",
        ),
    ] {
        assert_eq!(encode(model(name), request), Ok(hex(bytes)), "{request:?}");
    }
}

// The bytes of everything that rests on `evidence::AGREED`: what we write is what its sources write.
// provenance: observed by others: FreeArc presets HuaweiPods bb3ffac
// HuaweiEqualizerCodecFreeArcTest.kt:27-31; the Pro 3's 5 is the FreeBuds 7's captured frame, and its
// 2, 3 and 9 are the FreeArc's. Changes of the others: the captured frames of the same request in
// `requests_match_captured_frames`, whose layout OpenFreebuds eeac9cd handler/{anc,low_latency,
// config_auto_pause,config_equalizer}.py writes for these models too
#[expect(clippy::too_many_lines, reason = "one row per frame")]
#[test]
fn what_the_evidence_table_names_is_written_as_its_sources_write_it() {
    let (off, on) = (NoiseMode::Off, NoiseMode::NoiseCancelling);
    let mut opened = std::collections::HashSet::new();
    for (name, request, bytes) in [
        (
            "HUAWEI FreeArc",
            eq(EqPreset::Default),
            "5A0006002B490101012F1A",
        ),
        (
            "HUAWEI FreeArc",
            eq(EqPreset::Sport),
            "5A0006002B4901010A9E71",
        ),
        (
            "HUAWEI FreeArc",
            eq(EqPreset::Bass),
            "5A0006002B490101021F79",
        ),
        (
            "HUAWEI FreeArc",
            eq(EqPreset::Treble),
            "5A0006002B490101030F58",
        ),
        (
            "HUAWEI FreeArc",
            eq(EqPreset::Voice),
            "5A0006002B49010109AE12",
        ),
        (
            "HUAWEI FreeBuds 5i",
            eq(EqPreset::Default),
            "5A0006002B490101012F1A",
        ),
        (
            "HUAWEI FreeBuds 5i",
            eq(EqPreset::Bass),
            "5A0006002B490101021F79",
        ),
        (
            "HUAWEI FreeBuds 5i",
            eq(EqPreset::Treble),
            "5A0006002B490101030F58",
        ),
        (
            "HUAWEI FreeBuds 5i",
            eq(EqPreset::Voice),
            "5A0006002B49010109AE12",
        ),
        (
            "HUAWEI FreeBuds Pro 3",
            eq(EqPreset::Default),
            "5A0006002B490101056F9E",
        ),
        (
            "HUAWEI FreeBuds Pro 3",
            eq(EqPreset::Bass),
            "5A0006002B490101021F79",
        ),
        (
            "HUAWEI FreeBuds Pro 3",
            eq(EqPreset::Treble),
            "5A0006002B490101030F58",
        ),
        (
            "HUAWEI FreeBuds Pro 3",
            eq(EqPreset::Voice),
            "5A0006002B49010109AE12",
        ),
        (
            "HUAWEI FreeBuds SE 2",
            Request::SetLowLatency(true),
            "5A0006002B6C010101A411",
        ),
        (
            "HUAWEI FreeBuds SE 2",
            Request::SetLowLatency(false),
            "5A0006002B6C010100B430",
        ),
        (
            "HUAWEI FreeClip",
            Request::SetLowLatency(true),
            "5A0006002B6C010101A411",
        ),
        (
            "HUAWEI FreeClip",
            Request::SetLowLatency(false),
            "5A0006002B6C010100B430",
        ),
        (
            "HUAWEI FreeClip",
            Request::SetWearDetection(true),
            "5A0006002B10010101A956",
        ),
        (
            "HUAWEI FreeClip",
            Request::SetWearDetection(false),
            "5A0006002B10010100B977",
        ),
        (
            "HUAWEI FreeLace Pro 2",
            Request::SetLowLatency(true),
            "5A0006002B6C010101A411",
        ),
        (
            "HUAWEI FreeLace Pro 2",
            Request::SetLowLatency(false),
            "5A0006002B6C010100B430",
        ),
        (
            "HUAWEI FreeLace Pro 2",
            noise(off, None),
            "5A0007002B0401020000D22D",
        ),
        (
            "HUAWEI FreeLace Pro 2",
            noise(on, None),
            "5A0007002B04010201FFFFEC",
        ),
        (
            "HUAWEI FreeLace Pro 2",
            noise(NoiseMode::Awareness, None),
            "5A0007002B04010202FFAABF",
        ),
        (
            "HUAWEI FreeLace Pro 2",
            level(CancellingLevel::Cozy),
            "5A0007002B0401020101F13D",
        ),
        (
            "HUAWEI FreeLace Pro 2",
            level(CancellingLevel::Ultra),
            "5A0007002B0401020102C15E",
        ),
        (
            "HUAWEI FreeLace Pro 2",
            level(CancellingLevel::Dynamic),
            "5A0007002B0401020103D17F",
        ),
        (
            "HUAWEI FreeLace Pro 2",
            level(CancellingLevel::General),
            "5A0007002B0401020100E11C",
        ),
        (
            "HUAWEI FreeBuds 4",
            noise(on, None),
            "5A0007002B04010201FFFFEC",
        ),
        (
            "HUAWEI FreeBuds 4",
            noise(off, None),
            "5A0007002B0401020000D22D",
        ),
        (
            "HUAWEI FreeBuds 4",
            level(CancellingLevel::Cozy),
            "5A0007002B0401020101F13D",
        ),
        (
            "HUAWEI FreeBuds 4",
            level(CancellingLevel::General),
            "5A0007002B0401020100E11C",
        ),
        (
            "HUAWEI FreeBuds 4",
            Request::SetWearDetection(true),
            "5A0006002B10010101A956",
        ),
        (
            "HUAWEI FreeBuds 4",
            Request::SetWearDetection(false),
            "5A0006002B10010100B977",
        ),
        (
            "HUAWEI FreeBuds Pro 2+",
            noise(on, None),
            "5A0007002B04010201FFFFEC",
        ),
        (
            "HUAWEI FreeBuds Pro 2+",
            noise(off, None),
            "5A0007002B0401020000D22D",
        ),
        (
            "HUAWEI FreeBuds Pro 2+",
            noise(NoiseMode::Awareness, None),
            "5A0007002B04010202FFAABF",
        ),
        (
            "HUAWEI FreeBuds Pro 2+",
            level(CancellingLevel::Dynamic),
            "5A0007002B0401020103D17F",
        ),
        (
            "HUAWEI FreeBuds Pro 2+",
            level(CancellingLevel::Cozy),
            "5A0007002B0401020101F13D",
        ),
        (
            "HUAWEI FreeBuds Pro 2+",
            level(CancellingLevel::General),
            "5A0007002B0401020100E11C",
        ),
        (
            "HUAWEI FreeBuds Pro 2+",
            level(CancellingLevel::Ultra),
            "5A0007002B0401020102C15E",
        ),
        (
            "HUAWEI FreeBuds Pro 2+",
            Request::SetWearDetection(true),
            "5A0006002B10010101A956",
        ),
        (
            "HUAWEI FreeBuds Pro 2+",
            Request::SetWearDetection(false),
            "5A0006002B10010100B977",
        ),
        (
            "HUAWEI FreeBuds Pro 2+",
            Request::SetLowLatency(true),
            "5A0006002B6C010101A411",
        ),
        (
            "HUAWEI FreeBuds Pro 2+",
            Request::SetLowLatency(false),
            "5A0006002B6C010100B430",
        ),
        (
            "HUAWEI FreeBuds SE 5 MAX",
            noise(on, None),
            "5A0007002B04010201FFFFEC",
        ),
        (
            "HUAWEI FreeBuds SE 5 MAX",
            noise(off, None),
            "5A0007002B0401020000D22D",
        ),
        (
            "HUAWEI FreeBuds SE 5 MAX",
            noise(NoiseMode::Awareness, None),
            "5A0007002B04010202FFAABF",
        ),
        (
            "HUAWEI FreeBuds SE 5 MAX",
            level(CancellingLevel::Dynamic),
            "5A0007002B0401020103D17F",
        ),
        (
            "HUAWEI FreeBuds SE 5 MAX",
            level(CancellingLevel::Cozy),
            "5A0007002B0401020101F13D",
        ),
        (
            "HUAWEI FreeBuds SE 5 MAX",
            level(CancellingLevel::General),
            "5A0007002B0401020100E11C",
        ),
        (
            "HUAWEI FreeBuds SE 5 MAX",
            level(CancellingLevel::Ultra),
            "5A0007002B0401020102C15E",
        ),
        (
            "HUAWEI FreeBuds SE 5 MAX",
            Request::SetLowLatency(true),
            "5A0006002B6C010101A411",
        ),
        (
            "HUAWEI FreeBuds SE 5 MAX",
            Request::SetLowLatency(false),
            "5A0006002B6C010100B430",
        ),
        (
            "HUAWEI FreeBuds Neo",
            noise(on, None),
            "5A0007002B04010201FFFFEC",
        ),
        (
            "HUAWEI FreeBuds Neo",
            noise(off, None),
            "5A0007002B0401020000D22D",
        ),
        (
            "HUAWEI FreeBuds Neo",
            noise(NoiseMode::Awareness, None),
            "5A0007002B04010202FFAABF",
        ),
        (
            "HUAWEI FreeBuds Neo",
            level(CancellingLevel::Dynamic),
            "5A0007002B0401020103D17F",
        ),
        (
            "HUAWEI FreeBuds Neo",
            level(CancellingLevel::Cozy),
            "5A0007002B0401020101F13D",
        ),
        (
            "HUAWEI FreeBuds Neo",
            level(CancellingLevel::General),
            "5A0007002B0401020100E11C",
        ),
        (
            "HUAWEI FreeBuds Neo",
            level(CancellingLevel::Ultra),
            "5A0007002B0401020102C15E",
        ),
        (
            "HUAWEI FreeBuds Neo",
            eq(EqPreset::Default),
            "5A0006002B490101056F9E",
        ),
        (
            "HUAWEI FreeBuds Neo",
            eq(EqPreset::Bass),
            "5A0006002B490101021F79",
        ),
        (
            "HUAWEI FreeBuds Neo",
            eq(EqPreset::Treble),
            "5A0006002B490101030F58",
        ),
        (
            "HUAWEI FreeBuds Neo",
            eq(EqPreset::Voice),
            "5A0006002B49010109AE12",
        ),
        (
            "HUAWEI FreeBuds Neo",
            Request::SetWearDetection(true),
            "5A0006002B10010101A956",
        ),
        (
            "HUAWEI FreeBuds Neo",
            Request::SetWearDetection(false),
            "5A0006002B10010100B977",
        ),
        (
            "HUAWEI FreeBuds Neo",
            Request::SetLowLatency(true),
            "5A0006002B6C010101A411",
        ),
        (
            "HUAWEI FreeBuds Neo",
            Request::SetLowLatency(false),
            "5A0006002B6C010100B430",
        ),
        (
            "HUAWEI FreeBuds Lipstick",
            noise(on, None),
            "5A0007002B04010201FFFFEC",
        ),
        (
            "HUAWEI FreeBuds Lipstick",
            noise(off, None),
            "5A0007002B0401020000D22D",
        ),
        (
            "HUAWEI FreeBuds Lipstick",
            level(CancellingLevel::Cozy),
            "5A0007002B0401020101F13D",
        ),
        (
            "HUAWEI FreeBuds Lipstick",
            level(CancellingLevel::General),
            "5A0007002B0401020100E11C",
        ),
        (
            "HUAWEI FreeBuds Lipstick",
            Request::SetWearDetection(true),
            "5A0006002B10010101A956",
        ),
        (
            "HUAWEI FreeBuds Lipstick",
            Request::SetWearDetection(false),
            "5A0006002B10010100B977",
        ),
        (
            "HUAWEI FreeBuds Lipstick 2",
            noise(on, None),
            "5A0007002B04010201FFFFEC",
        ),
        (
            "HUAWEI FreeBuds Lipstick 2",
            noise(off, None),
            "5A0007002B0401020000D22D",
        ),
        (
            "HUAWEI FreeBuds Lipstick 2",
            level(CancellingLevel::Dynamic),
            "5A0007002B0401020103D17F",
        ),
        (
            "HUAWEI FreeBuds Lipstick 2",
            level(CancellingLevel::Cozy),
            "5A0007002B0401020101F13D",
        ),
        (
            "HUAWEI FreeBuds Lipstick 2",
            level(CancellingLevel::General),
            "5A0007002B0401020100E11C",
        ),
        (
            "HUAWEI FreeBuds Lipstick 2",
            Request::SetWearDetection(true),
            "5A0006002B10010101A956",
        ),
        (
            "HUAWEI FreeBuds Lipstick 2",
            Request::SetWearDetection(false),
            "5A0006002B10010100B977",
        ),
        (
            "HUAWEI FreeBuds Lipstick 2",
            Request::SetLowLatency(true),
            "5A0006002B6C010101A411",
        ),
        (
            "HUAWEI FreeBuds Lipstick 2",
            Request::SetLowLatency(false),
            "5A0006002B6C010100B430",
        ),
        (
            "HUAWEI FreeBuds SE",
            Request::SetWearDetection(true),
            "5A0006002B10010101A956",
        ),
        (
            "HUAWEI FreeBuds SE",
            Request::SetWearDetection(false),
            "5A0006002B10010100B977",
        ),
        (
            "HUAWEI FreeBuds SE 2",
            Request::SetWearDetection(true),
            "5A0006002B10010101A956",
        ),
        (
            "HUAWEI FreeBuds SE 2",
            Request::SetWearDetection(false),
            "5A0006002B10010100B977",
        ),
        (
            "HUAWEI FreeBuds SE 3",
            Request::SetLowLatency(true),
            "5A0006002B6C010101A411",
        ),
        (
            "HUAWEI FreeBuds SE 3",
            Request::SetLowLatency(false),
            "5A0006002B6C010100B430",
        ),
        (
            "HUAWEI FreeArc",
            Request::SetLowLatency(true),
            "5A0006002B6C010101A411",
        ),
        (
            "HUAWEI FreeArc",
            Request::SetLowLatency(false),
            "5A0006002B6C010100B430",
        ),
        (
            "HONOR Earbuds 3 Pro",
            Request::SetWearDetection(true),
            "5A0006002B10010101A956",
        ),
        (
            "HONOR Earbuds 3 Pro",
            Request::SetWearDetection(false),
            "5A0006002B10010100B977",
        ),
        (
            "HONOR Earbuds 3 Pro",
            Request::SetAwarenessTime(AwarenessTime::Seconds5),
            "5A0006002B640101056156",
        ),
        // derived-doc: PairFree 67877f47 docs/huawei/PROTOCOL.md L197, the mode alone; the CRC is that of the frames above.
        (
            "HUAWEI FreeBuds 3",
            noise(NoiseMode::NoiseCancelling, None),
            "5A0006002B040101017800",
        ),
        (
            "HUAWEI FreeLace Pro",
            noise(NoiseMode::NoiseCancelling, None),
            "5A0006002B040101017800",
        ),
        (
            "HONOR Earbuds 2 SE",
            noise(NoiseMode::NoiseCancelling, Some(2)),
            "5A0007002B0401020102C15E",
        ),
        (
            "HONOR Earbuds 2 SE",
            noise(NoiseMode::Off, Some(2)),
            "5A0007002B0401020002F26F",
        ),
        (
            "HONOR Earbuds 2 Lite",
            noise(NoiseMode::NoiseCancelling, Some(2)),
            "5A0007002B0401020102C15E",
        ),
        (
            "HONOR Earbuds 2 Lite",
            noise(NoiseMode::Off, Some(2)),
            "5A0007002B0401020002F26F",
        ),
        (
            "HONOR Earbuds S2",
            noise(NoiseMode::NoiseCancelling, Some(2)),
            "5A0007002B04010201FFFFEC",
        ),
        (
            "HONOR Earbuds S2",
            noise(NoiseMode::Off, Some(2)),
            "5A0007002B0401020000D22D",
        ),
        (
            "HONOR Earbuds 4",
            noise(NoiseMode::NoiseCancelling, Some(2)),
            "5A0007002B0401020102C15E",
        ),
        (
            "HONOR Earbuds 4",
            noise(NoiseMode::Off, Some(2)),
            "5A0007002B0401020002F26F",
        ),
        (
            "HONOR Earbuds X9",
            noise(NoiseMode::NoiseCancelling, Some(2)),
            "5A0007002B0401020102C15E",
        ),
        (
            "HONOR Earbuds X9",
            noise(NoiseMode::Off, Some(2)),
            "5A0007002B0401020002F26F",
        ),
        (
            "HONOR Earbuds X10 Pro",
            noise(NoiseMode::NoiseCancelling, Some(2)),
            "5A0007002B0401020102C15E",
        ),
        (
            "HONOR Earbuds X10 Pro",
            noise(NoiseMode::Off, Some(2)),
            "5A0007002B0401020000D22D",
        ),
        // provenance: derived-upstream: PairFree 67877f47 docs/huawei/PROTOCOL.md L123 (`01 2C`, tag 1, 0 locked); the
        // frame is assembled from it, the CRC computed apart.
        (
            "HUAWEI FreeBuds Studio",
            Request::SetTouchControls(false),
            "5A000600012C01010094B6",
        ),
    ] {
        let sent = encode(model(name), request).unwrap();
        assert_eq!(sent, unspaced(bytes), "{name} {request:?}");
        opened.insert((name, u16::from_be_bytes([sent[4], sent[5]])));
    }
    for a in AGREED {
        let change = match a.command {
            EQ => EQ_SET,
            NOISE_OLD => NOISE_SET,
            command => command,
        };
        let read = a.what == What::Batteries;
        assert!(read || opened.contains(&(a.model, change)), "{}", a.model);
    }
}

/// Bytes as `HuaweiPods` writes them, without spaces.
fn unspaced(bytes: &str) -> Vec<u8> {
    let pairs = bytes.as_bytes().chunks(2);
    let text = pairs.map(|b| std::str::from_utf8(b).unwrap());
    hex(&text.collect::<Vec<_>>().join(" "))
}

fn eq(preset: EqPreset) -> Request {
    Request::SetEqualizer(preset)
}

fn level(level: CancellingLevel) -> Request {
    Request::SetLevel(level)
}

// provenance: observed by others: HyperEars 4b5ab1a docs/honor-x5s-protocol.md:21-23 (Honor's own
// app); the level byte is the one the earbuds report (MFBuds e5aaee3 docs/protocol.md:73,
// my-x5s-pro 085240f README.md:157-159)
#[test]
fn honor_earbuds_are_told_the_level_they_reported() {
    let x5s = model("HONOR CHOICE Earbuds X5s Pro");
    for (mode, level, bytes) in [
        (
            NoiseMode::NoiseCancelling,
            1,
            "5A 00 07 00 2B 04 01 02 01 01 F1 3D",
        ),
        (
            NoiseMode::Awareness,
            0,
            "5A 00 07 00 2B 04 01 02 02 00 B4 4F",
        ),
        (NoiseMode::Off, 0, "5A 00 07 00 2B 04 01 02 00 00 D2 2D"),
    ] {
        assert_eq!(encode(x5s, noise(mode, Some(level))), Ok(hex(bytes)));
    }
    for level in [None, Some(4), Some(0xFF)] {
        assert_eq!(
            encode(x5s, noise(NoiseMode::NoiseCancelling, level)),
            Err(Refusal::LevelUnknown)
        );
    }
    assert_eq!(
        encode(x5s, Request::SetWearDetection(false)),
        Err(Refusal::NotOnModel(HONOR_WEAR))
    );
}

#[test]
fn a_model_is_refused_what_nobody_showed_it_taking() {
    let refused = |name, request| encode(model(name), request).is_err();
    assert!(refused(
        "HUAWEI FreeBuds 5",
        noise(NoiseMode::Awareness, None)
    ));
    assert!(refused(
        "HUAWEI FreeBuds 5",
        Request::SetLevel(CancellingLevel::Ultra)
    ));
    assert!(refused(
        "HUAWEI FreeBuds 5",
        Request::SetEqualizer(EqPreset::Movie)
    ));
    for level in [CancellingLevel::Cozy, CancellingLevel::Dynamic] {
        assert!(refused("HUAWEI FreeBuds Pro 3", Request::SetLevel(level)));
        assert!(refused("HUAWEI FreeBuds 5i", Request::SetLevel(level)));
    }
    // The FreeClips answer noise control requests and have no noise control.
    for name in ["HUAWEI FreeClip", "HUAWEI FreeClip 2"] {
        assert!(refused(name, Request::Noise));
        assert!(refused(name, noise(NoiseMode::Off, None)));
    }
    assert!(refused("HUAWEI FreeBuds Pro 4", Request::LowLatency));
    for request in every_request() {
        assert!(refused("HUAWEI FreeLace", request));
    }
}

// Ringing, resetting, updating and unpairing stay off both lists.
#[test]
fn the_dangerous_commands_are_listed() {
    for command in [
        0x010D, 0x0901, 0x0A0D, 0x2B26, 0x2B2E, 0x2B33, 0x2B5D, 0x2B73, 0x2B90,
    ] {
        assert!(never_sent(command), "{command:04X}");
    }
}

// provenance: derived-doc: PairFree 629c134 docs/huawei/PROTOCOL.md L114: Huawei's old app asks for the
// batteries by tag 1 alone; the check is the frame's own CRC (`frame::tests::the_crc_is_xmodem`)
#[test]
fn the_models_of_the_old_app_are_asked_as_it_asks() {
    for name in [
        "HUAWEI FreeBuds 3i",
        "HONOR FlyPods 3",
        "HONOR Magic Earbuds",
    ] {
        let sent = encode(model(name), Request::Battery).unwrap();
        assert_eq!(sent[..8], hex("5a 00 05 00 01 08 01 00"), "{name}");
        assert_eq!(sent.len(), 10);
    }
}

// provenance: observed by others: OpenFreebuds d362277 test_honor_3_pro.py (HONOR Earbuds 3 Pro,
// firmware 6.0.0.178, Honor's own app). The wear change is the FreeBuds 5's captured frame, whose
// layout the same project writes for this model; the time is derived-doc: PairFree 67877f4
// docs/honor/PROTOCOL.md L41, built here.
#[test]
fn the_earbuds_3_pro_are_told_what_their_app_tells_them() {
    let m = model("HONOR Earbuds 3 Pro");
    let (off, nc, aware) = (
        NoiseMode::Off,
        NoiseMode::NoiseCancelling,
        NoiseMode::Awareness,
    );
    for (request, bytes) in [
        (noise(off, Some(2)), "5a0007002b0401020002f26f"),
        (noise(aware, Some(2)), "5a0007002b0401020202940d"),
        (noise(nc, Some(2)), "5a0007002b0401020102c15e"),
        (noise(nc, None), "5a0007002b0401020103d17f"),
        (
            level(CancellingLevel::Intelligent),
            "5a0007002b0401020103d17f",
        ),
        (level(CancellingLevel::Moderate), "5a0007002b0401020101f13d"),
        (Request::AiAwareness, "5a0005002b68010031b3"),
        (Request::SetAiAwareness(true), "5a0006002b690101011854"),
        (Request::DoubleTap, "5a000700012001000200e897"),
        (
            Request::SetDoubleTap(Side::Right, TapAction::Next),
            "5a000600011f0201025a91",
        ),
        (Request::Hold, "5a0007002b170100020030a7"),
        (
            Request::SetHold(HoldAction::NoiseControl),
            "5a0009002b1601010a0201ff2d3e",
        ),
        (Request::HoldModes, "5a0007002b1901000200ff0f"),
        (
            Request::SetHoldModes(HoldModes::CancellingAwareness),
            "5a0009002b18010103020103c252",
        ),
        (Request::SetWearDetection(true), "5a0006002b10010101a956"),
    ] {
        assert_eq!(encode(m, request), Ok(unspaced(bytes)), "{request:?}");
    }
    // Asked for everything, or the model code would not come.
    assert_eq!(
        encode(m, Request::Info),
        encode(model("HUAWEI FreeBuds 5"), Request::Info)
    );
    let sent = encode(m, Request::SetAwarenessTime(AwarenessTime::Seconds30)).unwrap();
    assert_eq!(sent[..9], hex("5a 00 06 00 2b 64 01 01 1e"));
    for refused in [
        Request::SetAwarenessTime(AwarenessTime::Unknown(7)),
        Request::SetDoubleTap(Side::Left, TapAction::Unknown(11)),
        Request::SetHold(HoldAction::Unknown(0)),
        Request::SetHoldModes(HoldModes::Unknown(5)),
        level(CancellingLevel::General),
        Request::SetLowLatency(true),
        Request::Equalizer,
    ] {
        assert!(encode(m, refused).is_err(), "{refused:?}");
    }
}

// rule H2: one official source, and it says which app and where.
#[test]
fn the_official_commands_name_their_app_and_place() {
    for o in OFFICIAL_HUAWEI {
        assert!(o.source.agrees_id(o.command), "{:04X}", o.command);
        assert_ne!(o.place, "");
        assert!(!never_sent(o.command));
    }
}

// derived-doc: PairFree 67877f47 docs/huawei/PROTOCOL.md L118 and L197: the oldest models ask `2B 05` with tag 1 and change
// `2B 04` with the mode alone.
#[test]
fn the_oldest_noise_control_is_asked_and_changed_in_its_own_form() {
    let three = model_by_name("HUAWEI FreeBuds 3").unwrap();
    let fields = |request| {
        let bytes = encode(three, request).unwrap();
        // 5A, length (2), 0, command (2), fields, CRC (2)
        (
            u16::from_be_bytes([bytes[4], bytes[5]]),
            bytes[6..bytes.len() - 2].to_vec(),
        )
    };
    assert_eq!(fields(Request::Noise), (0x2B05, vec![1, 0]));
    let on = Request::SetNoise {
        mode: NoiseMode::NoiseCancelling,
        level: None,
    };
    assert_eq!(fields(on), (0x2B04, vec![1, 1, 1]));
    let aware = Request::SetNoise {
        mode: NoiseMode::Awareness,
        level: None,
    };
    assert_eq!(
        encode(three, aware),
        Err(Refusal::Value("noise control mode"))
    );
    // its noise control is not asked for in the newer form, and other models never get this one
    assert!(
        encode(model_by_name("HUAWEI FreeBuds 5").unwrap(), Request::Noise).unwrap()[4..6]
            == [0x2B, 0x2A]
    );
}
