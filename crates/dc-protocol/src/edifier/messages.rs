// Command numbers and layouts from BudsLink (https://github.com/maniacx/BudsLink),
// edifierBuds/edifierBudsConfig.js (:64-111) and edifierBuds/edifierBudsSocket.js (:209-313),
// commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5, which says they were recovered from Edifier's
// app; only numbers and layouts are taken. Each layout is also in frames of real devices: the X5
// Pro log of BudsLink pull request 76 and silverpoetry/HyperEars `docs/edifier-bes-protocol.md`
// (GPL-3.0), read 2026-12-05; see `docs/edifier-id-audit.md`. The code is ours.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Edifier requests this app sends and the answers it reads.

use super::catalog::{FAMILY, Protocol, X5_MODES};
use super::frame::{Dialect, Frame, XOR};
use super::guard::{Refusal, encode};
use super::timer::durations;
use super::touch::{Gesture, TouchAction};

/// Ask the device state (the batteries of earbuds).
pub(super) const DEVICE_STATE: u8 = 0xF2;
/// Ask the noise control mode.
pub(super) const NOISE_QUERY: u8 = 0xCC;
/// Change the noise control mode.
pub(super) const NOISE_SET: u8 = 0xC1;
/// Ask the firmware version.
pub(super) const VERSION: u8 = 0xC6;
/// Ask the battery of headphones, one percentage.
pub(super) const BATTERY: u8 = 0xD0;
/// Ask the sound mode (game mode).
pub(super) const SOUND_QUERY: u8 = 0x08;
/// Change the sound mode (game mode).
pub(super) const SOUND_SET: u8 = 0x09;
/// Ask the equalizer preset.
pub(super) const EQ_QUERY: u8 = 0xD5;
/// Change the equalizer preset.
pub(super) const EQ_SET: u8 = 0xC4;
/// Ask the LDAC setting.
pub(super) const LDAC_QUERY: u8 = 0x48;
/// Ask what the device can do.
pub(super) const CAPABILITY: u8 = 0xD8;
/// Ask what a tap or hold does (the app's command 240).
pub(super) const TOUCH_QUERY: u8 = 0xF0;
/// Change it (241).
pub(super) const TOUCH_SET: u8 = 0xF1;
/// Set the automatic power-off timer.
pub(super) const TIMER_SET: u8 = 0xD1;
/// Turn it off.
pub(super) const TIMER_OFF: u8 = 0xD2;
/// Ask it.
pub(super) const TIMER_QUERY: u8 = 0xD3;
/// The first byte of the device state of headphones, which have one battery.
const HEADSET: u8 = 0x04;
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
    /// Change the noise control mode, in the group of the model.
    SetNoiseControl(NoiseMode),
    /// Ask the battery of headphones.
    Battery,
    /// Ask the sound mode.
    SoundMode,
    /// Change the sound mode.
    SetSoundMode(SoundMode),
    /// Ask the equalizer preset.
    Equalizer,
    /// Change the equalizer preset.
    SetEqualizer(EqPreset),
    /// Ask the LDAC setting.
    Ldac,
    /// Ask what the device can do.
    Capability,
    /// Ask what one tap or hold does, on a model whose capability answer named this group.
    Touch {
        /// The group of its gestures.
        group: u8,
        /// Which tap or hold.
        gesture: Gesture,
    },
    /// Change it.
    SetTouch {
        /// The group of its gestures.
        group: u8,
        /// Which tap or hold.
        gesture: Gesture,
        /// What it is to do.
        action: TouchAction,
    },
    /// Ask how long the earbuds wait before they turn themselves off.
    Timer,
    /// Change it, on a model whose capability answer named this menu.
    SetTimer {
        /// The menu of its durations.
        group: u8,
        /// The minutes; 0 for never.
        minutes: u16,
    },
}

impl Request {
    /// The bytes to send to a device whose model is not known.
    ///
    /// # Errors
    /// What the guard refuses.
    pub fn encode(self) -> Result<Vec<u8>, Refusal> {
        encode(self)
    }
}

/// What the capability answer says that is read here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capability {
    /// The noise control group that the low four bits of the first byte name; `None` for 0.
    pub noise: Option<u8>,
    /// The group of the taps and holds, byte 16; `None` for 0 or an answer too short to have it.
    pub touch: Option<u8>,
    /// The menu of the power-off timer, byte 9; `None` for a number that names none, or an answer too short to have it.
    pub timer: Option<u8>,
}

/// What one tap or hold does, as the device says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Touched {
    /// The gesture's number.
    pub gesture: u8,
    /// The action's number in the group's list for the gesture; `None` for an answer of another length, which says nothing
    /// that can be read.
    pub action: Option<u8>,
    /// The entry of a list of its own that the action names, where one is sent.
    pub entry: Option<u8>,
}

/// A noise control mode. Which ones a model has, and their bytes, is in its
/// [`Protocol`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum NoiseMode {
    /// Noise cancelling, on a model with one strength.
    NoiseCancelling,
    /// Ambient sound.
    Ambient,
    /// Off.
    Off,
    /// Deep noise cancelling.
    Deep,
    /// Comfort noise cancelling, a lighter one.
    Comfort,
    /// Light noise cancelling, the lightest one.
    Light,
    /// Broadband noise cancelling.
    Broadband,
    /// Noise cancelling whose strength the earbuds choose.
    Adaptive,
    /// Wind noise reduction.
    Wind,
}

/// A sound mode: what Edifier's app calls a scene. Game mode is one of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum SoundMode {
    /// The normal mode, for music.
    Music,
    /// Game mode, with less delay.
    Game,
    /// Spatial sound.
    Spatial,
}

/// An equalizer preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum EqPreset {
    /// The maker's own sound.
    Classic,
    /// Pop.
    Pop,
    /// Classical music.
    Classical,
    /// Rock.
    Rock,
    /// Dynamic.
    Dynamic,
    /// Clear vocals.
    Vocal,
    /// More bass.
    Bass,
    /// More treble.
    Treble,
    /// The curve set in the maker's app.
    Custom,
}

/// The LDAC setting of the headphones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Ldac {
    /// LDAC is off.
    Off,
    /// LDAC up to 48 kHz.
    Khz48,
    /// LDAC up to 96 kHz.
    Khz96,
}

impl Ldac {
    /// The setting of a byte.
    #[must_use]
    pub fn of(byte: u8) -> Option<Self> {
        match byte {
            0 => Some(Self::Off),
            1 => Some(Self::Khz48),
            2 => Some(Self::Khz96),
            _ => None,
        }
    }
}

impl NoiseMode {
    /// The mode of `byte` in `group`, on a device whose model is not known: only group
    /// [`GROUP_X5`] is.
    #[must_use]
    pub fn of(group: u8, byte: u8) -> Option<Self> {
        (group == GROUP_X5).then(|| X5_MODES.value(byte)).flatten()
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

/// What an answer that was sent plain is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum About {
    /// The device state.
    DeviceState,
    /// Noise control.
    NoiseControl,
    /// The firmware version.
    Version,
}

/// A message from the device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// The device state; `Err` with the payload length when it is not 6 bytes.
    DeviceState(Result<Batteries, usize>),
    /// The device state of headphones: their one battery.
    HeadsetState(Level),
    /// The battery of headphones; `Err` with the payload length when it is not 1 byte.
    Battery(Result<Level, usize>),
    /// The sound mode's byte; `Err` with the payload length when it is not 1 or 2 bytes.
    SoundMode(Result<u8, usize>),
    /// The answer to a sound mode change. It confirms nothing on its own.
    SoundModeSet,
    /// The equalizer preset's byte; `Err` with the payload length when it is not 1 byte.
    Equalizer(Result<u8, usize>),
    /// The answer to an equalizer change. It confirms nothing on its own.
    EqualizerSet,
    /// The LDAC setting's byte; `Err` with the payload length when it is not 1 byte.
    Ldac(Result<u8, usize>),
    /// The noise control mode, asked for or reported on its own; `Err` with the payload length
    /// when it is too short.
    NoiseControl(Result<Noise, usize>),
    /// The answer to a noise control change: the group and mode it took. It is the device's
    /// acknowledgement, and confirms nothing on its own.
    NoiseSet(Result<Noise, usize>),
    /// The firmware version, one number per byte.
    Version(Vec<u8>),
    /// An answer whose payload was sent plain by a device taken to XOR it: nothing in it is read.
    Plain {
        /// What it was about.
        about: About,
        /// The first payload byte, as sent.
        first: u8,
    },
    /// What the device can do, as far as it is read here.
    Capability(Result<Capability, usize>),
    /// What one tap or hold does; `Err` with the payload length when it is too short.
    Touch(Result<Touched, usize>),
    /// The answer to a change of a tap or hold. It confirms nothing on its own.
    TouchSet,
    /// The power-off timer in minutes; `Err` with the payload length when it is not 2 bytes.
    Timer(Result<u16, usize>),
    /// The answer to a change of the timer. It confirms nothing on its own.
    TimerSet,
    /// Anything else, by command (now playing, name, settings this app does not read).
    Other(u8),
}

/// The message of a frame of a device whose model is not known.
#[must_use]
pub fn decode(frame: &Frame) -> Message {
    decode_for(&FAMILY, frame)
}

/// The message of a frame of a model that speaks `protocol`. What the model is not known to have is
/// [`Message::Other`].
#[must_use]
pub fn decode_for(protocol: &Protocol, frame: &Frame) -> Message {
    let p = frame.payload.as_slice();
    let one = || match p {
        [byte] => Ok(*byte),
        _ => Err(p.len()),
    };
    if let Some(plain) = sent_plain(protocol.dialect, frame) {
        return plain;
    }
    match frame.command {
        BATTERY if protocol.battery_command() == Request::Battery => {
            Message::Battery(one().map(Level::of))
        }
        // `[mode]`, or `[mode, menu]` with a menu this app does not read.
        SOUND_QUERY if protocol.sound_modes.is_some() => Message::SoundMode(match p {
            [mode] | [mode, _] => Ok(*mode),
            _ => Err(p.len()),
        }),
        SOUND_SET if protocol.sound_modes.is_some() => Message::SoundModeSet,
        EQ_QUERY if protocol.equalizer.is_some() => Message::Equalizer(one()),
        EQ_SET if protocol.equalizer.is_some() => Message::EqualizerSet,
        LDAC_QUERY if protocol.ldac => Message::Ldac(one()),
        NOISE_QUERY if protocol.ungrouped_noise() => Message::NoiseControl(ungrouped(p)),
        NOISE_SET if protocol.ungrouped_noise() => Message::NoiseSet(ungrouped(p)),
        DEVICE_STATE if p.len() == 6 && p.first() == Some(&HEADSET) => {
            // `04`, two bytes that are 0, the battery, two more this app does not read.
            Message::HeadsetState(Level::of(p.get(3).copied().unwrap_or_default()))
        }
        DEVICE_STATE => Message::DeviceState(match p {
            [_, left, right, case, _, _] => Ok(Batteries {
                left: Level::of(*left),
                right: Level::of(*right),
                case: Level::of(*case),
            }),
            _ => Err(p.len()),
        }),
        CAPABILITY if protocol.asks_group => Message::Capability(
            p.first()
                .map(|byte| Capability {
                    noise: Some(byte & 0x0F).filter(|group| *group > 0),
                    touch: p.get(16).copied().filter(|group| *group > 0),
                    timer: p.get(9).copied().filter(|g| durations(*g).is_some()),
                })
                .ok_or(p.len()),
        ),
        // `[gesture, action]`, and a third byte for the entry of a list of its own.
        TOUCH_QUERY if protocol.asks_group => Message::Touch(match p {
            [gesture, action, rest @ ..] if rest.len() <= 1 => Ok(Touched {
                gesture: *gesture,
                action: Some(*action),
                entry: rest.first().copied(),
            }),
            [gesture, ..] => Ok(Touched {
                gesture: *gesture,
                action: None,
                entry: None,
            }),
            [] => Err(0),
        }),
        TOUCH_SET if protocol.asks_group => Message::TouchSet,
        TIMER_QUERY if protocol.asks_group => Message::Timer(match p {
            [high, low] => Ok(u16::from_be_bytes([*high, *low])),
            _ => Err(p.len()),
        }),
        TIMER_SET | TIMER_OFF if protocol.asks_group => Message::TimerSet,
        NOISE_QUERY => Message::NoiseControl(noise(p)),
        NOISE_SET => Message::NoiseSet(noise(p)),
        VERSION if !p.is_empty() && p.len() <= 8 => Message::Version(p.to_vec()),
        other => Message::Other(other),
    }
}

/// [`Message::Plain`], when a device taken to XOR its payloads sent this one plain. The
/// device state starts with a type (`03`, `04`), noise control with a group (`10` to `20`) and the
/// version with a small number. The XOR sets the top bit of each on the wire, so a first byte
/// without it was never XOR-ed.
fn sent_plain(dialect: Dialect, frame: &Frame) -> Option<Message> {
    let about = match frame.command {
        DEVICE_STATE => About::DeviceState,
        NOISE_QUERY | NOISE_SET => About::NoiseControl,
        VERSION => About::Version,
        _ => return None,
    };
    let first = *frame.payload.first()? ^ XOR;
    (dialect == Dialect::V2Xor && first < 0x80).then_some(Message::Plain { about, first })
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

/// `[mode]`, or `[mode, ambient level]`: a version 1 report names no group.
fn ungrouped(p: &[u8]) -> Result<Noise, usize> {
    match p {
        [mode] | [mode, _] => Ok(Noise {
            group: super::catalog::NO_GROUP,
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

    // provenance: derived-doc: OldWooood/edifier-fit900nb docs/fit900nb-protocol.md (259d49b) L197
    // (a Fit900NB at 96%); the layout is also in NeoBuds-Connect MECHANICS.md (302ec81) L63
    #[test]
    fn the_device_state_of_headphones_has_one_battery() {
        let state = Frame {
            command: DEVICE_STATE,
            payload: vec![0x04, 0x00, 0x00, 0x60, 0x00, 0x00],
        };
        assert_eq!(decode(&state), Message::HeadsetState(Level::Percent(96)));
    }

    // provenance: derived-doc: xandroalmeida/edifier-atom-max investigacao-edifier-atom-max.md
    // (b8dd216) L54 (payloads are plain, no XOR; the mode report `10 05 07`, L116) and
    // OldWooood/edifier-fit900nb docs/fit900nb-protocol.md (259d49b) L197, L280 (a Fit900NB, plain).
    // The sum bytes are computed from the layout; the version `01 00 01` is a value of ours.
    #[test]
    fn a_plain_payload_is_refused_when_the_model_is_not_known() {
        let plain = |about, first| Message::Plain { about, first };
        assert_eq!(
            one("bb ec c6 00 03 01 00 01 72"),
            plain(About::Version, 0x01)
        );
        assert_eq!(
            one("bb ec f2 00 06 04 00 00 60 00 00 03"),
            plain(About::DeviceState, 0x04)
        );
        assert_eq!(
            one("bb ec cc 00 03 10 05 07 92"),
            plain(About::NoiseControl, 0x10)
        );
        assert_eq!(
            one("bb ec c1 00 02 10 05 7f"),
            plain(About::NoiseControl, 0x10)
        );
    }

    // provenance: derived-doc: mEDIFIER W820NB_Double_Gold.txt (10056b5) L173, L180, L183, L195 and
    // L122, frames of real W820NB Double Gold headphones
    #[test]
    fn a_model_decodes_what_it_has_and_the_family_does_not() {
        let gold = super::super::catalog::by_name(Some("EDIFIER W820NB Double Gold")).unwrap();
        for (command, payload, want) in [
            (0xD0, vec![0x4D], Message::Battery(Ok(Level::Percent(77)))),
            (0x08, vec![0x00], Message::SoundMode(Ok(0))),
            (
                0xCC,
                vec![0x01, 0x06],
                Message::NoiseControl(Ok(Noise { group: 0, mode: 1 })),
            ),
            (0x48, vec![0x01], Message::Ldac(Ok(1))),
            (0xD5, vec![0x02], Message::Equalizer(Ok(2))),
        ] {
            let frame = Frame { command, payload };
            assert_eq!(decode_for(gold.protocol, &frame), want);
            if command != 0xCC {
                assert_eq!(decode(&frame), Message::Other(command));
            }
        }
        assert_eq!(
            [0, 1, 2, 3].map(Ldac::of),
            [Some(Ldac::Off), Some(Ldac::Khz48), Some(Ldac::Khz96), None]
        );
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
