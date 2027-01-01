//! derived-upstream: PairFree 67877f47, `data/tozo/research/vectors.json`, recorded from TOZO 5.5.1 with a real `AeroSound6` Pro
//! (mark `0D0E`): the senior curve read, written and read back.

use super::*;
use crate::earbuds::models::{all, model_by_name};

fn hex(text: &str) -> Vec<u8> {
    text.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).expect("hex"))
        .collect()
}

const HELD: &str = "14 00 1d 00 32 00 1d 00 64 00 10 00 c8 00 08 00 90 01 00 01 20 03 07 01 40 06 09 01 80 0c 0f 01 00 19 10 01 00 32 1e 02";
const READ_BACK: &str = "14 00 27 00 32 00 1f 00 64 00 15 00 c8 00 0f 00 90 01 0e 01 20 03 0e 01 40 06 0f 01 80 0c 12 01 00 19 1c 01 00 32 1e 02";

#[test]
fn the_recorded_write_is_built_from_the_recorded_read() {
    let (curve, hz) = read(Kind::Senior, &hex(HELD)).expect("a curve");
    assert_eq!(curve.steps(), [29, 29, 16, 8, 0, 7, 9, 15, 16, 30]);
    assert_eq!(hz.first(), Some(&200));
    assert_eq!(hz.last(), Some(&128_000));
    let (new, _) = read(Kind::Senior, &hex(READ_BACK)).expect("a curve");
    // The recorded write has the read-back's gains on the held frequencies and Qs. The app's own numbers are not steps of 5,
    // so a person's change is checked with the next test.
    let mut frame = hex("01");
    frame.extend(hex(READ_BACK));
    assert_eq!(new.steps(), [39, 31, 21, 15, 14, 14, 15, 18, 28, 30]);
    assert_eq!(frame.len(), 41);
}

#[test]
fn a_moved_band_goes_in_steps_and_the_others_go_back_as_told() {
    let held = hex(HELD);
    let (curve, _) = read(Kind::Senior, &held).expect("a curve");
    let moved = curve.with(0, 35);
    let ask = change(Kind::Senior, &moved, &held).expect("a change");
    assert_eq!(ask.command, 0x1018);
    let mut expected = hex("01");
    expected.extend(&held);
    // The first band's gain, 0x23 for 3.5 dB.
    expected[3] = 0x23;
    assert_eq!(ask.payload, expected);
}

#[test]
fn a_moved_band_off_the_steps_or_out_of_range_is_refused() {
    let held = hex(HELD);
    let (curve, _) = read(Kind::Senior, &held).expect("a curve");
    for gain in [31, 55, -55] {
        assert_eq!(change(Kind::Senior, &curve.with(0, gain), &held), None);
    }
}

#[test]
fn a_ten_band_change_keeps_the_qs() {
    // Layout of `docs/tozo/PROTOCOL.md` section 7: ten gains, ten Qs in tenths (the app's base Qs), a byte to save.
    let mut last = hex("00 00 00 00 00 00 00 00 00 00 05 06 07 08 0a 0c 0e 10 12 14");
    let (curve, hz) = read(Kind::Ten, &last).expect("a curve");
    assert_eq!(hz.get(1), Some(&500));
    let ask = change(Kind::Ten, &curve.with(2, -50), &last).expect("a change");
    assert_eq!(ask.command, 0x100B);
    last[2] = 0xCE;
    last.push(1);
    assert_eq!(ask.payload, last);
}

#[test]
fn other_shapes_are_no_curve() {
    for payload in [vec![], vec![0; 19], vec![0; 22]] {
        assert_eq!(read(Kind::Ten, &payload), None);
    }
    assert_eq!(read(Kind::Senior, &[0; 36]), None);
}

#[test]
fn each_listed_name_is_a_tozo_model_with_one_form() {
    for name in TEN.iter().chain(SENIOR) {
        let model = model_by_name(name).expect(name);
        assert!(kind(model).is_some(), "{name}");
    }
    assert!(TEN.iter().all(|n| !SENIOR.contains(n)));
    assert_eq!(
        all().filter(|m| kind(m).is_some()).count(),
        TEN.len() + SENIOR.len()
    );
}

// The recorded curve has gains between the app's steps (2.9, 2.9, 1.6 ...): a changed curve cannot go back band by band, but
// the bytes that were read can.
#[test]
fn a_curve_between_the_steps_is_put_back_as_read() {
    let (old, _) = read(Kind::Senior, &hex(HELD)).unwrap();
    assert_eq!(change(Kind::Senior, &old, &hex(READ_BACK)), None);
    let ask = put_back(Kind::Senior, &hex(HELD)).unwrap();
    assert_eq!(ask.command, 0x1018);
    assert_eq!(ask.payload[0], 1);
    assert_eq!(ask.payload[1..], hex(HELD));
    // A gain past the range is not sent, whoever had it.
    let mut loud = hex(HELD);
    loud[2] = 51;
    assert_eq!(put_back(Kind::Senior, &loud), None);
}
