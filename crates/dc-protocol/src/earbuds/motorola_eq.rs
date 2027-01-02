//! The own equalizer of Motorola models ("Manual", set 63), which the earbuds say back (`0x0305` read, `0x0306` written).
//!
//! derived-upstream: PairFree 67877f47, `docs/motorola/PROTOCOL.md` sections 5 and 6 (opcodes 773, 774 and 777) and
//! `data/motorola/commands.json` (`five_band`), which read Moto Buds 2.001 and name its classes: official under rule H2.
//! No code copied. Nobody is known to have tried it on a real device.
//!
//! The payload, read and written alike: the set number 63, the gain of the left and of the right earbud, the number of bands,
//! then per band a type, a gain, a frequency and a Q; numbers of four bytes, lowest first, the gains, frequencies and Q as
//! IEEE 754 single precision. Only the gain of a moved band is changed, in whole dB; every other byte goes back as told. The
//! app's sliders stop at -10 and +10 dB with five bands and at -3 and +3 dB with ten.

use super::Ask;
use super::eq::Curve;
use super::models::{Maker, Model};

/// The question.
pub const READ: u16 = 0x0305;
/// The change.
pub const WRITE: u16 = 0x0306;
/// The report that repeats the question's answer after a change.
pub const REPORT: u16 = 0x0309;
/// A moved band goes in whole dB.
pub const STEP_TENTHS: i8 = 10;
/// The number of the person's own set.
const OWN: u8 = 63;
const HEAD: usize = 13;
const RECORD: usize = 16;

/// How many bands `model` has in its own equalizer; `None` for a model of another maker.
#[must_use]
pub fn bands(model: &Model) -> Option<usize> {
    (model.maker == Maker::Motorola).then(|| {
        if model.name == "moto buds 2 ultra" {
            5
        } else {
            10
        }
    })
}

/// The highest gain of a band, and negated the lowest, in tenths of a dB.
#[must_use]
pub const fn max_tenths(bands: usize) -> i8 {
    if bands == 5 { 100 } else { 30 }
}

/// The question for the curve.
#[must_use]
pub fn question() -> Ask {
    Ask {
        command: READ,
        payload: vec![OWN],
    }
}

/// Ten times the number these bits stand for, rounded; `None` for a number that cannot be a gain or a frequency here.
fn tenths(bits: [u8; 4]) -> Option<i32> {
    let bits = u32::from_le_bytes(bits);
    let exponent = (bits >> 23) & 0xFF;
    if exponent == 0 {
        return Some(0);
    }
    // The number is the mantissa times 2 to the power of `exponent - 150`.
    let shift = 150_u32.checked_sub(exponent).filter(|s| *s > 0)?;
    let mantissa = u64::from((bits & 0x007F_FFFF) | 0x0080_0000).checked_mul(10)?;
    let rounded = if shift < 40 {
        let half = 1_u64.checked_shl(shift.checked_sub(1)?)?;
        mantissa.checked_add(half)?.checked_shr(shift)?
    } else {
        0
    };
    let size = i32::try_from(rounded).ok()?;
    if bits >> 31 == 0 {
        Some(size)
    } else {
        size.checked_neg()
    }
}

/// The bits of the whole number `value`.
fn whole(value: i8) -> Option<[u8; 4]> {
    let size = u32::from(value.unsigned_abs());
    if size == 0 {
        return Some([0; 4]);
    }
    let top = 31_u32.checked_sub(size.leading_zeros())?;
    let exponent = top.checked_add(127)?.checked_shl(23)?;
    let mantissa = size.checked_shl(23_u32.checked_sub(top)?)? & 0x007F_FFFF;
    let sign = if value < 0 { 0x8000_0000 } else { 0 };
    Some((sign | exponent | mantissa).to_le_bytes())
}

/// The gains and each band's frequency (tenths of a hertz) of an answer; `None` for another shape, another number of bands, or
/// a gain that the app's sliders cannot have.
#[must_use]
pub fn read(bands: usize, payload: &[u8]) -> Option<(Curve, Vec<u32>)> {
    let (head, records) = payload.split_at_checked(HEAD)?;
    let [OWN, _, _, _, _, _, _, _, _, count @ ..] = head else {
        return None;
    };
    let (records, left) = records.as_chunks::<RECORD>();
    let count = u32::from_le_bytes(count.try_into().ok()?);
    if usize::try_from(count).ok()? != bands || records.len() != bands || !left.is_empty() {
        return None;
    }
    let max = i32::from(max_tenths(bands));
    let mut gains = Vec::with_capacity(bands);
    let mut hz = Vec::with_capacity(bands);
    for record in records {
        let [_, _, _, _, g0, g1, g2, g3, f0, f1, f2, f3, ..] = *record;
        let gain = tenths([g0, g1, g2, g3]).filter(|g| (max.wrapping_neg()..=max).contains(g))?;
        gains.push(i8::try_from(gain).ok()?);
        hz.push(u32::try_from(tenths([f0, f1, f2, f3])?).ok()?);
    }
    Some((Curve::new(&gains)?, hz))
}

/// The change to `curve`, built on `last`, the answer the earbuds last gave. `None` where a band that changes is not a whole
/// dB of the app's range, or `last` is no curve.
#[must_use]
pub fn change(bands: usize, curve: &Curve, last: &[u8]) -> Option<Ask> {
    let (old, _) = read(bands, last)?;
    if curve.steps().len() != bands {
        return None;
    }
    let max = max_tenths(bands);
    let mut payload = last.to_vec();
    let records = payload.get_mut(HEAD..)?.as_chunks_mut::<RECORD>().0;
    for (record, (new, old)) in records
        .iter_mut()
        .zip(curve.steps().iter().zip(old.steps()))
    {
        if new == old {
            continue;
        }
        if new.checked_rem(STEP_TENTHS) != Some(0) || !(max.wrapping_neg()..=max).contains(new) {
            return None;
        }
        let bytes = whole(new.checked_div(STEP_TENTHS)?)?;
        record.get_mut(4..8)?.copy_from_slice(&bytes);
    }
    Some(Ask {
        command: WRITE,
        payload,
    })
}

/// The write that gives the earbuds the curve of the answer `before` again: its own bytes. `None` for another shape, or a
/// gain past the app's range.
#[must_use]
pub fn put_back(bands: usize, before: &[u8]) -> Option<Ask> {
    read(bands, before)?;
    // The bits of a number without its sign grow with its size.
    let most = u32::from_le_bytes(whole(max_tenths(bands).checked_div(STEP_TENTHS)?)?);
    let records = before.get(HEAD..)?.as_chunks::<RECORD>().0;
    let inside = records.iter().all(|record| {
        let [_, _, _, _, g0, g1, g2, g3, ..] = *record;
        u32::from_le_bytes([g0, g1, g2, g3]) & 0x7FFF_FFFF <= most
    });
    inside.then(|| Ask {
        command: WRITE,
        payload: before.to_vec(),
    })
}

#[cfg(test)]
mod tests;
