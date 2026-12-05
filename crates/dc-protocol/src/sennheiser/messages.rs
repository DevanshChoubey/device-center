// The numbers are facts from BudsLink (https://github.com/maniacx/BudsLink),
// senhBuds/senhBudsConfig.js (`CommandType` :31-205) and senhBuds/senhBudsSocket.js (the answer
// and error offsets :97, the payload layouts :501-760), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. Each layout has a second source that saw it on a real
// device; see `docs/sennheiser-id-audit.md`. The code is ours.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The requests this app sends to Sennheiser devices and the messages it reads.
//!
//! The answer to a request has the request's number plus `0100`, an error plus `0180`; a report
//! the device sends on its own has the number of the question plus `0080`.

use super::frame::{Frame, VENDOR};
use super::guard::{Refusal, encode};
use super::models::{ModelId, model_id};

const ANSWER: u16 = 0x0100;
const ERROR: u16 = 0x0180;
const REPORT: u16 = 0x0080;

/// The reports a device can be asked to send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reports {
    /// Battery levels and charging.
    Battery,
    /// Noise control.
    NoiseControl,
}

/// A request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// Ask which model it is.
    ModelId,
    /// Ask the device to report changes.
    Subscribe(Reports),
    /// Ask for the battery levels.
    Battery,
    /// Ask which batteries are charging.
    Charging,
    /// Ask whether noise cancelling is on.
    NoiseCancelling,
    /// Turn noise cancelling on or off.
    SetNoiseCancelling(bool),
    /// Ask for the noise control modes (anti-wind and adaptive).
    Modes,
    /// Turn adaptive noise cancelling on or off.
    SetAdaptive(bool),
}

impl Request {
    /// Its command number.
    #[must_use]
    pub const fn command(self) -> u16 {
        match self {
            Self::ModelId => 0x1206,
            Self::Subscribe(_) => 0x0007,
            Self::Battery => 0x0603,
            Self::Charging => 0x0602,
            Self::NoiseCancelling => 0x1A05,
            Self::SetNoiseCancelling(_) => 0x1A04,
            Self::Modes => 0x1A01,
            Self::SetAdaptive(_) => 0x1A00,
        }
    }

    /// The bytes to send.
    ///
    /// # Errors
    /// [`Refusal`] when the guard does not let the request pass.
    pub fn encode(self) -> Result<Vec<u8>, Refusal> {
        let command = self.command();
        match self {
            Self::ModelId
            | Self::Battery
            | Self::Charging
            | Self::NoiseCancelling
            | Self::Modes => encode(command, &[]),
            Self::Subscribe(Reports::Battery) => encode(command, &[0x03]),
            Self::Subscribe(Reports::NoiseControl) => encode(command, &[0x0D]),
            Self::SetNoiseCancelling(on) => encode(command, &[u8::from(on)]),
            Self::SetAdaptive(on) => encode(command, &[ADAPTIVE, u8::from(on)]),
        }
    }
}

/// The mode number of anti-wind in the noise control modes.
const ANTI_WIND: u8 = 0x01;
/// The mode number of adaptive noise cancelling.
const ADAPTIVE: u8 = 0x03;

/// The anti-wind setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AntiWind {
    /// Off.
    Off,
    /// Always at its strongest.
    Max,
    /// Automatic.
    Auto,
}

/// The level of one battery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// A percentage, 1 to 100.
    Percent(u8),
    /// The device has no level for it (`FF`, or `00`).
    NotReported,
    /// Not a percentage.
    Invalid(u8),
}

/// A value that may not be one we know.
pub type Raw<T> = Result<T, u8>;

/// The noise control modes, by mode number. A mode the message does not hold is `None`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modes {
    /// Anti-wind (mode 1).
    pub anti_wind: Option<Raw<AntiWind>>,
    /// Adaptive noise cancelling (mode 3).
    pub adaptive: Option<Raw<bool>>,
}

/// Where a message came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// It answers a question.
    Answer,
    /// The device sent it on its own.
    Report,
}

/// A message from the device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// The model id.
    ModelId(ModelId),
    /// The device will send the reports asked for.
    Subscribed,
    /// Battery levels, in the order the device sends them.
    Battery(Origin, Vec<Level>),
    /// Whether each battery is charging, in the order the device sends them; `None` for a value we do
    /// not know.
    Charging(Origin, Vec<Option<bool>>),
    /// Whether noise cancelling is on.
    NoiseCancelling(Origin, Raw<bool>),
    /// The noise control modes; `Err` with the length when the pairs do not add up.
    Modes(Origin, Result<Modes, usize>),
    /// The device took the change with this command number (which does not say that it made it).
    Acknowledged(u16),
    /// The device refused the request with this command number.
    Failed(u16),
    /// Anything else.
    Other,
}

/// What `frame` says.
#[must_use]
pub fn decode(frame: &Frame) -> Message {
    if frame.vendor != VENDOR {
        return Message::Other;
    }
    let payload = frame.payload.as_slice();
    let (origin, question) = match frame.command & ERROR {
        ANSWER => (Origin::Answer, frame.command ^ ANSWER),
        REPORT => (Origin::Report, frame.command ^ REPORT),
        ERROR => return failed(frame.command ^ ERROR),
        _ => return Message::Other,
    };
    match (origin, question, payload) {
        (Origin::Answer, 0x1206, _) => Message::ModelId(model_id(payload)),
        (Origin::Answer, 0x0007, []) => Message::Subscribed,
        (_, 0x0603, _) => Message::Battery(origin, payload.iter().map(|b| level(*b)).collect()),
        (_, 0x0602, _) => Message::Charging(origin, payload.iter().map(|b| charging(*b)).collect()),
        (_, 0x1A05, [raw]) => Message::NoiseCancelling(origin, flag(*raw)),
        (_, 0x1A01, _) => Message::Modes(origin, modes(payload)),
        (Origin::Answer, 0x1A04 | 0x1A00, []) => Message::Acknowledged(question),
        _ => Message::Other,
    }
}

/// An error answer, if it is to a command we send.
fn failed(question: u16) -> Message {
    if super::guard::SENT.iter().any(|s| s.command == question) {
        Message::Failed(question)
    } else {
        Message::Other
    }
}

const fn level(raw: u8) -> Level {
    match raw {
        // 00 is taken for "no level" too, to be safe: a device that reports 0% is off.
        0 | 0xFF => Level::NotReported,
        1..=100 => Level::Percent(raw),
        _ => Level::Invalid(raw),
    }
}

const fn charging(raw: u8) -> Option<bool> {
    match raw {
        0 => Some(false),
        1 => Some(true),
        // 02 is "charged" in one vendor-derived source only; anything else is unknown
        _ => None,
    }
}

const fn flag(raw: u8) -> Raw<bool> {
    match raw {
        0 => Ok(false),
        1 => Ok(true),
        other => Err(other),
    }
}

fn modes(payload: &[u8]) -> Result<Modes, usize> {
    let (pairs, rest) = payload.as_chunks::<2>();
    if !rest.is_empty() {
        return Err(payload.len());
    }
    let mut out = Modes::default();
    for [mode, state] in pairs {
        match *mode {
            ANTI_WIND => {
                out.anti_wind = Some(match state {
                    0 => Ok(AntiWind::Off),
                    1 => Ok(AntiWind::Max),
                    2 => Ok(AntiWind::Auto),
                    other => Err(*other),
                });
            }
            ADAPTIVE => out.adaptive = Some(flag(*state)),
            // Mode 2 means something different in each source, so it is not read.
            _ => {}
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(command: u16, payload: &[u8]) -> Frame {
        Frame {
            vendor: VENDOR,
            command,
            payload: payload.to_vec(),
        }
    }

    // derived-doc: skurtz97/momentum-anc docs/protocol.md L72-L76 (a real Momentum 4), read
    // 2026-12-05
    #[test]
    fn momentum_4_answers() {
        assert_eq!(
            decode(&frame(0x0703, &[0x5A])),
            Message::Battery(Origin::Answer, vec![Level::Percent(90)])
        );
        assert_eq!(decode(&frame(0x1B04, &[])), Message::Acknowledged(0x1A04));
        assert_eq!(
            decode(&frame(0x1B05, &[1])),
            Message::NoiseCancelling(Origin::Answer, Ok(true))
        );
        let modes = Modes {
            anti_wind: Some(Ok(AntiWind::Auto)),
            adaptive: Some(Ok(true)),
        };
        assert_eq!(
            decode(&frame(0x1B01, &[1, 2, 2, 0, 3, 1])),
            Message::Modes(Origin::Answer, Ok(modes))
        );
    }

    // derived-doc: sandrolucy/Sennheiser-MOMENTUM-TW4-widget-gaia-protocol README.md L121-L145 and
    // L241-L243 (captures of a real Momentum True Wireless 4), read 2026-12-05
    #[test]
    fn true_wireless_4_reports() {
        assert_eq!(
            decode(&frame(0x0683, &[0x50, 0xFF, 0x3C])),
            Message::Battery(
                Origin::Report,
                vec![Level::Percent(80), Level::NotReported, Level::Percent(60)]
            )
        );
        assert_eq!(
            decode(&frame(0x0682, &[1, 0])),
            Message::Charging(Origin::Report, vec![Some(true), Some(false)])
        );
        assert_eq!(
            decode(&frame(0x1A85, &[0])),
            Message::NoiseCancelling(Origin::Report, Ok(false))
        );
        assert_eq!(decode(&frame(0x0107, &[])), Message::Subscribed);
    }

    // derived-upstream: senhBudsSocket.js :97 (`requestCommand | 0x0180`), c7d169b; derived-doc:
    // skurtz97/momentum-anc docs/protocol.md L45, read 2026-12-05
    #[test]
    fn errors_name_the_request() {
        assert_eq!(decode(&frame(0x1B84, &[])), Message::Failed(0x1A04));
        assert_eq!(decode(&frame(0x1386, &[])), Message::Failed(0x1206));
        // an error to a command we never send is nothing to us
        assert_eq!(decode(&frame(0x2D82, &[])), Message::Other);
    }

    #[test]
    fn requests_are_built_by_the_guard() {
        assert_eq!(
            Request::SetAdaptive(true).encode().unwrap(),
            [0xFF, 3, 0, 2, 0x04, 0x95, 0x1A, 0x00, 3, 1]
        );
        assert_eq!(
            Request::Subscribe(Reports::NoiseControl).encode().unwrap(),
            [0xFF, 3, 0, 1, 0x04, 0x95, 0x00, 0x07, 0x0D]
        );
    }

    #[test]
    fn odd_values_are_kept_as_raw() {
        assert_eq!(
            decode(&frame(0x1B01, &[1, 7, 3, 9, 2, 1])),
            Message::Modes(
                Origin::Answer,
                Ok(Modes {
                    anti_wind: Some(Err(7)),
                    adaptive: Some(Err(9)),
                })
            )
        );
        assert_eq!(
            decode(&frame(0x1B01, &[1, 2, 3])),
            Message::Modes(Origin::Answer, Err(3))
        );
        assert_eq!(
            decode(&frame(0x0703, &[0, 101])),
            Message::Battery(
                Origin::Answer,
                vec![Level::NotReported, Level::Invalid(101)]
            )
        );
        assert_eq!(
            decode(&frame(0x0702, &[2])),
            Message::Charging(Origin::Answer, vec![None])
        );
        assert_eq!(
            decode(&Frame {
                vendor: 0x001D,
                command: 0x0103,
                payload: vec![]
            }),
            Message::Other
        );
    }
}
