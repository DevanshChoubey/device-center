use super::*;
use crate::headsets::models::{MODELS, find};

fn model(product: u16) -> &'static Model {
    find(0x1532, product).unwrap()
}

// `bbesli/Synapse-for-Linux` 89fac49 `docs/PROTOCOL.md` L39-L59 (derived-upstream): `02 00 SS 00 00 00 LEN 00 00 TT CC 00 N
// args`, byte 62 the exclusive or of bytes 0 to 61, byte 63 zero. The sums are worked out by hand.
#[test]
fn the_frames_are_those_of_the_sources() {
    let battery = encode(model(0x0565), Ask::read(BATTERY), 1).unwrap();
    assert_eq!(
        battery.bytes()[..13],
        [2, 0, 0x61, 0, 0, 0, 4, 0, 0, 0x80, 0x21, 0, 0]
    );
    assert_eq!(battery.bytes().len(), 64);
    // 02 ^ 61 ^ 04 ^ 80 ^ 21.
    assert_eq!(battery.bytes()[62..], [0xC6, 0]);
    let light = encode(model(0x0565), Ask::write(LIGHT, 2), 33).unwrap();
    assert_eq!(
        light.bytes()[..14],
        [2, 0, 0x61, 0, 0, 0, 5, 0, 0, 0, 0xE6, 0, 1, 2]
    );
}

#[test]
fn each_model_takes_only_its_own_list() {
    let takes = |product, ask| encode(model(product), ask, 0).is_ok();
    assert!(takes(0x0565, Ask::write(PRESET, 0)));
    assert!(!takes(0x0574, Ask::write(PRESET, 0)));
    assert!(takes(0x0574, Ask::write(PRESET, 0xFF)));
    assert!(!takes(0x0574, Ask::read(LIGHT)));
    // A Kraken V4 Pro does not say what its sidetone is.
    for ask in [
        Ask::read(SIDETONE),
        Ask::write(SIDETONE, 1),
        Ask::read(SLEEP),
        Ask::read(LINK),
    ] {
        assert!(!takes(0x0568, ask), "{ask:?}");
    }
    for ask in [
        Ask::write(SIDETONE, 16),
        Ask::write(SIDETONE_ON, 2),
        Ask::write(SLEEP, 1),
        Ask::write(BATTERY, 1),
        Ask::write(LINK, 0),
        Ask::write(PRESET, 1),
    ] {
        assert!(!takes(0x0565, ask), "{ask:?}");
    }
    assert!(encode(find(0x1038, 0x227E).unwrap(), Ask::read(BATTERY), 0).is_err());
}

#[test]
fn what_must_not_be_sent_is_refused_by_the_bytes() {
    let m = model(0x0565);
    for number in [0x1E, 0x5F] {
        let bytes = build(false, Ask::write(number, 1), 0);
        assert!(matches!(check(m, &bytes), Err(Refusal::NeverSent(_))));
    }
    let good = build(false, Ask::read(BATTERY), 0);
    assert!(check(m, &good).is_ok());
    // The service channel's reports, a wrong sum, bytes after the values, another target, a wrong length.
    for (at, value) in [(0, 6), (0, 7), (62, 0), (20, 1), (9, 0), (9, 0x40), (6, 5)] {
        let mut bad = good.clone();
        bad[at] = value;
        assert!(check(m, &bad).is_err(), "{at} {value}");
        let end = xor(&bad[..62]);
        bad[62] = end;
        assert!(at == 62 || check(m, &bad).is_err(), "{at} {value}");
    }
}

// The owner's rule of 2026-12-25: each entry names its source, and fails without it.
#[test]
fn every_number_rests_on_a_source_and_every_model_has_a_list() {
    for (product, list) in LISTS {
        assert!(find(0x1532, *product).is_some(), "{product:04x}");
        for s in *list {
            assert_eq!(s.basis.lacks(u16::from(s.id)), None, "{}", s.name);
            let write = s.id | WRITE;
            assert!(NEVER_SENT.iter().all(|n| n.number != s.id));
            assert!(s.values.is_empty() || NEVER_SENT.iter().all(|n| n.number != write));
        }
    }
    for m in MODELS.iter().filter(|m| m.family == Family::Razer) {
        for product in m.products {
            assert!(LISTS.iter().any(|(p, _)| p == product), "{}", m.name);
        }
    }
}
