//! The settings of the later Logitech headsets: G522, G325 and PRO X 3 LIGHTSPEED.
//!
//! [`encode`] is the only way to the [`Frame`]s for them, and checks what is sent. They speak as a PRO X 2 does
//! ([`crate::headsets::centurion`]), but a frame starts with `50 23`, and the settings have later layouts. Two projects that do not
//! take it from each other have them: `HeadsetControl`, from captures of G HUB and from real headsets, and Solaar, from a real G522.
//! No code was copied.
//!
//! Not here: their volume limiter, their firmware, and feature 0601, which one of the two calls the light of the muted microphone and
//! the other the mute itself.

use super::{BRIDGE, Feature, Frame, Refusal, SOFTWARE_ID};
use crate::headsets::models::{Extra, Family, Model, Values};
use crate::wire::{Basis, Source};

/// What every frame starts with: the report, and the address of the headset.
pub(super) const START: [u8; 2] = [0x50, 0x23];

/// Feature: noise reduction of the microphone.
pub const NOISE: u16 = 0x0602;
/// Feature: how loud the microphone is.
pub const GAIN: u16 = 0x0611;
/// Feature: the equalizer.
pub const EQUALIZER: u16 = 0x020D;
/// Its bands.
pub const BANDS: usize = 10;
/// A band: its frequency, its width and its gain, each in the bytes of the headset.
const BAND: usize = 5;
/// The bytes of all of them.
pub const ALL: usize = BANDS * BAND;
/// The highest gain, which is +6 dB in steps of 0.05; 0 is -6 dB.
pub const LOUDEST: u8 = 240;
/// The highest level of the sidetone.
pub const SIDETONE_MAX: u8 = 9;
/// The first version of the sidetone and of the equalizer that has the layout here.
pub const FROM_VERSION: u8 = 2;

/// The times of the power-off timer as the headset has them: the first is the timer, and one with lights has two more for these.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Times {
    /// Only the timer.
    One(u8),
    /// The timer, then after how long the lights are dimmed and go out.
    Three([u8; 3]),
}

impl Times {
    /// Reads them. `None` for another layout.
    #[must_use]
    pub const fn read(answer: &[u8]) -> Option<Self> {
        match *answer {
            [timer] => Some(Self::One(timer)),
            [timer, dim, dark] => Some(Self::Three([timer, dim, dark])),
            _ => None,
        }
    }

    /// The minutes until it switches off.
    #[must_use]
    pub const fn minutes(self) -> u8 {
        match self {
            Self::One(timer) | Self::Three([timer, _, _]) => timer,
        }
    }

    /// The same with another timer.
    #[must_use]
    pub const fn with(self, minutes: u8) -> Self {
        match self {
            Self::One(_) => Self::One(minutes),
            Self::Three([_, dim, dark]) => Self::Three([minutes, dim, dark]),
        }
    }
}

/// The equalizer as the headset has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bands([u8; ALL]);

impl Bands {
    /// Reads the answer to [`Ask::Bands`]: which equalizer it is, and the bands. `None` for another layout, fewer bands, or a gain that
    /// it cannot have.
    #[must_use]
    pub fn read(answer: &[u8]) -> Option<Self> {
        let [0, bands @ ..] = answer else {
            return None;
        };
        let all = Self(*bands.first_chunk()?);
        let known = (0..BANDS).all(|n| all.gain(n).is_some() && all.hertz(n).is_some());
        known.then_some(all)
    }

    fn band(&self, n: usize) -> Option<[u8; BAND]> {
        self.0.as_chunks::<BAND>().0.get(n).copied()
    }

    /// The gain of a band, in steps of 0.05 dB from -6 dB.
    #[must_use]
    pub fn gain(&self, n: usize) -> Option<u8> {
        let [_, _, _, 0, gain] = self.band(n)? else {
            return None;
        };
        (gain <= LOUDEST).then_some(gain)
    }

    /// The frequency of a band.
    #[must_use]
    pub fn hertz(&self, n: usize) -> Option<u16> {
        let [high, low, ..] = self.band(n)?;
        Some(u16::from_be_bytes([high, low])).filter(|hertz| *hertz != 0)
    }

    /// The same with another gain in one band; everything else stays as it is.
    #[must_use]
    pub fn with(mut self, n: usize, gain: u8) -> Option<Self> {
        let band = self.0.as_chunks_mut::<BAND>().0.get_mut(n)?;
        let [_, _, _, high, low] = band;
        (*high, *low) = (0, gain);
        (gain <= LOUDEST).then_some(self)
    }
}

/// What can be asked. Nothing else makes a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// At which place the headset has a feature.
    Find(u16),
    /// The sidetone.
    Sidetone,
    /// Another level, for the microphone that the answer named.
    SetSidetone {
        /// Its number.
        microphone: u8,
        /// The level.
        level: u8,
    },
    /// The power-off timer.
    Times,
    /// Another one.
    SetTimes(Times),
    /// The range of the equalizer.
    Range,
    /// Which equalizer is in use.
    InUse,
    /// The bands of the first one.
    Bands,
    /// Sets them.
    SetBands(Bands),
    /// How loud the microphone can be.
    GainRange,
    /// How loud it is.
    Gain,
    /// Another gain, in decibels.
    SetGain(i8),
    /// Whether the noise reduction is on.
    Noise,
    /// Switches it.
    SetNoise(bool),
}

impl Ask {
    /// The feature and the function of it.
    #[must_use]
    pub const fn command(self) -> (u16, u8) {
        match self {
            Self::Find(_) => (0, 0),
            Self::Sidetone => (super::FEATURE_VOICE, 0),
            Self::SetSidetone { .. } => (super::FEATURE_VOICE, 1),
            Self::Times => (super::FEATURE_TIMER, 0),
            Self::SetTimes(_) => (super::FEATURE_TIMER, 1),
            Self::Range => (EQUALIZER, 0),
            Self::InUse => (EQUALIZER, 3),
            Self::Bands => (EQUALIZER, 1),
            Self::SetBands(_) => (EQUALIZER, 2),
            Self::GainRange => (GAIN, 0),
            Self::Gain => (GAIN, 1),
            Self::SetGain(_) => (GAIN, 2),
            Self::Noise => (NOISE, 0),
            Self::SetNoise(_) => (NOISE, 1),
        }
    }

    /// Whether it changes something.
    #[must_use]
    pub const fn changes(self) -> bool {
        match self {
            Self::SetSidetone { .. }
            | Self::SetTimes(_)
            | Self::SetBands(_)
            | Self::SetGain(_)
            | Self::SetNoise(_) => true,
            Self::Find(_)
            | Self::Sidetone
            | Self::Times
            | Self::Range
            | Self::InUse
            | Self::Bands
            | Self::GainRange
            | Self::Gain
            | Self::Noise => false,
        }
    }
}

/// A command we send.
#[derive(Debug, Clone, Copy)]
pub struct Sent {
    /// The feature.
    pub feature: u16,
    /// The function of it.
    pub function: u8,
    /// What it is.
    pub name: &'static str,
    /// What it rests on.
    pub basis: Basis,
}

macro_rules! two {
    ($feature:literal, $function:literal, $name:literal, $hc:literal, $solaar:literal) => {
        Sent {
            feature: $feature,
            function: $function,
            name: $name,
            basis: Basis::Separate([
                Source::Command {
                    name: $name,
                    id: $feature,
                    url: concat!(
                        "https://github.com/Sapd/HeadsetControl/blob/17fc34ffe23904e6396646e036d8133670608d3e/",
                        $hc
                    ),
                    date: "2026-12-28",
                },
                Source::Command {
                    name: $name,
                    id: $feature,
                    url: concat!(
                        "https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/",
                        $solaar
                    ),
                    date: "2026-12-28",
                },
            ]),
        }
    };
}
/// Read only, by Solaar alone: a wrong answer closes the setting.
macro_rules! seen {
    ($feature:literal, $function:literal, $name:literal, $solaar:literal) => {
        Sent {
            feature: $feature,
            function: $function,
            name: $name,
            basis: Basis::Seen(Source::Command {
                name: $name,
                id: $feature,
                url: concat!(
                    "https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/",
                    $solaar
                ),
                date: "2026-12-28",
            }),
        }
    };
}

/// Every command.
#[rustfmt::skip]
pub static SENT: &[Sent] = &[
    two!(0x0604, 0, "sidetone", "lib/devices/protocols/logitech_centurion_headset.hpp#L172-L211", "settings_templates.py#L1705-L1767"),
    two!(0x0604, 1, "set the sidetone", "lib/devices/protocols/logitech_centurion_headset.hpp#L138-L170", "settings_templates.py#L1705-L1767"),
    two!(0x0108, 0, "power-off timer", "lib/devices/protocols/logitech_centurion_protocol.hpp#L191-L235", "settings_templates.py#L1833-L1897"),
    two!(0x0108, 1, "set the power-off timer", "lib/devices/protocols/logitech_centurion_protocol.hpp#L191-L235", "settings_templates.py#L1833-L1897"),
    seen!(0x020D, 0, "equalizer, range", "advanced_para_eq.py#L72-L135"),
    seen!(0x020D, 3, "equalizer, the one in use", "advanced_para_eq.py#L168-L178"),
    seen!(0x020D, 1, "equalizer, bands", "advanced_para_eq.py#L181-L224"),
    two!(0x020D, 2, "equalizer, set the bands", "lib/devices/protocols/logitech_centurion_headset.hpp#L322-L345", "settings_templates.py#L1983-L2021"),
    seen!(0x0611, 0, "microphone, range", "settings_templates.py#L1769-L1820"),
    seen!(0x0611, 1, "microphone level", "settings_templates.py#L1769-L1820"),
    two!(0x0611, 2, "set the microphone level", "lib/devices/logitech_gpro_x3_lightspeed.hpp#L28-L31", "settings_templates.py#L1769-L1820"),
    two!(0x0602, 0, "noise reduction", "lib/devices/logitech_g325_lightspeed.hpp#L141-L155", "settings_templates.py#L1679-L1684"),
    two!(0x0602, 1, "set the noise reduction", "lib/devices/logitech_g325_lightspeed.hpp#L122-L139", "settings_templates.py#L1679-L1684"),
];

/// Whether the answer to [`Ask::Range`] is the range of [`LOUDEST`]: -6 to 6 dB in 241 steps.
#[must_use]
pub const fn is_known_range(answer: &[u8]) -> bool {
    matches!(answer, [_, _, 0xFA, 6, 0, 0xF1, ..])
}

/// The number of the microphone and the level, from the answer to [`Ask::Sidetone`]: how many there are, the number of the first, a byte
/// nobody can name, the level.
#[must_use]
pub const fn sidetone(answer: &[u8]) -> Option<(u8, u8)> {
    match *answer {
        [1, microphone, _, level, ..] => Some((microphone, level)),
        _ => None,
    }
}

/// The lowest and highest gain of the microphone that this model is offered.
#[must_use]
pub fn gains_of(model: &Model) -> Option<(i8, i8)> {
    match model.extra(Extra::MicrophoneLevel)?.values {
        Values::Decibels { min, max, .. } => Some((min, max)),
        Values::Named(_) | Values::Switch | Values::Level { .. } | Values::Balance { .. } => None,
    }
}

/// The parameters, when the model is offered this.
fn parameters(model: &Model, ask: Ask) -> Option<Vec<u8>> {
    let has = |what| model.extra(what).is_some();
    let equalizer = has(Extra::Band(0));
    let gains = gains_of(model);
    let asked = match ask {
        Ask::Find(id) => id.to_be_bytes().to_vec(),
        Ask::SetSidetone { microphone, level } => {
            let fits = microphone <= 1 && level <= SIDETONE_MAX;
            fits.then_some(vec![microphone, 0xFF, level])?
        }
        Ask::SetTimes(times) if !model.power_off_choices.contains(&times.minutes()) => return None,
        Ask::SetTimes(Times::One(timer)) => vec![timer],
        Ask::SetTimes(Times::Three(all)) => all.to_vec(),
        Ask::Range | Ask::InUse | Ask::Bands | Ask::SetBands(_) if !equalizer => return None,
        Ask::InUse => vec![0],
        Ask::Bands => vec![0, 0],
        Ask::SetBands(Bands(all)) => [&[0; 3][..], &all].concat(),
        Ask::GainRange | Ask::Gain => gains.map(|_| Vec::new())?,
        Ask::SetGain(gain) => {
            let (low, high) = gains?;
            let fits = (low..=high).contains(&gain);
            fits.then_some(vec![gain.cast_unsigned()])?
        }
        Ask::Noise | Ask::SetNoise(_) if !has(Extra::NoiseFilter) => return None,
        Ask::Sidetone | Ask::Times | Ask::Range | Ask::Noise => Vec::new(),
        Ask::SetNoise(on) => vec![u8::from(on)],
    };
    Some(asked)
}

/// Makes the frame for `ask`; `feature` is where this headset said that it has the feature.
///
/// # Errors
/// [`Refusal`] for another model, a feature that is not used here, and a value that is not offered.
pub fn encode(model: &Model, ask: Ask, feature: Option<Feature>) -> Result<Frame, Refusal> {
    let not_here = Refusal::NotOnModel(super::NO_QUESTION);
    if model.family != Family::CenturionLater || !model.sidetone.is_change() {
        return Err(not_here);
    }
    let (id, function) = ask.command();
    let command = |id: u16, function: u8| (u32::from(id) << 8) | u32::from(function);
    let index = if let Ask::Find(wanted) = ask {
        if !SENT.iter().any(|s| s.feature == wanted) {
            return Err(Refusal::NotListed(command(wanted, 0)));
        }
        0
    } else {
        if !SENT
            .iter()
            .any(|s| (s.feature, s.function) == (id, function))
        {
            return Err(Refusal::NotListed(command(id, function)));
        }
        let later = matches!(id, super::FEATURE_VOICE | EQUALIZER);
        let found = feature.filter(|f| f.id == id && f.index != 0);
        let found = found.filter(|f| !later || f.version >= FROM_VERSION);
        found.ok_or(not_here)?.index
    };
    let value = Refusal::Value(command(id, function));
    let about = parameters(model, ask).ok_or(value)?;
    let asked = [&[0, index, (function << 4) | SOFTWARE_ID][..], &about].concat();
    let length = u8::try_from(asked.len()).map_err(|_| value)?;
    let whole = length.checked_add(5).ok_or(value)?;
    let head = [whole, 0, BRIDGE, 0x10 | SOFTWARE_ID, 0, length];
    Ok(Frame {
        bytes: [&START[..], &head, &asked].concat(),
    })
}

#[cfg(test)]
mod tests;
