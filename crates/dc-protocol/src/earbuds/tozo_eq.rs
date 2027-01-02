//! The equalizer of TOZO models, which the earbuds say back: ten bands, as fixed bands (`000B` read, `100B` written) or as the
//! "senior" curve with frequencies of its own (`0018`, `1018`).
//!
//! derived-upstream: PairFree 67877f47, `docs/tozo/PROTOCOL.md` section 7, a reading of TOZO 5.5.2 that names the classes
//! (`EqSynthesisUtils`, `FunctionViewModel.compileArray`, `SeniorEQView`): official under rule H2. Which model has which is the
//! app's own function table (`data/tozo/commands.json`, by the marks that the maker's server gives each name).
//!
//! Gains are tenths of a dB. A band the person moves goes in the app's steps of 0.5 dB between -5 and +5 dB; a band left alone goes
//! back exactly as the earbuds told it, and so do the frequencies and Qs. Models whose chip needs filter coefficients (Airoha,
//! `JuXin`) or that only take presets have no curve here.

use super::Ask;
use super::eq::Curve;
use super::models::{Maker, Model};

/// The highest gain of a band, and negated the lowest, in tenths of a dB.
pub const MAX_TENTHS: i8 = 50;
/// The app's step, in tenths of a dB.
pub const STEP_TENTHS: i8 = 5;
const BANDS: usize = 10;

/// The fixed bands of the ten-band form, in Hz.
const FIXED_HZ: [u16; BANDS] = [20, 50, 100, 200, 400, 800, 1600, 3200, 6400, 12800];

/// Which form a model takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Ten bands at fixed frequencies.
    Ten,
    /// Ten points with frequencies of their own.
    Senior,
}

/// The models that the app gives the ten-band curve and no other form, whatever mark a pair has.
const TEN: &[&str] = &[
    "TOZO A3",
    "TOZO AeroSound",
    "TOZO AeroSound2",
    "TOZO AeroSound3",
    "TOZO AeroSound4",
    "TOZO Agile Nova",
    "TOZO Agile Solo",
    "TOZO Agile Vela",
    "TOZO Anybuds Fits",
    "TOZO Anybuds Pro",
    "TOZO Color Pods",
    "TOZO Crystal Pods",
    "TOZO E1",
    "TOZO E2",
    "TOZO E3",
    "TOZO H10",
    "TOZO H100",
    "TOZO H20",
    "TOZO HA1",
    "TOZO HT2",
    "TOZO HT3",
    "TOZO NC11",
    "TOZO NC3",
    "TOZO NC9",
    "TOZO Open EarRing",
    "TOZO Open EarRing 2",
    "TOZO OpenEgo",
    "TOZO OpenRhyme",
    "TOZO OpenRhyme 2",
    "TOZO OpenZeo",
    "TOZO QuietFit",
];

/// The models that the app gives the senior curve (its function `eq3`).
const SENIOR: &[&str] = &[
    "TOZO A5 NC",
    "TOZO AeroSound Pro",
    "TOZO AeroSound6 Pro",
    "TOZO NC20",
    "TOZO NC20 Pro",
    "TOZO Open X2 Pro",
];

/// The form that `model` takes, if it has a curve.
#[must_use]
pub fn kind(model: &Model) -> Option<Kind> {
    if model.maker != Maker::Tozo {
        return None;
    }
    if TEN.contains(&model.name) {
        return Some(Kind::Ten);
    }
    SENIOR.contains(&model.name).then_some(Kind::Senior)
}

impl Kind {
    /// The question for the curve.
    #[must_use]
    pub const fn question(self) -> u16 {
        match self {
            Self::Ten => 0x000B,
            Self::Senior => 0x0018,
        }
    }

    /// The change of it.
    #[must_use]
    pub const fn change(self) -> u16 {
        match self {
            Self::Ten => 0x100B,
            Self::Senior => 0x1018,
        }
    }
}

const fn signed(byte: u8) -> i8 {
    i8::from_ne_bytes([byte])
}

/// The curve and each band's frequency (in tenths of a hertz) of the answer `payload`; `None` for another shape.
#[must_use]
pub fn read(kind: Kind, payload: &[u8]) -> Option<(Curve, Vec<u32>)> {
    let (gains, hz): (Vec<i8>, Vec<u16>) = match kind {
        // Ten gains and ten Qs, and a byte to save that an answer may repeat.
        Kind::Ten if payload.len() == 20 || payload.len() == 21 => (
            payload.get(..BANDS)?.iter().map(|b| signed(*b)).collect(),
            FIXED_HZ.to_vec(),
        ),
        Kind::Senior if payload.len() == BANDS.checked_mul(4)? => {
            let bands = payload.as_chunks::<4>().0;
            (
                bands.iter().map(|[_, _, gain, _]| signed(*gain)).collect(),
                bands
                    .iter()
                    .map(|[low, high, ..]| u16::from_le_bytes([*low, *high]))
                    .collect(),
            )
        }
        Kind::Ten | Kind::Senior => return None,
    };
    let tenths = hz.iter().map(|hz| u32::from(*hz).saturating_mul(10));
    Some((Curve::new(&gains)?, tenths.collect()))
}

/// The change to `curve`, built on `last`, the payload the earbuds last answered with. `None` where a band that changes is not one
/// of the app's steps in its range, or `last` is not a curve.
#[must_use]
pub fn change(kind: Kind, curve: &Curve, last: &[u8]) -> Option<Ask> {
    let (old, _) = read(kind, last)?;
    let moved_ok = curve.steps().len() == BANDS
        && curve.steps().iter().zip(old.steps()).all(|(new, old)| {
            new == old
                || ((-MAX_TENTHS..=MAX_TENTHS).contains(new)
                    && new.checked_rem(STEP_TENTHS) == Some(0))
        });
    if !moved_ok {
        return None;
    }
    let gains = curve.steps().iter().map(|g| g.to_ne_bytes()[0]);
    let payload = match kind {
        Kind::Ten => {
            let mut out: Vec<u8> = gains.collect();
            out.extend(last.get(BANDS..BANDS.checked_mul(2)?)?);
            // Keep it over a restart, as the app does.
            out.push(1);
            out
        }
        Kind::Senior => {
            let mut out = vec![1];
            for ([low, high, _, q], gain) in last.as_chunks::<4>().0.iter().zip(gains) {
                out.extend([*low, *high, gain, *q]);
            }
            out
        }
    };
    Some(Ask {
        command: kind.change(),
        payload,
    })
}

/// The write that gives the earbuds the curve of the answer `before` again: its own bytes, whatever the step, in the app's
/// range. `None` for another shape, or a gain past the range.
#[must_use]
pub fn put_back(kind: Kind, before: &[u8]) -> Option<Ask> {
    let (curve, _) = read(kind, before)?;
    if !curve
        .steps()
        .iter()
        .all(|g| (-MAX_TENTHS..=MAX_TENTHS).contains(g))
    {
        return None;
    }
    let payload = match kind {
        Kind::Ten => {
            let mut out = before.get(..BANDS.checked_mul(2)?)?.to_vec();
            out.push(1);
            out
        }
        Kind::Senior => std::iter::once(1).chain(before.iter().copied()).collect(),
    };
    Some(Ask {
        command: kind.change(),
        payload,
    })
}

#[cfg(test)]
mod tests;
