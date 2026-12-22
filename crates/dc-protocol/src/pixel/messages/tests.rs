//! Tests for the Pixel messages. Frame vectors were computed from upstream's algorithm
//! (`googleBudsProtocol.js` and `googleBudsConfig.js` at c7d169b) by an independent script, never
//! by this crate; the values inside them are synthetic.

use proptest::prelude::*;

use super::*;
use crate::pixel::eq::{bits_of_gain, tenths_from_bits};
use crate::pixel::hdlc::Decoder;
use crate::pixel::rpc;

fn bytes(hex: &str) -> Vec<u8> {
    hex.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).expect("hex byte"))
        .collect()
}

fn ch18() -> Channel {
    Channel::new(18).expect("candidate")
}

/// Decodes one `in` vector (checking its CRC through the frame decoder) into its packet.
fn packet_of(hex: &str) -> RpcPacket {
    let frames = Decoder::new().push(&bytes(hex));
    assert_eq!(frames.len(), 1, "one frame");
    let frame = frames
        .into_iter()
        .next()
        .expect("frame")
        .expect("valid frame");
    rpc::decode(&frame.data).expect("rpc packet")
}

const SW_INFO: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 44 fa 99 71 2a 21 0a 09 0a 07 31 2e 32 2e 33 30 30 12 09 0a 07 31 2e 32 2e 33 30 30 1a 09 0a 07 31 2e 32 2e 33 30 30 30 00 38 ff ff ff ff 0f 53 98 ce 22 7e";
const RUNTIME_FULL: &str = "7e 00 2b 03 08 07 10 12 1d ea 71 de 7d 5e 25 90 82 1e e6 2a 14 32 12 0a 04 08 28 10 01 12 04 08 48 10 01 1a 04 08 41 10 02 30 00 38 01 fa 08 2b 6a 7e";
const RUNTIME_NO_CASE: &str = "7e 00 2b 03 08 07 10 12 1d ea 71 de 7d 5e 25 90 82 1e e6 2a 0e 32 0c 12 04 08 47 10 01 1a 04 08 41 10 02 30 00 38 01 5e f1 c5 e0 7e";
const GESTURE: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 0c 22 0a 62 08 08 01 10 01 18 01 20 00 30 00 38 03 25 e8 47 82 7e";
const ANC2: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 04 22 02 68 02 30 00 38 02 eb 66 6a 53 7e";
const VOL_ON: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 04 22 02 78 01 30 00 38 05 03 8b 78 89 7e";
const EQ_5300: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 1e 22 1c 82 01 19 0d 00 00 a0 40 15 00 00 40 40 1d 00 00 00 00 25 00 00 00 00 2d 00 00 00 00 30 00 38 06 3b 53 70 dd 7e";
const LAST_SAVED: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 1e 22 1c 92 01 19 0d 00 00 80 bf 15 00 00 00 00 1d 00 00 80 40 25 00 00 00 40 2d 00 00 00 00 30 00 38 07 dc 6d 3b ed 7e";
const STREAM_ANC3: &str = "7e 00 2b 03 08 07 10 12 1d ea 71 de 7d 5e 25 f5 ad 21 28 2a 04 22 02 68 03 30 00 38 04 5c b1 ae c0 7e";
const WRITE_SERVER_ERROR: &str =
    "7e 00 2b 03 08 05 10 12 1d ea 71 de 7d 5e 25 1d 9a 8c 9e 2a 00 30 09 38 65 c3 ab 8a 90 7e";
const WRITE_OK: &str =
    "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 1d 9a 8c 9e 2a 00 30 00 38 65 ae 9d 33 76 7e";
const UNKNOWN_STREAM: &str =
    "7e 00 2b 03 08 07 10 12 1d ea 71 de 7d 5e 25 78 56 34 12 2a 00 30 00 38 09 32 c9 73 8c 7e";

#[test]
fn request_frames_match_vectors() {
    let whole_gains = EqBands::new([-3, 1, 1, -1, 3]).expect("in range");
    let cases: [(Request, u32, &str); 10] = [
        (
            Request::SubscribeRuntimeInfo,
            1,
            "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 90 82 1e e6 2a 00 30 00 38 01 af f7 cf 5d 7e",
        ),
        (
            Request::SubscribeSettingsChanges,
            4,
            "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 f5 ad 21 28 2a 00 30 00 38 04 61 24 ec 87 7e",
        ),
        (
            Request::Read(SettingId::AncGestureLoop),
            3,
            "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 0c 30 00 38 03 e1 cf 7d 5d 14 7e",
        ),
        (
            Request::Read(SettingId::CurrentAncState),
            2,
            "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 0d 30 00 38 02 c7 d6 1a 5e 7e",
        ),
        (
            Request::Read(SettingId::VolumeEqEnable),
            5,
            "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 0f 30 00 38 05 04 10 be ba 7e",
        ),
        (
            Request::Read(SettingId::CurrentUserEq),
            6,
            "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 10 30 00 38 06 ed 41 07 c1 7e",
        ),
        (
            Request::Read(SettingId::LastSavedUserEq),
            7,
            "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 12 30 00 38 07 1b 22 c0 cc 7e",
        ),
        (
            Request::WriteAncState(NoiseMode::Off),
            101,
            "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 1d 9a 8c 9e 2a 04 22 02 68 01 30 00 38 65 e0 bf f8 e1 7e",
        ),
        (
            Request::WriteEq(whole_gains),
            101,
            "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 1d 9a 8c 9e 2a 1e 22 1c 82 01 19 0d 00 00 40 c0 15 00 00 80 3f 1d 00 00 80 3f 25 00 00 80 bf 2d 00 00 40 40 30 00 38 65 94 6f 64 e2 7e",
        ),
        (
            Request::WriteVolumeEq(false),
            101,
            "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 1d 9a 8c 9e 2a 04 22 02 78 00 30 00 38 65 cb 94 4e df 7e",
        ),
    ];
    // derived-upstream: googleBudsProtocol.js:195-230 and googleBudsSocket.js:222-244.
    for (request, call_id, hex) in cases {
        assert_eq!(
            request.frame(ch18(), call_id),
            Ok(bytes(hex)),
            "{request:?}"
        );
    }
    // The read-back vectors use the same builder with call ids 102.
    // derived-upstream: googleBudsSocket.js:372-400.
    assert_eq!(
        Request::Read(SettingId::CurrentAncState).frame(ch18(), 102),
        Ok(bytes(
            "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 0d 30 00 38 66 86 73 c5 14 7e"
        ))
    );
    assert_eq!(
        Request::Read(SettingId::CurrentUserEq).frame(ch18(), 102),
        Ok(bytes(
            "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 10 30 00 38 66 b5 20 b5 8c 7e"
        ))
    );
}

fn runtime(hex: &str) -> Option<RuntimeBattery> {
    decode_runtime_info(&packet_of(hex).payload).expect("decodes")
}

#[test]
fn runtime_info_parts() {
    // derived-upstream: googleBudsProtocol.js:168-193, :348-379 (field 6; 2 left, 3 right, 1 case).
    let full = runtime(RUNTIME_FULL).expect("battery");
    assert_eq!(
        full.left,
        Some(PartBattery::Level {
            percent: 72,
            state: ChargeState::NotCharging
        })
    );
    assert_eq!(
        full.right,
        Some(PartBattery::Level {
            percent: 65,
            state: ChargeState::Charging
        })
    );
    assert_eq!(
        full.case,
        Some(PartBattery::Level {
            percent: 40,
            state: ChargeState::NotCharging
        })
    );
    let no_case = runtime(RUNTIME_NO_CASE).expect("battery");
    assert_eq!(no_case.case, None);
    assert_eq!(
        no_case.left,
        Some(PartBattery::Level {
            percent: 71,
            state: ChargeState::NotCharging
        })
    );
}

fn part(level: Option<u8>, state: Option<u8>) -> Option<PartBattery> {
    let mut sub = Vec::new();
    if let Some(l) = level {
        sub.extend([0x08, l]);
    }
    if let Some(s) = state {
        sub.extend([0x10, s]);
    }
    let mut inner = Vec::new();
    put_bytes(&mut inner, 2, &sub);
    let mut payload = Vec::new();
    put_bytes(&mut payload, 6, &inner);
    decode_runtime_info(&payload)
        .expect("decodes")
        .expect("battery")
        .left
}

#[test]
fn battery_level_rules() {
    // derived-upstream: googleBudsDevice.js:269-274 (0 invalid), googleBudsProtocol.js:359-364
    // (no level -> null; state 2 is charging); the rest are our rulings (plan call 8).
    assert_eq!(part(Some(0), Some(1)), Some(PartBattery::ZeroLevel));
    assert_eq!(
        part(Some(101), Some(1)),
        Some(PartBattery::LevelOutOfRange(101))
    );
    assert_eq!(part(None, Some(2)), Some(PartBattery::NoLevel));
    assert_eq!(
        part(Some(50), Some(5)),
        Some(PartBattery::Level {
            percent: 50,
            state: ChargeState::Other(5)
        })
    );
    assert_eq!(
        part(Some(50), None),
        Some(PartBattery::Level {
            percent: 50,
            state: ChargeState::Unknown
        })
    );
    assert_eq!(
        part(Some(100), Some(0)),
        Some(PartBattery::Level {
            percent: 100,
            state: ChargeState::Unknown
        })
    );
}

#[test]
fn runtime_without_field_6_is_none() {
    // derived-upstream: googleBudsProtocol.js:172-174.
    assert_eq!(decode_runtime_info(&[]), Ok(None));
    assert_eq!(decode_runtime_info(&[0x08, 0x01]), Ok(None));
}

fn setting(hex: &str, id: SettingId) -> Option<SettingValue> {
    decode_setting(&packet_of(hex).payload, id).expect("decodes")
}

#[test]
fn decodes_each_setting() {
    // derived-upstream: googleBudsProtocol.js:232-320.
    assert_eq!(
        setting(GESTURE, SettingId::AncGestureLoop),
        Some(SettingValue::GestureLoop(GestureLoop {
            active: true,
            off: true,
            aware: true,
            adaptive: false
        }))
    );
    assert_eq!(
        setting(ANC2, SettingId::CurrentAncState),
        Some(SettingValue::AncState(AncState::Known(
            NoiseMode::NoiseCancelling
        )))
    );
    assert_eq!(
        setting(VOL_ON, SettingId::VolumeEqEnable),
        Some(SettingValue::VolumeEq(true))
    );
    assert_eq!(
        setting(EQ_5300, SettingId::CurrentUserEq),
        Some(SettingValue::CurrentEq(
            EqBands::new([5, 3, 0, 0, 0]).expect("range")
        ))
    );
    assert_eq!(
        setting(LAST_SAVED, SettingId::LastSavedUserEq),
        Some(SettingValue::LastSavedEq(
            EqBands::new([-1, 0, 4, 2, 0]).expect("range")
        ))
    );
}

#[test]
fn missing_setting_field_is_none() {
    // derived-upstream: googleBudsProtocol.js:232-320 (every decoder returns null).
    for id in [
        SettingId::AncGestureLoop,
        SettingId::CurrentAncState,
        SettingId::VolumeEqEnable,
        SettingId::CurrentUserEq,
        SettingId::LastSavedUserEq,
    ] {
        assert_eq!(decode_setting(&[], id), Ok(None), "{id:?}");
    }
    // A reply that carries a different setting is also "missing" for this one.
    assert_eq!(setting(ANC2, SettingId::VolumeEqEnable), None);
}

#[test]
fn anc_state_outside_1_to_4_is_unknown() {
    // Our ruling (plan call 6, rule A3): upstream passes the raw value on.
    let payload = [0x22, 0x02, 0x68, 0x07];
    assert_eq!(
        decode_setting(&payload, SettingId::CurrentAncState),
        Ok(Some(SettingValue::AncState(AncState::Unknown(7))))
    );
}

#[test]
fn bool_other_than_0_or_1_is_out_of_range() {
    // Our ruling (plan call 11): upstream reads `!== 0`.
    let payload = [0x22, 0x02, 0x78, 0x02];
    assert_eq!(
        decode_setting(&payload, SettingId::VolumeEqEnable),
        Err(MessageError::BoolOutOfRange(2))
    );
}

#[test]
fn settings_change_carries_three_settings() {
    // derived-upstream: googleBudsSocket.js:484-496.
    let change = decode_settings_change(&packet_of(STREAM_ANC3).payload).expect("decodes");
    assert_eq!(change.anc, Some(AncState::Known(NoiseMode::Transparency)));
    assert_eq!((change.volume_eq, change.eq), (None, None));

    // Fields 13, 15 and 16, and a field 12 that is skipped.
    let mut eq = Vec::new();
    for (n, bits) in (1_u32..).zip([0x3f80_0000_u32, 0, 0, 0, 0xc040_0000]) {
        put_fixed32(&mut eq, n, bits.to_le_bytes());
    }
    let mut inner = Vec::new();
    put_bytes(&mut inner, 12, &[0x08, 0x01]);
    put_varint(&mut inner, 13, 2);
    put_varint(&mut inner, 15, 1);
    put_bytes(&mut inner, 16, &eq);
    let mut payload = Vec::new();
    put_bytes(&mut payload, 4, &inner);
    let change = decode_settings_change(&payload).expect("decodes");
    assert_eq!(
        change.anc,
        Some(AncState::Known(NoiseMode::NoiseCancelling))
    );
    assert_eq!(change.volume_eq, Some(true));
    assert_eq!(change.eq, EqBands::new([1, 0, 0, 0, -3]));
}

#[test]
fn gain_bits_are_read_to_the_nearest_tenth() {
    // derived-doc: IEEE-754 binary32 layout, https://en.wikipedia.org/wiki/Single-precision_floating-point_format
    // (read 2026-11-30); the nearest tenth is ours (upstream rounds to
    // whole dB, which shows 0.3 dB as 0: captures/pro2_android.txt).
    let cases: [(u32, i8); 16] = [
        (0x0000_0000, 0),   // +0
        (0x8000_0000, 0),   // -0
        (0x3f00_0000, 5),   // 0.5
        (0xbf00_0000, -5),  // -0.5
        (0x3fc0_0000, 15),  // 1.5
        (0xbfc0_0000, -15), // -1.5
        (0x4020_0000, 25),  // 2.5
        (0xc020_0000, -25), // -2.5
        (0x403f_ef9e, 30),  // 2.999
        (0xc03f_ef9e, -30), // -2.999
        (0x40b0_0000, 55),  // 5.5
        (0xc0b0_0000, -55), // -5.5
        (0x40c0_0000, 60),
        (0xc0c0_0000, -60),
        (0x0000_0001, 0), // smallest subnormal
        (0x3eff_ffff, 5), // just under 0.5
    ];
    for (bits, expected) in cases {
        assert_eq!(tenths_from_bits(bits), Ok(expected), "{bits:#010x}");
    }
}

#[test]
fn gain_outside_six_is_out_of_range() {
    // Our ruling (plan call 5): upstream clamps (googleBudsProtocol.js:319).
    for bits in [
        0x40d0_0000_u32,
        0x4100_0000,
        0xc0d0_0000,
        0x40c0_0001,
        0x7f7f_ffff,
    ] {
        assert_eq!(
            tenths_from_bits(bits),
            Err(MessageError::GainOutOfRange),
            "{bits:#010x}"
        );
    }
}

#[test]
fn nan_and_infinity_are_not_finite() {
    for bits in [0x7fc0_0000_u32, 0x7f80_0000, 0xff80_0000, 0x7f80_0001] {
        assert_eq!(
            tenths_from_bits(bits),
            Err(MessageError::NotFinite),
            "{bits:#010x}"
        );
    }
}

#[test]
fn bits_of_gain_table() {
    // derived-doc: IEEE-754 binary32, as above.
    assert_eq!(bits_of_gain(0), Some(0x0000_0000));
    assert_eq!(bits_of_gain(1), Some(0x3f80_0000));
    assert_eq!(bits_of_gain(3), Some(0x4040_0000));
    assert_eq!(bits_of_gain(5), Some(0x40a0_0000));
    assert_eq!(bits_of_gain(-1), Some(0xbf80_0000));
    assert_eq!(bits_of_gain(-3), Some(0xc040_0000));
    assert_eq!(bits_of_gain(-6), Some(0xc0c0_0000));
    assert_eq!(bits_of_gain(7), None);
    assert_eq!(bits_of_gain(-7), None);
    assert_eq!(bits_of_gain(i8::MIN), None);
}

#[test]
fn bands_reject_gains_outside_six() {
    assert_eq!(EqBands::new([0, 0, 0, 0, 7]), None);
    assert_eq!(EqBands::new([-7, 0, 0, 0, 0]), None);
    assert!(EqBands::new([6, -6, 0, 0, 0]).is_some());
}

proptest! {
    #[test]
    fn gain_round_trips(gain in -6_i8..=6) {
        let bits = bits_of_gain(gain).expect("in range");
        prop_assert_eq!(tenths_from_bits(bits), Ok(gain.saturating_mul(10)));
    }

    #[test]
    fn tenths_from_bits_never_panics(bits in any::<u32>()) {
        let _ = tenths_from_bits(bits);
    }
}

#[test]
fn presets_are_the_curves_googles_app_writes() {
    // provenance: derived-doc: read from a real Pixel Buds Pro 2 (tedsluis/opencontrolpixelbudspro2
    // 29ca74d, PROTOCOL.md:977-988) and a real Pixel Buds Pro (nikhil-prabhu/BarBuds dd376d8,
    // drivers/pixel_buds_pro/mod.rs:69-81), the same six curves in both. This test had BudsLink's
    // table (googleBudsConfig.js:64-71, c7d169b), which rounds the third and fourth to whole dB:
    // [-5, -1, 0, 0, 0] and [-3, 1, 1, -1, 3].
    let table: [(EqPreset, [f32; 5]); 6] = [
        (EqPreset::Default, [0.0, 0.0, 0.0, 0.0, 0.0]),
        (EqPreset::BassBoost, [5.0, 3.0, 0.0, 0.0, 0.0]),
        (EqPreset::BassReducer, [-5.0, -1.5, 0.0, 0.0, 0.0]),
        (EqPreset::Balanced, [-3.5, 0.5, 1.0, -1.0, 2.5]),
        (EqPreset::VocalBoost, [-1.0, 0.0, 4.0, 2.0, 0.0]),
        (EqPreset::Clarity, [-2.0, 0.0, 2.0, 3.0, 5.0]),
    ];
    for (preset, gains) in table {
        let bands = EqBands::from_bits(gains.map(f32::to_bits)).expect("in range");
        assert_eq!(preset.bands(), bands, "{preset:?}");
        assert_eq!(EqPreset::of(bands), Some(preset));
    }
    // A rounded curve is not Google's preset.
    assert_eq!(
        EqPreset::of(EqBands::new([-3, 1, 1, -1, 3]).expect("in range")),
        None
    );
}

#[test]
fn preset_of_unlisted_bands_is_none() {
    assert_eq!(
        EqPreset::of(EqBands::new([1, 2, 3, 4, 5]).expect("range")),
        None
    );
}

#[test]
fn version_match_rules() {
    // derived-upstream: googleBudsProtocol.js:339, the regex \d+(?:\.\d+)+, leftmost and greedy.
    let cases: [(&str, Option<&str>); 8] = [
        ("v1.2.3-x", Some("1.2.3")),
        ("build 12 v3.4", Some("3.4")),
        ("1..2", None),
        ("12", None),
        ("a1.2.b", Some("1.2")),
        ("", None),
        ("1.2.3.4.5", Some("1.2.3.4.5")),
        ("1. 2.3", Some("2.3")),
    ];
    for (text, expected) in cases {
        assert_eq!(version_in(text.as_bytes()), expected, "{text:?}");
    }
}

#[test]
fn firmware_majority_then_first() {
    // derived-upstream: googleBudsDevice.js:300-310.
    let owned = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    assert_eq!(pick_firmware(&owned(&["1.2", "1.3", "1.3"])), Some("1.3"));
    assert_eq!(pick_firmware(&owned(&["1.2", "1.3"])), Some("1.2"));
    assert_eq!(pick_firmware(&[]), None);
}

#[test]
fn decodes_firmware_versions() {
    // derived-upstream: googleBudsProtocol.js:322-346; the sw-info vector holds "1.2.300" three
    // times.
    let versions = decode_firmware(&packet_of(SW_INFO).payload).expect("decodes");
    assert_eq!(versions, vec!["1.2.300", "1.2.300", "1.2.300"]);
    assert_eq!(pick_firmware(&versions), Some("1.2.300"));
}

#[test]
fn classify_rules() {
    // derived-upstream: googleBudsSocket.js:69-211.
    let sw = packet_of(SW_INFO);
    assert_eq!(classify(&sw), Inbound::SoftwareInfo);
    assert_eq!(
        classify(&RpcPacket {
            channel: 20,
            ..sw.clone()
        }),
        Inbound::Other
    );
    assert_eq!(
        classify(&RpcPacket {
            call_id: 1,
            ..sw.clone()
        }),
        Inbound::Other
    );
    // derived-doc: issue 24 of github.com/qzed/pbpctrl, read 2026-12-05 (Pixel Buds Pro, 4.467)
    assert_eq!(
        classify(&RpcPacket {
            call_id: 0,
            ..sw.clone()
        }),
        Inbound::SoftwareInfo
    );
    assert_eq!(classify(&RpcPacket { service: 1, ..sw }), Inbound::Other);
    assert_eq!(classify(&packet_of(UNKNOWN_STREAM)), Inbound::Other);
    assert_eq!(
        classify(&packet_of(WRITE_SERVER_ERROR)),
        Inbound::WriteReply { server_error: true }
    );
    assert_eq!(
        classify(&packet_of(WRITE_OK)),
        Inbound::WriteReply {
            server_error: false
        }
    );
    assert_eq!(classify(&packet_of(RUNTIME_FULL)), Inbound::RuntimeInfo);
    assert_eq!(classify(&packet_of(STREAM_ANC3)), Inbound::SettingsChange);
    assert_eq!(classify(&packet_of(ANC2)), Inbound::ReadReply);
}

// ours (cross-brand ruling: an answered read is never left untyped): a SERVER_ERROR answer to a
// read is a read reply, and one to the runtime-info subscription is a refusal. The packet types
// are those of googleBudsProtocol.js (RESPONSE 1, SERVER_ERROR 5); upstream ignores both.
#[test]
fn classify_server_errors() {
    let read = packet_of(ANC2);
    assert_eq!(
        classify(&RpcPacket {
            kind: PacketType::ServerError,
            ..read.clone()
        }),
        Inbound::ReadReply
    );
    let subscription = RpcPacket {
        kind: PacketType::ServerError,
        method: Method::SubscribeRuntimeInfo,
        call_id: 1,
        ..read.clone()
    };
    assert_eq!(classify(&subscription), Inbound::RuntimeRefused);
    // a plain RESPONSE to a subscription is only an acknowledgement
    assert_eq!(
        classify(&RpcPacket {
            kind: PacketType::Response,
            ..subscription
        }),
        Inbound::Other
    );
}
