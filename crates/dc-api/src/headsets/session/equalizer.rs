//! One band of an equalizer that is sent whole: the others go back as they were read, and must be the same afterwards.

use std::sync::atomic::Ordering;

use dc_protocol::headsets::guard::nova::{Bands as Full, Curve, gain, with_gain};
use dc_protocol::headsets::guard::{addressed, nine, pro_x_2};
use dc_protocol::headsets::models::{Extra, Family, Model};

use super::logitech::{gain_of, value_of};
use super::{Fault, Features, Talk};

/// An equalizer as it was read, in the form the headset has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Equalizer {
    /// Ten full bands of a Nova 7, 5 or 3.
    Full(Curve, Full),
    /// The own preset of a Nova Pro Wireless.
    Halves([u8; 10]),
    /// An Arctis 9.
    Nine(nine::Gains),
    /// A G933 or G935.
    Ten([i8; 10]),
    /// A PRO X 2.
    Few(pro_x_2::Gains),
    /// A G522, G325 or PRO X 3.
    Later(addressed::Bands),
    /// A `BlackShark` V3 X.
    Shark([i8; 10]),
}

/// The same gains with another one for band `n`.
fn put<T: Copy, const N: usize>(mut all: [T; N], n: usize, gain: T) -> Option<[T; N]> {
    *all.get_mut(n)? = gain;
    Some(all)
}

impl Equalizer {
    /// What band `n` has, as its setting counts it.
    fn value(&self, model: &Model, n: u8) -> Option<u8> {
        let at = usize::from(n);
        match self {
            Self::Full(_, bands) => gain(model, bands, n).map(|(value, _)| value),
            Self::Halves(gains) | Self::Nine(gains) => gains.get(at).copied(),
            Self::Ten(gains) => value_of(*gains.get(at)?).ok(),
            Self::Few(gains) => value_of(*gains.get(at)?).ok(),
            Self::Later(bands) => bands.gain(at),
            Self::Shark(gains) => super::razer_x::value_of(*gains.get(at)?),
        }
    }

    /// The same with another gain for band `n`, everything else as it is.
    fn with(self, model: &Model, n: u8, value: u8) -> Option<Self> {
        let at = usize::from(n);
        Some(match self {
            Self::Full(curve, bands) => Self::Full(curve, with_gain(model, bands, n, value)?),
            Self::Halves(gains) => Self::Halves(put(gains, at, value)?),
            Self::Nine(gains) => Self::Nine(put(gains, at, value)?),
            Self::Ten(gains) => Self::Ten(put(gains, at, gain_of(value).ok()?)?),
            Self::Few(gains) => Self::Few(put(gains, at, gain_of(value).ok()?)?),
            Self::Later(bands) => Self::Later(bands.with(at, value)?),
            Self::Shark(gains) => Self::Shark(put(gains, at, super::razer_x::gain_of(value)?)?),
        })
    }
}

/// Whether two bands are of the same equalizer.
pub(super) fn is_beside(one: Extra, other: Extra) -> bool {
    one.band().is_some() && std::mem::discriminant(&one) == std::mem::discriminant(&other)
}

impl Talk<'_> {
    /// The equalizer that the band `what` is of, as the headset has it now.
    fn equalizer(&mut self, known: &mut Features, what: Extra) -> Result<Equalizer, Fault> {
        match self.model.family {
            Family::NovaPro => self.nova_gains().map(Equalizer::Halves),
            Family::ArctisNine => self.nine_gains().map(Equalizer::Nine),
            Family::HidPp => self.logitech_gains(known).map(Equalizer::Ten),
            Family::Centurion => self.pro_x_2_gains(known).map(Equalizer::Few),
            Family::CenturionLater => self.later_bands(known).map(Equalizer::Later),
            Family::RazerFeature => self.razer_x_gains().map(Equalizer::Shark),
            Family::NovaPercent | Family::NovaFive => {
                let curve = super::nova_more::curve_of(what).ok_or(Fault::Missing)?;
                let bands = self.nova_bands(curve)?;
                Ok(Equalizer::Full(curve, bands))
            }
            Family::NovaElite
            | Family::GameBuds
            | Family::NovaSteps
            | Family::ArctisOne
            | Family::ArctisSeven
            | Family::ArctisPro
            | Family::CorsairVoid
            | Family::CorsairNew
            | Family::CloudTwo
            | Family::CloudThreeS
            | Family::CloudThree
            | Family::CloudAlpha
            | Family::AudezeMaxwell
            | Family::Inzone
            | Family::InzoneBuds
            | Family::Razer
            | Family::RazerListening
            | Family::RazerRemote
            | Family::RazerTells
            | Family::AstroThree
            | Family::AstroFour
            | Family::AstroFive => Err(Fault::Missing),
        }
    }

    /// Sends it whole, and waits until the headset can be asked for it again.
    fn send_equalizer(&mut self, known: &mut Features, all: &Equalizer) -> Result<(), Fault> {
        match all {
            Equalizer::Full(curve, bands) => self.send_curve(known, *curve, *bands),
            Equalizer::Halves(gains) => self.send_halves(known, *gains),
            Equalizer::Nine(gains) => self.nine_send(nine::Ask::SetGains(*gains)),
            Equalizer::Ten(gains) => self.send_ten(known, *gains),
            Equalizer::Few(gains) => self.send_few(known, *gains),
            Equalizer::Later(bands) => self.send_later(known, *bands),
            Equalizer::Shark(gains) => self.send_shark(*gains),
        }
    }

    /// Changes one band and returns what the headset then says it has. When anything beside it is not as it was, the old equalizer is sent
    /// once more and read again: [`Fault::ChangedMore`].
    pub(super) fn change_band(
        &mut self,
        known: &mut Features,
        what: Extra,
        value: u8,
    ) -> Result<u8, Fault> {
        let band = what.band().ok_or(Fault::Missing)?;
        let before = self.equalizer(known, what)?;
        let wanted = before.with(self.model, band, value);
        self.send_equalizer(known, &wanted.ok_or(Fault::Missing)?)?;
        match self.equalizer(known, what) {
            // The band itself may have kept its old gain, or have a third one: that is only not confirmed.
            Ok(after) if after.with(self.model, band, value) == wanted => {
                after.value(self.model, band).ok_or(Fault::Missing)
            }
            // What it has now cannot be its equalizer.
            Ok(_) | Err(Fault::Missing | Fault::Invalid(_)) => {
                let back = self.send_equalizer(known, &before);
                let back = back.and_then(|()| self.equalizer(known, what));
                if self.stop.load(Ordering::Relaxed) {
                    return Err(Fault::Refused);
                }
                Err(Fault::ChangedMore {
                    put_back: back == Ok(before),
                })
            }
            Err(fault) => Err(fault),
        }
    }
}
