//! Tests for Nothing messages.
//!
//! Frame bytes are derived-upstream: encoder `nothingBudsSocket.js:104-121`, CRC
//! `nothingBudsConfig.js:137-178`, parser `nothingBudsSocket.js:166-272`, commit c7d169b, computed
//! by an independent script (not by our encoder). Expected values are what the upstream parser
//! produces from those bytes.

use super::*;
use crate::nothing::frame::{Decoder, encode};
use crate::nothing::models::{NoiseMode, model_by_id};

mod headphone_a;

fn bytes(text: &str) -> Vec<u8> {
    text.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).expect("hex byte"))
        .collect()
}

fn read(text: &str) -> Result<Message, MessageError> {
    let mut frames = Decoder::new().push(&bytes(text));
    assert_eq!(frames.len(), 1, "one frame in {text}");
    decode(&frames.remove(0).expect("frame decodes"))
}

fn lv(percent: u8, charging: bool) -> BatteryLevel {
    BatteryLevel { percent, charging }
}

#[test]
fn model_reply() {
    assert_eq!(
        read("55 60 01 1c 40 02 00 03 71 b1 b4 7d"),
        Ok(Message::Model(0xB171))
    );
    assert_eq!(
        read("55 60 01 1c 40 02 00 03 99 b9 fb bb"),
        Ok(Message::Model(0xB999))
    );
}

#[test]
fn battery_reply_buds() {
    assert_eq!(
        read("55 60 01 07 40 07 00 04 03 02 48 03 41 04 a8 26 80"),
        Ok(Message::Battery(vec![
            (Part::Left, lv(72, false)),
            (Part::Right, lv(65, false)),
            (Part::Case, lv(40, true)),
        ]))
    );
}

#[test]
fn battery_push_two_parts() {
    assert_eq!(
        read("55 60 01 01 e0 05 00 21 02 02 47 03 41 1d e0"),
        Ok(Message::Battery(vec![
            (Part::Left, lv(71, false)),
            (Part::Right, lv(65, false)),
        ]))
    );
}

#[test]
fn battery_single() {
    assert_eq!(
        read("55 40 01 07 40 03 00 04 01 06 50"),
        Ok(Message::Battery(vec![(Part::Single, lv(80, false))]))
    );
}

#[test]
fn battery_wrong_length_is_error() {
    let frame = |payload: &[u8]| Frame {
        control: 0x0160,
        kind: kind::BATTERY_RET,
        seq: 1,
        payload: payload.to_vec(),
    };
    // Count 3 with two pairs.
    assert_eq!(
        decode(&frame(&[3, 2, 10, 3, 20])),
        Err(MessageError::TooShort {
            kind: kind::BATTERY_RET,
            len: 5
        })
    );
    // Count 1 with two pairs.
    assert_eq!(
        decode(&frame(&[1, 2, 10, 3, 20])),
        Err(MessageError::InvalidValue {
            kind: kind::BATTERY_RET
        })
    );
    // Unknown part id.
    assert_eq!(
        decode(&frame(&[1, 9, 10])),
        Err(MessageError::UnknownPart { id: 9 })
    );
    // 101 percent.
    assert_eq!(
        decode(&frame(&[1, 2, 101])),
        Err(MessageError::InvalidValue {
            kind: kind::BATTERY_RET
        })
    );
    // 100 percent charging is fine.
    assert_eq!(
        decode(&frame(&[1, 2, 0xE4])),
        Ok(Message::Battery(vec![(Part::Left, lv(100, true))]))
    );
}

#[test]
fn firmware_reply() {
    assert_eq!(
        read("55 60 01 42 40 08 00 06 32 2e 30 2e 39 2e 39 38 06 25"),
        Ok(Message::Firmware("2.0.9.98".to_owned()))
    );
    let frame = Frame {
        control: 0x0160,
        kind: kind::FIRMWARE_RET,
        seq: 1,
        payload: vec![0x32, 0xFF],
    };
    assert_eq!(
        decode(&frame),
        Err(MessageError::InvalidValue {
            kind: kind::FIRMWARE_RET
        })
    );
}

#[test]
fn anc_reply_and_push() {
    assert_eq!(
        read("55 60 01 1e 40 03 00 0a 01 07 00 89 58"),
        Ok(Message::Anc(0x07))
    );
    assert_eq!(
        read("55 60 01 03 e0 03 00 22 01 03 00 e2 a7"),
        Ok(Message::Anc(0x03))
    );
    assert_eq!(
        read("55 60 01 1e 40 03 00 0e 01 01 00 8b c8"),
        Ok(Message::Anc(0x01))
    );
}

// A noise reply is a list of `(type, value, 0)` groups: type 1 is the mode now, type 2 the last
// noise cancelling level. The order is the device's.
// observed, by others: CMF Buds Pro 2 (B172), aneesh-pradhan/buddy `tests/test_protocol.cpp` L37,
// commit 9a6aec9e9f6b0bd7f8311c94bbb36794d23e22eb (MIT). The groups: marc-alexis-com/
// nothing-toolbox `docs/PROTOCOL.md` L73-77, commit eaa27f1, confirmed there on a Headphone (1).
// Both read 2026-12-05.
#[test]
fn the_noise_mode_is_the_group_of_type_one() {
    let frame = |payload: &[u8]| Frame {
        control: 0x0120,
        kind: kind::ANC_RET,
        seq: 1,
        payload: payload.to_vec(),
    };
    // The capture, with the level group first. Both groups hold 1 here.
    assert_eq!(decode(&frame(&[2, 1, 0, 1, 1, 0])), Ok(Message::Anc(1)));
    // The same layout with the mode off (5) after a last level of 4: the mode is 5, not 4.
    assert_eq!(decode(&frame(&[2, 4, 0, 1, 5, 0])), Ok(Message::Anc(5)));
    assert_eq!(decode(&frame(&[1, 7, 0, 2, 4, 0])), Ok(Message::Anc(7)));
    // Only a level: the mode was not reported.
    assert_eq!(
        decode(&frame(&[2, 4, 0])),
        Err(MessageError::InvalidValue {
            kind: kind::ANC_RET
        })
    );
    assert_eq!(
        decode(&frame(&[])),
        Err(MessageError::TooShort {
            kind: kind::ANC_RET,
            len: 0
        })
    );
}

// An in-ear reply is `count, (id, value) * count`; id 1 is in-ear detection.
// derived-doc: marc-alexis-com/nothing-toolbox `docs/PROTOCOL.md` L123, commit
// eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180 (MIT, confirmed there on a Headphone (1)), 2026-12-05.
#[test]
fn in_ear_detection_is_the_feature_with_id_one() {
    let frame = |payload: &[u8]| Frame {
        control: 0x0160,
        kind: kind::IN_EAR_RET,
        seq: 1,
        payload: payload.to_vec(),
    };
    assert_eq!(decode(&frame(&[2, 3, 1, 1, 0])), Ok(Message::InEar(false)));
    assert_eq!(decode(&frame(&[2, 1, 1, 3, 0])), Ok(Message::InEar(true)));
    assert_eq!(
        decode(&frame(&[1, 3, 1])),
        Err(MessageError::InvalidValue {
            kind: kind::IN_EAR_RET
        })
    );
    assert_eq!(
        decode(&frame(&[2, 3, 1])),
        Err(MessageError::TooShort {
            kind: kind::IN_EAR_RET,
            len: 3
        })
    );
}

#[test]
fn eq_replies() {
    assert_eq!(read("55 60 01 1f 40 01 00 05 03 9e 46"), Ok(Message::Eq(3)));
    assert_eq!(read("55 60 01 50 40 01 00 05 00 d0 78"), Ok(Message::Eq(0)));
}

#[test]
fn in_ear_reply() {
    assert_eq!(
        read("55 60 01 0e 40 03 00 07 01 01 01 48 98"),
        Ok(Message::InEar(true))
    );
}

#[test]
fn latency_reply() {
    assert_eq!(
        read("55 60 01 41 40 01 00 08 02 56 68"),
        Ok(Message::Latency(false))
    );
    // The state push needs two bytes.
    let state = |payload: &[u8]| Frame {
        control: 0x0160,
        kind: kind::LATENCY_STATE,
        seq: 1,
        payload: payload.to_vec(),
    };
    assert_eq!(
        decode(&state(&[1])),
        Err(MessageError::TooShort {
            kind: kind::LATENCY_STATE,
            len: 1
        })
    );
    assert_eq!(decode(&state(&[1, 0])), Ok(Message::Latency(true)));
    assert_eq!(
        decode(&state(&[3, 0])),
        Err(MessageError::InvalidValue {
            kind: kind::LATENCY_STATE
        })
    );
}

#[test]
fn personalized_anc_reply() {
    assert_eq!(
        read("55 60 01 20 40 01 00 09 00 de 48"),
        Ok(Message::PersonalizedAnc(false))
    );
}

#[test]
fn bass_reply_and_state() {
    assert_eq!(
        read("55 60 01 4e 40 02 00 0b 01 06 23 cc"),
        Ok(Message::Bass { on: true, level: 3 })
    );
    assert_eq!(
        read("55 60 01 51 70 02 00 0d 01 08 a9 38"),
        Ok(Message::Bass { on: true, level: 4 })
    );
    // An odd raw byte is not a level.
    let odd = Frame {
        control: 0x0160,
        kind: kind::BASS_RET,
        seq: 1,
        payload: vec![1, 5],
    };
    assert_eq!(
        decode(&odd),
        Err(MessageError::InvalidValue {
            kind: kind::BASS_RET
        })
    );
}

#[test]
fn dual_reply() {
    assert_eq!(
        read("55 60 01 27 40 01 00 0c 01 1d 6f"),
        Ok(Message::Dual(true))
    );
}

#[test]
fn spatial_reply_and_bad_boolean() {
    let frame = |payload: &[u8]| Frame {
        control: 0x0160,
        kind: kind::SPATIAL_RET,
        seq: 1,
        payload: payload.to_vec(),
    };
    assert_eq!(decode(&frame(&[1])), Ok(Message::Spatial(true)));
    assert_eq!(
        decode(&frame(&[2])),
        Err(MessageError::InvalidValue {
            kind: kind::SPATIAL_RET
        })
    );
    assert_eq!(
        decode(&frame(&[])),
        Err(MessageError::TooShort {
            kind: kind::SPATIAL_RET,
            len: 0
        })
    );
}

#[test]
fn unknown_type() {
    assert_eq!(
        read("55 60 01 99 40 03 00 32 01 02 03 8e ef"),
        Ok(Message::Unknown {
            kind: 0x4099,
            len: 3
        })
    );
}

#[test]
fn request_bytes() {
    let cases: [(Request, &str); 10] = [
        (
            Request::SetAnc(0x07),
            "55 60 01 0f f0 03 00 0d 01 07 00 f9 27",
        ),
        (
            Request::SetEq {
                listening_mode: false,
                raw: 1,
            },
            "55 60 01 10 f0 02 00 0d 01 00 e6 3a",
        ),
        (
            Request::SetEq {
                listening_mode: true,
                raw: 1,
            },
            "55 60 01 1d f0 02 00 0d 01 00 3a fa",
        ),
        (
            Request::SetBass { on: true, level: 4 },
            "55 60 01 51 f0 02 00 0d 01 08 b6 f8",
        ),
        (
            Request::SetLatency(true),
            "55 60 01 40 f0 02 00 0d 01 00 b6 3f",
        ),
        (
            Request::SetLatency(false),
            "55 60 01 40 f0 02 00 0d 02 00 b6 cf",
        ),
        (
            Request::SetInEar(false),
            "55 60 01 04 f0 03 00 0d 01 01 00 bb 34",
        ),
        (
            Request::SetPersonalizedAnc(true),
            "55 60 01 11 f0 01 00 0d 01 58 b3",
        ),
        (
            // Two bytes, as `guard::ONE_BYTE` says where they are not one; the check by hand (CRC-16/MODBUS).
            Request::SetSpatial(true),
            "55 60 01 52 f0 02 00 0d 01 00 84 3e",
        ),
        (Request::SetDual(false), "55 60 01 1a f0 01 00 0d 00 98 08"),
    ];
    for (request, wire) in cases {
        assert_eq!(
            encode(request.kind(), 0x0d, &request.payload()).unwrap(),
            bytes(wire),
            "{request:?}"
        );
    }
}

// derived-upstream: the parser reads EQ replies from 0x4050 on eqListeningModeType models
// (nothingBudsSocket.js:218-224) and the setter writes 0xF01D (:613-614), but the request code
// asks 0xC01F there (:582-583). Owner ruling 2 (2026-11-30): follow the parser and setter.
#[test]
fn eq_get_follows_parser() {
    let listening = Request::Eq {
        listening_mode: true,
    };
    assert_eq!(listening.kind(), 0xC050);
    assert_eq!(
        encode(listening.kind(), 5, &[]).unwrap(),
        bytes("55 60 01 50 c0 00 00 05 d8 d0")
    );
    assert_eq!(listening.reply_kind(), kind::LISTENING_MODE_RET);
    let plain = Request::Eq {
        listening_mode: false,
    };
    assert_eq!(plain.kind(), 0xC01F);
    assert_eq!(
        encode(plain.kind(), 5, &[]).unwrap(),
        bytes("55 60 01 1f c0 00 00 05 8d 1e")
    );
    assert_eq!(plain.reply_kind(), kind::EQ_RET);
}

#[test]
fn reply_kind_masks_high_bit() {
    assert_eq!(Request::Anc.reply_kind(), 0x401E);
    assert_eq!(Request::SetBass { on: true, level: 1 }.reply_kind(), 0x7051);
}

#[test]
fn every_get_replies_with_its_decoded_kind() {
    for (request, reply) in [
        (Request::Model, kind::MODEL_RET),
        (Request::Battery, kind::BATTERY_RET),
        (Request::Firmware, kind::FIRMWARE_RET),
        (Request::Anc, kind::ANC_RET),
        (Request::PersonalizedAnc, kind::PERSONALIZED_ANC_RET),
        (Request::Bass, kind::BASS_RET),
        (Request::Latency, kind::LATENCY_RET),
        (Request::InEar, kind::IN_EAR_RET),
        (Request::Spatial, kind::SPATIAL_RET),
        (Request::Dual, kind::DUAL_RET),
    ] {
        assert_eq!(request.reply_kind(), reply, "{request:?}");
    }
}

#[test]
fn listed_kinds() {
    assert!(kind::is_listed(kind::ANC_SET));
    assert!(kind::is_listed(kind::SERIAL_RET));
    assert!(kind::is_listed(kind::DUAL_DEVICES_PUSH));
    assert!(kind::is_listed(kind::DUAL_DEVICES_SET));
    assert!(!kind::is_listed(0x4099));
    assert!(!kind::is_listed(0x4001));
}

// derived-upstream: Task 2 tables (nothingBuds/deviceConfigs/*.js, c7d169b): B171 has raw 0x01 as
// high ANC, B157 has 0x01 as off.
#[test]
fn noise_byte_is_read_per_model() {
    let b171 = model_by_id(0xB171).unwrap();
    let b157 = model_by_id(0xB157).unwrap();
    assert_eq!(b171.noise.mode(0x01), Some(NoiseMode::AncHigh));
    assert_eq!(b157.noise.mode(0x01), Some(NoiseMode::Off));
    assert_eq!(b171.noise.mode(0x06), None);
    assert_eq!(b157.noise.mode(0x06), None);
}

// provenance: derived-doc: the replies of a Headphone (1) and a CMF Buds Pro 2 (see `gesture/tests.rs`
// and `hosts.rs`), and a curve never saved (`custom_eq/tests.rs`). Which type holds which reading:
// marc-alexis-com/nothing-toolbox `docs/PROTOCOL.md` L102, L117, L147, commit eaa27f1.
#[test]
fn the_later_replies_are_decoded_by_type() {
    let reply = |kind, payload: &[u8]| {
        decode(&Frame {
            control: 0x0160,
            kind,
            seq: 1,
            payload: payload.to_vec(),
        })
    };
    assert!(matches!(
        reply(0x4018, &[1, 6, 1, 7, 1]),
        Ok(Message::Gestures(table)) if table.len() == 1
    ));
    assert!(matches!(
        reply(0x4044, &[0; 53]),
        Ok(Message::CustomEq(Curve {
            bass: 0,
            mid: 0,
            treble: 0
        }))
    ));
    assert_eq!(
        reply(0x4028, &[1, 0, 0]),
        Ok(Message::PairedDevices {
            list: Vec::new(),
            more: false
        })
    );
    for kind in [0x4018, 0x4044, 0x4028] {
        assert_eq!(
            reply(kind, &[9, 9]),
            Err(MessageError::InvalidValue { kind })
        );
        assert!(kind::is_listed(kind) && kind::is_listed(kind | 0x8000));
    }
}
