//! derived-upstream: PairFree 67877f47 `docs/motorola/PROTOCOL.md` section 6 for the layout; the values are made up. The
//! numbers of four bytes are IEEE 754 single precision, typed out.

use super::*;

/// `-8.0`, `0.75`, `100.0`, `300.0`, `1000.0`, `3000.0`, `10000.0`, lowest byte first.
const MINUS_8: [u8; 4] = [0x00, 0x00, 0x00, 0xC1];
const Q: [u8; 4] = [0x00, 0x00, 0x40, 0x3F];
const HZ: [[u8; 4]; 5] = [
    [0x00, 0x00, 0xC8, 0x42],
    [0x00, 0x00, 0x96, 0x43],
    [0x00, 0x00, 0x7A, 0x44],
    [0x00, 0x80, 0x3B, 0x45],
    [0x00, 0x40, 0x1C, 0x46],
];
const TYPE: [u8; 4] = [0x00, 0x00, 0x00, 0x01];

/// Five bands, left and right at -8, the gains as typed.
fn payload(gains: [[u8; 4]; 5]) -> Vec<u8> {
    let mut out = vec![63];
    out.extend(MINUS_8);
    out.extend(MINUS_8);
    out.extend(5_u32.to_le_bytes());
    for (gain, hz) in gains.into_iter().zip(HZ) {
        out.extend(TYPE);
        out.extend(gain);
        out.extend(hz);
        out.extend(Q);
    }
    out
}

const ZERO: [u8; 4] = [0; 4];
/// `2.5`, `-10.0`, `3.0`.
const TWO_AND_A_HALF: [u8; 4] = [0x00, 0x00, 0x20, 0x40];
const MINUS_10: [u8; 4] = [0x00, 0x00, 0x20, 0xC1];
const THREE: [u8; 4] = [0x00, 0x00, 0x40, 0x40];

#[test]
fn a_curve_reads_in_tenths() {
    let told = payload([ZERO, TWO_AND_A_HALF, MINUS_10, THREE, ZERO]);
    let (curve, hz) = read(5, &told).unwrap();
    assert_eq!(curve.steps(), [0, 25, -100, 30, 0]);
    assert_eq!(hz, [1000, 3000, 10_000, 30_000, 100_000]);
}

#[test]
fn a_moved_band_goes_in_whole_db_and_the_rest_goes_back_as_told() {
    let told = payload([ZERO, TWO_AND_A_HALF, ZERO, ZERO, ZERO]);
    let curve = Curve::new(&[0, 25, -100, 30, 0]).unwrap();
    let ask = change(5, &curve, &told).unwrap();
    assert_eq!(ask.command, 0x0306);
    assert_eq!(
        ask.payload,
        payload([ZERO, TWO_AND_A_HALF, MINUS_10, THREE, ZERO])
    );
    // A band moved to half a dB, or past the range, is not sent.
    for bad in [[5, 25, 0, 0, 0], [110, 25, 0, 0, 0]] {
        assert_eq!(change(5, &Curve::new(&bad).unwrap(), &told), None);
    }
}

#[test]
fn another_shape_is_no_curve() {
    let told = payload([ZERO; 5]);
    assert_eq!(read(10, &told), None);
    assert_eq!(read(5, &told[..told.len() - 1]), None);
    let mut other = told.clone();
    other[0] = 4;
    assert_eq!(read(5, &other), None);
    // 11 dB is past what the sliders have.
    let far = payload([[0x00, 0x00, 0x30, 0x41], ZERO, ZERO, ZERO, ZERO]);
    assert_eq!(read(5, &far), None);
}

#[test]
fn whole_numbers_are_written_as_read() {
    for value in -10..=10 {
        assert_eq!(tenths(whole(value).unwrap()), Some(i32::from(value) * 10));
    }
}

// A gain between the app's whole dB goes back with its own bytes; one past the range does not.
#[test]
fn a_curve_between_the_steps_is_put_back_as_read() {
    let before = payload([TWO_AND_A_HALF, ZERO, MINUS_10, ZERO, ZERO]);
    let ask = put_back(5, &before).unwrap();
    assert_eq!((ask.command, ask.payload), (0x0306, before));
    // 10.02 dB.
    let loud = payload([[0xEC, 0x51, 0x20, 0x41], ZERO, ZERO, ZERO, ZERO]);
    assert_eq!(put_back(5, &loud), None);
}
