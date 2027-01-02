//! The equalizers of the person's own that the earbuds say back: which form a model takes, and how it is read and written. Each
//! form has its sources at its module ([`super::tozo_eq`], [`super::onemore_eq`]).

use super::eq::Curve;
use super::models::Model;
use super::{Ask, motorola_eq, onemore_eq, tozo_eq};

/// The form of a model's curve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// TOZO's.
    Tozo(tozo_eq::Kind),
    /// 1MORE's, with the model's bands.
    OneMore(&'static onemore_eq::Bands),
    /// Motorola's, with so many bands.
    Motorola(usize),
}

/// The form `model` takes, if its earbuds say their curve.
#[must_use]
pub fn form(model: &Model) -> Option<Form> {
    tozo_eq::kind(model)
        .map(Form::Tozo)
        .or_else(|| onemore_eq::bands(model).map(Form::OneMore))
        .or_else(|| motorola_eq::bands(model).map(Form::Motorola))
}

impl Form {
    /// The question for the curve.
    #[must_use]
    pub fn question(self) -> Ask {
        match self {
            Self::Tozo(kind) => Ask::read(kind.question()),
            Self::OneMore(bands) => bands.question(),
            Self::Motorola(_) => motorola_eq::question(),
        }
    }

    /// The curve and each band's frequency, in tenths of a hertz, of an answer to `command`; `None` for another message or shape.
    #[must_use]
    pub fn read(self, command: u16, payload: &[u8]) -> Option<(Curve, Vec<u32>)> {
        if command != self.question().command {
            return None;
        }
        match self {
            Self::Tozo(kind) => tozo_eq::read(kind, payload),
            Self::OneMore(bands) => bands.read(payload),
            Self::Motorola(bands) => motorola_eq::read(bands, payload),
        }
    }

    /// The change to `curve`, built on `last`, the payload the earbuds last answered with.
    #[must_use]
    pub fn change(self, curve: &Curve, last: &[u8]) -> Option<Ask> {
        match self {
            Self::Tozo(kind) => tozo_eq::change(kind, curve, last),
            Self::OneMore(bands) => bands.change(curve, last),
            Self::Motorola(bands) => motorola_eq::change(bands, curve, last),
        }
    }

    /// The write that gives the earbuds the curve of the answer `before` again, byte for byte; `None` where that answer is
    /// no curve, or has a band past the app's range.
    #[must_use]
    pub fn put_back(self, before: &[u8]) -> Option<Ask> {
        match self {
            Self::Tozo(kind) => tozo_eq::put_back(kind, before),
            Self::OneMore(bands) => bands.put_back(before),
            Self::Motorola(bands) => motorola_eq::put_back(bands, before),
        }
    }

    /// Everything in the answer `payload` that makes the curve what it is: gains, frequencies and Qs, without the byte that
    /// says to save it. Two answers with one mark are one curve.
    #[must_use]
    pub fn mark(self, payload: &[u8]) -> Vec<u8> {
        let whole = match self {
            Self::Tozo(tozo_eq::Kind::Ten) => payload.get(..20),
            Self::Tozo(tozo_eq::Kind::Senior) | Self::OneMore(_) | Self::Motorola(_) => None,
        };
        whole.unwrap_or(payload).to_vec()
    }

    /// [`Self::mark`] of the answer that the write `payload` leaves.
    #[must_use]
    pub fn mark_of_write(self, payload: &[u8]) -> Vec<u8> {
        match self {
            // The senior curve's write starts with the save byte.
            Self::Tozo(tozo_eq::Kind::Senior) => payload.get(1..).unwrap_or_default().to_vec(),
            Self::Tozo(tozo_eq::Kind::Ten) | Self::OneMore(_) | Self::Motorola(_) => {
                self.mark(payload)
            }
        }
    }

    /// Whether the answers `one` and `other` have the same bytes where the gains are, whatever the rest says.
    #[must_use]
    pub fn same_gains(self, one: &[u8], other: &[u8]) -> bool {
        let gains = |payload: &[u8]| -> Option<Vec<u8>> {
            let picked = match self {
                Self::Tozo(tozo_eq::Kind::Ten) => payload.get(..10)?.to_vec(),
                Self::Tozo(tozo_eq::Kind::Senior) => {
                    payload.as_chunks::<4>().0.iter().map(|b| b[2]).collect()
                }
                Self::OneMore(_) => payload
                    .as_chunks::<7>()
                    .0
                    .iter()
                    .flat_map(|[_, g0, g1, ..]| [*g0, *g1])
                    .collect(),
                Self::Motorola(_) => payload
                    .get(13..)?
                    .as_chunks::<16>()
                    .0
                    .iter()
                    .flat_map(|record| record.get(4..8).unwrap_or_default().to_vec())
                    .collect(),
            };
            Some(picked)
        };
        gains(one).is_some_and(|one| gains(other) == Some(one))
    }

    /// The lowest and highest gain and the step of a moved band, in tenths of a dB.
    #[must_use]
    pub const fn range(self) -> (i8, i8, i8) {
        match self {
            Self::Tozo(_) => (
                -tozo_eq::MAX_TENTHS,
                tozo_eq::MAX_TENTHS,
                tozo_eq::STEP_TENTHS,
            ),
            Self::OneMore(_) => (
                -onemore_eq::MAX_TENTHS,
                onemore_eq::MAX_TENTHS,
                onemore_eq::STEP_TENTHS,
            ),
            Self::Motorola(bands) => (
                motorola_eq::max_tenths(bands).wrapping_neg(),
                motorola_eq::max_tenths(bands),
                motorola_eq::STEP_TENTHS,
            ),
        }
    }
}
