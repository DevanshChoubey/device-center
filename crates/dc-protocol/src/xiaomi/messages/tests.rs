use super::super::frame::{Decoder, Frame};
use super::*;

fn hex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .filter_map(|i| s.get(i..i.saturating_add(2)))
        .filter_map(|b| u8::from_str_radix(b, 16).ok())
        .collect()
}

fn decoded(raw: &str) -> Message {
    let frames = Decoder::new().push(&hex(raw));
    match frames.as_slice() {
        [Ok(frame)] => decode(frame),
        _ => Message::Malformed { opcode: 0 },
    }
}

fn sixteen(s: &str) -> [u8; 16] {
    <[u8; 16]>::try_from(hex(s)).unwrap_or_default()
}

// derived-doc: thetriu/OpenXia docs/auth-validation-results.md:63-114 (the official app and a
// Redmi Buds 6 Play), f2650cf, read 2026-12-05
#[test]
fn the_captured_handshake() {
    assert_eq!(
        Request::Challenge(sixteen("67c6697351ff4aec29cdbaabf2fbe346")).encode(0),
        Ok(hex("fedcbac4500012000167c6697351ff4aec29cdbaabf2fbe346ef"))
    );
    assert_eq!(
        decoded("fedcba0750001300000112953ffa34f0b875cd3b6850b974856cef"),
        Message::ChallengeAnswer {
            status: 0,
            response: Some(sixteen("12953ffa34f0b875cd3b6850b974856c")),
        }
    );
    assert_eq!(
        Request::Verdict.encode(1),
        Ok(hex("fedcbac4510003010100ef"))
    );
    assert_eq!(
        decoded("fedcba04510003000101ef"),
        Message::VerdictAcked { status: 0 }
    );
    assert_eq!(
        decoded("fedcbac750001202010c69eaea3a760b4c2e2234e9a5e4595cef"),
        Message::Challenge {
            seq: 2,
            challenge: sixteen("0c69eaea3a760b4c2e2234e9a5e4595c"),
        }
    );
    assert_eq!(
        Request::Answer {
            seq: 2,
            response: sixteen("a9b389a0be9dcd42d768435f8553c7bf"),
        }
        .encode(9),
        Ok(hex(
            "fedcba04500013000201a9b389a0be9dcd42d768435f8553c7bfef"
        ))
    );
    assert_eq!(
        decoded("fedcbac7510003030100ef"),
        Message::Verdict { seq: 3, result: 0 }
    );
    assert_eq!(
        Request::VerdictAck { seq: 3 }.encode(9),
        Ok(hex("fedcba04510003000301ef"))
    );
}

// derived-doc: thetriu/OpenXia docs/auth-validation-results.md:242, :282 and
// docs/feature-capture-findings.md:58-63, :83-86, :98, :186-193, f2650cf, read 2026-12-05
#[test]
fn the_captured_requests() {
    assert_eq!(
        Request::TargetInfo.encode(2),
        Ok(hex("fedcbac402000502ffffffffef"))
    );
    assert_eq!(
        Request::Get(vec![Config::EqPreset]).encode(0x0C),
        Ok(hex("fedcbac4f300030c0007ef"))
    );
    assert_eq!(
        Request::Set(ConfigSet::EqPreset(5)).encode(0x0E),
        Ok(hex("fedcbac4f200050e03000705ef"))
    );
    assert_eq!(
        Request::Set(ConfigSet::LowLatency(true)).encode(0x18),
        Ok(hex("fedcbac4f200051803002f01ef"))
    );
    // `F2 [09 05 00 02 04 08 ff]`: single tap, left none.
    assert_eq!(
        Request::Set(ConfigSet::Gesture {
            kind: GestureKind::Single,
            left: 8,
            right: 0xFF,
        })
        .frame(0x09)
        .payload,
        hex("0500020408ff")
    );
    assert_eq!(
        Request::Set(ConfigSet::Gesture {
            kind: GestureKind::Triple,
            left: 0xFF,
            right: 2,
        })
        .encode(0x36),
        Ok(hex("fedcbac4f200073605000202ff02ef"))
    );
    // Noise control is read, never changed.
    assert!(
        Request::Get(vec![Config::NoiseControl, Config::Gestures])
            .encode(1)
            .is_ok()
    );
}

// derived-doc: thetriu/OpenXia docs/feature-capture-findings.md:59-62, :192-193 and
// docs/auth-validation-results.md:242, f2650cf, read 2026-12-05
#[test]
fn the_captured_replies_and_reports() {
    assert_eq!(
        decoded("fedcba04f3000b000704000b000003000c00ef"),
        Message::Config {
            seq: 7,
            status: 0,
            values: vec![
                ConfigValue {
                    id: 0x000B,
                    value: vec![0, 0],
                },
                ConfigValue {
                    id: 0x000C,
                    value: vec![0],
                },
            ],
        }
    );
    assert_eq!(
        decoded("fedcbac7f400050203000706ef"),
        Message::Pushed(vec![ConfigValue {
            id: 0x0007,
            value: vec![6],
        }])
    );
    assert_eq!(
        decoded("fedcba04f200020018ef"),
        Message::SetAck {
            seq: 0x18,
            status: 0
        }
    );
    assert_eq!(
        decoded("fedcbac70e000603040064c664ef"),
        Message::Battery(vec![0x64, 0xC6, 0x64])
    );
    // The gesture reply `F3 [00 08 | 0e 00 02 04 03 03 01 08 08 02 08 08 03 08 00 | 04 00 0a 00 00]`.
    let reply = Frame {
        kind: 0x04,
        opcode: 0xF3,
        status: Some(0),
        seq: 8,
        payload: hex("0e000204030301080802080803080004000a0000"),
    };
    assert_eq!(
        decode(&reply),
        Message::Config {
            seq: 8,
            status: 0,
            values: vec![
                ConfigValue {
                    id: 0x0002,
                    value: hex("040303010808020808030800"),
                },
                ConfigValue {
                    id: 0x000A,
                    value: vec![0, 0],
                },
            ],
        }
    );
}

// derived-doc: the attributes of thetriu/OpenXia docs/auth-validation-results.md:380-392 (frame
// 293), in that order, f2650cf, read 2026-12-05; the framing is ours
#[test]
fn the_captured_target_info() {
    let mut payload = vec![0x12, 0x00];
    payload.extend_from_slice(b"Redmi Buds 6 Play");
    for attr in [
        "050120222022",
        "02020a",
        "05032717509b",
        "020401",
        "020500",
        "03060202",
        "0407e4ff64",
        "020d01",
    ] {
        payload.extend(hex(attr));
    }
    let frame = Frame {
        kind: 0x04,
        opcode: 0x02,
        status: Some(0),
        seq: 2,
        payload,
    };
    assert_eq!(
        decode(&frame),
        Message::TargetInfo {
            seq: 2,
            status: 0,
            info: TargetInfo {
                firmware: Some([0x20, 0x22, 0x20, 0x22]),
                ids: Some((0x2717, 0x509B)),
                battery: Some(vec![0xE4, 0xFF, 0x64]),
            },
        }
    );
    // derived-doc: thetriu/OpenXia docs/feature-capture-findings.md:22 (firmware 2.0.2.2)
    assert_eq!(firmware_text([0x20, 0x22, 0x20, 0x22]), "2.0.2.2");
}

// derived-doc: thetriu/OpenXia docs/auth-validation-results.md:438-443 and
// creeperkafasi/redmi-buds-linux PROTOCOL.md:244-258, read 2026-12-05
#[test]
fn battery_bytes() {
    assert_eq!(
        Cell::of(0xE4),
        Cell::Level {
            percent: 100,
            charging: true,
        }
    );
    assert_eq!(
        Cell::of(0xBC),
        Cell::Level {
            percent: 60,
            charging: true,
        }
    );
    assert_eq!(
        Cell::of(0x64),
        Cell::Level {
            percent: 100,
            charging: false,
        }
    );
    assert_eq!(Cell::of(0xFF), Cell::NotReported);
    assert_eq!(Cell::of(0x65), Cell::Invalid(0x65));
}

#[test]
fn layouts_that_do_not_hold_together_are_malformed() {
    let frame = |kind, opcode, payload: &str| Frame {
        kind,
        opcode,
        status: (kind & 0x80 == 0).then_some(0),
        seq: 1,
        payload: hex(payload),
    };
    for (kind, opcode, payload) in [
        (0x04, 0xF3, "05000701"),
        (0x04, 0xF3, "0100"),
        (0xC7, 0xF4, "03"),
        (0x04, 0x02, "0501202220"),
        (0x04, 0x02, "040120"),
        (0xC7, 0x0E, "0400"),
        (0xC7, 0x50, "0101"),
        (0xC7, 0x51, "01"),
    ] {
        assert_eq!(
            decode(&frame(kind, opcode, payload)),
            Message::Malformed { opcode },
            "{opcode:#x} {payload}"
        );
    }
    // A short answer to our challenge has no response.
    assert_eq!(
        decode(&frame(0x07, 0x50, "0101")),
        Message::ChallengeAnswer {
            status: 0,
            response: None,
        }
    );
    assert_eq!(decode(&frame(0x04, 0x09, "0700")), Message::Other);
    // A report without a battery.
    assert_eq!(decode(&frame(0xC7, 0x0E, "03040102")), Message::Other);
}

// provenance: derived-doc: Sam11112222/xiaomi-buds-watch-control
// app/src/test/java/ProtocolSelfTest.java:56 (the official app switching a Redmi Buds 8 Pro to
// transparency) and :46 (its bass preset), c4f9e0f; the answers are those a Redmi Buds 3 Pro gave
// janKonicek/RedmiBuds3Pro_controller, src/frame.rs:252 and :256, b6497dc; read 2026-12-21
#[test]
fn noise_control_is_switched_as_the_official_app_does() {
    let sent = |set, seq| Request::Set(set).encode(seq).unwrap();
    assert_eq!(
        sent(ConfigSet::NoiseControl(2), 1),
        hex("fedcbac408000401020402ef")
    );
    assert_eq!(
        sent(ConfigSet::EqPreset(5), 0x2C),
        hex("fedcbac4f200052c03000705ef")
    );
    assert!(Request::Set(ConfigSet::NoiseControl(3)).encode(1).is_err());
    assert_eq!(ConfigSet::NoiseControl(1).config(), Config::NoiseControl);
    assert_eq!(
        decoded("fedcba040800020009ef"),
        Message::SetAck { seq: 9, status: 0 }
    );
    assert_eq!(
        decoded("fedcba040800020905ef"),
        Message::SetAck { seq: 5, status: 9 }
    );
}
