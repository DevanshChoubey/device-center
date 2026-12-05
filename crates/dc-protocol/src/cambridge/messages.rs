// Ported from BudsLink (https://github.com/maniacx/BudsLink), cambridgeBuds/cambridgeBudsSocket.js
// (`_handleCambridge` :209-243, `_emitBattery` :245-265) and cambridgeBuds/cambridgeBudsConfig.js
// (`CaCmd`, `CaRsp`, `NoiseControl` :60-102), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. The
// charging bytes are derived-doc: docs/battery-protocol.md of Sa1-t/a100-anc-widget, read 2026-12-05.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The requests this app sends to the Melomania A100 and the messages it reads.

use super::frame::{Frame, VENDOR};
use super::guard::{Refusal, encode};

/// What the earbuds do with outside noise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum NoiseControl {
    /// Neither.
    Off,
    /// Noise cancelling.
    NoiseCancelling,
    /// Transparency.
    Transparency,
}

impl NoiseControl {
    /// Every mode.
    pub const ALL: [Self; 3] = [Self::Off, Self::NoiseCancelling, Self::Transparency];

    const fn raw(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::NoiseCancelling => 1,
            Self::Transparency => 2,
        }
    }
}

/// A request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// Change the noise control mode.
    SetNoiseControl(NoiseControl),
    /// Ask whether mono is on.
    Mono,
    /// Turn mono on or off.
    SetMono(bool),
}

impl Request {
    /// The bytes to send.
    ///
    /// # Errors
    /// [`Refusal`] when the guard does not let the request pass.
    pub fn encode(self) -> Result<Vec<u8>, Refusal> {
        match self {
            Self::SetNoiseControl(mode) => encode(0x000E, &[mode.raw()]),
            Self::Mono => encode(0x0209, &[]),
            Self::SetMono(on) => encode(0x0208, &[u8::from(on)]),
        }
    }
}

/// The level of one battery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// A percentage, 1 to 100.
    Percent(u8),
    /// The earbuds have no level for it.
    NotReported,
    /// Not a percentage.
    Invalid(u8),
}

/// One battery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    /// Its level.
    pub level: Level,
    /// Whether it is charging, if the earbuds say.
    pub charging: Option<bool>,
}

/// A message from the earbuds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    /// The earbuds changed to this noise control mode because we asked.
    NoiseControlSet(NoiseControl),
    /// Whether mono is on; another value than 0 or 1 is an error.
    Mono(Result<bool, u8>),
    /// The left, right and case batteries.
    Battery([Cell; 3]),
    /// A battery message of another length than we know.
    BatteryLength(usize),
    /// Anything else.
    Other,
}

/// What `frame` says.
#[must_use]
pub fn decode(frame: &Frame) -> Message {
    if frame.vendor != VENDOR {
        return Message::Other;
    }
    match (frame.command, frame.payload.as_slice()) {
        (0x010E, [raw]) => NoiseControl::ALL
            .into_iter()
            .find(|m| m.raw() == *raw)
            .map_or(Message::Other, Message::NoiseControlSet),
        (0x0309, [raw]) => Message::Mono(match raw {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(*other),
        }),
        (0x0103, [_, lc, rc, cc, left, right, case, _, _]) => {
            Message::Battery([cell(*left, *lc), cell(*right, *rc), cell(*case, *cc)])
        }
        (0x0103, other) => Message::BatteryLength(other.len()),
        _ => Message::Other,
    }
}

const fn cell(level: u8, charging: u8) -> Cell {
    Cell {
        level: match level {
            // 0 is also what upstream takes for "no level" when it combines the earbuds (deviceUtils.js:66)
            0 | 0xFF => Level::NotReported,
            1..=100 => Level::Percent(level),
            _ => Level::Invalid(level),
        },
        charging: match charging {
            0 => Some(false),
            1 => Some(true),
            // 2 is "MIS_CHARGING", which nobody explains, and FF is unknown
            _ => None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(command: u16, payload: &[u8]) -> Message {
        decode(&Frame {
            vendor: VENDOR,
            command,
            payload: payload.to_vec(),
        })
    }

    const fn full(percent: u8) -> Cell {
        Cell {
            level: Level::Percent(percent),
            charging: Some(false),
        }
    }

    // derived-doc: the frames Sa1-t/a100-anc-widget sent to a real A100
    // (https://github.com/Sa1-t/a100-anc-widget/blob/9583b5184c901557521b30cc452ec4bd497cbd60/docs/single-ear-mode.md#L76
    // and docs/audio-features.md#L34-L36), read 2026-12-05
    #[test]
    fn requests_are_the_frames_a_real_a100_accepted() {
        let head = [0xFF, 3, 0];
        for (request, rest) in [
            (
                Request::SetNoiseControl(NoiseControl::Off),
                &[1, 0x0B, 0x9E, 0, 0x0E, 0][..],
            ),
            (
                Request::SetNoiseControl(NoiseControl::NoiseCancelling),
                &[1, 0x0B, 0x9E, 0, 0x0E, 1],
            ),
            (
                Request::SetNoiseControl(NoiseControl::Transparency),
                &[1, 0x0B, 0x9E, 0, 0x0E, 2],
            ),
            (Request::Mono, &[0, 0x0B, 0x9E, 2, 9]),
            (Request::SetMono(false), &[1, 0x0B, 0x9E, 2, 8, 0]),
            (Request::SetMono(true), &[1, 0x0B, 0x9E, 2, 8, 1]),
        ] {
            assert_eq!(request.encode().unwrap(), [&head[..], rest].concat());
        }
    }

    // derived-doc: docs/battery-protocol.md of the same project (a capture, and the names of the
    // charging values), read 2026-12-05. FF as "no level": cambridgeBudsSocket.js :17 and :247; 0: deviceUtils.js:66, c7d169b.
    #[test]
    fn battery_message() {
        assert_eq!(
            message(0x0103, &[1, 0, 0, 0, 0x62, 0x64, 0x4E, 0, 0]),
            Message::Battery([full(98), full(100), full(78)])
        );
        let Message::Battery([left, right, case]) =
            message(0x0103, &[1, 1, 2, 0xFF, 0xFF, 0, 101, 1, 0])
        else {
            panic!("no battery");
        };
        assert_eq!(
            (left.level, left.charging),
            (Level::NotReported, Some(true))
        );
        assert_eq!((right.level, right.charging), (Level::NotReported, None));
        assert_eq!((case.level, case.charging), (Level::Invalid(101), None));
        assert_eq!(message(0x0103, &[1, 0, 0]), Message::BatteryLength(3));
    }

    // derived-doc: as above, docs/single-ear-mode.md#L79 and docs/audio-features.md#L37. An error
    // frame (type 3 in `(feature << 9) | (type << 7) | command`) is no answer.
    #[test]
    fn only_the_known_answers_are_read() {
        assert_eq!(
            message(0x010E, &[2]),
            Message::NoiseControlSet(NoiseControl::Transparency)
        );
        assert_eq!(message(0x0309, &[1]), Message::Mono(Ok(true)));
        assert_eq!(message(0x0309, &[7]), Message::Mono(Err(7)));
        for (command, payload) in [
            (0x010E, &[3][..]),
            (0x010E, &[]),
            (0x010F, &[1]),
            (0x018E, &[1]),
            (0x0308, &[1]),
            (0x0389, &[1]),
            (0x0309, &[]),
        ] {
            assert_eq!(message(command, payload), Message::Other, "{command:#x}");
        }
        let other_vendor = Frame {
            vendor: 0x001D,
            command: 0x0309,
            payload: vec![1],
        };
        assert_eq!(decode(&other_vendor), Message::Other);
    }
}
