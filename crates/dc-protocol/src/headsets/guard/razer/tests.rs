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

/// The loudest that Synapse offers on the `HyperSpeed` is 10, although it takes 15. For the others no source says another limit.
#[test]
fn sidetone_goes_no_further_than_the_makers_app() {
    for (product, most) in [(0x0565, 10), (0x0574, 15), (0x0577, 15), (0x057A, 15)] {
        let m = model(product);
        assert_eq!(m.sidetone_max, most, "{product:X}");
        for level in 0..=20 {
            let taken = encode(m, Ask::write(SIDETONE, level), 0).is_ok();
            assert_eq!(taken, level <= most, "{product:X} {level}");
        }
    }
}

/// Somebody tried it on a real V3. On a V3 Pro nobody did, so there it is only asked for.
#[test]
fn the_function_key_is_changed_on_a_v3_alone() {
    for (product, changes) in [(0x0577, false), (0x057A, true)] {
        let m = model(product);
        assert!(encode(m, Ask::read(FUNCTION_KEY), 0).is_ok());
        for does in 0..4 {
            let taken = encode(m, Ask::write(FUNCTION_KEY, does), 0).is_ok();
            assert_eq!(taken, changes, "{product:X} {does}");
        }
        let why =
            crate::headsets::guard::only_shown(m, crate::headsets::models::Extra::FunctionKey);
        assert_eq!(why.is_none(), changes, "{product:X}");
    }
}

#[test]
fn what_must_not_be_sent_is_refused_by_the_bytes() {
    let m = model(0x0565);
    for number in [0x1E, 0x5F] {
        let bytes = build(false, Ask::write(number, 1), &[], 0);
        assert!(matches!(check(m, &bytes), Err(Refusal::NeverSent(_))));
    }
    let good = build(false, Ask::read(BATTERY), &[], 0);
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

// openrazer pull request 2794, 3d48ab3, `driver/razerkraken_driver.c` L1642-L1719, L2034-L2070 (derived-upstream).
#[test]
fn a_v3_pro_is_woken_and_asked_with_a_zero() {
    let m = model(0x0577);
    let battery = encode(m, Ask::read(BATTERY), 0).unwrap();
    assert_eq!(battery.bytes()[6..14], [5, 0, 0, 0x80, 0x21, 0, 1, 0]);
    let v3 = encode(model(0x057A), Ask::read(BATTERY), 0).unwrap();
    assert_eq!(v3.bytes()[6..14], [4, 0, 0, 0x80, 0x21, 0, 0, 0]);
    let woken = wake(m).unwrap().map(|f| (f.bytes()[9], f.bytes()[10]));
    assert_eq!(woken, [(0, 2), (0, 0x2A), (0x80, 0x2A)]);
    assert!(wake(model(0x0565)).is_err());
    let noise = encode(m, Ask::noise(0x50, 3), 0).unwrap();
    assert_eq!(noise.bytes()[10..15], [0x92, 0, 2, 0x50, 3]);
    for bad in [Ask::noise(0x50, 0), Ask::noise(1, 5), Ask::noise(2, 1)] {
        assert!(encode(m, bad, 0).is_err(), "{bad:?}");
    }
    // A V3 has no noise control, and how its balance is written is not proven.
    for ask in [
        Ask::noise(1, 1),
        Ask::read(BALANCE),
        Ask::write(BALANCE, 10),
    ] {
        assert!(encode(model(0x057A), ask, 0).is_err(), "{ask:?}");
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
    for m in MODELS.iter().filter(|m| m.vendor == 0x1532) {
        // The `BlackShark` V3 X has a frame and a list of its own, tested there; nothing of this one goes to it.
        if m.family == Family::RazerFeature {
            assert_eq!(m.products, [0x057D, 0x0A5B]);
            assert!(encode(m, Ask::read(BATTERY), 0).is_err());
            assert!(!super::super::razer_x::SENT.is_empty());
            continue;
        }
        // Those with remote mode, too.
        if matches!(m.family, Family::RazerRemote | Family::RazerTells) {
            assert!(super::super::razer_pa::list(m).is_some());
            assert!(encode(m, Ask::read(BATTERY), 0).is_err());
            continue;
        }
        for product in m.products {
            assert!(LISTS.iter().any(|(p, _)| p == product), "{}", m.name);
        }
    }
}
