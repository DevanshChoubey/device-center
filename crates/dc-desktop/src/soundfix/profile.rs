//! The `ParametricEQ.txt` file AutoEq-style tools write (Equalizer APO filter lines). Their
//! `GraphicEQ.txt` is recognised only to say so. The file is untrusted: its size, line
//! count and every number are bounded, and errors name a line number, never its text.
//!
//! All numbers are integers in thousandths (rule A8).

use std::fmt::Write as _;
use std::ops::RangeInclusive;

/// A larger file is not read.
pub const MAX_PROFILE_BYTES: usize = 64 * 1024;
/// The most filters a profile may hold.
pub(super) const MAX_FILTERS: usize = 32;

/// Thousandths: 10 to 24000 Hz.
const FREQ: RangeInclusive<i64> = 10_000..=24_000_000;
/// ±20 dB, the most `PipeWire`'s biquad gain control names (1.0.5 `builtin_plugin.c`).
const GAIN: RangeInclusive<i64> = -20_000..=20_000;
/// 0.1 to 10, the most `PipeWire`'s biquad Q control names.
const Q: RangeInclusive<i64> = 100..=10_000;
/// `PipeWire`'s shelves ignore Q and run with slope 1, which is Q 0.707 (1.0.5 and 1.2.0
/// `biquad.c`), so only that is accepted.
const SHELF_Q: RangeInclusive<i64> = 690..=720;
const PREAMP: RangeInclusive<i64> = -40_000..=20_000;

/// A filter's shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterKind {
    /// A bell around a frequency (`PK`).
    Peaking,
    /// Everything below a frequency (`LSC`).
    LowShelf,
    /// Everything above a frequency (`HSC`).
    HighShelf,
}

impl FilterKind {
    fn code(self) -> &'static str {
        match self {
            Self::Peaking => "PK",
            Self::LowShelf => "LSC",
            Self::HighShelf => "HSC",
        }
    }
}

/// One filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Filter {
    /// Its shape.
    pub kind: FilterKind,
    /// Frequency in millihertz.
    pub freq: i64,
    /// Gain in thousandths of a dB.
    pub gain: i64,
    /// Q in thousandths.
    pub q: i64,
}

/// A parametric profile whose every number is within range.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    /// The file's preamp in thousandths of a dB (0 when it names none).
    pub preamp: i64,
    /// The filters, in file order; those marked `OFF` are left out.
    pub filters: Vec<Filter>,
}

/// Why a file was refused. Line numbers start at 1; the file's text is never repeated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ProfileError {
    /// Larger than [`MAX_PROFILE_BYTES`].
    #[error("the file is too large to be an equalizer profile")]
    TooLarge,
    /// Not UTF-8 text.
    #[error("the file is not a text file")]
    NotText,
    /// Nothing to apply in it.
    #[error("the file holds no filters")]
    Empty,
    /// A line that is not part of either format.
    #[error("line {0} is not a line of a ParametricEQ.txt or GraphicEQ.txt file")]
    Line(usize),
    /// A number outside what is accepted.
    #[error("line {0}: a number is out of range (gain ±20 dB, 10 to 24000 Hz, Q 0.1 to 10)")]
    Range(usize),
    /// A shelf with a Q this computer's filter cannot make.
    #[error("line {0}: only shelf filters with Q 0.70 can be applied on this computer")]
    ShelfQ(usize),
    /// Too many filters.
    #[error("the file holds too many filters")]
    TooMany,
    /// A `GraphicEQ.txt` file.
    #[error("this is a GraphicEQ file; choose the ParametricEQ.txt instead")]
    GraphicEq,
    /// Loud enough that no safe preamp exists.
    #[error("the filters boost more than 40 dB together, so they cannot be applied safely")]
    TooLoud,
}

/// A decimal number as thousandths. Digits past the third place are dropped; no exponent, no
/// `inf`, no `nan`. A number too long to hold saturates, so the range check refuses it.
fn number(text: &str) -> Option<i64> {
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let all_digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if whole.is_empty() || !all_digits(whole) || !all_digits(fraction) {
        return None;
    }
    let mut value: i64 = 0;
    for b in whole
        .bytes()
        .chain(fraction.bytes().chain(b"000".iter().copied()).take(3))
    {
        value = value
            .saturating_mul(10)
            .saturating_add(i64::from(b.saturating_sub(b'0')));
    }
    Some(if negative {
        value.saturating_neg()
    } else {
        value
    })
}

fn ranged(text: &str, range: RangeInclusive<i64>, line: usize) -> Result<i64, ProfileError> {
    let value = number(text).ok_or(ProfileError::Line(line))?;
    if range.contains(&value) {
        Ok(value)
    } else {
        Err(ProfileError::Range(line))
    }
}

/// The words of a filter line after its `Filter N:`; `None` for a filter that is off.
fn filter(words: &[&str], line: usize) -> Result<Option<Filter>, ProfileError> {
    match words {
        ["OFF", ..] => Ok(None),
        ["ON", kind, "Fc", freq, "Hz", "Gain", gain, "dB", "Q", q] => {
            let kind = match *kind {
                "PK" => FilterKind::Peaking,
                "LSC" => FilterKind::LowShelf,
                "HSC" => FilterKind::HighShelf,
                _ => return Err(ProfileError::Line(line)),
            };
            let filter = Filter {
                kind,
                freq: ranged(freq, FREQ, line)?,
                gain: ranged(gain, GAIN, line)?,
                q: ranged(q, Q, line)?,
            };
            match kind {
                FilterKind::LowShelf | FilterKind::HighShelf if !SHELF_Q.contains(&filter.q) => {
                    Err(ProfileError::ShelfQ(line))
                }
                FilterKind::Peaking | FilterKind::LowShelf | FilterKind::HighShelf => {
                    Ok(Some(filter))
                }
            }
        }
        _ => Err(ProfileError::Line(line)),
    }
}

/// Reads a `ParametricEQ.txt` file.
///
/// # Errors
/// [`ProfileError`].
pub fn parse(bytes: &[u8]) -> Result<Profile, ProfileError> {
    if bytes.len() > MAX_PROFILE_BYTES {
        return Err(ProfileError::TooLarge);
    }
    let text = std::str::from_utf8(bytes).map_err(|_| ProfileError::NotText)?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut preamp = None;
    let mut filters = Vec::new();
    let mut lines = 0usize;
    for (line, content) in (1usize..).zip(text.lines()) {
        let content = content.trim();
        if content.is_empty() || content.starts_with('#') {
            continue;
        }
        if content.starts_with("GraphicEQ:") {
            return Err(ProfileError::GraphicEq);
        }
        if let Some(rest) = content.strip_prefix("Preamp:") {
            let words: Vec<&str> = rest.split_whitespace().collect();
            let ([value, "dB"], None) = (words.as_slice(), preamp) else {
                return Err(ProfileError::Line(line));
            };
            preamp = Some(ranged(value, PREAMP, line)?);
        } else if let Some((number, rest)) = content
            .strip_prefix("Filter")
            .and_then(|rest| rest.split_once(':'))
        {
            if !number.trim().bytes().all(|b| b.is_ascii_digit()) {
                return Err(ProfileError::Line(line));
            }
            lines = lines.saturating_add(1);
            if lines > MAX_FILTERS {
                return Err(ProfileError::TooMany);
            }
            let words: Vec<&str> = rest.split_whitespace().collect();
            filters.extend(filter(&words, line)?);
        } else {
            return Err(ProfileError::Line(line));
        }
    }
    if filters.is_empty() {
        return Err(ProfileError::Empty);
    }
    Ok(Profile {
        preamp: preamp.unwrap_or(0),
        filters,
    })
}

impl Profile {
    /// The profile as `ParametricEQ.txt` text, written from the numbers alone.
    pub fn text(&self) -> String {
        let mut out = format!("Preamp: {} dB\n", decimal(self.preamp));
        for (number, f) in (1usize..).zip(&self.filters) {
            let _ = writeln!(
                out,
                "Filter {number}: ON {} Fc {} Hz Gain {} dB Q {}",
                f.kind.code(),
                decimal(f.freq),
                decimal(f.gain),
                decimal(f.q),
            );
        }
        out
    }
}

/// Thousandths written as a decimal number with three places.
pub(crate) fn decimal(milli: i64) -> String {
    let sign = if milli < 0 { "-" } else { "" };
    let abs = milli.unsigned_abs();
    format!("{sign}{}.{:03}", abs / 1000, abs % 1000)
}
