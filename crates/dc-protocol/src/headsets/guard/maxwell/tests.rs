use super::*;
use crate::headsets::models::find;

fn maxwell() -> &'static Model {
    find(0x3329, 0x4B19).unwrap()
}

fn bytes(ask: Ask) -> Vec<u8> {
    encode(maxwell(), ask).unwrap().bytes().to_vec()
}

// Typed out from audezectl f6dc2c5 docs/PROTOCOL.md, "Transport" and "Request and reply layouts", and
// HeadsetControl 580e62d audeze_maxwell_device.hpp (derived-upstream): `06 len route 05 5A len 00 command`.
#[test]
fn the_frames_are_those_of_the_sources() {
    assert_eq!(
        bytes(Ask::Battery),
        [6, 7, 0x80, 5, 0x5A, 3, 0, 0xD6, 0x0C, 0]
    );
    assert_eq!(bytes(Ask::Dongle), [6, 7, 0, 5, 0x5A, 3, 0, 0xD6, 0x0C, 0]);
    assert_eq!(bytes(Ask::Preset), [6, 8, 0x80, 5, 0x5A, 4, 0, 1, 9, 0, 0]);
    assert_eq!(
        bytes(Ask::PowerOff),
        [6, 8, 0x80, 5, 0x5A, 4, 0, 0x83, 0x2C, 1, 0]
    );
    assert_eq!(
        bytes(Ask::SetSidetoneLevel(31)),
        [6, 9, 0x80, 5, 0x5A, 5, 0, 0, 9, 0x2C, 0, 31]
    );
    assert_eq!(
        bytes(Ask::SetSidetoneOn(true)),
        [6, 9, 0x80, 5, 0x5A, 5, 0, 0x82, 0x2C, 7, 0, 1]
    );
    // 15 minutes are 900 seconds, 0x0384.
    assert_eq!(
        bytes(Ask::SetPowerOff(15)),
        [
            6, 16, 0x80, 5, 0x5A, 12, 0, 0x82, 0x2C, 1, 0, 1, 0, 0x84, 3, 1, 0, 0x84, 3
        ]
    );
    assert_eq!(
        bytes(Ask::SetPowerOff(0)),
        [
            6, 16, 0x80, 5, 0x5A, 12, 0, 0x82, 0x2C, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0
        ]
    );
}

#[test]
fn values_that_are_not_listed_make_no_frame() {
    for ask in [
        Ask::SetSidetoneLevel(0),
        Ask::SetSidetoneLevel(32),
        Ask::SetPreset(0),
        Ask::SetPreset(11),
        Ask::SetPowerOff(1),
        Ask::SetPowerOff(255),
    ] {
        assert!(encode(maxwell(), ask).is_err(), "{ask:?}");
    }
}

#[test]
fn another_headset_gets_none_of_it() {
    let nova = find(0x1038, 0x227E).unwrap();
    assert!(encode(nova, Ask::Battery).is_err());
}

// The volume limiter is only read; the gains, the balance, firmware and stored data are never touched.
#[test]
fn what_must_not_be_sent_is_refused_by_the_bytes() {
    let frame = |body: &[u8]| {
        let n = u8::try_from(body.len()).unwrap();
        [&[6, n + 4, 0x80, 5, 0x5A, n, 0][..], body].concat()
    };
    for body in [
        &[0, 9, 0x28, 0, 0x8E][..],
        &[0, 9, 0x25, 0, 0x7A],
        &[0, 9, 0x29, 0, 100],
        &[0, 9, 0x2A, 0, 100],
        &[0x01, 0x11, 0x95, 0],
        &[0x00, 0x1C, 0, 0],
        &[0x01, 0x0A, 0, 0],
        &[0x0D, 0x0A, 0, 0],
        &[0x03, 0x0E, 0, 0],
    ] {
        assert!(
            matches!(check(&frame(body)), Err(Refusal::NeverSent(_))),
            "{body:02x?}"
        );
    }
    // A wrong length, an unknown key, a command on the dongle's route that is not the liveness one.
    let mut wrong = bytes(Ask::Battery);
    wrong[1] = 8;
    assert!(check(&wrong).is_err());
    assert!(check(&frame(&[1, 9, 0x22, 0])).is_err());
    let mut dongle = bytes(Ask::Preset);
    dongle[2] = 0;
    assert!(check(&dongle).is_err());
}

// The owner's rule of 2026-12-25: each entry names its source, and fails without it.
#[test]
fn every_command_rests_on_a_source() {
    for s in SENT {
        assert_eq!(s.basis.lacks(s.command), None, "{}", s.name);
    }
    for n in NEVER_SENT {
        assert!(
            SENT.iter()
                .all(|s| s.command != n.command || n.key.is_some_and(|k| k != s.key))
        );
    }
}

// audezeforlinux e158a4e `docs/PROTOCOL.md` L119-L152 (derived-upstream): its limiter says 0x80 and nothing else, and its
// timer was never seen changed.
#[test]
fn a_maxwell_2_is_not_asked_for_its_limiter_or_timer() {
    let second = find(0x3329, 0x4B28).unwrap();
    for ask in [Ask::Limiter, Ask::PowerOff, Ask::SetPowerOff(15)] {
        assert!(encode(second, ask).is_err(), "{ask:?}");
        assert!(encode(maxwell(), ask).is_ok(), "{ask:?}");
    }
    let frame = encode(second, Ask::SetNoiseFilter(2)).unwrap();
    assert_eq!(frame.bytes(), [6, 9, 0x80, 5, 0x5A, 5, 0, 0, 9, 0x24, 0, 2]);
    assert!(encode(second, Ask::SetNoiseFilter(3)).is_err());
}

#[test]
fn flash_memory_and_firmware_are_never_reached() {
    for command in [0x0402u16, 0x0404, 0x1680, 0x1681, 0x1C00, 0x1C02, 0x1C0A] {
        let [low, high] = command.to_le_bytes();
        let frame = [6, 8, 0, 5, 0x5A, 4, 0, low, high, 0, 0];
        assert!(
            matches!(check(&frame), Err(Refusal::NeverSent(_))),
            "{command:04x}"
        );
    }
}
