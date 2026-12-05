// Command numbers and layouts from BudsLink (https://github.com/maniacx/BudsLink),
// edifierBuds/edifierBudsConfig.js (:64-111) and edifierBuds/edifierBudsSocket.js (:209-313),
// commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5, which says they were recovered from Edifier's
// app; only numbers and layouts are taken. Each layout is also in frames of real devices: the X5
// Pro log of BudsLink pull request 76 and silverpoetry/HyperEars `docs/edifier-bes-protocol.md`
// (GPL-3.0), read 2026-12-05; see `docs/edifier-id-audit.md`. The code is ours.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Edifier requests this app sends and the answers it reads.

use super::frame::Frame;
use super::guard::{Refusal, encode};

/// Ask the device state (the batteries of earbuds).
pub(super) const DEVICE_STATE: u8 = 0xF2;
/// Ask the noise control mode.
pub(super) const NOISE_QUERY: u8 = 0xCC;
/// Change the noise control mode.
pub(super) const NOISE_SET: u8 = 0xC1;
/// Ask the firmware version.
pub(super) const VERSION: u8 = 0xC6;
/// The noise control group whose modes are known (the X5 Pro's).
pub const GROUP_X5: u8 = 0x17;

/// A request a session may send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// Ask the device state.
    DeviceState,
    /// Ask the noise control mode.
    NoiseControl,
    /// Ask the firmware version.
    Version,
    /// Change the noise control mode, in group [`GROUP_X5`].
    SetNoiseControl(NoiseMode),
}

impl Request {
    /// The bytes to send.
    ///
    /// # Errors
    /// What the guard refuses.
    pub fn encode(self) -> Result<Vec<u8>, Refusal> {
        encode(self)
    }
}

/// A noise control mode of group [`GROUP_X5`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum NoiseMode {
    /// Noise cancelling (`01`).
    NoiseCancelling,
    /// Ambient sound (`02`).
    Ambient,
    /// Off (`03`).
    Off,
}

impl NoiseMode {
    /// The mode's byte in group [`GROUP_X5`].
    #[must_use]
    pub fn byte(self) -> u8 {
        match self {
            Self::NoiseCancelling => 0x01,
            Self::Ambient => 0x02,
            Self::Off => 0x03,
        }
    }

    /// The mode of `byte` in `group`, if both are known.
    #[must_use]
    pub fn of(group: u8, byte: u8) -> Option<Self> {
        if group != GROUP_X5 {
            return None;
        }
        [Self::NoiseCancelling, Self::Ambient, Self::Off]
            .into_iter()
            .find(|m| m.byte() == byte)
    }
}

/// A battery level as the device state gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// A percentage, 1 to 100.
    Percent(u8),
    /// `00`: the part is not there (a case with no earbud in it, an earbud out of reach).
    NotReported,
    /// Above 100.
    Invalid(u8),
}

impl Level {
    fn of(byte: u8) -> Self {
        match byte {
            0 => Self::NotReported,
            1..=100 => Self::Percent(byte),
            _ => Self::Invalid(byte),
        }
    }
}

/// The batteries of the device state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Batteries {
    /// The left earbud.
    pub left: Level,
    /// The right earbud.
    pub right: Level,
    /// The case.
    pub case: Level,
}

/// A noise control report: the group, and the mode's byte in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Noise {
    /// The group, which says what the mode bytes mean.
    pub group: u8,
    /// The mode's byte.
    pub mode: u8,
}

impl Noise {
    /// The mode, if the group and the byte are known.
    #[must_use]
    pub fn known(self) -> Option<NoiseMode> {
        NoiseMode::of(self.group, self.mode)
    }
}

/// A message from the device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// The device state; `Err` with the payload length when it is not 6 bytes.
    DeviceState(Result<Batteries, usize>),
    /// The noise control mode, asked for or reported on its own; `Err` with the payload length
    /// when it is too short.
    NoiseControl(Result<Noise, usize>),
    /// The answer to a noise control change: the group and mode it took. It is the device's
    /// acknowledgement, and confirms nothing on its own.
    NoiseSet(Result<Noise, usize>),
    /// The firmware version, one number per byte.
    Version(Vec<u8>),
    /// Anything else, by command (now playing, name, settings this app does not read).
    Other(u8),
}

/// The message of a frame.
#[must_use]
pub fn decode(frame: &Frame) -> Message {
    let p = frame.payload.as_slice();
    match frame.command {
        DEVICE_STATE => Message::DeviceState(match p {
            [_, left, right, case, _, _] => Ok(Batteries {
                left: Level::of(*left),
                right: Level::of(*right),
                case: Level::of(*case),
            }),
            _ => Err(p.len()),
        }),
        NOISE_QUERY => Message::NoiseControl(noise(p)),
        NOISE_SET => Message::NoiseSet(noise(p)),
        VERSION if !p.is_empty() && p.len() <= 8 => Message::Version(p.to_vec()),
        other => Message::Other(other),
    }
}

/// `[group, mode]`, and a level after it that this app does not read.
fn noise(p: &[u8]) -> Result<Noise, usize> {
    match p {
        [group, mode, ..] if p.len() <= 3 => Ok(Noise {
            group: *group,
            mode: *mode,
        }),
        _ => Err(p.len()),
    }
}

#[cfg(test)]
mod tests {
    use super::super::frame::Decoder;
    use super::*;

    fn one(hex: &str) -> Message {
        let bytes: Vec<u8> = hex
            .split_whitespace()
            .map(|b| u8::from_str_radix(b, 16).unwrap())
            .collect();
        let frames = Decoder::new().push(&bytes);
        assert_eq!(frames.len(), 1, "{hex}");
        decode(&frames[0])
    }

    fn batteries(left: Level, right: Level, case: Level) -> Message {
        Message::DeviceState(Ok(Batteries { left, right, case }))
    }

    // observed: the X5 Pro log (edifier_x5_pro_observed.txt); derived-doc: HyperEars
    // docs/edifier-bes-protocol.md L136-L137 (花再 Evo Pro); marcwgls/earbuds-tray-windows
    // docs/PROTOCOLS_EDIFIER.md L69-L77 (NeoBuds Pro 3: `03 4E 51 34 02 11`, case 52%)
    #[test]
    fn the_device_state_gives_left_right_and_case() {
        assert_eq!(
            one("bb ec f2 00 06 a6 c1 c1 a5 a6 b4 c6"),
            batteries(Level::Percent(100), Level::Percent(100), Level::NotReported)
        );
        assert_eq!(
            one("bb ec f2 00 06 a6 c1 c7 a5 a6 b4 cc"),
            batteries(Level::Percent(100), Level::Percent(98), Level::NotReported)
        );
        let frame = Frame {
            command: DEVICE_STATE,
            payload: vec![0x03, 0x4E, 0x51, 0x34, 0x02, 0x11],
        };
        assert_eq!(
            decode(&frame),
            batteries(Level::Percent(78), Level::Percent(81), Level::Percent(52))
        );
        let odd = Frame {
            command: DEVICE_STATE,
            payload: vec![0x03, 0, 0x65, 0xFF, 0x03, 0x11],
        };
        assert_eq!(
            decode(&odd),
            batteries(
                Level::NotReported,
                Level::Invalid(0x65),
                Level::Invalid(0xFF)
            )
        );
        let short = Frame {
            command: DEVICE_STATE,
            payload: vec![0x03, 0x3B, 0x3C],
        };
        assert_eq!(decode(&short), Message::DeviceState(Err(3)));
    }

    // observed: the X5 Pro log, each mode set and reported back; derived-doc: HyperEars L103
    #[test]
    fn noise_control_is_known_only_in_the_x5_group() {
        let noise = |group, mode| Ok(Noise { group, mode });
        assert_eq!(
            one("bb ec cc 00 02 b2 a4 cb"),
            Message::NoiseControl(noise(0x17, 1))
        );
        assert_eq!(
            one("bb ec cc 00 02 b2 a6 cd"),
            Message::NoiseControl(noise(0x17, 3))
        );
        assert_eq!(
            one("bb ec cc 00 03 b2 a7 a6 75"),
            Message::NoiseControl(noise(0x17, 2))
        );
        assert_eq!(
            one("bb ec c1 00 02 b2 a6 c2"),
            Message::NoiseSet(noise(0x17, 3))
        );
        assert_eq!(NoiseMode::of(0x17, 1), Some(NoiseMode::NoiseCancelling));
        assert_eq!(NoiseMode::of(0x17, 2), Some(NoiseMode::Ambient));
        assert_eq!(NoiseMode::of(0x17, 3), Some(NoiseMode::Off));
        assert_eq!(NoiseMode::of(0x17, 4), None);
        // W860NB PRO's group: its modes mean something else
        assert_eq!(
            one("bb ec cc 00 02 b5 a0 ca"),
            Message::NoiseControl(noise(0x10, 5))
        );
        assert_eq!(NoiseMode::of(0x10, 1), None);
        let short = Frame {
            command: NOISE_QUERY,
            payload: vec![0x17],
        };
        assert_eq!(decode(&short), Message::NoiseControl(Err(1)));
    }

    // observed: the X5 Pro log (`bb ec c6 00 03 a4 a5 a4 5d`)
    #[test]
    fn the_version_and_everything_else() {
        assert_eq!(
            one("bb ec c6 00 03 a4 a5 a4 5d"),
            Message::Version(vec![1, 0, 1])
        );
        assert_eq!(one("bb ec 50 00 03 a4 a5 a5 e8"), Message::Other(0x50));
        assert_eq!(one("bb ec 08 00 01 a5 55"), Message::Other(0x08));
    }
}
