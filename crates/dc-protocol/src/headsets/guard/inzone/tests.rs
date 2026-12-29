use super::*;
use crate::headsets::models::find;

fn h9() -> &'static Model {
    find(0x054C, 0x0FA8).unwrap()
}
fn buds() -> &'static Model {
    find(0x054C, 0x0EC2).unwrap()
}

// `slauzinho/inzone-settings` 3806a2a `PROTOCOL.md` L66-L109 (derived-upstream): `02 n 01 00 FC L 96 C3 address id kind tid tid
// values sum`, the sum worked out by hand: 96+C3+41+04+01+01+00 = 1A0.
#[test]
fn the_frames_are_those_of_the_sources() {
    let bytes = |m, ask| encode(m, ask, 1).unwrap().bytes().to_vec();
    assert_eq!(
        bytes(h9(), Ask::Battery),
        [2, 12, 1, 0, 0xFC, 8, 0x96, 0xC3, 0x41, 4, 1, 1, 0, 0xA0]
    );
    // 96+C3+21+01+01+01 = 17D.
    assert_eq!(
        bytes(h9(), Ask::Link),
        [2, 12, 1, 0, 0xFC, 8, 0x96, 0xC3, 0x21, 1, 1, 1, 0, 0x7D]
    );
    let values = |m, ask| {
        let b = bytes(m, ask);
        b[13..b.len() - 1].to_vec()
    };
    assert_eq!(values(h9(), Ask::SetSidetone(3)), [3, 0xFF]);
    assert_eq!(values(h9(), Ask::SetSleep(30)), [30, 30]);
    assert_eq!(values(buds(), Ask::SetLanguage(2)), [2]);
    assert_eq!(values(buds(), Ask::SetSleep(15)), [15]);
    let noise = Noise {
        mode: 2,
        level: 10,
        voices: true,
    };
    assert_eq!(values(h9(), Ask::SetNoise(noise)), [2, 10, 0xFF, 1]);
}

#[test]
fn values_and_settings_that_are_not_listed_make_no_frame() {
    let noise = |mode, level| {
        Ask::SetNoise(Noise {
            mode,
            level,
            voices: false,
        })
    };
    for ask in [
        Ask::SetSidetone(11),
        Ask::SetBalance(101),
        Ask::SetBalance(55),
        Ask::SetSleep(1),
        Ask::SetStartNoise(4),
        Ask::SetStartBluetooth(3),
        Ask::SetLanguage(3),
        noise(3, 1),
        noise(1, 0),
        noise(2, 21),
    ] {
        assert!(encode(h9(), ask, 1).is_err(), "{ask:?}");
    }
    // The Buds sleep after 15 minutes or never, and have nothing for when they are switched on.
    for ask in [
        Ask::SetSleep(30),
        Ask::StartNoise,
        Ask::SetStartNoise(1),
        Ask::StartBluetooth,
    ] {
        assert!(encode(buds(), ask, 1).is_err(), "{ask:?}");
    }
}

#[test]
fn an_h5_is_only_asked_for_its_battery() {
    let h5 = find(0x054C, 0x0EBF).unwrap();
    assert!(encode(h5, Ask::Battery, 1).is_ok());
    assert!(encode(h5, Ask::Link, 1).is_ok());
    for ask in [Ask::Sidetone, Ask::SetSidetone(1), Ask::Noise] {
        assert!(encode(h5, ask, 1).is_err(), "{ask:?}");
    }
    assert!(encode(find(0x1038, 0x227E).unwrap(), Ask::Battery, 1).is_err());
}

/// A packet with a right length and sum.
fn frame(address: u8, id: u8, kind: u8, values: &[u8]) -> Vec<u8> {
    let mut packet = vec![0x96, 0xC3, address, id, kind, 1, 0];
    packet.extend_from_slice(values);
    packet.push(sum(&packet));
    let n = u8::try_from(packet.len()).unwrap();
    [&[2, n.saturating_add(4), 1, 0, 0xFC, n][..], &packet].concat()
}

#[test]
fn what_must_not_be_sent_is_refused_by_the_bytes() {
    for id in [0xA0, 0x02, 0x05, 0x8B, 0x21] {
        for (address, kind) in [(0x41, 1), (0x41, 2), (0x21, 1)] {
            let refused = check(h9(), &frame(address, id, kind, &[]));
            assert!(matches!(refused, Err(Refusal::NeverSent(_))), "{id:02x}");
        }
    }
    // The battery is not written, the link is only the receiver's, and an unknown kind or number is nothing.
    for bad in [
        frame(0x41, 4, 2, &[1, 1]),
        frame(0x41, 1, 1, &[]),
        frame(0x21, 4, 1, &[]),
        frame(0x41, 4, 3, &[]),
        frame(0x41, 0x24, 1, &[]),
        frame(0x41, 0x23, 2, &[3, 0]),
        frame(0x41, 0x81, 2, &[30, 15]),
    ] {
        assert!(check(h9(), &bad).is_err(), "{bad:02x?}");
    }
    // Reports 6 and 7 are the chip maker's service channel.
    let mut service = frame(0x41, 4, 1, &[]);
    service[0] = 6;
    assert!(check(h9(), &service).is_err());
    let mut wrong = frame(0x41, 4, 1, &[]);
    *wrong.last_mut().unwrap() ^= 1;
    assert!(check(h9(), &wrong).is_err());
}

// The owner's rule of 2026-12-25: each entry names its source, and fails without it.
#[test]
fn every_number_rests_on_a_source() {
    for s in SENT {
        assert_eq!(s.basis.lacks(u16::from(s.id)), None, "{}", s.name);
        assert!(NEVER_SENT.iter().all(|n| n.id != s.id), "{}", s.name);
    }
}
