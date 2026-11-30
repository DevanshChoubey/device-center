// Ported from BudsLink src/lib/devices/senhBuds/senhBudsSocket.js and senhBudsConfig.js (c7d169b),
// GPL-3.0-or-later.
// Deviation: the EQ read is one GET `[00]` that expects all five gains back; upstream sends one GET per
// band (`senhBudsSocket.js:824-834`). The serial GET (`:613-616`) is never built.

//! Requests the app sends: every read, the notification registration, and the writes.

use super::frame::{self, FrameError};
use super::message::{MessageError, VENDOR_SENH};
use super::values::{AntiWind, AudioMode, AutoPowerOff, Crossfeed};

/// Largest noise level (`sliderBin.js:60-65`).
pub(super) const MAX_NOISE_LEVEL: u8 = 100;
/// Largest sidetone level: the biggest model has five levels, 0 to 4 (`configureWindow.js:683`).
pub(super) const MAX_SIDETONE: u8 = 4;
/// Largest EQ band index: five bands.
pub(super) const MAX_EQ_BAND: u8 = 4;
/// Largest EQ gain magnitude in tenths of a dB (`deviceConfigs/MomentumWireless4.js:21` `range: 6`).
pub(super) const MAX_EQ_TENTHS: i8 = 60;

/// A message the app sends to the device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// Read the model id.
    ModelId,
    /// Register for one notification group (setup; the reply is only an acknowledgement).
    Register(u8),
    /// Read the firmware version.
    Firmware,
    /// Read the battery level(s).
    BatteryLevel,
    /// Read the battery charging state(s).
    BatteryStatus,
    /// Read the in-ear state.
    InEarState,
    /// Read whether noise cancelling is on.
    AncStatus,
    /// Read the noise-control mode (wind, comfort, adaptive).
    AncMode,
    /// Read the noise level.
    NoiseLevel,
    /// Read the audio mode.
    AudioMode,
    /// Read the equaliser bands.
    EqBands,
    /// Read bass boost.
    BassBoost,
    /// Read crossfeed.
    Crossfeed,
    /// Read the sidetone level.
    Sidetone,
    /// Read comfort calls.
    ComfortCall,
    /// Read pause on transparency.
    PauseOnTransparency,
    /// Read on-head detection.
    OnHeadDetection,
    /// Read smart pause.
    SmartPause,
    /// Read auto answer.
    AutoAnswer,
    /// Read the auto power off delay.
    AutoPowerOff,
    /// Read the active codec.
    Codec,
    /// Change one setting.
    Set(Write),
}

/// One setting change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Write {
    /// Noise cancelling on or off.
    Anc(bool),
    /// Adaptive noise cancelling on or off.
    Adaptive(bool),
    /// The anti-wind mode.
    AntiWind(AntiWind),
    /// The noise level, 0 to 100.
    NoiseLevel(u8),
    /// The audio mode.
    AudioMode(AudioMode),
    /// One equaliser band, gain in tenths of a dB.
    EqBand {
        /// Band number, 0 to 4.
        index: u8,
        /// Gain in tenths of a dB, -60 to 60.
        gain_tenths: i8,
    },
    /// Bass boost.
    BassBoost(bool),
    /// Crossfeed.
    Crossfeed(Crossfeed),
    /// Sidetone level, 0 to 4.
    Sidetone(u8),
    /// Comfort calls.
    ComfortCall(bool),
    /// Pause on transparency.
    PauseOnTransparency(bool),
    /// On-head detection.
    OnHeadDetection(bool),
    /// Smart pause.
    SmartPause(bool),
    /// Auto answer.
    AutoAnswer(bool),
    /// Auto power off delay.
    AutoPowerOff(AutoPowerOff),
}

fn invalid(command: u16, what: &'static str, raw: u16) -> MessageError {
    MessageError::InvalidValue { command, what, raw }
}

fn flag(on: bool) -> u8 {
    u8::from(on)
}

impl Write {
    /// The SET command (`senhBudsConfig.js:31-209`, the `*_SET` entries).
    #[must_use]
    pub const fn command(self) -> u16 {
        match self {
            Self::Anc(_) => 0x1a04,
            Self::Adaptive(_) | Self::AntiWind(_) => 0x1a00,
            Self::NoiseLevel(_) => 0x1a02,
            Self::AudioMode(_) => 0x0803,
            Self::EqBand { .. } => 0x1001,
            Self::BassBoost(_) => 0x1008,
            Self::Crossfeed(_) => 0x2e00,
            Self::Sidetone(_) => 0x0805,
            Self::ComfortCall(_) => 0x0814,
            Self::PauseOnTransparency(_) => 0x1800,
            Self::OnHeadDetection(_) => 0x0400,
            Self::SmartPause(_) => 0x080c,
            Self::AutoAnswer(_) => 0x080a,
            Self::AutoPowerOff(_) => 0x0600,
        }
    }

    /// The read that shows what this write set: the GET the app sends to confirm it. The anti-wind
    /// and adaptive writes share one read (`senhBudsConfig.js:31-209`, each `*_SET` and its `*_GET`).
    #[must_use]
    pub const fn read_back(self) -> Request {
        match self {
            Self::Anc(_) => Request::AncStatus,
            Self::Adaptive(_) | Self::AntiWind(_) => Request::AncMode,
            Self::NoiseLevel(_) => Request::NoiseLevel,
            Self::AudioMode(_) => Request::AudioMode,
            Self::EqBand { .. } => Request::EqBands,
            Self::BassBoost(_) => Request::BassBoost,
            Self::Crossfeed(_) => Request::Crossfeed,
            Self::Sidetone(_) => Request::Sidetone,
            Self::ComfortCall(_) => Request::ComfortCall,
            Self::PauseOnTransparency(_) => Request::PauseOnTransparency,
            Self::OnHeadDetection(_) => Request::OnHeadDetection,
            Self::SmartPause(_) => Request::SmartPause,
            Self::AutoAnswer(_) => Request::AutoAnswer,
            Self::AutoPowerOff(_) => Request::AutoPowerOff,
        }
    }

    fn payload(self) -> Result<Vec<u8>, MessageError> {
        let command = self.command();
        Ok(match self {
            Self::Anc(on)
            | Self::BassBoost(on)
            | Self::ComfortCall(on)
            | Self::PauseOnTransparency(on)
            | Self::OnHeadDetection(on)
            | Self::SmartPause(on)
            | Self::AutoAnswer(on) => vec![flag(on)],
            // `senhBudsSocket.js:748-757`: a `[mode, state]` pair; 1 wind, 3 adaptive.
            Self::Adaptive(on) => vec![3, flag(on)],
            Self::AntiWind(wind) => {
                let byte = wind
                    .to_byte()
                    .ok_or_else(|| invalid(command, "anti wind", wind_raw(wind)))?;
                vec![1, byte]
            }
            Self::NoiseLevel(level) if level <= MAX_NOISE_LEVEL => vec![level],
            Self::NoiseLevel(level) => {
                return Err(invalid(command, "noise level", u16::from(level)));
            }
            Self::AudioMode(mode) => {
                let byte = mode
                    .to_byte()
                    .ok_or_else(|| invalid(command, "audio mode", audio_raw(mode)))?;
                vec![0, byte]
            }
            Self::EqBand { index, .. } if index > MAX_EQ_BAND => {
                return Err(invalid(command, "eq band", u16::from(index)));
            }
            Self::EqBand { index, gain_tenths } => {
                if !(-MAX_EQ_TENTHS..=MAX_EQ_TENTHS).contains(&gain_tenths) {
                    return Err(invalid(command, "eq gain", gain_raw(gain_tenths)));
                }
                vec![index, u8::from_ne_bytes(gain_tenths.to_ne_bytes())]
            }
            Self::Crossfeed(level) => {
                let byte = level
                    .to_byte()
                    .ok_or_else(|| invalid(command, "crossfeed", crossfeed_raw(level)))?;
                vec![byte]
            }
            Self::Sidetone(level) if level <= MAX_SIDETONE => vec![level],
            Self::Sidetone(level) => return Err(invalid(command, "sidetone", u16::from(level))),
            Self::AutoPowerOff(delay) => {
                let [hi, lo] = delay.seconds().to_be_bytes();
                vec![0, hi, lo]
            }
        })
    }
}

fn wind_raw(wind: AntiWind) -> u16 {
    match wind {
        AntiWind::Unknown(raw) => u16::from(raw),
        AntiWind::Off | AntiWind::Max | AntiWind::Auto => 0,
    }
}

fn audio_raw(mode: AudioMode) -> u16 {
    match mode {
        AudioMode::Unknown(raw) => u16::from(raw),
        AudioMode::Off
        | AudioMode::Eq
        | AudioMode::Podcast
        | AudioMode::Personalized
        | AudioMode::Peq => 0,
    }
}

fn crossfeed_raw(level: Crossfeed) -> u16 {
    match level {
        Crossfeed::Unknown(raw) => u16::from(raw),
        Crossfeed::Low | Crossfeed::High | Crossfeed::Off => 0,
    }
}

/// A gain as the byte that would go on the wire, for error reports.
pub(super) fn gain_raw(gain_tenths: i8) -> u16 {
    u16::from(u8::from_ne_bytes(gain_tenths.to_ne_bytes()))
}

impl Request {
    /// Every read request, in the order `docs` lists them.
    pub const READS: [Request; 20] = [
        Request::ModelId,
        Request::Firmware,
        Request::BatteryLevel,
        Request::BatteryStatus,
        Request::InEarState,
        Request::AncStatus,
        Request::AncMode,
        Request::NoiseLevel,
        Request::AudioMode,
        Request::EqBands,
        Request::BassBoost,
        Request::Crossfeed,
        Request::Sidetone,
        Request::ComfortCall,
        Request::PauseOnTransparency,
        Request::OnHeadDetection,
        Request::SmartPause,
        Request::AutoAnswer,
        Request::AutoPowerOff,
        Request::Codec,
    ];

    /// The command id (`senhBudsConfig.js:31-209`).
    #[must_use]
    pub const fn command(self) -> u16 {
        match self {
            Self::ModelId => 0x1206,
            Self::Register(_) => 0x0007,
            Self::Firmware => 0x1202,
            Self::BatteryLevel => 0x0603,
            Self::BatteryStatus => 0x0602,
            Self::InEarState => 0x0402,
            Self::AncStatus => 0x1a05,
            Self::AncMode => 0x1a01,
            Self::NoiseLevel => 0x1a03,
            Self::AudioMode => 0x0804,
            Self::EqBands => 0x1002,
            Self::BassBoost => 0x1009,
            Self::Crossfeed => 0x2e01,
            Self::Sidetone => 0x0806,
            Self::ComfortCall => 0x0815,
            Self::PauseOnTransparency => 0x1801,
            Self::OnHeadDetection => 0x0401,
            Self::SmartPause => 0x080d,
            Self::AutoAnswer => 0x080b,
            Self::AutoPowerOff => 0x0601,
            Self::Codec => 0x0800,
            Self::Set(write) => write.command(),
        }
    }

    /// The command the device answers with: the request with `0x0100` set
    /// (`senhBudsSocket.js:95-96`).
    #[must_use]
    pub const fn reply_command(self) -> u16 {
        self.command() | 0x0100
    }

    /// The read request that a reply or notification command belongs to, if any. Replies to sets
    /// and to commands this app does not read give `None`.
    #[must_use]
    pub fn read_for(command: u16) -> Option<Request> {
        Self::READS
            .into_iter()
            .find(|r| command == r.reply_command() || command == (r.command() | 0x0080))
    }

    fn payload(self) -> Result<Vec<u8>, MessageError> {
        match self {
            Self::Register(group) => Ok(vec![group]),
            // `senhBudsSocket.js:1206-1210` sends one zero byte; our EQ read asks for band 0.
            Self::AutoPowerOff | Self::EqBands => Ok(vec![0]),
            Self::Set(write) => write.payload(),
            Self::ModelId
            | Self::Firmware
            | Self::BatteryLevel
            | Self::BatteryStatus
            | Self::InEarState
            | Self::AncStatus
            | Self::AncMode
            | Self::NoiseLevel
            | Self::AudioMode
            | Self::BassBoost
            | Self::Crossfeed
            | Self::Sidetone
            | Self::ComfortCall
            | Self::PauseOnTransparency
            | Self::OnHeadDetection
            | Self::SmartPause
            | Self::AutoAnswer
            | Self::Codec => Ok(Vec::new()),
        }
    }

    /// The bytes to send.
    ///
    /// # Errors
    /// [`MessageError::InvalidValue`] when a write is out of range or names an unknown value.
    pub fn encode(self) -> Result<Vec<u8>, MessageError> {
        let payload = self.payload()?;
        frame::encode(VENDOR_SENH, self.command(), &payload)
            .map_err(|FrameError::TooLong { .. }| MessageError::TooLong)
    }
}

#[cfg(test)]
mod tests;
