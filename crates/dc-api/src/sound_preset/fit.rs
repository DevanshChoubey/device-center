//! The nearest a few whole-step bands come to a wanted change of the sound.
//!
//! This is what "Closer to neutral" needs. No model uses it yet: it asks for how much one step of
//! each band changes at each frequency, which no source gives for the WH-1000XM4, and for a
//! measurement we may distribute (`docs/sound-presets.md`). Neither is guessed here.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "`closest` takes at most 4096 values of at most 100 000 and `i8` steps, so nothing here comes near the \
              ends of i64 or i128, and it divides only by the number of values, which is not 0"
)]

use std::ops::RangeInclusive;

use thiserror::Error;

/// The largest value taken, in thousandths of a dB: past anything a headphone does.
const MAX_MILLI_DB: i32 = 100_000;
/// The most frequencies taken.
const MAX_POINTS: usize = 4096;

/// Why nothing was computed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum FitError {
    /// No frequency, or too many.
    #[error("the measurement has no usable number of points")]
    Points,
    /// A band's response is not given at the same frequencies as the wanted change.
    #[error("a band's response does not match the measurement's points")]
    Mismatch,
    /// A value past 100 dB.
    #[error("a value is out of range")]
    OutOfRange,
    /// The range of steps is empty or does not hold 0.
    #[error("the range of steps does not hold 0")]
    Steps,
}

/// The nearest setting found, and what it leaves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fit<const N: usize> {
    /// The step of each band.
    pub steps: [i8; N],
    /// What is still missing at each frequency, in thousandths of a dB, apart from the overall
    /// level.
    pub remaining: Vec<i32>,
    /// The largest of them, as a size.
    pub largest: i32,
}

/// `N` times the sum of squares less the square of the sum: how uneven `rest` is. The overall
/// level does not count, since the volume control sets it.
fn unevenness(rest: &[i64]) -> i128 {
    let count = i128::try_from(rest.len()).unwrap_or(i128::MAX);
    let sum: i128 = rest.iter().map(|r| i128::from(*r)).sum();
    let squares: i128 = rest.iter().map(|r| i128::from(*r) * i128::from(*r)).sum();
    count * squares - sum * sum
}

/// The steps that bring the sound closest to `wanted`, the change asked for at each frequency in
/// thousandths of a dB. `per_step` is what one step of each band changes there. It is assumed that
/// steps add up; the search moves one band, or two together, while that makes the rest more even.
///
/// Whole steps of a few wide bands only come near a measured curve: show [`Fit::remaining`].
///
/// # Errors
/// [`FitError`].
pub fn closest<const N: usize>(
    wanted: &[i32],
    per_step: &[Vec<i32>; N],
    range: &RangeInclusive<i8>,
) -> Result<Fit<N>, FitError> {
    if wanted.is_empty() || wanted.len() > MAX_POINTS {
        return Err(FitError::Points);
    }
    if per_step.iter().any(|band| band.len() != wanted.len()) {
        return Err(FitError::Mismatch);
    }
    let mut values = wanted.iter().chain(per_step.iter().flatten());
    if values.any(|v| !(-MAX_MILLI_DB..=MAX_MILLI_DB).contains(v)) {
        return Err(FitError::OutOfRange);
    }
    if !range.contains(&0) {
        return Err(FitError::Steps);
    }

    let mut steps = [0_i8; N];
    let mut rest: Vec<i64> = wanted.iter().map(|w| i64::from(*w)).collect();
    let mut left = unevenness(&rest);
    // Each round makes a whole number smaller, so this ends.
    loop {
        let mut best: Option<([i8; N], Vec<i64>, i128)> = None;
        for next in neighbours(&steps, range) {
            let rest = remaining(wanted, per_step, &next);
            let cost = unevenness(&rest);
            if cost < best.as_ref().map_or(left, |(_, _, c)| *c) {
                best = Some((next, rest, cost));
            }
        }
        let Some(found) = best else { break };
        (steps, rest, left) = found;
    }

    let count = i64::try_from(rest.len()).unwrap_or(i64::MAX);
    let level = rest.iter().sum::<i64>() / count;
    let remaining: Vec<i32> = rest
        .iter()
        .map(|r| i32::try_from(r - level).unwrap_or(i32::MAX))
        .collect();
    let largest = remaining.iter().map(|r| r.saturating_abs()).max();
    Ok(Fit {
        steps,
        largest: largest.unwrap_or(0),
        remaining,
    })
}

fn remaining<const N: usize>(
    wanted: &[i32],
    per_step: &[Vec<i32>; N],
    steps: &[i8; N],
) -> Vec<i64> {
    let mut rest: Vec<i64> = wanted.iter().map(|w| i64::from(*w)).collect();
    for (band, step) in per_step.iter().zip(steps) {
        for (r, change) in rest.iter_mut().zip(band) {
            *r -= i64::from(*change) * i64::from(*step);
        }
    }
    rest
}

/// `steps` with one band moved by one, or two bands, inside `range`.
fn neighbours<const N: usize>(steps: &[i8; N], range: &RangeInclusive<i8>) -> Vec<[i8; N]> {
    let moved = |from: &[i8; N], band: usize, by: i8| {
        let mut to = *from;
        let value = to.get_mut(band)?;
        *value = value.checked_add(by).filter(|v| range.contains(v))?;
        Some(to)
    };
    let mut all = Vec::new();
    for band in 0..N {
        for by in [-1, 1] {
            let Some(one) = moved(steps, band, by) else {
                continue;
            };
            all.push(one);
            for other in band + 1..N {
                all.extend([-1, 1].into_iter().filter_map(|by| moved(&one, other, by)));
            }
        }
    }
    all
}
