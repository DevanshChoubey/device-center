//! The custom equalizer of 1MORE models, which the earbuds say back (`0054` read, `0053` written).
//!
//! derived-upstream: PairFree 67877f47, `docs/1more/PROTOCOL.md` ("Custom EQ") and `data/1more/devices.json`, which read 1MORE's
//! apps and name their classes (`CustomSoundActivity.getEqBandConfig`): official under rule H2. Made with a script from the data
//! file; no code copied. Nobody is known to have tried it on a real device.
//!
//! Per band a record of seven bytes: `01`, the raw gain, the frequency and the Q in hundredths, high byte first. The raw gain is the
//! model's own number for 0 dB of that band plus a hundred for each dB, and the app's sliders stop at -3 and +3 dB. A moved band
//! goes in whole dB; one left alone goes back exactly as told. Left out: the Q12, whose curve has twelve bands where the read of the
//! app writes a fixed length.

use super::Ask;
use super::eq::Curve;
use super::models::{Maker, Model};

/// The highest gain of a band, and negated the lowest, in tenths of a dB.
pub const MAX_TENTHS: i8 = 30;
/// A moved band goes in whole dB.
pub const STEP_TENTHS: i8 = 10;
const BANDS: usize = 10;
const RECORD: usize = 7;
/// The question and the change.
pub const READ: u16 = 0x0054;
/// See [`READ`].
pub const WRITE: u16 = 0x0053;

/// The bands of one model: frequency in Hz, Q in hundredths, and the raw gain that is 0 dB.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bands {
    hz: [u16; BANDS],
    q: [u16; BANDS],
    zero: [u16; BANDS],
}

/// The bands of `model`, if its app has a custom curve for it.
#[must_use]
pub fn bands(model: &Model) -> Option<&'static Bands> {
    if model.maker != Maker::OneMore {
        return None;
    }
    MODELS
        .iter()
        .find(|(n, _)| *n == model.name)
        .map(|(_, b)| *b)
}

impl Bands {
    /// The question: each band's frequency, as 1MORE's app sends it.
    #[must_use]
    pub fn question(&self) -> Ask {
        Ask {
            command: READ,
            payload: self.hz.iter().flat_map(|hz| hz.to_be_bytes()).collect(),
        }
    }

    /// The gains and each band's frequency (tenths of a hertz) of an answer; `None` for another shape, or a gain that the
    /// app's sliders cannot have.
    #[must_use]
    pub fn read(&self, payload: &[u8]) -> Option<(Curve, Vec<u32>)> {
        if payload.len() != BANDS.checked_mul(RECORD)? {
            return None;
        }
        let mut gains = Vec::with_capacity(BANDS);
        let mut hz = Vec::with_capacity(BANDS);
        for (record, zero) in payload.as_chunks::<RECORD>().0.iter().zip(self.zero) {
            let [1, g0, g1, f0, f1, _, _] = *record else {
                return None;
            };
            let raw = i32::from(u16::from_be_bytes([g0, g1]));
            let tenths = raw.checked_sub(i32::from(zero))?.checked_div(10)?;
            let tenths = i8::try_from(tenths).ok()?;
            if !(-MAX_TENTHS..=MAX_TENTHS).contains(&tenths) {
                return None;
            }
            gains.push(tenths);
            hz.push(u32::from(u16::from_be_bytes([f0, f1])).checked_mul(10)?);
        }
        Some((Curve::new(&gains)?, hz))
    }

    /// The write that gives the earbuds the curve of the answer `before` again: its own bytes, fractions of a tenth and
    /// all. `None` for another shape, or a band past the app's range.
    #[must_use]
    pub fn put_back(&self, before: &[u8]) -> Option<Ask> {
        self.read(before)?;
        let most = u16::from(MAX_TENTHS.unsigned_abs()).checked_mul(10)?;
        let inside = before
            .as_chunks::<RECORD>()
            .0
            .iter()
            .zip(self.zero)
            .all(|([_, g0, g1, ..], zero)| u16::from_be_bytes([*g0, *g1]).abs_diff(zero) <= most);
        inside.then(|| Ask {
            command: WRITE,
            payload: before.to_vec(),
        })
    }

    /// The change to `curve`, built on `last`, the answer the earbuds last gave. `None` where a band that changes is not a whole
    /// dB of the app's range, or `last` is no curve.
    #[must_use]
    pub fn change(&self, curve: &Curve, last: &[u8]) -> Option<Ask> {
        let (old, _) = self.read(last)?;
        if curve.steps().len() != BANDS {
            return None;
        }
        let mut payload = last.to_vec();
        let records = payload.as_chunks_mut::<RECORD>().0.iter_mut();
        for ((record, zero), (new, old)) in records
            .zip(self.zero)
            .zip(curve.steps().iter().zip(old.steps()))
        {
            if new == old {
                continue;
            }
            let whole = new.checked_rem(STEP_TENTHS) == Some(0);
            if !(whole && (-MAX_TENTHS..=MAX_TENTHS).contains(new)) {
                return None;
            }
            let raw = i32::from(zero).checked_add(i32::from(*new).checked_mul(10)?)?;
            let [high, low] = u16::try_from(raw).ok()?.to_be_bytes();
            let [_, g0, g1, ..] = record;
            (*g0, *g1) = (high, low);
        }
        Some(Ask {
            command: WRITE,
            payload,
        })
    }
}

#[rustfmt::skip]
const B0: Bands = Bands { hz: [69, 282, 682, 1234, 2013, 3107, 4641, 6794, 9815, 14_053], q: [60, 70, 80, 90, 100, 140, 150, 200, 220, 200], zero: [1200, 1200, 1200, 1200, 1200, 1200, 1200, 1200, 1200, 1200] };
#[rustfmt::skip]
const B1: Bands = Bands { hz: [68, 288, 682, 1600, 2000, 3560, 4800, 7192, 9300, 13_236], q: [60, 70, 80, 90, 100, 140, 150, 200, 220, 200], zero: [1500, 1500, 1500, 1500, 1500, 1500, 1500, 1500, 1500, 1500] };
#[rustfmt::skip]
const B2: Bands = Bands { hz: [74, 200, 800, 1200, 2000, 3200, 4800, 6700, 11_000, 13_500], q: [80, 200, 110, 70, 90, 80, 150, 100, 200, 200], zero: [1950, 700, 1750, 1500, 1500, 1800, 1500, 1500, 1650, 1500] };
#[rustfmt::skip]
const B3: Bands = Bands { hz: [68, 282, 682, 1234, 2013, 3080, 4800, 6794, 9815, 13_236], q: [60, 70, 80, 90, 100, 140, 150, 200, 220, 200], zero: [1500, 1500, 1500, 1500, 1500, 1500, 1500, 1500, 1500, 1500] };
#[rustfmt::skip]
const B4: Bands = Bands { hz: [76, 260, 680, 1200, 2200, 3200, 4800, 7300, 10_000, 13_000], q: [130, 80, 90, 100, 120, 220, 120, 160, 200, 200], zero: [1500, 1500, 1500, 1500, 1500, 1500, 1500, 1500, 1500, 1500] };
#[rustfmt::skip]
const B5: Bands = Bands { hz: [20, 65, 160, 360, 800, 2800, 4600, 6000, 8500, 16_000], q: [50, 80, 100, 100, 80, 80, 200, 250, 200, 120], zero: [2300, 1900, 1300, 1500, 1850, 2500, 1400, 800, 1500, 2000] };
#[rustfmt::skip]
const B6: Bands = Bands { hz: [100, 229, 682, 1232, 2570, 3107, 4641, 6749, 9550, 14_500], q: [80, 80, 80, 90, 140, 140, 150, 180, 110, 60], zero: [400, 600, 1200, 1200, 900, 1200, 1200, 680, 850, 1300] };
#[rustfmt::skip]
const B7: Bands = Bands { hz: [68, 288, 682, 1600, 2000, 3560, 4800, 7400, 9308, 13_236], q: [60, 70, 80, 90, 100, 140, 150, 200, 220, 200], zero: [1500, 1500, 1500, 1500, 1500, 1500, 1500, 1500, 1500, 1500] };
#[rustfmt::skip]
const B8: Bands = Bands { hz: [100, 250, 1000, 1475, 2600, 3700, 5500, 6800, 9550, 13_000], q: [40, 120, 100, 180, 140, 60, 100, 300, 100, 60], zero: [400, 900, 1100, 1900, 900, 2700, 800, 1400, 1100, 1800] };

#[rustfmt::skip]
const MODELS: &[(&str, &Bands)] = &[
    ("1MORE Aero", &B0),
    ("1MORE ComfoBuds 2", &B0),
    ("1MORE EVO", &B0),
    ("1MORE Fit SE", &B0),
    ("1MORE G50", &B0),
    ("1MORE HQ20", &B0),
    ("1MORE PistonBuds Pro", &B0),
    ("1MORE S15", &B0),
    ("1MORE HQ31", &B1),
    ("1MORE SonoFlow S", &B1),
    ("1MORE HQ36", &B2),
    ("1MORE HQ51", &B3),
    ("1MORE HQ60", &B4),
    ("1MORE PistonBuds PRO Q30", &B5),
    ("1MORE SonoFlow", &B6),
    ("1MORE SonoFlow QC30", &B7),
    ("1MORE SonoFlow SE", &B8),
];

#[cfg(test)]
mod tests;
