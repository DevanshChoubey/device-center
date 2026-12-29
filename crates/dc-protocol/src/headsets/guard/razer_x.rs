//! What the receiver of a Razer `BlackShark` V3 X may be sent. It has a frame of its own, in feature report 7.
//!
//! [`encode`] is the only way to a [`Frame`] for it, and checks the finished bytes against [`SENT`]. The sources are in
//! `docs/headset-id-audit.md`, "Razer".

use super::razer::xor;
use super::{Frame, Refusal};
use crate::headsets::models::{Family, Model};
use crate::wire::{Basis, Source};

/// The feature report of questions and answers.
pub const REPORT: u8 = 0x07;
/// The whole report, with its number.
const LENGTH: usize = 64;

/// The loudest sidetone.
pub const SIDETONE_MAX: u8 = 15;
/// The power-off times that were seen, in minutes.
pub const MINUTES: &[u8] = &[30, 45, 60];

/// How many bands its equalizer has, and their frequencies in Hz.
pub const BANDS: usize = 10;
/// The frequencies of the bands, in Hz.
pub const HERTZ: [u16; BANDS] = [31, 63, 125, 250, 500, 1000, 2000, 4000, 8000, 16_000];
/// The strongest change of a band, in dB, up or down: that of the maker's app.
pub const GAIN: i8 = 6;
/// In a band, the bit that makes it weaker.
const MINUS: u8 = 0x80;

/// The gains in the answer to [`Ask::Bands`], in dB; `None` when one is not in the known range.
#[must_use]
pub fn gains(values: &[u8]) -> Option<[i8; BANDS]> {
    let [_, _, bands @ ..] = values else {
        return None;
    };
    let bands: &[u8; BANDS] = bands.first_chunk()?;
    let mut out = [0; BANDS];
    for (gain, raw) in out.iter_mut().zip(bands) {
        let size = i8::try_from(raw & !MINUS).ok().filter(|s| *s <= GAIN)?;
        *gain = if raw & MINUS == 0 {
            size
        } else {
            size.checked_neg()?
        };
    }
    Some(out)
}

/// What can be asked. Nothing else makes a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// The battery, in percent.
    Battery,
    /// Whether it charges.
    Charging,
    /// The sidetone level.
    Sidetone,
    /// The power-off timer.
    Sleep,
    /// Whether it saves power.
    PowerSaving,
    /// The noise filter of the microphone.
    NoiseFilter,
    /// The ten bands of the equalizer.
    Bands,
    /// Sets the sidetone level, 0 to [`SIDETONE_MAX`].
    SetSidetone(u8),
    /// Sets the power-off timer, in minutes.
    SetSleep(u8),
    /// Switches power saving.
    SetPowerSaving(bool),
    /// Switches the noise filter.
    SetNoiseFilter(bool),
    /// Sets all bands, in dB up to [`GAIN`]. They always go together.
    SetBands([i8; BANDS]),
}

impl Ask {
    /// The class and the number on the wire.
    #[must_use]
    pub const fn command(self) -> (u8, u8) {
        match self {
            Self::Battery => (0x07, 0x80),
            Self::Charging => (0x07, 0x84),
            Self::Sidetone => (0x18, 0x83),
            Self::Sleep => (0x07, 0x83),
            Self::PowerSaving => (0x07, 0x88),
            Self::NoiseFilter => (0x18, 0x8F),
            Self::Bands => (0x18, 0x81),
            Self::SetSidetone(_) => (0x18, 0x03),
            Self::SetSleep(_) => (0x07, 0x03),
            Self::SetPowerSaving(_) => (0x07, 0x08),
            Self::SetNoiseFilter(_) => (0x18, 0x0F),
            Self::SetBands(_) => (0x18, 0x01),
        }
    }

    /// What follows it: a question has two zeros.
    fn values(self) -> Option<Vec<u8>> {
        Some(match self {
            Self::Battery
            | Self::Charging
            | Self::Sidetone
            | Self::Sleep
            | Self::PowerSaving
            | Self::Bands
            | Self::NoiseFilter => vec![0, 0],
            Self::SetSidetone(level) => vec![0, 3, level],
            // Seconds, the high byte first.
            Self::SetSleep(minutes) => u16::from(minutes).checked_mul(60)?.to_be_bytes().to_vec(),
            Self::SetPowerSaving(on) | Self::SetNoiseFilter(on) => vec![0, u8::from(on)],
            Self::SetBands(gains) => {
                let bands = gains.map(|g| g.unsigned_abs() | if g < 0 { MINUS } else { 0 });
                [&[0, 1][..], &bands].concat()
            }
        })
    }
}

/// A command we send.
#[derive(Debug, Clone, Copy)]
pub struct Sent {
    /// Its class and number.
    pub command: (u8, u8),
    /// What it is.
    pub name: &'static str,
    /// What it rests on.
    pub basis: Basis,
}

/// The class and the number as one id.
const fn id((class, number): (u8, u8)) -> u16 {
    u16::from_be_bytes([class, number])
}

/// `evyrx/blackshark-linux` a5bb564, MIT: captures of Razer Synapse with a real V3 X for Xbox, kept in the project.
macro_rules! capture {
    ($class:literal, $number:literal, $name:literal, $lines:literal) => {
        Sent {
            command: ($class, $number),
            name: $name,
            basis: Basis::Official {
                app: "Razer Synapse",
                place: "USB captures with a BlackShark V3 X",
                read_in: Source::Command {
                    name: $name,
                    id: id(($class, $number)),
                    url: concat!(
                        "https://github.com/evyrx/blackshark-linux/blob/a5bb5649eb3d527a73248308d16769f7730015e7/PROTOCOL.md?plain=1#",
                        $lines
                    ),
                    date: "2026-12-26",
                },
            },
        }
    };
}
/// The same project, a recording of Synapse starting: its question and the answer.
macro_rules! recorded {
    ($class:literal, $number:literal, $name:literal) => {
        Sent {
            command: ($class, $number),
            name: $name,
            basis: Basis::Official {
                app: "Razer Synapse",
                place: "USB capture of its start, with a BlackShark V3 X for Xbox",
                read_in: Source::Command {
                    name: $name,
                    id: id(($class, $number)),
                    url: "https://github.com/evyrx/blackshark-linux/blob/a5bb5649eb3d527a73248308d16769f7730015e7/captures/synapse_restart.pcap",
                    date: "2026-12-26",
                },
            },
        }
    };
}
/// openrazer pull request 2899 4afe386, GPL-2.0-or-later: asked and answered on a real one.
macro_rules! read {
    ($class:literal, $number:literal, $name:literal, $lines:literal) => {
        Sent {
            command: ($class, $number),
            name: $name,
            basis: Basis::Seen(Source::Command {
                name: $name,
                id: id(($class, $number)),
                url: concat!(
                    "https://github.com/openrazer/openrazer/blob/4afe3869ff4db82ea1d625a9c31e1d2ddbd40c87/driver/razerblackshark_driver.c#",
                    $lines
                ),
                date: "2026-12-26",
            }),
        }
    };
}

/// Every command we send. The numbers of a change are those of the question without the upper bit.
pub static SENT: &[Sent] = &[
    capture!(0x07, 0x80, "battery", "L133-L139"),
    recorded!(0x07, 0x84, "charging"),
    read!(0x18, 0x83, "sidetone level", "L429-L469"),
    recorded!(0x07, 0x83, "power-off timer"),
    read!(0x07, 0x88, "power saving", "L527-L567"),
    read!(0x18, 0x8F, "noise filter", "L690-L730"),
    capture!(0x18, 0x03, "sidetone level", "L95-L105"),
    capture!(0x07, 0x03, "power-off timer", "L122-L131"),
    capture!(0x07, 0x08, "power saving", "L115-L120"),
    capture!(0x18, 0x0F, "noise filter", "L107-L113"),
    read!(0x18, 0x81, "equalizer bands", "L627-L654"),
    capture!(0x18, 0x01, "equalizer bands", "L68-L93"),
];

/// Makes the whole report for `ask`.
fn build(ask: Ask, counter: u8) -> Option<Vec<u8>> {
    let (class, number) = ask.command();
    let values = ask.values()?;
    let count = u8::try_from(values.len()).ok()?;
    let mut out = vec![REPORT, 0, counter, 0, 0, 0, count, class, number];
    out.extend(values);
    out.resize(LENGTH.checked_sub(2)?, 0);
    out.push(total(&out));
    out.push(0);
    Some(out)
}

/// Bytes 3 to 60 combined by exclusive or, as in questions and answers.
pub(crate) fn total(report: &[u8]) -> u8 {
    report.get(3..61).map_or(0, xor)
}

/// Whether the finished bytes are a listed command with a value it takes.
fn check(bytes: &[u8]) -> Result<(), Refusal> {
    let [REPORT, 0, _, 0, 0, 0, count, class, number, rest @ ..] = bytes else {
        return Err(Refusal::NotListed(u32::MAX));
    };
    let command = (*class, *number);
    let id = u32::from(id(command));
    let (values, tail) = rest
        .split_at_checked(usize::from(*count))
        .ok_or(Refusal::NotListed(id))?;
    let sound = bytes.len() == LENGTH
        && bytes.ends_with(&[total(bytes), 0])
        && tail.iter().rev().skip(2).all(|b| *b == 0);
    if !sound || !SENT.iter().any(|s| s.command == command) {
        return Err(Refusal::NotListed(id));
    }
    let fits = match (command, values) {
        ((_, 0x80..), [0, 0]) | ((0x07, 0x08) | (0x18, 0x0F), [0, 0 | 1]) => true,
        ((0x18, 0x03), [0, 3, level]) => *level <= SIDETONE_MAX,
        ((0x18, 0x01), [0, 1, bands @ ..]) => bands.len() == BANDS && gains(values).is_some(),
        ((0x07, 0x03), [high, low]) => {
            let seconds = u16::from_be_bytes([*high, *low]);
            MINUTES
                .iter()
                .any(|m| u16::from(*m).checked_mul(60) == Some(seconds))
        }
        _ => false,
    };
    fits.then_some(()).ok_or(Refusal::Value(id))
}

/// Makes the feature report for `ask`; `counter` comes back in the answer.
///
/// # Errors
/// [`Refusal`] for another model, or a value that is not on the list.
pub fn encode(model: &Model, ask: Ask, counter: u8) -> Result<Frame, Refusal> {
    if model.family != Family::RazerFeature {
        return Err(Refusal::NotOnModel("it is not a BlackShark V3 X"));
    }
    let bytes = build(ask, counter).ok_or(Refusal::Value(u32::MAX))?;
    check(&bytes)?;
    Ok(Frame { bytes })
}

#[cfg(test)]
mod tests;
