use super::super::frame::Decoder;
use super::super::models::model_by_name;
use super::*;
use crate::vivo::guard::Named;

fn say(command: u16, payload: &[u8]) -> Message {
    decode(&Frame {
        vendor: VENDOR,
        command,
        payload: payload.to_vec(),
    })
}

const fn cell(level: Level, charging: bool) -> Cell {
    Cell { level, charging }
}

const fn noise(mode: Raw<NoiseMode>, levels: Option<(NoiseLevel, TransparencyKind)>) -> Message {
    Message::Noise(Noise {
        mode,
        levels: match levels {
            Some((level, transparency)) => Some(Levels {
                level,
                transparency,
            }),
            None => None,
        },
    })
}

// provenance: derived-doc: silverpoetry/HyperEars docs/vivo-tws-air3-pro-protocol.md L19-L24 and L53
// at 4b5ab1a (frames of a real vivo TWS Air3 Pro), read 2026-12-21
#[test]
fn air3_pro_answers() {
    let mut bytes = vec![0xFF, 3, 0, 4, 0, 0x0A, 0x83, 0, 0, 3, 3, 1];
    bytes.extend([0xFF, 3, 0, 5, 0, 0x1B, 0x82, 7, 0, 0x53, 0x52, 0x5F, 0]);
    bytes.extend([0xFF, 3, 0, 4, 0, 0x1B, 0x82, 0x30, 0, 1, 4, 0]);
    bytes.extend([0xFF, 3, 0, 4, 0, 0x1B, 0x81, 0x30, 0, 2, 4, 0]);
    let got: Vec<Message> = Decoder::new().push(&bytes).iter().map(decode).collect();
    assert_eq!(
        got,
        [
            Message::Greeting(Named::from_greeting(&[0, 3, 3, 1])),
            Message::Battery(Ok([
                cell(Level::Percent(83), false),
                cell(Level::Percent(82), false),
                cell(Level::Percent(95), false),
            ])),
            // its two last bytes are fixed on this generation, so a session does not read them
            noise(
                Ok(NoiseMode::Off),
                Some((NoiseLevel::Unknown(4), TransparencyKind::Unknown(0)))
            ),
            Message::Acknowledged(0x0130),
        ]
    );
}

// provenance: derived-doc: ex1side/vivo-tws crates/proto/tests/reports.rs at 1394938 (payloads of a
// real vivo TWS 4, firmware 2.60.1), read 2026-12-21
#[test]
fn tws_4_reports() {
    assert_eq!(
        say(0x8230, &[0, 1, 1, 1]),
        noise(
            Ok(NoiseMode::Off),
            Some((NoiseLevel::Mild, TransparencyKind::Standard))
        )
    );
    assert_eq!(
        say(0x8207, &[0, 0x64, 0x5F, 0xFF, 0]),
        Message::Battery(Ok([
            cell(Level::Percent(100), false),
            cell(Level::Percent(95), false),
            cell(Level::NotReported, false),
        ]))
    );
    assert_eq!(
        say(0x8207, &[0, 0x50, 0x50, 0x64, 6]),
        Message::Battery(Ok([
            cell(Level::Percent(80), false),
            cell(Level::Percent(80), true),
            cell(Level::Percent(100), true),
        ]))
    );
    assert_eq!(
        say(0x820D, &[0, 8]),
        Message::Wear(Places {
            left: Place::Out,
            right: Place::Worn
        })
    );
    assert_eq!(say(0x8218, &[0, 2]), Message::Equalizer(EqPreset::Bass));
    assert_eq!(say(0x8251, &[0, 1]), Message::GameMode(Ok(true)));
    assert_eq!(say(0x8203, &[0, 1]), Message::WearDetection(Ok(true)));
    assert_eq!(
        say(0x821B, b"\x00\x08DPD2327A\x07QCC3081"),
        Message::Model(Some("DPD2327A".to_owned()))
    );
    let report = br#"{"eventId":"A102|10206","V":"2.60.1_2.60.1","C":"100_96"}"#;
    assert_eq!(
        say(0x8224, &[&[0, 0, 0x39], &report[..], &[0]].concat()),
        Message::Firmware("2.60.1".to_owned())
    );
}

// provenance: derived-doc: p4radigma/kalm tests/test_kalm.cpp L101-L114 at 394e3e9 (a stream of a
// real vivo TWS 5 Hi-Fi, firmware 2.10.55; the usage report cut to its version field, with its
// two-byte length set to match), read 2026-12-21
#[test]
fn tws_5_hi_fi_stream() {
    let report = br#","V":"2.10.55_2.10.55","C":"57_91""#;
    let mut bytes = vec![0xFF, 3, 0, 5, 0, 0x1B, 0x82, 7, 0, 0x39, 0x5B, 0xFF, 0];
    bytes.extend([0xFF, 3, 0, 2, 0, 0x1B, 0x82, 0x0D, 0, 0x0C]);
    let len = u8::try_from(report.len()).unwrap();
    bytes.extend([0xFF, 4, 2, 0, len + 1, 0, 0x1B, 0x82, 0x24, 0]);
    bytes.extend(report);
    bytes.extend([0xFF, 3, 0, 4, 0, 0x1B, 0x82, 0x30, 0, 0, 2, 2]);
    let mut decoder = Decoder::new();
    let got: Vec<Message> = bytes
        .chunks(17)
        .flat_map(|chunk| decoder.push(chunk))
        .map(|f| decode(&f))
        .collect();
    assert_eq!(
        got,
        [
            Message::Battery(Ok([
                cell(Level::Percent(57), false),
                cell(Level::Percent(91), false),
                cell(Level::NotReported, false),
            ])),
            Message::Wear(Places {
                left: Place::Worn,
                right: Place::Worn
            }),
            Message::Firmware("2.10.55".to_owned()),
            noise(
                Ok(NoiseMode::NoiseCancelling),
                Some((NoiseLevel::Deep, TransparencyKind::Voice))
            ),
        ]
    );
}

// provenance: derived-doc: Zhaoyi-ya/TWS-Pods-PC vivo/PROTOCOL.md L158-L161 and L230-L237 at 3350f42
// (a real vivo TWS 3e, firmware 2.5.9), read 2026-12-21
#[test]
fn tws_3e_noise_control_has_one_byte_after_the_mode() {
    assert_eq!(
        say(0x8230, &[0, 2, 3]),
        noise(Ok(NoiseMode::Transparency), None)
    );
    assert_eq!(say(0x8130, &[0, 2, 3]), Message::Acknowledged(0x0130));
    assert_eq!(
        say(0x820D, &[0, 3]),
        Message::Wear(Places {
            left: Place::InCase,
            right: Place::InCase
        })
    );
}

// provenance: derived-doc: Star-ZER0/Pods-Protocol-Reverse-Engineering handmade/vivo-Protocol.txt
// L15-L17 at 7c5c566 and p4radigma/kalm tests/test_kalm.cpp L92 at 394e3e9 (version 4);
// moculll/ScrewVivoTWS VivoController/VivoController.h L230-L235 at 81beeef (3e); read 2026-12-21
#[test]
fn changes_are_built_for_the_generation() {
    let levels = |level, transparency| {
        Some(Levels {
            level,
            transparency,
        })
    };
    let bytes = |name: &str, r: Request| r.encode(model_by_name(name).unwrap()).unwrap();
    let adaptive = levels(NoiseLevel::Adaptive, TransparencyKind::Standard);
    assert_eq!(
        bytes(
            "vivo TWS 5",
            Request::SetNoise(NoiseMode::Transparency, adaptive)
        ),
        [0xFF, 4, 0, 3, 0, 0x1B, 1, 0x30, 2, 3, 1]
    );
    let plane = levels(NoiseLevel::Plane, TransparencyKind::Voice);
    assert_eq!(
        bytes(
            "vivo TWS 5 Hi-Fi",
            Request::SetNoise(NoiseMode::NoiseCancelling, plane)
        ),
        [0xFF, 4, 0, 3, 0, 0x1B, 1, 0x30, 0, 5, 2]
    );
    assert_eq!(
        bytes("vivo TWS 3e", Request::SetNoise(NoiseMode::Off, None)),
        [0xFF, 3, 0, 2, 0, 0x1B, 1, 0x30, 1, 3]
    );
    assert_eq!(
        bytes("vivo TWS 3e", Request::SetEqualizer(EqPreset::Audiobook)),
        [0xFF, 3, 0, 1, 0, 0x1B, 1, 0x18, 5]
    );
    assert_eq!(
        bytes("vivo TWS 3e", Request::SetWearDetection(true)),
        [0xFF, 3, 0, 1, 0, 0x1B, 1, 3, 1]
    );
    // without the levels, or with one no source has, the guard refuses
    let tws4 = model_by_name("vivo TWS 4").unwrap();
    for levels in [
        None,
        levels(NoiseLevel::Unknown(4), TransparencyKind::Standard),
        levels(NoiseLevel::Deep, TransparencyKind::Unknown(0)),
    ] {
        let change = Request::SetNoise(NoiseMode::Off, levels);
        assert_eq!(change.encode(tws4), Err(Refusal::Payload(0x0130)));
    }
}

#[test]
fn odd_values_are_kept_as_raw_or_refused() {
    assert_eq!(say(0x8230, &[0, 9, 3, 1]), {
        noise(
            Err(9),
            Some((NoiseLevel::Adaptive, TransparencyKind::Standard)),
        )
    });
    assert_eq!(
        say(0x8218, &[0, 4]),
        Message::Equalizer(EqPreset::Unknown(4))
    );
    assert_eq!(say(0x8251, &[0, 2]), Message::GameMode(Err(2)));
    assert_eq!(say(0x8207, &[0, 1, 2]), Message::Battery(Err(3)));
    assert_eq!(
        say(0x8207, &[0, 0, 101, 254, 0]),
        Message::Battery(Ok([
            cell(Level::NotReported, false),
            cell(Level::Invalid(101), false),
            cell(Level::Invalid(254), false),
        ]))
    );
    // an error status, an answer to a registration, and a number nobody asked for
    assert_eq!(say(0x8218, &[1]), Message::Failed(0x0218));
    assert_eq!(say(0x8203, &[0]), Message::Registered(0x0203));
    assert_eq!(say(0x8202, &[0, 3, 0x13]), Message::Registered(0x0202));
    assert_eq!(say(0x8509, &[]), Message::Other);
    assert_eq!(say(0x8249, &[0, 0]), Message::Other);
    // a request is not an answer
    assert_eq!(say(0x0207, &[]), Message::Other);
}

#[test]
fn only_a_plain_version_and_a_plain_code_are_read() {
    for report in [
        &br#""V":"SN1234_1""#[..],
        br#""V":"2.60.1"#,
        br#""V":"_""#,
        br#""V":"...""#,
        br#""V":"1.2.3.4.5.6.7.8.9.0""#,
        br#"{"D":"886432"}"#,
    ] {
        assert_eq!(say(0x8224, &[&[0], report].concat()), Message::Other);
    }
    for code in [
        &b"\x00"[..],
        b"\x00\x09DPD2327A",
        b"\x00\x03a/b",
        b"\x00\x00",
    ] {
        assert_eq!(say(0x821B, code), Message::Model(None));
    }
}
