//! What the transmitter of an Arctis 9 takes beside what [`super::Request`] asks of it: the gain of the microphone, surround sound and
//! the equalizer.
//!
//! [`encode`] is the only way to a [`Frame`] for these, and checks the finished bytes against [`SENT`]. An answer does not name its
//! question and is filled up with zeros, so each is taken only in its own shape.
//!
//! derived-upstream: milescoviello/steelmc 7f97b20b, `arctis/src/protocol.rs`, read from the transmitter's firmware 1.1 and tried on a real
//! one while the headset was off.

use super::{Frame, Refusal, denied};
use crate::headsets::arctis_nine::alone;
use crate::headsets::models::{Extra, Family, Model};
use crate::wire::{Basis, Source};

/// The ten gains of the own preset, in half decibels from -10 dB.
pub type Gains = [u8; 10];
/// Half a decibel as the transmitter counts it: one is 2^23 (L46).
const HALF: i32 = 1 << 22;
/// The lowest gain of the microphone, in decibels; the highest is 0 (L42).
const QUIETEST: i8 = -25;

/// What can be asked. Nothing else makes a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// The ten gains of the own preset.
    Gains,
    /// One of the other settings.
    Value(Extra),
    /// Sets the ten gains.
    SetGains(Gains),
    /// Sets one of the others.
    Set(Extra, u8),
}

/// A command we send.
#[derive(Debug, Clone, Copy)]
pub struct Sent {
    /// Its number.
    pub command: u8,
    /// What it is.
    pub name: &'static str,
    /// What it rests on.
    pub basis: Basis,
}

macro_rules! sent {
    ($command:literal, $name:literal, $line:literal) => {
        Sent {
            command: $command,
            name: $name,
            basis: Basis::Official {
                app: "the firmware 1.1 of the transmitter of the Arctis 9",
                place: "the handler of each command",
                read_in: Source::Command {
                    name: $name,
                    id: $command,
                    url: concat!(
                        "https://github.com/milescoviello/steelmc/blob/7f97b20bdce95308930b836028ea13f3077b7f46/arctis/src/protocol.rs#",
                        $line
                    ),
                    date: "2026-12-28",
                },
            },
        }
    };
}

/// Every command.
pub static SENT: &[Sent] = &[
    sent!(0x13, "own equalizer", "L21"),
    sent!(0x15, "microphone gain", "L23"),
    sent!(0x17, "surround sound", "L25"),
    sent!(0x1B, "equalizer", "L26"),
    sent!(0x03, "own equalizer", "L32"),
    sent!(0x05, "microphone gain", "L34"),
    sent!(0x07, "surround sound", "L36"),
    sent!(0x0B, "equalizer", "L38"),
];

/// The question and the change of a setting.
fn commands(what: Extra) -> Option<(u8, u8)> {
    if what == Extra::MicrophoneLevel {
        Some((0x15, 0x05))
    } else if what == Extra::Surround {
        Some((0x17, 0x07))
    } else if what == Extra::Preset {
        Some((0x1B, 0x0B))
    } else {
        None
    }
}

/// A value as the transmitter has it: the gain of the microphone is a signed number of decibels.
fn raw_of(what: Extra, value: u8) -> Option<u8> {
    if what != Extra::MicrophoneLevel {
        return Some(value);
    }
    let decibels = i16::from(value).checked_add(i16::from(QUIETEST))?;
    let decibels = i8::try_from(decibels).ok().filter(|d| *d <= 0)?;
    Some(decibels.cast_unsigned())
}

fn build(ask: Ask) -> Option<Vec<u8>> {
    Some(match ask {
        Ask::Gains => vec![0, 0x13],
        Ask::Value(what) => vec![0, commands(what)?.0],
        Ask::SetGains(gains) => {
            let raw = gains.map(|g| i32::from(g).saturating_sub(20).saturating_mul(HALF));
            let raw: Vec<u8> = raw.iter().flat_map(|g| g.to_le_bytes()).collect();
            [&[0, 0x03, 0][..], &raw].concat()
        }
        Ask::Set(what, value) => vec![0, commands(what)?.1, 0, raw_of(what, value)?],
    })
}

/// The last look at the finished bytes.
fn check(bytes: &[u8]) -> Result<(), Refusal> {
    let [0, command, rest @ ..] = bytes else {
        return Err(Refusal::NotListed(u32::MAX));
    };
    let id = u32::from(*command);
    if let Some(never) = denied(Family::ArctisNine, id) {
        return Err(Refusal::NeverSent(never));
    }
    if !SENT.iter().any(|s| s.command == *command) {
        return Err(Refusal::NotListed(id));
    }
    let fits = match (*command, rest) {
        (0x10.., []) => true,
        (0x03, [0, raw @ ..]) => raw.len() == 40 && gains(raw).is_some_and(|g| g.is_ok()),
        (0x05, [0, raw]) => (QUIETEST..=0).contains(&raw.cast_signed()),
        (0x07, [0, on]) => *on <= 1,
        (0x0B, [0, preset]) => *preset <= 4,
        _ => false,
    };
    fits.then_some(()).ok_or(Refusal::Value(id))
}

/// Makes the report for `ask`.
///
/// # Errors
/// [`Refusal`] for another model, and for a value that it does not take.
pub fn encode(model: &Model, ask: Ask) -> Result<Frame, Refusal> {
    if model.family != Family::ArctisNine {
        return Err(Refusal::NotOnModel("it is not an Arctis 9"));
    }
    let bytes = build(ask).ok_or(Refusal::Value(u32::MAX))?;
    check(&bytes)?;
    Ok(Frame { bytes })
}

/// A gain that lies between two half decibels: another program set it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Between;

/// The ten gains (`13`). `None` for another report.
#[must_use]
pub fn gains(bytes: &[u8]) -> Option<Result<Gains, Between>> {
    let (raw, rest) = bytes.split_at_checked(40)?;
    if rest.iter().any(|b| *b != 0) {
        return None;
    }
    let mut out = [0; 10];
    for (to, four) in out.iter_mut().zip(raw.as_chunks::<4>().0) {
        let raw = i32::from_le_bytes(*four);
        let above = raw.checked_div(HALF)?.checked_add(20)?;
        if raw.checked_rem(HALF)? != 0 {
            let most = HALF.unsigned_abs().checked_mul(20)?;
            return (raw.unsigned_abs() <= most).then_some(Err(Between));
        }
        *to = u8::try_from(above).ok().filter(|v| *v <= 40)?;
    }
    Some(Ok(out))
}

/// One of the other settings. `None` for another report.
#[must_use]
pub fn value(what: Extra, bytes: &[u8]) -> Option<u8> {
    let raw = *bytes.first().filter(|_| alone(bytes, 1))?;
    if what == Extra::MicrophoneLevel {
        let above = raw.cast_signed().checked_sub(QUIETEST)?;
        return u8::try_from(above).ok().filter(|v| *v <= 25);
    }
    let most = if what == Extra::Preset { 4 } else { 1 };
    (raw <= most).then_some(raw)
}

#[cfg(test)]
mod tests;
