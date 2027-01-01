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
