use super::super::super::models::find;
use super::*;

fn bytes(ask: Ask) -> Result<Vec<u8>, Refusal> {
    encode(find(0x1038, 0x12C2).unwrap(), ask).map(|f| f.bytes().to_vec())
}

fn report(start: &[u8]) -> Vec<u8> {
    let mut bytes = start.to_vec();
    bytes.resize(64, 0);
    bytes
}

// derived-upstream: steelmc 7f97b20b `arctis/src/protocol.rs` L17-L50, L111-L117.
#[test]
fn the_reports_are_those_of_the_firmware() {
    assert_eq!(bytes(Ask::Gains), Ok(vec![0, 0x13]));
    for (what, question, change, value, raw) in [
        (Extra::MicrophoneLevel, 0x15, 0x05, 0, 0xE7),
        (Extra::MicrophoneLevel, 0x15, 0x05, 25, 0),
        (Extra::Surround, 0x17, 0x07, 1, 1),
        (Extra::Preset, 0x1B, 0x0B, 4, 4),
    ] {
        assert_eq!(bytes(Ask::Value(what)), Ok(vec![0, question]));
        assert_eq!(bytes(Ask::Set(what, value)), Ok(vec![0, change, 0, raw]));
        assert_eq!(super::value(what, &report(&[raw])), Some(value));
    }
    // +10 dB is ten times 2^23, -10 dB the same below 0, half a decibel 2^22.
    let mut wanted = [20; 10];
    (wanted[0], wanted[1], wanted[9]) = (40, 0, 21);
    let sent = bytes(Ask::SetGains(wanted)).unwrap();
    assert_eq!(sent[..11], [0, 3, 0, 0, 0, 0, 5, 0, 0, 0, 0xFB]);
    assert_eq!(sent[11..39], [0; 28]);
    assert_eq!(sent[39..], [0, 0, 0x40, 0]);
    assert_eq!(gains(&report(&sent[3..])), Some(Ok(wanted)));
}

#[test]
fn nothing_else_makes_a_report_and_another_answer_is_not_taken() {
    let mut loud = [20; 10];
    loud[3] = 41;
    for ask in [
        Ask::Set(Extra::MicrophoneLevel, 26),
        Ask::Set(Extra::Surround, 2),
        Ask::Set(Extra::Preset, 5),
        Ask::Set(Extra::NoiseGate, 0),
        Ask::Value(Extra::Band(0)),
        Ask::SetGains(loud),
    ] {
        assert!(bytes(ask).is_err(), "{ask:?}");
    }
    assert!(encode(find(0x1038, 0x12E0).unwrap(), Ask::Gains).is_err());
    // Its status, and an answer with more behind it.
    let status = report(&[0xAA, 1, 0x0F, 0x20, 3, 0, 0xF8, 1, 0xEE, 100, 100, 1]);
    assert_eq!(value(Extra::Preset, &status), None);
    assert_eq!(value(Extra::Preset, &report(&[5])), None);
    let long: Vec<u8> = vec![1; 64];
    assert_eq!(gains(&long), None);
    assert_eq!(gains(&report(&[1])), Some(Err(Between)));
    for wrong in [&[0, 9][..], &[0, 5, 0, 1], &[0, 5, 0xE7], &[0, 0x13, 0]] {
        assert!(check(wrong).is_err(), "{wrong:?}");
    }
    assert_eq!(check(&[0, 1]), Err(Refusal::NeverSent("reset")));
}

#[test]
fn every_command_has_its_source() {
    for s in SENT {
        assert_eq!(s.basis.lacks(u16::from(s.command)), None, "{}", s.name);
        assert_eq!(denied(Family::ArctisNine, u32::from(s.command)), None);
    }
}
