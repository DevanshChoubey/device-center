//! The loudest point of a profile's frequency response, and the preamp that keeps it at or below
//! 0 dB.
//!
//! All in integers (rule A8), Q32 fixed point. The filters are the Audio EQ Cookbook biquads
//! `PipeWire` runs; each is its analog prototype read at `x = tan(π f/fs) / tan(π f0/fs)` (the
//! bilinear transform), where its power gain is a ratio of polynomials in `x²`:
//!
//! - peaking: `((1−x²)² + x²A²/Q²) / ((1−x²)² + x²/(A²Q²))`
//! - low shelf: `A²((A−x²)² + A x²/Q²) / ((1−Ax²)² + A x²/Q²)`
//! - high shelf: `A²((1−Ax²)² + A x²/Q²) / ((A−x²)² + A x²/Q²)`
//!
//! with `A = 10^(gain/40)`; shelves run with `1/Q² = 2`.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "fixed point with every input bounded by the parser and every product saturating"
)]

use super::profile::{Filter, FilterKind, Profile, ProfileError};

const ONE: i128 = 1 << 32;
/// π and log₂10, in Q32.
const PI: i128 = 13_493_037_705;
const LOG2_10: i128 = 14_267_572_527;
/// `x²` is capped here: far beyond any filter's effect, and no product overflows.
const X2_MAX: i128 = ONE << 20;
/// The power gain is capped at 200 dB, so products cannot overflow.
const POWER_MAX: i128 = ONE * 100_000_000_000_000_000_000;
/// The rates the graph or a headset link may run at.
const RATES: [i64; 8] = [
    8000, 16_000, 32_000, 44_100, 48_000, 88_200, 96_000, 192_000,
];
/// Ours is this much below the peak, for the rounding and the sampling of frequencies.
const MARGIN: i64 = 100;
/// The lowest preamp: a profile needing more is refused.
const LOWEST: i64 = -40_000;

fn mul(a: i128, b: i128) -> i128 {
    a.saturating_mul(b) >> 32
}

fn div(a: i128, b: i128) -> i128 {
    a.saturating_mul(ONE).checked_div(b).unwrap_or(POWER_MAX)
}

fn sqrt(a: i128) -> i128 {
    a.max(0)
        .saturating_mul(ONE)
        .unsigned_abs()
        .isqrt()
        .cast_signed()
}

/// `10^(numerator/denominator)`, for a result below about 2^90.
fn pow10(numerator: i64, denominator: i64) -> i128 {
    let exponent = LOG2_10
        .saturating_mul(i128::from(numerator))
        .checked_div(i128::from(denominator))
        .unwrap_or(0);
    let (whole, fraction) = (exponent >> 32, exponent & (ONE - 1));
    let mut result = ONE;
    let mut root = 2 * ONE;
    for bit in (0..32).rev() {
        root = sqrt(root);
        if fraction & (1 << bit) != 0 {
            result = mul(result, root);
        }
    }
    let shift = u32::try_from(whole.unsigned_abs().min(90)).unwrap_or(90);
    if whole < 0 {
        result >> shift
    } else {
        result.saturating_mul(1 << shift)
    }
}

/// `tan(π f/fs)` for `0 ≤ f < fs/2`, `f` in millihertz.
fn tan(freq: i64, rate: i64) -> i128 {
    let angle = PI.saturating_mul(i128::from(freq)) / i128::from(rate.saturating_mul(1000).max(1));
    let square = mul(angle, angle);
    // Taylor series of sine and cosine; the angle is below π/2.
    let (mut sine, mut cosine) = (angle, ONE);
    let (mut s, mut c) = (angle, ONE);
    for k in 1..=10i128 {
        s = -mul(s, square) / (2 * k * (2 * k + 1));
        c = -mul(c, square) / ((2 * k - 1) * 2 * k);
        sine += s;
        cosine += c;
    }
    div(sine, cosine.max(1))
}

/// One filter at one rate, ready to be read at any frequency.
struct Section {
    kind: FilterKind,
    /// `tan(π f0/fs)`; `None` when `f0` is at or above half the rate.
    centre: Option<i128>,
    /// `A` and `A²`.
    a: i128,
    a2: i128,
    /// `1/Q²`.
    inverse_q2: i128,
}

impl Section {
    fn new(f: &Filter, rate: i64) -> Self {
        let q = i128::from(f.q).saturating_mul(ONE) / 1000;
        Self {
            kind: f.kind,
            centre: (f.freq < rate.saturating_mul(500)).then(|| tan(f.freq, rate)),
            a: pow10(f.gain, 40_000),
            a2: pow10(f.gain, 20_000),
            inverse_q2: match f.kind {
                FilterKind::Peaking => div(ONE, mul(q, q)),
                FilterKind::LowShelf | FilterKind::HighShelf => 2 * ONE,
            },
        }
    }

    /// The power gain where `tan(π f/fs)` is `t` (`None`: at half the rate).
    fn power(&self, t: Option<i128>) -> i128 {
        let Some(centre) = self.centre else {
            // What PipeWire runs then: a low shelf is a flat gain, the others do nothing.
            return match self.kind {
                FilterKind::LowShelf => mul(self.a2, self.a2),
                FilterKind::Peaking | FilterKind::HighShelf => ONE,
            };
        };
        let x2 = t.map_or(X2_MAX, |t| {
            let x = div(t, centre.max(1)).min(ONE << 26);
            mul(x, x).min(X2_MAX)
        });
        let square = |v: i128| mul(v, v);
        let x2q = mul(x2, self.inverse_q2);
        match self.kind {
            FilterKind::Peaking => {
                let base = square(ONE - x2);
                div(base + mul(x2q, self.a2), base + div(x2q, self.a2))
            }
            FilterKind::LowShelf => {
                let damp = mul(self.a, x2q);
                let top = square(self.a - x2) + damp;
                mul(self.a2, div(top, square(ONE - mul(self.a, x2)) + damp))
            }
            FilterKind::HighShelf => {
                let damp = mul(self.a, x2q);
                let top = square(ONE - mul(self.a, x2)) + damp;
                mul(self.a2, div(top, square(self.a - x2) + damp))
            }
        }
    }
}

/// The frequencies looked at, in millihertz: 1/48 octave from 10 Hz, and every filter's own.
fn frequencies(filters: &[Filter]) -> Vec<i64> {
    // 2^(1/48) in millionths is 1_014_545.
    let grid = std::iter::successors(Some(10_000i64), |f| {
        Some(f.saturating_mul(1_014_545) / 1_000_000).filter(|f| *f < 96_000_000)
    });
    std::iter::once(0)
        .chain(grid)
        .chain(filters.iter().map(|f| f.freq))
        .collect()
}

/// The largest boost of the filters together, in thousandths of a dB (0 when they only cut).
pub(crate) fn peak(filters: &[Filter]) -> i64 {
    let frequencies = frequencies(filters);
    let mut highest = ONE;
    for rate in RATES {
        let sections: Vec<Section> = filters.iter().map(|f| Section::new(f, rate)).collect();
        let points = frequencies
            .iter()
            .filter(|f| **f < rate.saturating_mul(500))
            .map(|f| Some(tan(*f, rate)))
            .chain([None]);
        for t in points {
            let power = sections
                .iter()
                .fold(ONE, |total, s| mul(total, s.power(t)).min(POWER_MAX));
            highest = highest.max(power);
        }
    }
    // The smallest m (thousandths of a dB) with 10^(m/10000) at least the highest power.
    let (mut low, mut high) = (0i64, 200_000i64);
    while low < high {
        let middle = i64::midpoint(low, high);
        if pow10(middle, 10_000) >= highest {
            high = middle;
        } else {
            low = middle.saturating_add(1);
        }
    }
    low
}

/// The preamp to run `profile` with: never above 0, never above the file's own, and at least as
/// low as the filters' peak.
pub(crate) fn safe_preamp(profile: &Profile) -> Result<i64, ProfileError> {
    let peak = peak(&profile.filters);
    let ours = if peak > 0 {
        -peak.saturating_add(MARGIN)
    } else {
        0
    };
    let preamp = profile.preamp.min(ours).min(0);
    if preamp < LOWEST {
        Err(ProfileError::TooLoud)
    } else {
        Ok(preamp)
    }
}

/// The linear factor of `preamp`, in millionths, rounded down (never louder than asked).
pub(crate) fn linear_millionths(preamp: i64) -> i64 {
    // One part in 2^28 is added first, so an exact power of ten is not rounded a step down.
    let factor = pow10(preamp.min(0), 20_000);
    let millionths = (factor + 16).saturating_mul(1_000_000) >> 32;
    i64::try_from(millionths).unwrap_or(0).min(1_000_000)
}
