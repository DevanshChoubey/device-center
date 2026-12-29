// Ported from BudsLink (https://github.com/maniacx/BudsLink), sonyConfig.js, sonySocketV1.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.
// Expressions also found in Gadgetbridge (AGPL-3.0); see NOTICE.

//! Sony protocol v1 messages: request payloads and reply/notification decoding.

use std::fmt;

use dc_core::{Battery, Part, Percent};
use thiserror::Error;

use super::frame::MessageType;
use super::guard::{Dialect, Refusal, check};
use super::listed::Listed;
use crate::model::{NcCycle, SonyCaps, TouchFunction};

/// Highest ambient-sound level the device accepts.
pub(super) const MAX_AMBIENT_LEVEL: u8 = 20;
/// Bands are signed steps in this range; the wire carries them offset by [`BAND_OFFSET`].
const MAX_BAND: i8 = 10;
/// Offset between a signed EQ band and its wire value.
const BAND_OFFSET: i8 = 10;
/// Number of EQ bands.
const BAND_COUNT: usize = 6;

/// Parameter ids inside the SYSTEM and AUDIO families.
const PARAM_AUDIO_UPSAMPLING: u8 = 0x02;
const PARAM_PAUSE: u8 = 0x03;
const PARAM_DSEE: u8 = 0x02;
const PARAM_AUTO_POWER_OFF: u8 = 0x04;
const PARAM_SPEAK_TO_CHAT: u8 = 0x05;
/// Byte 2 of a speak-to-chat message that says whether it is on (02 is the preview mode).
const SPEAK_TO_CHAT_ON_OFF: u8 = 0x01;
/// Auto-power-off state byte without timed power off: on (when taken off).
const APO_STATE_ENABLE: u8 = 0x10;
/// Auto-power-off state byte: off.
const APO_STATE_DISABLE: u8 = 0x11;
/// Highest power-off time code.
const APO_MAX_TIME: u8 = 0x03;

// Opcodes (`sonyConfig.js` `PayloadTypeV1T1`).
const OP_GET_PROTOCOL_INFO: u8 = 0x00;
const OP_RET_PROTOCOL_INFO: u8 = 0x01;
const OP_GET_DEVICE_INFO: u8 = 0x04;
const OP_RET_DEVICE_INFO: u8 = 0x05;
const OP_GET_SUPPORT: u8 = 0x06;
const OP_RET_SUPPORT: u8 = 0x07;
const OP_GET_BATTERY: u8 = 0x10;
const OP_RET_BATTERY: u8 = 0x11;
const OP_NTFY_BATTERY: u8 = 0x13;
const OP_GET_AUDIO_PARAM: u8 = 0xE6;
const OP_RET_AUDIO_PARAM: u8 = 0xE7;
const OP_SET_AUDIO_PARAM: u8 = 0xE8;
const OP_NTFY_AUDIO_PARAM: u8 = 0xE9;
const OP_GET_SYSTEM_PARAM: u8 = 0xF6;
const OP_RET_SYSTEM_PARAM: u8 = 0xF7;
const OP_SET_SYSTEM_PARAM: u8 = 0xF8;
const OP_NTFY_SYSTEM_PARAM: u8 = 0xF9;
const OP_GET_SYSTEM_EXT: u8 = 0xFA;
const OP_RET_SYSTEM_EXT: u8 = 0xFB;
const OP_SET_SYSTEM_EXT: u8 = 0xFC;
const OP_NTFY_SYSTEM_EXT: u8 = 0xFD;
const OP_GET_EQ: u8 = 0x56;
const OP_RET_EQ: u8 = 0x57;
const OP_SET_EQ: u8 = 0x58;
/// The preset byte of a SET that carries bands (mos9527 `EqPresetId::UNSPECIFIED`).
const EQ_PRESET_UNSPECIFIED: u8 = 0xFF;
const OP_NTFY_EQ: u8 = 0x59;
const OP_GET_NC_ASM: u8 = 0x66;
const OP_RET_NC_ASM: u8 = 0x67;
const OP_SET_NC_ASM: u8 = 0x68;
const OP_NTFY_NC_ASM: u8 = 0x69;
// Command-2 opcodes (`sonyConfig.js` `PayloadTypeV1T2` and `PayloadTypeV1T1`'s voice-prompt ids).
const OP_GET_VOICE_NOTIFICATIONS: u8 = 0x46;
const OP_RET_VOICE_NOTIFICATIONS: u8 = 0x47;
const OP_SET_VOICE_NOTIFICATIONS: u8 = 0x48;
const OP_NTFY_VOICE_NOTIFICATIONS: u8 = 0x49;
const OP_GET_PAIRED_HOSTS: u8 = 0x36;
const OP_RET_PAIRED_HOSTS: u8 = 0x37;
const OP_NTFY_PAIRED_HOSTS: u8 = 0x39;
/// Sub-type of the paired-host list (`payload[1] === 0x01`).
const PAIRED_HOSTS_LIST: u8 = 0x01;
/// Length of an ASCII Bluetooth address.
const HOST_ADDRESS_LEN: usize = 17;

/// Device-info sub-type carrying the firmware version (`ValueType.FW_VERSION`).
const DEVICE_INFO_FIRMWARE: u8 = 0x02;

// Support-function ids (`sonyConfig.js` `FunctionTypeV1T1`).
const FN_NOISE_CANCELLING: u8 = 0x61;
const FN_NC_AND_AMBIENT: u8 = 0x62;
const FN_AMBIENT: u8 = 0x63;

/// Errors from validating a request or decoding a message.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MessageError {
    /// The payload has no bytes, so there is no opcode.
    #[error("empty message payload")]
    Empty,
    /// The payload does not have the length its opcode requires.
    #[error("message 0x{opcode:02x} has the wrong length ({len} bytes)")]
    TooShort {
        /// Opcode of the message.
        opcode: u8,
        /// Length of the payload received.
        len: usize,
    },
    /// A value is outside the range the device can legitimately report or accept.
    #[error("{what} out of range: {raw}")]
    OutOfRange {
        /// Which value.
        what: &'static str,
        /// The raw value.
        raw: u8,
    },
    /// The three mode bytes of a noise-control reply match no known listening mode.
    #[error("unknown listening mode bytes {m0:#04x} {m1:#04x} {m2:#04x}")]
    UnknownMode {
        /// First mode byte.
        m0: u8,
        /// Second mode byte.
        m1: u8,
        /// Third mode byte.
        m2: u8,
    },
    /// The request needs a feature this model does not have.
    #[error("not available on this model: {what}")]
    NotOnModel {
        /// The missing feature.
        what: &'static str,
    },
    /// The device's own support list rules the feature out (v2): `what` is the reason, as a
    /// sentence fragment. Unlike [`MessageError::NotOnModel`] it names no model.
    #[error("{what}")]
    NotListed {
        /// Why the request cannot be made, from the support list.
        what: &'static str,
    },
    /// A text field (firmware version, host name) is not valid UTF-8.
    #[error("text in the message is not valid UTF-8")]
    BadUtf8,
    /// The request exists in the message set but this protocol version does not send it yet.
    #[error("{what}")]
    NotPorted {
        /// What is not ported.
        what: &'static str,
    },
    /// The request is turned off by the wire guard: its command has no second source (rule "Wire
    /// safety"), so it stays off until it is verified on hardware. `reason` is shown to the user.
    #[error("{reason}")]
    Disabled {
        /// Why it is off.
        reason: &'static str,
    },
    /// The wire guard refused a command that must never be sent.
    #[error("command {opcode:#04x} ({name}) must never be sent")]
    NeverSent {
        /// The opcode.
        opcode: u8,
        /// Its upstream name.
        name: &'static str,
    },
    /// The wire guard refused a command that is on no list of commands we send.
    #[error("not a command we send")]
    NotSent,
    /// The write must carry a value the device has not reported (rule A1: never guessed).
    #[error("{what} has not been reported by the device")]
    CurrentUnknown {
        /// The value that is not known.
        what: &'static str,
    },
}

impl From<Refusal> for MessageError {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::NeverSent { opcode, name } => MessageError::NeverSent { opcode, name },
            Refusal::Disabled { reason } => MessageError::Disabled { reason },
            Refusal::NotListed { .. } => MessageError::NotSent,
        }
    }
}

/// Which battery a battery request or reply is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatteryKind {
    /// One battery (headphones).
    Single,
    /// Left and right earbuds.
    Dual,
    /// Charging case.
    Case,
}

impl BatteryKind {
    pub(super) fn code(self) -> u8 {
        match self {
            BatteryKind::Single => 0x00,
            BatteryKind::Dual => 0x01,
            BatteryKind::Case => 0x02,
        }
    }

    pub(super) fn from_code(code: u8) -> Option<Self> {
        match code {
            0x00 => Some(BatteryKind::Single),
            0x01 => Some(BatteryKind::Dual),
            0x02 => Some(BatteryKind::Case),
            _ => None,
        }
    }
}

/// Listening mode (noise control).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ListeningMode {
    /// Noise cancelling on.
    NoiseCancelling,
    /// Ambient sound on.
    Ambient,
    /// Wind-noise reduction.
    Wind,
    /// Noise control off.
    Off,
}

/// A noise-control / ambient-sound setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct NcAsmSetting {
    /// The listening mode.
    pub mode: ListeningMode,
    /// Whether ambient sound focuses on voice.
    pub focus_on_voice: bool,
    /// Ambient level, 0 to 20.
    pub ambient_level: u8,
}

/// Speak-to-chat microphone sensitivity. Open set: unknown codes are kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Speak2ChatSensitivity {
    /// Automatic.
    Auto,
    /// High.
    High,
    /// Low.
    Low,
    /// A code this version does not know.
    Unknown(u8),
}

impl Speak2ChatSensitivity {
    /// The wire code.
    pub fn code(self) -> u8 {
        match self {
            Speak2ChatSensitivity::Auto => 0x00,
            Speak2ChatSensitivity::High => 0x01,
            Speak2ChatSensitivity::Low => 0x02,
            Speak2ChatSensitivity::Unknown(raw) => raw,
        }
    }

    /// Reads a wire code; unknown codes are kept.
    pub fn from_code(code: u8) -> Self {
        match code {
            0x00 => Speak2ChatSensitivity::Auto,
            0x01 => Speak2ChatSensitivity::High,
            0x02 => Speak2ChatSensitivity::Low,
            other => Speak2ChatSensitivity::Unknown(other),
        }
    }
}

/// How long speak-to-chat waits before ending. Open set: unknown codes are kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Speak2ChatTimeout {
    /// Short.
    Short,
    /// Standard.
    Standard,
    /// Long.
    Long,
    /// Never ends on its own.
    Off,
    /// A code this version does not know.
    Unknown(u8),
}

impl Speak2ChatTimeout {
    /// The wire code.
    pub fn code(self) -> u8 {
        match self {
            Speak2ChatTimeout::Short => 0x00,
            Speak2ChatTimeout::Standard => 0x01,
            Speak2ChatTimeout::Long => 0x02,
            Speak2ChatTimeout::Off => 0x03,
            Speak2ChatTimeout::Unknown(raw) => raw,
        }
    }

    /// Reads a wire code; unknown codes are kept.
    pub fn from_code(code: u8) -> Self {
        match code {
            0x00 => Speak2ChatTimeout::Short,
            0x01 => Speak2ChatTimeout::Standard,
            0x02 => Speak2ChatTimeout::Long,
            0x03 => Speak2ChatTimeout::Off,
            other => Speak2ChatTimeout::Unknown(other),
        }
    }
}

/// Speak-to-chat configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SpeakToChatConfig {
    /// Microphone sensitivity.
    pub sensitivity: Speak2ChatSensitivity,
    /// How long it waits before ending.
    pub timeout: Speak2ChatTimeout,
}

/// Idle time before the device powers off on its own. Open set: unknown codes are kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PowerOffTime {
    /// After 5 minutes.
    Min5,
    /// After 30 minutes.
    Min30,
    /// After 1 hour.
    Hour1,
    /// After 3 hours.
    Hour3,
    /// After 15 minutes: only read, on protocol v2.
    Min15,
    /// A code this version does not know.
    Unknown(u8),
}

impl PowerOffTime {
    /// The wire code.
    pub fn code(self) -> u8 {
        match self {
            PowerOffTime::Min5 => 0x00,
            PowerOffTime::Min30 => 0x01,
            PowerOffTime::Hour1 => 0x02,
            PowerOffTime::Hour3 => 0x03,
            PowerOffTime::Min15 => 0x04,
            PowerOffTime::Unknown(raw) => raw,
        }
    }

    /// Reads a wire code; unknown codes are kept.
    pub fn from_code(code: u8) -> Self {
        match code {
            0x00 => PowerOffTime::Min5,
            0x01 => PowerOffTime::Min30,
            0x02 => PowerOffTime::Hour1,
            0x03 => PowerOffTime::Hour3,
            0x04 => PowerOffTime::Min15,
            other => PowerOffTime::Unknown(other),
        }
    }
}

/// Automatic power off. Which variants exist depends on the model: `WhenTakenOff` on models
/// without timed power off, `After` on models with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AutoPowerOff {
    /// Never powers off on its own.
    Off,
    /// Powers off when taken off (models without timed power off).
    WhenTakenOff,
    /// Powers off after the given idle time (models with timed power off).
    After(PowerOffTime),
}

/// Equalizer preset. Open set: firmware may add presets, so unknown codes are kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EqPreset {
    /// Flat (`0x00`).
    Off,
    /// Bright (`0x10`).
    Bright,
    /// Excited (`0x11`).
    Excited,
    /// Mellow (`0x12`).
    Mellow,
    /// Relaxed (`0x13`).
    Relaxed,
    /// Vocal (`0x14`).
    Vocal,
    /// Treble boost (`0x15`).
    TrebleBoost,
    /// Bass boost (`0x16`).
    BassBoost,
    /// Speech (`0x17`).
    Speech,
    /// Manual bands (`0xA0`).
    Manual,
    /// Custom slot 1 (`0xA1`).
    Custom1,
    /// Custom slot 2 (`0xA2`).
    Custom2,
    /// A preset code this codec does not know; the raw code is kept.
    Unknown(u8),
}

impl EqPreset {
    /// The wire code of this preset.
    pub fn code(self) -> u8 {
        match self {
            EqPreset::Off => 0x00,
            EqPreset::Bright => 0x10,
            EqPreset::Excited => 0x11,
            EqPreset::Mellow => 0x12,
            EqPreset::Relaxed => 0x13,
            EqPreset::Vocal => 0x14,
            EqPreset::TrebleBoost => 0x15,
            EqPreset::BassBoost => 0x16,
            EqPreset::Speech => 0x17,
            EqPreset::Manual => 0xA0,
            EqPreset::Custom1 => 0xA1,
            EqPreset::Custom2 => 0xA2,
            EqPreset::Unknown(raw) => raw,
        }
    }

    /// Maps a wire code to a preset; unrecognised codes become [`EqPreset::Unknown`].
    pub fn from_code(code: u8) -> Self {
        match code {
            0x00 => EqPreset::Off,
            0x10 => EqPreset::Bright,
            0x11 => EqPreset::Excited,
            0x12 => EqPreset::Mellow,
            0x13 => EqPreset::Relaxed,
            0x14 => EqPreset::Vocal,
            0x15 => EqPreset::TrebleBoost,
            0x16 => EqPreset::BassBoost,
            0x17 => EqPreset::Speech,
            0xA0 => EqPreset::Manual,
            0xA1 => EqPreset::Custom1,
            0xA2 => EqPreset::Custom2,
            other => EqPreset::Unknown(other),
        }
    }
}

/// The error for any change on a model that is only read ([`SonyCaps::read_only`]).
pub const READ_ONLY_MODEL: &str =
    "Not confirmed on this model yet, so Device Center only shows it.";

/// Refuses a touch sensor function this table does not name: it is never sent.
fn check_level(raw: u8) -> Result<(), MessageError> {
    if raw > MAX_AMBIENT_LEVEL {
        let what = "ambient level";
        return Err(MessageError::OutOfRange { what, raw });
    }
    Ok(())
}

fn check_touch(left: TouchFunction, right: TouchFunction) -> Result<(), MessageError> {
    for function in [left, right] {
        if let TouchFunction::Unknown(raw) = function {
            return Err(MessageError::OutOfRange {
                what: "touch sensor function",
                raw,
            });
        }
    }
    Ok(())
}

/// A request to the device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// Ask for the protocol version.
    ProtocolInfo,
    /// Ask for the firmware version.
    Firmware,
    /// Ask which functions the device supports.
    SupportFunctions,
    /// Ask for the Command-2 support list; asked on protocol v2 only.
    SupportFunctions2,
    /// Ask for a battery level.
    Battery(BatteryKind),
    /// Ask for the equalizer.
    Equalizer,
    /// Ask for the noise-control state; `asm_type` comes from [`asm_type_for`].
    NcAsm {
        /// Noise-control flavour the device understands.
        asm_type: u8,
    },
    /// Set the listening mode.
    SetNcAsm(NcAsmSetting),
    /// Select an equalizer preset.
    SetEqPreset(EqPreset),
    /// Set a preset together with its six band gains (each -10 to 10).
    SetEqBands {
        /// The preset to store the bands under. Protocol v1 cannot name one with the bands: the
        /// device selects [`EqPreset::Manual`] itself.
        preset: EqPreset,
        /// Band gains.
        bands: [i8; 6],
    },
    /// Set the ten band gains (each -6 to 6) of a ten-band equalizer, as the user's own preset
    /// (protocol v2).
    SetTenBands([i8; 10]),
    /// Choose a preset of a ten-band equalizer (protocol v2 only): one of
    /// [`super::v2::TEN_BAND_PRESETS`].
    SetTenBandPreset(super::v2::TenBandPreset),
    /// Ask whether speak-to-chat is on.
    SpeakToChat,
    /// Turn speak-to-chat on or off.
    SetSpeakToChat(bool),
    /// Ask for the speak-to-chat configuration.
    SpeakToChatConfig,
    /// Set the speak-to-chat configuration.
    SetSpeakToChatConfig {
        /// The sensitivity and timeout to set.
        config: SpeakToChatConfig,
        /// Voice focus as the device last reported it, `None` when it has not. Protocol v1
        /// writes it in the same command, so it is carried, never guessed: v1 refuses the write
        /// without it ([`MessageError::CurrentUnknown`]). Protocol v2 has no such byte.
        focus_on_voice: Option<bool>,
    },
    /// Ask whether playback pauses when the device is taken off.
    PauseWhenTakenOff,
    /// Turn pause-when-taken-off on or off.
    SetPauseWhenTakenOff(bool),
    /// Ask for the automatic power-off state.
    AutoPowerOff,
    /// Set the automatic power-off state.
    SetAutoPowerOff(AutoPowerOff),
    /// Ask whether DSEE (audio upsampling) is on.
    Dsee,
    /// Turn DSEE on or off.
    SetDsee(bool),
    /// Ask whether voice notifications are on (command 2).
    VoiceNotifications,
    /// Turn voice notifications on or off (command 2).
    SetVoiceNotifications(bool),
    /// Ask for the list of paired hosts (command 2).
    PairedHosts,
    /// Ask what each earbud's touch sensor does (protocol v2).
    TouchFunctions,
    /// Ask which functions each earbud can have (protocol v2).
    TouchChoices,
    /// Set both earbuds' touch sensor functions in one message (protocol v2).
    SetTouchFunctions {
        /// The left earbud's function.
        left: TouchFunction,
        /// The right earbud's function.
        right: TouchFunction,
    },
    /// Ask which modes the noise control steps through (protocol v2).
    NcCycle,
    /// Set the modes the noise control steps through (protocol v2).
    SetNcCycle(NcCycle),
    /// Ask for a setting the device lists itself (protocol v2).
    Listed(Listed),
    /// Set one of them to one of its values (protocol v2).
    SetListed(Listed, u8),
    /// Ask what one of the four general settings is (protocol v2).
    GeneralName(u8),
    /// Ask whether a way of listening could be turned on now (protocol v2).
    ListedAvailable(Listed),
}

impl Request {
    /// Checks that every value can be sent to the device; callers validate before
    /// [`Request::payload`].
    ///
    /// # Errors
    /// [`MessageError::OutOfRange`] for an ambient level above 20 or a band outside -10 to 10.
    pub fn validate(&self) -> Result<(), MessageError> {
        match self {
            Request::SetNcAsm(setting) => check_level(setting.ambient_level),
            Request::SetEqBands { preset, bands } => {
                check_preset(*preset)?;
                for band in bands {
                    if !(-MAX_BAND..=MAX_BAND).contains(band) {
                        return Err(MessageError::OutOfRange {
                            what: "eq band",
                            raw: u8::from_ne_bytes(band.to_ne_bytes()),
                        });
                    }
                }
                Ok(())
            }
            Request::SetTenBands(bands) => super::v2::check_ten_bands(bands),
            Request::SetTenBandPreset(preset) => super::v2::check_ten_band_preset(*preset),
            Request::SetAutoPowerOff(AutoPowerOff::After(
                time @ (PowerOffTime::Min15 | PowerOffTime::Unknown(_)),
            )) => Err(MessageError::OutOfRange {
                what: "power off time",
                raw: time.code(),
            }),
            Request::ProtocolInfo
            | Request::Firmware
            | Request::SupportFunctions
            | Request::SupportFunctions2
            | Request::Battery(_)
            | Request::Equalizer
            | Request::NcAsm { .. }
            | Request::SpeakToChat
            | Request::SetSpeakToChat(_)
            | Request::SpeakToChatConfig
            | Request::PauseWhenTakenOff
            | Request::SetPauseWhenTakenOff(_)
            | Request::AutoPowerOff
            | Request::Dsee
            | Request::SetDsee(_)
            | Request::VoiceNotifications
            | Request::SetVoiceNotifications(_)
            | Request::PairedHosts
            | Request::TouchFunctions
            | Request::TouchChoices
            | Request::NcCycle
            | Request::Listed(_)
            | Request::SetListed(_, _)
            | Request::GeneralName(_)
            | Request::ListedAvailable(_)
            | Request::SetNcCycle(
                NcCycle::NcAmbientOff | NcCycle::NcAmbient | NcCycle::NcOff | NcCycle::AmbientOff,
            )
            | Request::SetAutoPowerOff(
                AutoPowerOff::Off | AutoPowerOff::WhenTakenOff | AutoPowerOff::After(_),
            ) => Ok(()),
            Request::SetEqPreset(preset) => check_preset(*preset),
            Request::SetTouchFunctions { left, right } => check_touch(*left, *right),
            Request::SetNcCycle(NcCycle::Unknown(raw)) => Err(MessageError::OutOfRange {
                what: "noise control cycle",
                raw: *raw,
            }),
            Request::SetSpeakToChatConfig { config, .. } => {
                if let Speak2ChatSensitivity::Unknown(raw) = config.sensitivity {
                    return Err(MessageError::OutOfRange {
                        what: "speak-to-chat sensitivity",
                        raw,
                    });
                }
                if let Speak2ChatTimeout::Unknown(raw) = config.timeout {
                    return Err(MessageError::OutOfRange {
                        what: "speak-to-chat timeout",
                        raw,
                    });
                }
                Ok(())
            }
        }
    }

    /// Refuses a request that changes a setting on a model that is only read
    /// ([`SonyCaps::read_only`]).
    pub(super) fn check_writable(&self, caps: &SonyCaps) -> Result<(), MessageError> {
        if caps.read_only && self.is_set() {
            return Err(MessageError::NotPorted {
                what: READ_ONLY_MODEL,
            });
        }
        Ok(())
    }

    /// Whether the request changes something on the device.
    fn is_set(&self) -> bool {
        match self {
            Request::SetNcAsm(_)
            | Request::SetEqPreset(_)
            | Request::SetEqBands { .. }
            | Request::SetTenBands(_)
            | Request::SetTenBandPreset(_)
            | Request::SetSpeakToChat(_)
            | Request::SetSpeakToChatConfig { .. }
            | Request::SetPauseWhenTakenOff(_)
            | Request::SetAutoPowerOff(_)
            | Request::SetDsee(_)
            | Request::SetVoiceNotifications(_)
            | Request::SetTouchFunctions { .. }
            | Request::SetNcCycle(_)
            | Request::SetListed(_, _) => true,
            Request::ProtocolInfo
            | Request::Firmware
            | Request::SupportFunctions
            | Request::SupportFunctions2
            | Request::Battery(_)
            | Request::Equalizer
            | Request::NcAsm { .. }
            | Request::SpeakToChat
            | Request::SpeakToChatConfig
            | Request::PauseWhenTakenOff
            | Request::AutoPowerOff
            | Request::Dsee
            | Request::VoiceNotifications
            | Request::PairedHosts
            | Request::TouchFunctions
            | Request::TouchChoices
            | Request::NcCycle
            | Request::Listed(_)
            | Request::GeneralName(_)
            | Request::ListedAvailable(_) => false,
        }
    }

    /// The command payload for this request on a model with the given capabilities. Validates
    /// first and never substitutes a value.
    ///
    /// # Errors
    /// Any error of [`Request::validate`], or [`MessageError::NotOnModel`] for
    /// [`ListeningMode::Wind`] on a model without wind-noise reduction, for a timed
    /// [`AutoPowerOff`] on a model without timed power off, or for
    /// [`AutoPowerOff::WhenTakenOff`] on a model with it, or [`MessageError::NotPorted`] for
    /// [`Request::SupportFunctions2`]; [`MessageError::Disabled`], [`MessageError::NeverSent`] or
    /// [`MessageError::NotSent`] from the wire guard (`super::guard`).
    pub fn payload(&self, caps: &SonyCaps) -> Result<Vec<u8>, MessageError> {
        let payload = self.build_unguarded(caps)?;
        // The wire guard, in production: a payload that is not on the list of commands we send
        // does not leave this function.
        check(Dialect::V1, self.message_type(), &payload)?;
        Ok(payload)
    }

    pub(super) fn build_unguarded(&self, caps: &SonyCaps) -> Result<Vec<u8>, MessageError> {
        self.validate()?;
        self.check_writable(caps)?;
        Ok(match self {
            Request::ProtocolInfo => vec![OP_GET_PROTOCOL_INFO, 0x00],
            Request::Firmware => vec![OP_GET_DEVICE_INFO, DEVICE_INFO_FIRMWARE],
            Request::SupportFunctions => vec![OP_GET_SUPPORT, 0x00],
            Request::SupportFunctions2 => {
                return Err(MessageError::NotPorted {
                    what: "the command-2 support list is not asked on protocol v1",
                });
            }
            Request::Battery(kind) => vec![OP_GET_BATTERY, kind.code()],
            Request::Equalizer => vec![OP_GET_EQ, 0x01],
            Request::NcAsm { asm_type } => vec![OP_GET_NC_ASM, *asm_type],
            Request::SetNcAsm(setting) => set_nc_asm_payload(*setting, caps.wind_noise_reduction)?,
            Request::SetEqPreset(preset) => vec![OP_SET_EQ, 0x01, preset.code(), 0x00],
            Request::SetEqBands { preset: _, bands } => {
                // Our deviation from upstream, which sends the preset with the bands: a WH-1000XM4
                // acknowledges that frame and drops it. With no preset named it applies the bands
                // and selects Manual itself (mos9527 d9f7a61, frames from that headset;
                // Gadgetbridge `SonyProtocolImplV1.setEqualizerCustomBands` sends the same).
                let mut out = vec![OP_SET_EQ, 0x01, EQ_PRESET_UNSPECIFIED, 0x06];
                for band in bands {
                    out.push(band_to_wire(*band)?);
                }
                out
            }
            Request::SpeakToChat => vec![OP_GET_SYSTEM_PARAM, PARAM_SPEAK_TO_CHAT],
            Request::SetSpeakToChat(on) => {
                vec![
                    OP_SET_SYSTEM_PARAM,
                    PARAM_SPEAK_TO_CHAT,
                    0x01,
                    u8::from(*on),
                ]
            }
            Request::SpeakToChatConfig => vec![OP_GET_SYSTEM_EXT, PARAM_SPEAK_TO_CHAT],
            Request::SetSpeakToChatConfig {
                config,
                focus_on_voice,
            } => speak_to_chat_config_payload(*config, *focus_on_voice)?,
            Request::PauseWhenTakenOff => vec![OP_GET_SYSTEM_PARAM, PARAM_PAUSE],
            Request::SetPauseWhenTakenOff(on) => {
                vec![OP_SET_SYSTEM_PARAM, PARAM_PAUSE, 0x00, u8::from(*on)]
            }
            Request::AutoPowerOff => vec![OP_GET_SYSTEM_PARAM, PARAM_AUTO_POWER_OFF],
            Request::SetAutoPowerOff(setting) => {
                let (state, time) = auto_power_off_bytes(*setting, caps.auto_power_off_by_time)?;
                vec![OP_SET_SYSTEM_PARAM, PARAM_AUTO_POWER_OFF, 0x01, state, time]
            }
            Request::Dsee => vec![OP_GET_AUDIO_PARAM, PARAM_AUDIO_UPSAMPLING],
            Request::SetDsee(on) => {
                vec![
                    OP_SET_AUDIO_PARAM,
                    PARAM_AUDIO_UPSAMPLING,
                    0x00,
                    u8::from(*on),
                ]
            }
            Request::VoiceNotifications => vec![OP_GET_VOICE_NOTIFICATIONS, 0x01, 0x01],
            Request::SetVoiceNotifications(on) => {
                vec![OP_SET_VOICE_NOTIFICATIONS, 0x01, 0x01, u8::from(*on)]
            }
            Request::PairedHosts => vec![OP_GET_PAIRED_HOSTS, PAIRED_HOSTS_LIST],
            // Upstream reads and sets these on protocol v2 only (`sonySocketV2.js`); its v1
            // socket has neither, although some v1 models carry `touchSensorSingle`.
            Request::SetTenBands(_) | Request::SetTenBandPreset(_) => {
                return Err(MessageError::NotPorted {
                    what: "the ten-band equalizer is read and set on protocol v2 only",
                });
            }
            Request::TouchFunctions
            | Request::TouchChoices
            | Request::SetTouchFunctions { .. }
            | Request::NcCycle
            | Request::SetNcCycle(_)
            | Request::Listed(_)
            | Request::SetListed(_, _)
            | Request::GeneralName(_)
            | Request::ListedAvailable(_) => {
                return Err(MessageError::NotPorted {
                    what: "touch controls are read and set on protocol v2 only",
                });
            }
        })
    }

    /// The message type this request is sent as: command 2 for the command-2 support list,
    /// voice notifications and paired hosts, command 1 for everything else.
    pub fn message_type(&self) -> MessageType {
        match self {
            Request::SupportFunctions2
            | Request::VoiceNotifications
            | Request::SetVoiceNotifications(_)
            | Request::PairedHosts => MessageType::Command2,
            Request::ProtocolInfo
            | Request::Firmware
            | Request::SupportFunctions
            | Request::Battery(_)
            | Request::Equalizer
            | Request::NcAsm { .. }
            | Request::SetNcAsm(_)
            | Request::SetEqPreset(_)
            | Request::SetEqBands { .. }
            | Request::SetTenBands(_)
            | Request::SetTenBandPreset(_)
            | Request::SpeakToChat
            | Request::SetSpeakToChat(_)
            | Request::SpeakToChatConfig
            | Request::SetSpeakToChatConfig { .. }
            | Request::PauseWhenTakenOff
            | Request::SetPauseWhenTakenOff(_)
            | Request::AutoPowerOff
            | Request::SetAutoPowerOff(_)
            | Request::Dsee
            | Request::SetDsee(_)
            | Request::TouchFunctions
            | Request::TouchChoices
            | Request::SetTouchFunctions { .. }
            | Request::NcCycle
            | Request::SetNcCycle(_)
            | Request::Listed(_)
            | Request::SetListed(_, _)
            | Request::GeneralName(_)
            | Request::ListedAvailable(_) => MessageType::Command1,
        }
    }
}

/// `FC 05 00 sens focus timeout`. Byte 4 is voice focus (Gadgetbridge@a0948ee1
/// SonyProtocolImplV1.java:191; mos9527@6d6296ad ProtocolV1T1.hpp:4064-4079, `voiceFocus`).
/// Upstream BudsLink writes 00, which turns voice focus off on every write
/// (`docs/upstream-sync.md`); here it is carried, and the write is refused when it is not known.
fn speak_to_chat_config_payload(
    config: SpeakToChatConfig,
    focus_on_voice: Option<bool>,
) -> Result<Vec<u8>, MessageError> {
    let Some(focus) = focus_on_voice else {
        return Err(MessageError::CurrentUnknown {
            what: "speak-to-chat voice focus",
        });
    };
    Ok(vec![
        OP_SET_SYSTEM_EXT,
        PARAM_SPEAK_TO_CHAT,
        0x00,
        config.sensitivity.code(),
        u8::from(focus),
        config.timeout.code(),
    ])
}

/// The `(state, time)` bytes upstream sends for an auto-power-off setting.
fn auto_power_off_bytes(setting: AutoPowerOff, by_time: bool) -> Result<(u8, u8), MessageError> {
    match setting {
        AutoPowerOff::Off => Ok((APO_STATE_DISABLE, 0x00)),
        AutoPowerOff::WhenTakenOff if by_time => Err(MessageError::NotOnModel {
            what: "auto power off when taken off",
        }),
        AutoPowerOff::WhenTakenOff => Ok((APO_STATE_ENABLE, 0x00)),
        AutoPowerOff::After(_) if !by_time => Err(MessageError::NotOnModel {
            what: "timed auto power off",
        }),
        AutoPowerOff::After(time) => Ok((time.code(), time.code())),
    }
}

/// Interprets the raw bytes of an auto-power-off reply for a model, with or without timed
/// power off.
///
/// # Errors
/// [`MessageError::OutOfRange`] for a state or time byte the model cannot report.
pub fn auto_power_off_from(
    state: u8,
    time: u8,
    by_time: bool,
) -> Result<AutoPowerOff, MessageError> {
    if by_time {
        if time > APO_MAX_TIME {
            return Err(MessageError::OutOfRange {
                what: "power off time",
                raw: time,
            });
        }
        match state {
            APO_STATE_DISABLE => Ok(AutoPowerOff::Off),
            0..=APO_MAX_TIME => Ok(AutoPowerOff::After(PowerOffTime::from_code(time))),
            raw => Err(MessageError::OutOfRange {
                what: "auto power off state",
                raw,
            }),
        }
    } else {
        if time != 0x00 {
            return Err(MessageError::OutOfRange {
                what: "auto power off time",
                raw: time,
            });
        }
        match state {
            APO_STATE_ENABLE => Ok(AutoPowerOff::WhenTakenOff),
            APO_STATE_DISABLE => Ok(AutoPowerOff::Off),
            raw => Err(MessageError::OutOfRange {
                what: "auto power off state",
                raw,
            }),
        }
    }
}

pub(super) fn check_preset(preset: EqPreset) -> Result<(), MessageError> {
    match preset {
        EqPreset::Unknown(raw) => Err(MessageError::OutOfRange {
            what: "eq preset",
            raw,
        }),
        EqPreset::Off
        | EqPreset::Bright
        | EqPreset::Excited
        | EqPreset::Mellow
        | EqPreset::Relaxed
        | EqPreset::Vocal
        | EqPreset::TrebleBoost
        | EqPreset::BassBoost
        | EqPreset::Speech
        | EqPreset::Manual
        | EqPreset::Custom1
        | EqPreset::Custom2 => Ok(()),
    }
}

pub(super) fn band_to_wire(band: i8) -> Result<u8, MessageError> {
    band.checked_add(BAND_OFFSET)
        .and_then(|v| u8::try_from(v).ok())
        .ok_or(MessageError::OutOfRange {
            what: "eq band",
            raw: u8::from_ne_bytes(band.to_ne_bytes()),
        })
}

fn set_nc_asm_payload(
    setting: NcAsmSetting,
    wind_supported: bool,
) -> Result<Vec<u8>, MessageError> {
    let mode = setting.mode;
    let is_off = mode == ListeningMode::Off;
    let on = if is_off { 0x00 } else { 0x11 };
    let wnr = if wind_supported { 0x02 } else { 0x00 };
    let code = match mode {
        ListeningMode::NoiseCancelling if wind_supported => 0x02,
        ListeningMode::NoiseCancelling => 0x01,
        ListeningMode::Wind if wind_supported => 0x01,
        ListeningMode::Wind => {
            return Err(MessageError::NotOnModel {
                what: "wind noise reduction",
            });
        }
        ListeningMode::Ambient | ListeningMode::Off => 0x00,
    };
    let level = if is_off || mode == ListeningMode::Ambient {
        setting.ambient_level.max(1)
    } else {
        0x00
    };
    Ok(vec![
        OP_SET_NC_ASM,
        0x02,
        on,
        wnr,
        code,
        0x01,
        u8::from(setting.focus_on_voice),
        level,
    ])
}

/// One paired host as the device lists it. Holds a raw Bluetooth address and a name, so
/// [`fmt::Debug`] prints neither.
#[derive(Clone, PartialEq, Eq)]
pub struct PairedHostRaw {
    /// The address as 17 ASCII bytes (`AA:BB:CC:DD:EE:FF`), exactly as sent.
    pub address: [u8; 17],
    /// The name the device shows for the host.
    pub name: String,
    /// Whether the host is connected (`conn != 0`).
    pub connected: bool,
    /// Whether this is the playing host: the last one whose `conn` byte equals the list's
    /// trailing byte, and only when that byte is not 0.
    pub playing: bool,
}

impl fmt::Debug for PairedHostRaw {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PairedHostRaw")
            .field("address", &"<redacted>")
            .field("name", &"<redacted>")
            .field("connected", &self.connected)
            .field("playing", &self.playing)
            .finish()
    }
}

/// A decoded reply or notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// Protocol version.
    ProtocolInfo {
        /// Major version.
        major: u16,
        /// Minor version.
        minor: u16,
    },
    /// Firmware version string.
    Firmware(String),
    /// Ids of the functions the device supports.
    SupportFunctions(Vec<u8>),
    /// Ids of the Command-2 functions the device supports (protocol v2 only).
    SupportFunctions2(Vec<u8>),
    /// Battery levels. `None` for a part means the device did not report it (a bud or the case
    /// sent level 0).
    Battery {
        /// Which battery this is about.
        kind: BatteryKind,
        /// `true` for a notification (the device pushed it), `false` for a reply.
        pushed: bool,
        /// Each part with its reading, if reported.
        parts: Vec<(Part, Option<Battery>)>,
    },
    /// Noise-control state.
    NcAsm {
        /// The setting.
        setting: NcAsmSetting,
        /// `true` for a notification, `false` for a reply.
        pushed: bool,
    },
    /// Equalizer state.
    Equalizer {
        /// The preset.
        preset: EqPreset,
        /// Band gains, -10 to 10.
        bands: [i8; 6],
        /// `true` for a notification, `false` for a reply.
        pushed: bool,
    },
    /// Ten-band equalizer state (protocol v2).
    TenBandEqualizer {
        /// The preset.
        preset: super::v2::TenBandPreset,
        /// Band gains, -6 to 6.
        bands: [i8; 10],
        /// `true` for a notification, `false` for a reply.
        pushed: bool,
    },
    /// Speak-to-chat on or off.
    SpeakToChat {
        /// Whether it is on.
        enabled: bool,
        /// `true` for a notification, `false` for a reply.
        pushed: bool,
    },
    /// Speak-to-chat configuration.
    SpeakToChatConfig {
        /// The configuration.
        config: SpeakToChatConfig,
        /// Voice focus (protocol v1 only): `None` on v2, which does not carry it, and for a
        /// byte other than `00` (off) or `01` (on).
        focus_on_voice: Option<bool>,
        /// `true` for a notification, `false` for a reply.
        pushed: bool,
    },
    /// Pause when taken off, on or off.
    PauseWhenTakenOff {
        /// Whether it is on.
        enabled: bool,
        /// `true` for a notification, `false` for a reply.
        pushed: bool,
    },
    /// Automatic power off, as raw bytes; interpret with [`auto_power_off_from`], which needs
    /// the model.
    AutoPowerOff {
        /// The state byte.
        state: u8,
        /// The time byte.
        time: u8,
        /// `true` for a notification, `false` for a reply.
        pushed: bool,
    },
    /// DSEE (audio upsampling) on or off.
    Dsee {
        /// Whether it is on.
        enabled: bool,
        /// `true` for a notification, `false` for a reply.
        pushed: bool,
    },
    /// Voice notifications on or off (command 2).
    VoiceNotifications {
        /// Whether they are on.
        enabled: bool,
        /// `true` for a notification, `false` for a reply.
        pushed: bool,
    },
    /// The paired hosts (command 2), with raw addresses and names.
    PairedHosts {
        /// The hosts, in the order the device lists them.
        hosts: Vec<PairedHostRaw>,
        /// `true` for a notification, `false` for a reply.
        pushed: bool,
    },
    /// What each earbud's touch sensor does (protocol v2).
    TouchFunctions {
        /// The left earbud's function.
        left: TouchFunction,
        /// The right earbud's function.
        right: TouchFunction,
        /// `true` for a notification, `false` for a reply.
        pushed: bool,
    },
    /// Which functions each earbud can have (protocol v2).
    TouchChoices(super::v2::TouchChoices),
    /// The modes the noise control steps through (protocol v2).
    NcCycle {
        /// The cycle.
        cycle: NcCycle,
        /// `true` for a notification, `false` for a reply.
        pushed: bool,
    },
    /// A setting the device lists itself (protocol v2).
    Listed {
        /// Which one.
        setting: Listed,
        /// Its value, as [`Listed::values`] has them.
        value: u8,
        /// The room, which comes with [`Listed::BackgroundMusic`] only.
        room: Option<u8>,
        /// `true` for a notification, `false` for a reply.
        pushed: bool,
    },
    /// What one of the general settings is (protocol v2).
    GeneralNamed {
        /// The byte that names it in a message.
        slot: u8,
        /// The setting, or `None` for one this app does not use.
        setting: Option<Listed>,
    },
    /// Whether a way of listening could be turned on now (protocol v2).
    ListedAvailable {
        /// Which one.
        setting: Listed,
        /// Whether the device says yes.
        available: bool,
        /// `true` for a notification, `false` for a reply.
        pushed: bool,
    },
    /// A message this codec does not handle; only opcode and length are kept.
    Unknown {
        /// Opcode.
        opcode: u8,
        /// Payload length.
        len: usize,
    },
}

/// Chooses the noise-control flavour to query from the support-function ids.
pub fn asm_type_for(support: &[u8]) -> u8 {
    if support.contains(&FN_NC_AND_AMBIENT) {
        0x02
    } else if support.contains(&FN_AMBIENT) {
        0x03
    } else if support.contains(&FN_NOISE_CANCELLING) {
        0x01
    } else {
        0x02
    }
}

/// Decodes one command payload (the payload of a [`super::frame::Frame`]) of the given type.
/// Command 1 and command 2 use separate opcode tables; any other type has no messages here and
/// decodes to [`Message::Unknown`].
///
/// # Errors
/// [`MessageError`] when the payload is empty, has the wrong length, or holds a value outside
/// its valid range. Nothing is clamped or replaced.
pub fn decode(kind: MessageType, payload: &[u8]) -> Result<Message, MessageError> {
    let Some((&opcode, _)) = payload.split_first() else {
        return Err(MessageError::Empty);
    };
    match kind {
        MessageType::Command1 => decode_command1(opcode, payload),
        MessageType::Command2 => decode_command2(opcode, payload),
        MessageType::Ack | MessageType::Unknown(_) => Ok(unknown(payload)),
    }
}

fn decode_command2(opcode: u8, payload: &[u8]) -> Result<Message, MessageError> {
    match opcode {
        OP_RET_VOICE_NOTIFICATIONS => decode_voice_notifications(payload, false),
        OP_NTFY_VOICE_NOTIFICATIONS => decode_voice_notifications(payload, true),
        OP_RET_PAIRED_HOSTS => decode_paired_hosts(payload, false),
        OP_NTFY_PAIRED_HOSTS => decode_paired_hosts(payload, true),
        other => Ok(Message::Unknown {
            opcode: other,
            len: payload.len(),
        }),
    }
}

/// Whether a v1 `47`/`49` payload is the voice-notification switch: a longer or shorter one with
/// the switch's two ids is a malformed switch.
pub fn is_voice_switch(payload: &[u8]) -> bool {
    matches!(payload, [_, 0x01, 0x01, ..])
}

// sonySocketV1.js `_parseVoiceNotifications`: length 4, then `booleanFromByte(payload[3])`.
// Upstream ignores `payload[2]`. A WH-1000XM3 on 4.5.2 sent `47 01 01 01` (the switch) but also
// `47 01 02 01` (language) and `47 01 03 07` (time) (mos9527 tests/, 6d6296a), so only detail 01
// is the switch.
fn decode_voice_notifications(payload: &[u8], pushed: bool) -> Result<Message, MessageError> {
    if !is_voice_switch(payload) {
        return Ok(unknown(payload));
    }
    let [_, _, _, value] = payload else {
        return Err(too_short(payload));
    };
    Ok(Message::VoiceNotifications {
        enabled: bool_byte(*value, "voice notifications")?,
        pushed,
    })
}

// sonySocketV1.js `_parseDeviceList`: `01 nn { addr[17] conn nameLen name }*nn pb`; the payload
// must end exactly one byte after the last host. Upstream's `playbackMac` is the last host whose
// `conn` equals `pb`, also when `pb` is 0. Deliberate deviation: `playing` needs `pb != 0`, so a
// disconnected host (conn 0) is never shown as playing.
fn decode_paired_hosts(payload: &[u8], pushed: bool) -> Result<Message, MessageError> {
    if payload.len() < 4 {
        return Err(too_short(payload));
    }
    if payload.get(1).copied() != Some(PAIRED_HOSTS_LIST) {
        return Ok(unknown(payload));
    }
    let count = payload.get(2).copied().map_or(0, usize::from);
    let mut offset = 3usize;
    let mut hosts = Vec::new();
    let mut conns = Vec::new();
    for _ in 0..count {
        let address_end = offset.saturating_add(HOST_ADDRESS_LEN);
        let mut address = [0u8; HOST_ADDRESS_LEN];
        match payload.get(offset..address_end) {
            Some(bytes) => address.copy_from_slice(bytes),
            None => return Err(too_short(payload)),
        }
        let (Some(&conn), Some(&name_len)) = (
            payload.get(address_end),
            payload.get(address_end.saturating_add(1)),
        ) else {
            return Err(too_short(payload));
        };
        let name_start = address_end.saturating_add(2);
        let name_end = name_start.saturating_add(usize::from(name_len));
        let Some(name_bytes) = payload.get(name_start..name_end) else {
            return Err(too_short(payload));
        };
        let name = std::str::from_utf8(name_bytes)
            .map_err(|_| MessageError::BadUtf8)?
            .to_owned();
        hosts.push(PairedHostRaw {
            address,
            name,
            connected: conn != 0,
            playing: false,
        });
        conns.push(conn);
        offset = name_end;
    }
    let Some(&play_byte) = payload.get(offset) else {
        return Err(too_short(payload));
    };
    if payload.len() != offset.saturating_add(1) {
        return Err(too_short(payload));
    }
    let playing = if play_byte == 0 {
        None
    } else {
        conns.iter().rposition(|conn| *conn == play_byte)
    };
    if let Some(host) = playing.and_then(|index| hosts.get_mut(index)) {
        host.playing = true;
    }
    Ok(Message::PairedHosts { hosts, pushed })
}

fn decode_command1(opcode: u8, payload: &[u8]) -> Result<Message, MessageError> {
    let len = payload.len();
    match opcode {
        OP_RET_PROTOCOL_INFO => decode_protocol_info(payload),
        OP_RET_DEVICE_INFO => decode_device_info(payload),
        OP_RET_SUPPORT => decode_support(payload),
        OP_RET_BATTERY => decode_battery(payload, false),
        OP_NTFY_BATTERY => decode_battery(payload, true),
        OP_RET_NC_ASM => decode_nc_asm(payload, false),
        OP_NTFY_NC_ASM => decode_nc_asm(payload, true),
        OP_RET_EQ => decode_eq(payload, false),
        OP_NTFY_EQ => decode_eq(payload, true),
        OP_RET_SYSTEM_PARAM => decode_system(payload, false),
        OP_NTFY_SYSTEM_PARAM => decode_system(payload, true),
        OP_RET_SYSTEM_EXT => decode_system_ext(payload, false),
        OP_NTFY_SYSTEM_EXT => decode_system_ext(payload, true),
        OP_RET_AUDIO_PARAM => decode_audio(payload, false),
        OP_NTFY_AUDIO_PARAM => decode_audio(payload, true),
        other => Ok(Message::Unknown { opcode: other, len }),
    }
}

/// Reads a 00/01 byte; upstream's `booleanFromByte` rejects anything else, and so do we.
pub(super) fn bool_byte(raw: u8, what: &'static str) -> Result<bool, MessageError> {
    match raw {
        0x00 => Ok(false),
        0x01 => Ok(true),
        raw => Err(MessageError::OutOfRange { what, raw }),
    }
}

fn unknown(payload: &[u8]) -> Message {
    let opcode = payload.first().copied().unwrap_or(0);
    Message::Unknown {
        opcode,
        len: payload.len(),
    }
}

fn decode_system(payload: &[u8], pushed: bool) -> Result<Message, MessageError> {
    match payload.get(1).copied() {
        Some(PARAM_PAUSE) => {
            let [_, _, _, value] = payload else {
                return Err(too_short(payload));
            };
            Ok(Message::PauseWhenTakenOff {
                enabled: bool_byte(*value, "pause when taken off")?,
                pushed,
            })
        }
        Some(PARAM_AUTO_POWER_OFF) => {
            let [_, _, _, state, time] = payload else {
                return Err(too_short(payload));
            };
            Ok(Message::AutoPowerOff {
                state: *state,
                time: *time,
                pushed,
            })
        }
        // Byte 2 names the parameter: only 01 is on/off (`_parseSpeakToChatEnable` returns on any
        // other). 02 is the preview mode, which a headset reports after a change of the setting.
        Some(PARAM_SPEAK_TO_CHAT)
            if payload
                .get(2)
                .is_some_and(|param| *param != SPEAK_TO_CHAT_ON_OFF) =>
        {
            Ok(unknown(payload))
        }
        Some(PARAM_SPEAK_TO_CHAT) => {
            let [_, _, _, value] = payload else {
                return Err(too_short(payload));
            };
            Ok(Message::SpeakToChat {
                enabled: bool_byte(*value, "speak to chat")?,
                pushed,
            })
        }
        Some(_) | None => Ok(unknown(payload)),
    }
}

fn decode_system_ext(payload: &[u8], pushed: bool) -> Result<Message, MessageError> {
    if payload.get(1).copied() != Some(PARAM_SPEAK_TO_CHAT) {
        return Ok(unknown(payload));
    }
    // Byte 4 is voice focus, `CommonOnOffSettingValue` OFF 00 / ON 01 (mos9527@6d6296ad
    // ProtocolV1T1.hpp:361-365, :3179-3194; Gadgetbridge@a0948ee1 SonyProtocolImplV1.java:1216).
    let [_, _, _, sensitivity, focus, timeout] = payload else {
        return Err(too_short(payload));
    };
    let focus_on_voice = match focus {
        0x00 => Some(false),
        0x01 => Some(true),
        _ => None,
    };
    Ok(Message::SpeakToChatConfig {
        config: SpeakToChatConfig {
            sensitivity: Speak2ChatSensitivity::from_code(*sensitivity),
            timeout: Speak2ChatTimeout::from_code(*timeout),
        },
        focus_on_voice,
        pushed,
    })
}

fn decode_audio(payload: &[u8], pushed: bool) -> Result<Message, MessageError> {
    // DSEE is parameter 02, the one its GET names. 01 is the connection mode: a WH-1000XM3 on
    // 4.5.2 sent both, `e7 01 00 00` and `e7 02 00 01` (mos9527 tests/, 6d6296a; named in its
    // `ProtocolV1T1.hpp` L150-154). Our deviation: upstream reads 01 as DSEE.
    if payload.get(1).copied() != Some(PARAM_DSEE) {
        return Ok(unknown(payload));
    }
    let [_, _, _, value] = payload else {
        return Err(too_short(payload));
    };
    Ok(Message::Dsee {
        enabled: bool_byte(*value, "dsee")?,
        pushed,
    })
}

pub(super) fn too_short(payload: &[u8]) -> MessageError {
    MessageError::TooShort {
        opcode: payload.first().copied().unwrap_or(0),
        len: payload.len(),
    }
}

fn decode_protocol_info(payload: &[u8]) -> Result<Message, MessageError> {
    match payload {
        [_, major, minor, ..] => Ok(Message::ProtocolInfo {
            major: u16::from(*major),
            minor: u16::from(*minor),
        }),
        _ => Err(too_short(payload)),
    }
}

pub(super) fn decode_device_info(payload: &[u8]) -> Result<Message, MessageError> {
    match payload {
        [_, DEVICE_INFO_FIRMWARE, n, rest @ ..] => {
            let n = usize::from(*n);
            let bytes = rest.get(..n).ok_or_else(|| too_short(payload))?;
            let text = std::str::from_utf8(bytes).map_err(|_| MessageError::BadUtf8)?;
            Ok(Message::Firmware(text.to_owned()))
        }
        [opcode, sub, ..] if *sub != DEVICE_INFO_FIRMWARE => Ok(Message::Unknown {
            opcode: *opcode,
            len: payload.len(),
        }),
        _ => Err(too_short(payload)),
    }
}

fn decode_support(payload: &[u8]) -> Result<Message, MessageError> {
    match payload {
        [_, _, n, rest @ ..] => {
            let ids = rest
                .get(..usize::from(*n))
                .ok_or_else(|| too_short(payload))?;
            Ok(Message::SupportFunctions(ids.to_vec()))
        }
        _ => Err(too_short(payload)),
    }
}

/// v1 charging status byte: `00`/`03` not charging, `01` charging, anything else unknown.
fn v1_charging(status: u8) -> Option<bool> {
    match status {
        0x00 | 0x03 => Some(false),
        0x01 => Some(true),
        _ => None,
    }
}

fn battery_reading(
    level: u8,
    status: u8,
    charging: fn(u8) -> Option<bool>,
) -> Result<Battery, MessageError> {
    let percent = Percent::new(level).ok_or(MessageError::OutOfRange {
        what: "battery level",
        raw: level,
    })?;
    Ok(Battery {
        percent,
        charging: charging(status),
    })
}

fn decode_battery(payload: &[u8], pushed: bool) -> Result<Message, MessageError> {
    let Some(kind_byte) = payload.get(1).copied() else {
        return Err(too_short(payload));
    };
    let Some(kind) = BatteryKind::from_code(kind_byte) else {
        // Other battery kinds (e.g. the 0x08..0x0A variants) are not handled; keep them visible.
        return Ok(Message::Unknown {
            opcode: payload.first().copied().unwrap_or(0),
            len: payload.len(),
        });
    };
    let parts = battery_parts(kind, payload, v1_charging)?;
    Ok(Message::Battery {
        kind,
        pushed,
        parts,
    })
}

/// The parts of a battery reply (`opcode kind level status [level status]`), with the charging
/// status byte read by `charging`.
pub(super) fn battery_parts(
    kind: BatteryKind,
    payload: &[u8],
    charging: fn(u8) -> Option<bool>,
) -> Result<Vec<(Part, Option<Battery>)>, MessageError> {
    // The patterns end in `..`: trailing bytes are accepted, as upstream does and v1 always did.
    // On v2 the THD replies may carry threshold bytes after the levels (a local choice, recorded
    // in docs/upstream-sync.md, not the exact length of plan call 4).
    // A bud or case level of 0 means the part did not report: not 0%. Upstream skips a bud at 0
    // and stores a case at 0 (`_parseBatteryStatus`); the case is our deviation (rule A1).
    let reported = |level: u8, status: u8| {
        if level == 0 {
            Ok(None)
        } else {
            battery_reading(level, status, charging).map(Some)
        }
    };
    Ok(match kind {
        BatteryKind::Single => {
            let [_, _, level, status, ..] = payload else {
                return Err(too_short(payload));
            };
            vec![(
                Part::Single,
                Some(battery_reading(*level, *status, charging)?),
            )]
        }
        BatteryKind::Case => {
            let [_, _, level, status, ..] = payload else {
                return Err(too_short(payload));
            };
            vec![(Part::Case, reported(*level, *status)?)]
        }
        BatteryKind::Dual => {
            let [_, _, left, left_status, right, right_status, ..] = payload else {
                return Err(too_short(payload));
            };
            vec![
                (Part::Left, reported(*left, *left_status)?),
                (Part::Right, reported(*right, *right_status)?),
            ]
        }
    })
}

fn decode_nc_asm(payload: &[u8], pushed: bool) -> Result<Message, MessageError> {
    let [_, _, m0, m1, m2, _, voice, level] = payload else {
        return Err(too_short(payload));
    };
    let mode = match (*m0, *m1, *m2) {
        (0x00, _, _) => ListeningMode::Off,
        (0x01, 0x00 | 0x02, 0x00) => ListeningMode::Ambient,
        (0x01, 0x00, _) | (0x01, 0x02, 0x02) => ListeningMode::NoiseCancelling,
        (0x01, 0x02, 0x01) => ListeningMode::Wind,
        (m0, m1, m2) => return Err(MessageError::UnknownMode { m0, m1, m2 }),
    };
    if *level > MAX_AMBIENT_LEVEL {
        return Err(MessageError::OutOfRange {
            what: "ambient level",
            raw: *level,
        });
    }
    // Upstream reads `payload[6] === 0x01`; any byte but 00 or 01 is an error here, not off.
    let focus_on_voice = match *voice {
        0x00 => false,
        0x01 => true,
        raw => {
            return Err(MessageError::OutOfRange {
                what: "focus on voice",
                raw,
            });
        }
    };
    Ok(Message::NcAsm {
        setting: NcAsmSetting {
            mode,
            focus_on_voice,
            ambient_level: *level,
        },
        pushed,
    })
}

pub(super) fn decode_eq(payload: &[u8], pushed: bool) -> Result<Message, MessageError> {
    let [_, _, preset, count, raw_bands @ ..] = payload else {
        return Err(too_short(payload));
    };
    if payload.len() != 4 + BAND_COUNT {
        return Err(too_short(payload));
    }
    if usize::from(*count) != BAND_COUNT {
        return Err(MessageError::OutOfRange {
            what: "eq band count",
            raw: *count,
        });
    }
    let mut bands = [0_i8; BAND_COUNT];
    for (slot, raw) in bands.iter_mut().zip(raw_bands) {
        let value = i8::try_from(*raw)
            .ok()
            .filter(|v| *v <= MAX_BAND.saturating_mul(2))
            .ok_or(MessageError::OutOfRange {
                what: "eq band",
                raw: *raw,
            })?;
        *slot = value.saturating_sub(BAND_OFFSET);
    }
    Ok(Message::Equalizer {
        preset: EqPreset::from_code(*preset),
        bands,
        pushed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::SonyCaps;
    use dc_core::{Battery, Part, Percent};
    use proptest::prelude::*;

    fn caps(wind: bool) -> SonyCaps {
        SonyCaps {
            wind_noise_reduction: wind,
            ..SonyCaps::NONE
        }
    }

    fn timed() -> SonyCaps {
        SonyCaps {
            auto_power_off_by_time: true,
            ..SonyCaps::NONE
        }
    }

    fn nc(mode: ListeningMode, voice: bool, level: u8) -> Request {
        Request::SetNcAsm(NcAsmSetting {
            mode,
            focus_on_voice: voice,
            ambient_level: level,
        })
    }

    // derived-upstream: sonySocketV1.js:setAmbientSoundControl, c7d169b, computed by hand from the algorithm
    #[test]
    fn set_nc_on_xm4() {
        let r = nc(ListeningMode::NoiseCancelling, false, 12);
        assert_eq!(
            r.payload(&caps(true)).unwrap(),
            vec![0x68, 0x02, 0x11, 0x02, 0x02, 0x01, 0x00, 0x00]
        );
    }

    // derived-upstream: sonySocketV1.js:setAmbientSoundControl, c7d169b, computed by hand from the algorithm
    #[test]
    fn set_ambient_12_voice_xm4() {
        let r = nc(ListeningMode::Ambient, true, 12);
        assert_eq!(
            r.payload(&caps(true)).unwrap(),
            vec![0x68, 0x02, 0x11, 0x02, 0x00, 0x01, 0x01, 0x0C]
        );
    }

    // derived-upstream: sonySocketV1.js:setAmbientSoundControl, c7d169b, computed by hand from the algorithm
    #[test]
    fn set_wind_xm4() {
        let r = nc(ListeningMode::Wind, false, 5);
        assert_eq!(
            r.payload(&caps(true)).unwrap(),
            vec![0x68, 0x02, 0x11, 0x02, 0x01, 0x01, 0x00, 0x00]
        );
    }

    // derived-upstream: sonySocketV1.js:setAmbientSoundControl, c7d169b, computed by hand from the algorithm
    #[test]
    fn set_off_keeps_level_at_least_1() {
        let r = nc(ListeningMode::Off, false, 0);
        assert_eq!(
            r.payload(&caps(true)).unwrap(),
            vec![0x68, 0x02, 0x00, 0x02, 0x00, 0x01, 0x00, 0x01]
        );
    }

    // derived-upstream: sonySocketV1.js:setAmbientSoundControl, c7d169b, computed by hand from the algorithm
    #[test]
    fn set_nc_without_wind() {
        let r = nc(ListeningMode::NoiseCancelling, false, 0);
        assert_eq!(
            r.payload(&caps(false)).unwrap(),
            vec![0x68, 0x02, 0x11, 0x00, 0x01, 0x01, 0x00, 0x00]
        );
    }

    // derived-upstream: sonySocketV1.js:_getProtocolInfo/_getDeviceInfoFirmware/_getSupportInfo/_getSingleBatteryRequest/_getDualBatteryRequest/_getCaseBatteryRequest/_getEqualizer/_getAmbientSoundControl, c7d169b
    #[test]
    fn request_payloads() {
        assert_eq!(
            Request::ProtocolInfo.payload(&caps(true)).unwrap(),
            vec![0x00, 0x00]
        );
        assert_eq!(
            Request::Firmware.payload(&caps(true)).unwrap(),
            vec![0x04, 0x02]
        );
        assert_eq!(
            Request::SupportFunctions.payload(&caps(true)).unwrap(),
            vec![0x06, 0x00]
        );
        assert_eq!(
            Request::Battery(BatteryKind::Single)
                .payload(&caps(true))
                .unwrap(),
            vec![0x10, 0x00]
        );
        assert_eq!(
            Request::Battery(BatteryKind::Dual)
                .payload(&caps(true))
                .unwrap(),
            vec![0x10, 0x01]
        );
        assert_eq!(
            Request::Battery(BatteryKind::Case)
                .payload(&caps(true))
                .unwrap(),
            vec![0x10, 0x02]
        );
        assert_eq!(
            Request::Equalizer.payload(&caps(true)).unwrap(),
            vec![0x56, 0x01]
        );
        assert_eq!(
            Request::NcAsm { asm_type: 0x02 }
                .payload(&caps(true))
                .unwrap(),
            vec![0x66, 0x02]
        );
        assert_eq!(
            Request::Equalizer.message_type(),
            crate::sony::frame::MessageType::Command1
        );
    }

    // derived-upstream: sonySocketV1.js:setEqualizerPreset, sonyConfig.js:EqualizerPreset, c7d169b, computed by hand from the algorithm
    // provenance of the bands frame: derived-upstream, `58 01 ff 06 ...` as mos9527 d9f7a61 records it
    // for a real WH-1000XM4 and Gadgetbridge SonyProtocolImplV1.java L409-426 builds it (a0948ee)
    #[test]
    fn eq_set_payloads() {
        assert_eq!(
            Request::SetEqPreset(EqPreset::Bright)
                .payload(&caps(true))
                .unwrap(),
            vec![0x58, 0x01, 0x10, 0x00]
        );
        let r = Request::SetEqBands {
            preset: EqPreset::Custom1,
            bands: [0, 2, 3, 0, -1, 1],
        };
        assert_eq!(
            r.payload(&caps(true)).unwrap(),
            vec![0x58, 0x01, 0xFF, 0x06, 0x0A, 0x0C, 0x0D, 0x0A, 0x09, 0x0B]
        );
    }

    // derived-upstream: sonyConfig.js:EqualizerPreset, c7d169b
    #[test]
    fn eq_preset_codes() {
        let table = [
            (EqPreset::Off, 0x00),
            (EqPreset::Bright, 0x10),
            (EqPreset::Excited, 0x11),
            (EqPreset::Mellow, 0x12),
            (EqPreset::Relaxed, 0x13),
            (EqPreset::Vocal, 0x14),
            (EqPreset::TrebleBoost, 0x15),
            (EqPreset::BassBoost, 0x16),
            (EqPreset::Speech, 0x17),
            (EqPreset::Manual, 0xA0),
            (EqPreset::Custom1, 0xA1),
            (EqPreset::Custom2, 0xA2),
            // our deviation (rule A3), not upstream: unknown codes are kept
            (EqPreset::Unknown(0x77), 0x77),
        ];
        for (preset, code) in table {
            assert_eq!(preset.code(), code);
            assert_eq!(EqPreset::from_code(code), preset);
        }
    }

    // derived-upstream: sonySocketV1.js:_parseBatteryStatus (Single), sonyConfig.js:PayloadTypeV1T1 COMMON_RET_BATTERY_LEVEL=0x11, c7d169b, computed by hand from the algorithm
    #[test]
    fn decodes_single_battery_reply() {
        assert_eq!(
            decode(MessageType::Command1, &[0x11, 0x00, 0x48, 0x00]).unwrap(),
            Message::Battery {
                kind: BatteryKind::Single,
                pushed: false,
                parts: vec![(
                    Part::Single,
                    Some(Battery {
                        percent: Percent::new(72).unwrap(),
                        charging: Some(false)
                    })
                )]
            }
        );
    }

    // derived-upstream: sonySocketV1.js:_parseBatteryStatus, sonyConfig.js:BatteryStatus (00 not charging, 01 charging, 03 charged), c7d169b, computed by hand from the algorithm;
    // status 02 (UNKNOWN) -> None is our deviation (rule A1), not upstream (upstream treats everything but 01 as discharging)
    #[test]
    fn decodes_case_battery_and_statuses() {
        let case = |status: u8| decode(MessageType::Command1, &[0x11, 0x02, 0x32, status]).unwrap();
        let charging = |m: Message| {
            let Message::Battery { parts, .. } = m else {
                panic!("not a battery: {m:?}");
            };
            parts[0].1.unwrap().charging
        };
        assert_eq!(charging(case(0x00)), Some(false));
        assert_eq!(charging(case(0x01)), Some(true));
        assert_eq!(charging(case(0x02)), None);
        assert_eq!(charging(case(0x03)), Some(false));
        let Message::Battery { kind, parts, .. } = case(0x00) else {
            panic!("not a battery");
        };
        assert_eq!(kind, BatteryKind::Case);
        assert_eq!(parts[0].0, Part::Case);
    }

    // derived-upstream: sonySocketV1.js:_parseBatteryStatus (Dual: level 0 skipped), sonyConfig.js COMMON_NTFY_BATTERY_LEVEL=0x13, c7d169b, computed by hand from the algorithm
    #[test]
    fn dual_zero_level_is_not_reported() {
        assert_eq!(
            decode(MessageType::Command1, &[0x13, 0x01, 0x00, 0x00, 0x3D, 0x01]).unwrap(),
            Message::Battery {
                kind: BatteryKind::Dual,
                pushed: true,
                parts: vec![
                    (Part::Left, None),
                    (
                        Part::Right,
                        Some(Battery {
                            percent: Percent::new(61).unwrap(),
                            charging: Some(true)
                        })
                    )
                ]
            }
        );
    }

    // derived-upstream for the layout: sonySocketV1.js:_parseBatteryStatus (Case: 11 02 <level> <status>), c7d169b;
    // level 0 -> not reported is our deviation (rule A1), not upstream (upstream stores the 0, shown as 0%)
    #[test]
    fn case_zero_level_is_not_reported() {
        assert_eq!(
            decode(MessageType::Command1, &[0x11, 0x02, 0x00, 0x00]).unwrap(),
            Message::Battery {
                kind: BatteryKind::Case,
                pushed: false,
                parts: vec![(Part::Case, None)]
            }
        );
    }

    // derived-upstream: sonySocketV1.js:_parseAmbientSoundControl, sonyConfig.js NC_ASM_RET_PARAM=0x67, c7d169b, computed by hand from the algorithm
    #[test]
    fn decodes_nc_asm_ambient() {
        assert_eq!(
            decode(
                MessageType::Command1,
                &[0x67, 0x02, 0x01, 0x02, 0x00, 0x01, 0x01, 0x0C]
            )
            .unwrap(),
            Message::NcAsm {
                setting: NcAsmSetting {
                    mode: ListeningMode::Ambient,
                    focus_on_voice: true,
                    ambient_level: 12
                },
                pushed: false
            }
        );
    }

    // derived-upstream: sonySocketV1.js:_parseAmbientSoundControl, sonyConfig.js NC_ASM_NTFY_PARAM=0x69, c7d169b, computed by hand from the algorithm
    #[test]
    fn decodes_nc_asm_wind_nc_off() {
        let mode = |p: [u8; 8]| {
            let Message::NcAsm { setting, pushed } = decode(MessageType::Command1, &p).unwrap()
            else {
                panic!("not nc/asm");
            };
            (setting.mode, pushed)
        };
        assert_eq!(
            mode([0x69, 0x02, 0x01, 0x02, 0x01, 0x01, 0x00, 0x00]),
            (ListeningMode::Wind, true)
        );
        assert_eq!(
            mode([0x69, 0x02, 0x01, 0x02, 0x02, 0x01, 0x00, 0x00]),
            (ListeningMode::NoiseCancelling, true)
        );
        assert_eq!(
            mode([0x67, 0x02, 0x01, 0x00, 0x00, 0x01, 0x00, 0x05]),
            (ListeningMode::Ambient, false)
        );
        assert_eq!(
            mode([0x67, 0x02, 0x01, 0x00, 0x01, 0x01, 0x00, 0x05]),
            (ListeningMode::NoiseCancelling, false)
        );
        assert_eq!(
            mode([0x67, 0x02, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01]),
            (ListeningMode::Off, false)
        );
    }

    // derived-upstream for the layout: sonySocketV1.js:_parseAmbientSoundControl (voice is payload[6]), c7d169b;
    // upstream reads voice as `payload[6] === 0x01` (any other byte is off); a byte other than 00 or 01 being an
    // error is our deviation (rule A1: not guessed as off)
    #[test]
    fn focus_on_voice_other_than_0_or_1_is_an_error() {
        assert!(matches!(
            decode(
                MessageType::Command1,
                &[0x67, 0x02, 0x01, 0x02, 0x00, 0x01, 0x02, 0x0C]
            ),
            Err(MessageError::OutOfRange {
                what: "focus on voice",
                raw: 0x02
            })
        ));
        let voice = |b: u8| match decode(
            MessageType::Command1,
            &[0x67, 0x02, 0x01, 0x02, 0x00, 0x01, b, 0x0C],
        ) {
            Ok(Message::NcAsm { setting, .. }) => setting.focus_on_voice,
            other => panic!("{other:?}"),
        };
        assert!(!voice(0x00));
        assert!(voice(0x01));
    }

    // derived-upstream: sonySocketV1.js:_parseBatteryStatus/_parseAmbientSoundControl/_parseEqualizer, c7d169b; out-of-range is an error, not clamped or replaced with 10: our deviation (rule A8), not upstream
    #[test]
    fn out_of_range_values_are_errors() {
        assert!(matches!(
            decode(MessageType::Command1, &[0x11, 0x00, 0x65, 0x00]),
            Err(MessageError::OutOfRange {
                what: "battery level",
                raw: 0x65
            })
        ));
        assert!(matches!(
            decode(
                MessageType::Command1,
                &[0x69, 0x02, 0x01, 0x02, 0x00, 0x01, 0x00, 0x15]
            ),
            Err(MessageError::OutOfRange {
                what: "ambient level",
                raw: 0x15
            })
        ));
        assert!(matches!(
            decode(
                MessageType::Command1,
                &[0x57, 0x01, 0xA0, 0x06, 0, 0, 21, 0, 0, 0]
            ),
            Err(MessageError::OutOfRange {
                what: "eq band",
                ..
            })
        ));
        assert!(matches!(
            decode(
                MessageType::Command1,
                &[0x67, 0x02, 0x01, 0x05, 0x00, 0x01, 0x00, 0x00]
            ),
            Err(MessageError::UnknownMode {
                m0: 1,
                m1: 5,
                m2: 0
            })
        ));
    }

    // derived-upstream: sonySocketV1.js:_parseEqualizer, c7d169b, computed by hand from the algorithm
    #[test]
    fn decodes_eq_and_unknown_preset() {
        assert_eq!(
            decode(
                MessageType::Command1,
                &[0x57, 0x01, 0xA1, 0x06, 0x0A, 0x0C, 0x0D, 0x0A, 0x09, 0x0B]
            )
            .unwrap(),
            Message::Equalizer {
                preset: EqPreset::Custom1,
                bands: [0, 2, 3, 0, -1, 1],
                pushed: false
            }
        );
        // our deviation (rule A3), not upstream: upstream drops unknown presets; we keep Unknown(0x77)
        assert_eq!(
            decode(
                MessageType::Command1,
                &[0x59, 0x01, 0x77, 0x06, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A]
            )
            .unwrap(),
            Message::Equalizer {
                preset: EqPreset::Unknown(0x77),
                bands: [0; 6],
                pushed: true
            }
        );
        // our deviation (rule A8), not upstream: upstream ignores an EQ frame whose band count is not 6; we report it.
        assert!(matches!(
            decode(
                MessageType::Command1,
                &[0x57, 0x01, 0xA1, 0x05, 0, 0, 0, 0, 0, 0]
            ),
            Err(MessageError::OutOfRange {
                what: "eq band count",
                raw: 5
            })
        ));
    }

    // derived-upstream: sonySocketV1.js:_parseDeviceInfoFirmware/_parseProtocolInfo/_parseSupportFunctionInfo, c7d169b, computed by hand from the algorithm
    #[test]
    fn decodes_firmware_protocol_info_and_support() {
        assert_eq!(
            decode(
                MessageType::Command1,
                &[0x05, 0x02, 0x05, b'2', b'.', b'5', b'.', b'0']
            )
            .unwrap(),
            Message::Firmware("2.5.0".to_owned())
        );
        assert_eq!(
            decode(MessageType::Command1, &[0x01, 0x02, 0x00]).unwrap(),
            Message::ProtocolInfo { major: 2, minor: 0 }
        );
        assert_eq!(
            decode(MessageType::Command1, &[0x05, 0x02, 0x02, 0xFF, 0xFE]),
            Err(MessageError::BadUtf8)
        );
        assert_eq!(
            decode(MessageType::Command1, &[0x07, 0x00, 0x03, 0x62, 0x10, 0x20]).unwrap(),
            Message::SupportFunctions(vec![0x62, 0x10, 0x20])
        );
    }

    // derived-upstream: sonySocketV1.js:_parseProtocolInfo/_parseBatteryStatus/_parseDeviceInfoFirmware/_parseSupportFunctionInfo length guards (upstream ignores short frames; we return TooShort: our deviation (rule A8), not upstream), c7d169b
    #[test]
    fn short_and_empty_payloads_are_errors() {
        assert_eq!(decode(MessageType::Command1, &[]), Err(MessageError::Empty));
        assert_eq!(
            decode(MessageType::Command1, &[0x01, 0x02]),
            Err(MessageError::TooShort {
                opcode: 0x01,
                len: 2
            })
        );
        assert_eq!(
            decode(MessageType::Command1, &[0x11, 0x00, 0x48]),
            Err(MessageError::TooShort {
                opcode: 0x11,
                len: 3
            })
        );
        assert_eq!(
            decode(MessageType::Command1, &[0x11, 0x01, 0x48, 0x00, 0x10]),
            Err(MessageError::TooShort {
                opcode: 0x11,
                len: 5
            })
        );
        assert_eq!(
            decode(MessageType::Command1, &[0x05, 0x02, 0x05, b'a']),
            Err(MessageError::TooShort {
                opcode: 0x05,
                len: 4
            })
        );
        assert_eq!(
            decode(MessageType::Command1, &[0x07, 0x00, 0x03, 0x62]),
            Err(MessageError::TooShort {
                opcode: 0x07,
                len: 4
            })
        );
        assert_eq!(
            decode(MessageType::Command1, &[0x67, 0x02, 0x01]),
            Err(MessageError::TooShort {
                opcode: 0x67,
                len: 3
            })
        );
        assert_eq!(
            decode(MessageType::Command1, &[0x57, 0x01]),
            Err(MessageError::TooShort {
                opcode: 0x57,
                len: 2
            })
        );
    }

    // derived-upstream: sonySocketV1.js message switch (unknown opcodes fall through), c7d169b; rule A9
    #[test]
    fn unknown_opcode_is_kept() {
        assert_eq!(
            decode(MessageType::Command1, &[0xEE, 1, 2]).unwrap(),
            Message::Unknown {
                opcode: 0xEE,
                len: 3
            }
        );
        // A device-info reply that is not the firmware kind is kept, not guessed at.
        assert_eq!(
            decode(MessageType::Command1, &[0x05, 0x01, 0x00]).unwrap(),
            Message::Unknown {
                opcode: 0x05,
                len: 3
            }
        );
    }

    // derived-upstream: sonySocketV1.js:setAmbientSoundControl/setEqualizer, c7d169b; refusing out-of-range requests: our deviation (rule A8), not upstream
    #[test]
    fn validate_refuses_out_of_range_requests() {
        let r = Request::SetEqBands {
            preset: EqPreset::Manual,
            bands: [11, 0, 0, 0, 0, 0],
        };
        assert!(matches!(
            r.validate(),
            Err(MessageError::OutOfRange {
                what: "eq band",
                ..
            })
        ));
        let r = Request::SetEqBands {
            preset: EqPreset::Manual,
            bands: [0, 0, 0, 0, 0, -11],
        };
        assert!(matches!(
            r.validate(),
            Err(MessageError::OutOfRange {
                what: "eq band",
                ..
            })
        ));
        let r = nc(ListeningMode::Ambient, false, 21);
        assert!(matches!(
            r.validate(),
            Err(MessageError::OutOfRange {
                what: "ambient level",
                ..
            })
        ));
        assert_eq!(nc(ListeningMode::Ambient, false, 20).validate(), Ok(()));
        let r = Request::SetEqBands {
            preset: EqPreset::Manual,
            bands: [10, -10, 0, 0, 0, 0],
        };
        assert_eq!(r.validate(), Ok(()));
    }

    // derived-upstream: sonySocketV1.js:_getCurrentState, sonyConfig.js FunctionTypeV1T1 0x61/0x62/0x63, c7d169b
    #[test]
    fn asm_type_selection() {
        assert_eq!(asm_type_for(&[0x11, 0x62, 0x63]), 0x02);
        assert_eq!(asm_type_for(&[0x63]), 0x03);
        assert_eq!(asm_type_for(&[0x61]), 0x01);
        assert_eq!(asm_type_for(&[]), 0x02);
    }

    proptest! {
        // Property: no input panics (rule B2); no expected bytes.
        #[test]
        fn decode_never_panics(p in proptest::collection::vec(any::<u8>(), 0..64)) {
            let _ = decode(MessageType::Command1, &p);
        }
    }

    // derived-upstream: sonySocketV1.js:_parseAmbientSoundControl, c7d169b (m1 02 knows m2 00, 01, 02 only); our deviation (rule A1), not upstream: other values are an error
    #[test]
    fn unknown_m2_under_m1_02_is_unknown_mode() {
        assert!(matches!(
            decode(
                MessageType::Command1,
                &[0x67, 0x02, 0x01, 0x02, 0x03, 0x01, 0x00, 0x00]
            ),
            Err(MessageError::UnknownMode {
                m0: 1,
                m1: 2,
                m2: 3
            })
        ));
    }

    // derived-upstream: sonySocketV1.js:setAmbientSoundControl (wind code only when _windNoiseReductionSupported), c7d169b; refusing instead of sending a different mode: our deviation (rule A8), not upstream
    #[test]
    fn wind_without_wind_support_is_refused() {
        let r = nc(ListeningMode::Wind, false, 0);
        assert_eq!(
            r.payload(&caps(false)),
            Err(MessageError::NotOnModel {
                what: "wind noise reduction"
            })
        );
    }

    // our deviation (rule A8), not upstream: payload() validates and never substitutes a value
    #[test]
    fn payload_refuses_invalid_requests() {
        assert!(matches!(
            nc(ListeningMode::Ambient, false, 21).payload(&caps(true)),
            Err(MessageError::OutOfRange {
                what: "ambient level",
                raw: 21
            })
        ));
        let r = Request::SetEqBands {
            preset: EqPreset::Manual,
            bands: [0, 0, 0, 0, 0, -11],
        };
        assert!(matches!(
            r.payload(&caps(true)),
            Err(MessageError::OutOfRange {
                what: "eq band",
                ..
            })
        ));
    }

    // derived-upstream: sonySocketV1.js:setEqualizerPreset (refuses invalid presets), c7d169b
    #[test]
    fn validate_refuses_unknown_eq_preset() {
        let r = Request::SetEqPreset(EqPreset::Unknown(0x77));
        assert_eq!(
            r.validate(),
            Err(MessageError::OutOfRange {
                what: "eq preset",
                raw: 0x77
            })
        );
        let r = Request::SetEqBands {
            preset: EqPreset::Unknown(0x01),
            bands: [0; 6],
        };
        assert_eq!(
            r.validate(),
            Err(MessageError::OutOfRange {
                what: "eq preset",
                raw: 0x01
            })
        );
        assert!(r.payload(&caps(true)).is_err());
    }

    fn too_short_err(opcode: u8, len: usize) -> MessageError {
        MessageError::TooShort { opcode, len }
    }

    // derived-upstream: sonySocketV1.js:_parseSpeakToChatEnable/setSpeakToChatEnabled, c7d169b
    #[test]
    fn speak_to_chat_roundtrip() {
        assert_eq!(
            Request::SpeakToChat.payload(&caps(false)).unwrap(),
            vec![0xF6, 0x05]
        );
        assert_eq!(
            decode(MessageType::Command1, &[0xF7, 0x05, 0x01, 0x01]).unwrap(),
            Message::SpeakToChat {
                enabled: true,
                pushed: false
            }
        );
        assert_eq!(
            decode(MessageType::Command1, &[0xF9, 0x05, 0x01, 0x00]).unwrap(),
            Message::SpeakToChat {
                enabled: false,
                pushed: true
            }
        );
    }

    // provenance: derived-doc, byte 2 names the parameter: 01 is on/off and 02 the preview mode
    // (mos9527/SonyHeadphonesClient@6d6296ad ProtocolV1T1.hpp:837-842
    // `SmartTalkingModeParameterType`, :2389-2398 the notification). BudsLink c7d169b
    // (sonySocketV1.js `_parseSpeakToChatEnable`) and Gadgetbridge@a0948ee1
    // (SonyProtocolImplV1.java `handleSpeakToChatEnabled`, "setting speak to chat sends a 0x02
    // back") read the state from parameter 01 alone.
    #[test]
    fn only_parameter_01_is_the_speak_to_chat_state() {
        for payload in [
            [0xF9, 0x05, 0x02, 0x00],
            [0xF9, 0x05, 0x02, 0x01],
            [0xF9, 0x05, 0x02, 0x07],
            [0xF7, 0x05, 0x02, 0x00],
            [0xF9, 0x05, 0x00, 0x01],
        ] {
            assert_eq!(
                decode(MessageType::Command1, &payload),
                Ok(Message::Unknown {
                    opcode: payload[0],
                    len: 4
                }),
                "{payload:02x?}"
            );
        }
    }

    // derived-upstream: sonySocketV1.js:_parseSpeakToChatConfig/setSpeakToChatConfig, sonyConfig.js:Speak2ChatSensitivity/Speak2ChatTimeout, c7d169b
    // Byte 4 of `FB/FD 05 00 sens focus timeout` is voice focus: Gadgetbridge@a0948ee1
    // SonyProtocolImplV1.java:1216 (`booleanFromByte(payload[4])`, null for any other byte) and
    // mos9527/SonyHeadphonesClient@6d6296ad ProtocolV1T1.hpp:3179-3194
    // (`RetSystemExParamChildPayloadSmartTalkingModeExParamType1Param`, `voiceFocus` at 0x4,
    // `CommonOnOffSettingValue` OFF 00 / ON 01, :361-365). BudsLink drops it.
    #[test]
    fn speak_to_chat_config_roundtrip() {
        assert_eq!(
            Request::SpeakToChatConfig.payload(&caps(false)).unwrap(),
            vec![0xFA, 0x05]
        );
        assert_eq!(
            decode(MessageType::Command1, &[0xFB, 0x05, 0x00, 0x01, 0x00, 0x02]).unwrap(),
            Message::SpeakToChatConfig {
                config: SpeakToChatConfig {
                    sensitivity: Speak2ChatSensitivity::High,
                    timeout: Speak2ChatTimeout::Long
                },
                focus_on_voice: Some(false),
                pushed: false
            }
        );
        assert_eq!(
            decode(MessageType::Command1, &[0xFD, 0x05, 0x00, 0x02, 0x00, 0x03]).unwrap(),
            Message::SpeakToChatConfig {
                config: SpeakToChatConfig {
                    sensitivity: Speak2ChatSensitivity::Low,
                    timeout: Speak2ChatTimeout::Off
                },
                focus_on_voice: Some(false),
                pushed: true
            }
        );
        assert_eq!(
            decode(MessageType::Command1, &[0xFB, 0x05, 0x00, 0x00, 0x00, 0x00]).unwrap(),
            Message::SpeakToChatConfig {
                config: SpeakToChatConfig {
                    sensitivity: Speak2ChatSensitivity::Auto,
                    timeout: Speak2ChatTimeout::Short
                },
                focus_on_voice: Some(false),
                pushed: false
            }
        );
        assert_eq!(
            decode(MessageType::Command1, &[0xFB, 0x05, 0x00, 0x00, 0x00, 0x01]).unwrap(),
            Message::SpeakToChatConfig {
                config: SpeakToChatConfig {
                    sensitivity: Speak2ChatSensitivity::Auto,
                    timeout: Speak2ChatTimeout::Standard
                },
                focus_on_voice: Some(false),
                pushed: false
            }
        );
        // Byte 4 is voice focus: 01 on, anything but 00 or 01 is not known (never "off").
        assert_eq!(
            decode(MessageType::Command1, &[0xFB, 0x05, 0x00, 0x01, 0x01, 0x02]).unwrap(),
            Message::SpeakToChatConfig {
                config: SpeakToChatConfig {
                    sensitivity: Speak2ChatSensitivity::High,
                    timeout: Speak2ChatTimeout::Long
                },
                focus_on_voice: Some(true),
                pushed: false
            }
        );
        assert_eq!(
            decode(MessageType::Command1, &[0xFB, 0x05, 0x00, 0x01, 0x02, 0x02]).unwrap(),
            Message::SpeakToChatConfig {
                config: SpeakToChatConfig {
                    sensitivity: Speak2ChatSensitivity::High,
                    timeout: Speak2ChatTimeout::Long
                },
                focus_on_voice: None,
                pushed: false
            }
        );
    }

    // derived-upstream: sonySocketV1.js:_parsePauseWhenTakenOff/setPauseWhenTakenOff, c7d169b
    #[test]
    fn pause_roundtrip() {
        assert_eq!(
            Request::PauseWhenTakenOff.payload(&caps(false)).unwrap(),
            vec![0xF6, 0x03]
        );
        assert_eq!(
            decode(MessageType::Command1, &[0xF7, 0x03, 0x00, 0x01]).unwrap(),
            Message::PauseWhenTakenOff {
                enabled: true,
                pushed: false
            }
        );
        assert_eq!(
            decode(MessageType::Command1, &[0xF9, 0x03, 0x00, 0x00]).unwrap(),
            Message::PauseWhenTakenOff {
                enabled: false,
                pushed: true
            }
        );
    }

    // derived-upstream: sonySocketV1.js:setAutomaticPowerOff (not by time: state ENABLE 0x10 / DISABLE 0x11, time 0), sonyConfig.js:AutoPowerOffState, c7d169b
    #[test]
    fn auto_power_off_on_off_only() {
        let c = caps(false);
        assert_eq!(
            Request::SetAutoPowerOff(AutoPowerOff::WhenTakenOff)
                .payload(&c)
                .unwrap(),
            vec![0xF8, 0x04, 0x01, 0x10, 0x00]
        );
        assert_eq!(
            Request::SetAutoPowerOff(AutoPowerOff::Off)
                .payload(&c)
                .unwrap(),
            vec![0xF8, 0x04, 0x01, 0x11, 0x00]
        );
        assert_eq!(Request::AutoPowerOff.payload(&c).unwrap(), vec![0xF6, 0x04]);
        assert_eq!(
            decode(MessageType::Command1, &[0xF7, 0x04, 0x01, 0x10, 0x00]).unwrap(),
            Message::AutoPowerOff {
                state: 0x10,
                time: 0x00,
                pushed: false
            }
        );
        assert_eq!(
            auto_power_off_from(0x10, 0x00, false),
            Ok(AutoPowerOff::WhenTakenOff)
        );
        assert_eq!(
            auto_power_off_from(0x11, 0x00, false),
            Ok(AutoPowerOff::Off)
        );
    }

    // derived-upstream: sonySocketV1.js:setAutomaticPowerOff/_parseAutomaticPowerOff (by time: state = time code, DISABLE 0x11, time 0), sonyConfig.js:AutoPowerOffTime, c7d169b
    #[test]
    fn auto_power_off_by_time() {
        let c = timed();
        assert_eq!(
            Request::SetAutoPowerOff(AutoPowerOff::After(PowerOffTime::Min30))
                .payload(&c)
                .unwrap(),
            vec![0xF8, 0x04, 0x01, 0x01, 0x01]
        );
        assert_eq!(
            Request::SetAutoPowerOff(AutoPowerOff::Off)
                .payload(&c)
                .unwrap(),
            vec![0xF8, 0x04, 0x01, 0x11, 0x00]
        );
        assert_eq!(
            auto_power_off_from(0x01, 0x01, true),
            Ok(AutoPowerOff::After(PowerOffTime::Min30))
        );
        assert_eq!(
            auto_power_off_from(0x03, 0x03, true),
            Ok(AutoPowerOff::After(PowerOffTime::Hour3))
        );
        assert_eq!(auto_power_off_from(0x11, 0x00, true), Ok(AutoPowerOff::Off));
        assert_eq!(
            auto_power_off_from(0x02, 0x02, true),
            Ok(AutoPowerOff::After(PowerOffTime::Hour1))
        );
        assert_eq!(
            auto_power_off_from(0x00, 0x00, true),
            Ok(AutoPowerOff::After(PowerOffTime::Min5))
        );
    }

    // provenance: observed, WH-1000XM3 firmware 4.5.2, 2026-10-08, mos9527 tests/ (6d6296a):
    // `e7 02 00 01`, `e9 02 00 00`, `e9 02 00 01` are DSEE; `e7 01 00 00` is the connection mode,
    // whose push has the same layout.
    #[test]
    fn dsee_reply_is_type_02_only() {
        assert_eq!(
            Request::Dsee.payload(&caps(false)).unwrap(),
            vec![0xE6, 0x02]
        );
        for (bytes, pushed) in [
            ([0xE7, 0x02, 0x00, 0x01], false),
            ([0xE9, 0x02, 0x00, 0x01], true),
        ] {
            assert_eq!(
                decode(MessageType::Command1, &bytes).unwrap(),
                Message::Dsee {
                    enabled: true,
                    pushed
                }
            );
        }
        assert_eq!(
            decode(MessageType::Command1, &[0xE9, 0x02, 0x00, 0x00]).unwrap(),
            Message::Dsee {
                enabled: false,
                pushed: true
            }
        );
        for bytes in [[0xE7, 0x01, 0x00, 0x00], [0xE9, 0x01, 0x00, 0x01]] {
            assert_eq!(
                decode(MessageType::Command1, &bytes).unwrap(),
                Message::Unknown {
                    opcode: bytes[0],
                    len: 4
                }
            );
        }
    }

    // derived-upstream: sonySocketV1.js:setSpeakToChatEnabled/setSpeakToChatConfig/setPauseWhenTakenOff/setAutomaticPowerOff/setAudioUpsampling, c7d169b
    #[test]
    fn set_payloads_match_upstream() {
        let c = timed();
        assert_eq!(
            Request::SetSpeakToChat(true).payload(&c).unwrap(),
            vec![0xF8, 0x05, 0x01, 0x01]
        );
        assert_eq!(
            Request::SetSpeakToChat(false).payload(&c).unwrap(),
            vec![0xF8, 0x05, 0x01, 0x00]
        );
        // Byte 4 carries voice focus as the device reported it: Gadgetbridge@a0948ee1
        // SonyProtocolImplV1.java:183-196 (`config.isFocusOnVoice() ? 0x01 : 0x00` at :191);
        // mos9527@6d6296ad ProtocolV1T1.hpp:4064-4079 (`SetSystemExParammartTalkingModeExParam
        // Type1Param`, `voiceFocus` at 0x4). BudsLink sends 00 whatever the device had.
        let low_standard = SpeakToChatConfig {
            sensitivity: Speak2ChatSensitivity::Low,
            timeout: Speak2ChatTimeout::Standard,
        };
        assert_eq!(
            Request::SetSpeakToChatConfig {
                config: low_standard,
                focus_on_voice: Some(false)
            }
            .payload(&c)
            .unwrap(),
            vec![0xFC, 0x05, 0x00, 0x02, 0x00, 0x01]
        );
        assert_eq!(
            Request::SetSpeakToChatConfig {
                config: low_standard,
                focus_on_voice: Some(true)
            }
            .payload(&c)
            .unwrap(),
            vec![0xFC, 0x05, 0x00, 0x02, 0x01, 0x01]
        );
        // Not reported: the write is refused, never sent with a guessed byte.
        assert_eq!(
            Request::SetSpeakToChatConfig {
                config: low_standard,
                focus_on_voice: None
            }
            .payload(&c),
            Err(MessageError::CurrentUnknown {
                what: "speak-to-chat voice focus"
            })
        );
        assert_eq!(
            Request::SetPauseWhenTakenOff(true).payload(&c).unwrap(),
            vec![0xF8, 0x03, 0x00, 0x01]
        );
        assert_eq!(
            Request::SetPauseWhenTakenOff(false).payload(&c).unwrap(),
            vec![0xF8, 0x03, 0x00, 0x00]
        );
        assert_eq!(
            Request::SetAutoPowerOff(AutoPowerOff::After(PowerOffTime::Hour3))
                .payload(&c)
                .unwrap(),
            vec![0xF8, 0x04, 0x01, 0x03, 0x03]
        );
        assert_eq!(
            Request::SetDsee(true).payload(&c).unwrap(),
            vec![0xE8, 0x02, 0x00, 0x01]
        );
        assert_eq!(
            Request::SetDsee(false).payload(&c).unwrap(),
            vec![0xE8, 0x02, 0x00, 0x00]
        );
    }

    // derived-upstream: sonyConfig.js:Speak2ChatSensitivity/Speak2ChatTimeout, c7d169b (codes
    // 00..02 and 00..03); an unknown code is refused before the payload is built (rule A1). Moved
    // out of `out_of_set_values_are_errors` unchanged.
    #[test]
    fn speak_to_chat_config_write_refuses_unknown_codes() {
        let bad_sens = Request::SetSpeakToChatConfig {
            config: SpeakToChatConfig {
                sensitivity: Speak2ChatSensitivity::Unknown(7),
                timeout: Speak2ChatTimeout::Short,
            },
            focus_on_voice: Some(false),
        };
        assert_eq!(
            bad_sens.payload(&caps(false)),
            Err(MessageError::OutOfRange {
                what: "speak-to-chat sensitivity",
                raw: 7
            })
        );
        let bad_timeout = Request::SetSpeakToChatConfig {
            config: SpeakToChatConfig {
                sensitivity: Speak2ChatSensitivity::Auto,
                timeout: Speak2ChatTimeout::Unknown(9),
            },
            focus_on_voice: Some(false),
        };
        assert_eq!(
            bad_timeout.payload(&caps(false)),
            Err(MessageError::OutOfRange {
                what: "speak-to-chat timeout",
                raw: 9
            })
        );
    }

    // derived-upstream: sonySocketV1.js:booleanFromByte users (_parsePauseWhenTakenOff etc.), isValidByte in _parseSpeakToChatConfig/_parseAutomaticPowerOff, c7d169b; our rule: out-of-set is an error
    #[test]
    fn out_of_set_values_are_errors() {
        assert_eq!(
            decode(MessageType::Command1, &[0xF7, 0x03, 0x00, 0x02]),
            Err(MessageError::OutOfRange {
                what: "pause when taken off",
                raw: 2
            })
        );
        assert!(matches!(
            decode(MessageType::Command1, &[0xF7, 0x05, 0x01, 0x02]),
            Err(MessageError::OutOfRange { raw: 2, .. })
        ));
        assert!(matches!(
            decode(MessageType::Command1, &[0xE7, 0x02, 0x00, 0x02]),
            Err(MessageError::OutOfRange { raw: 2, .. })
        ));
        // open-ended enums keep the raw value
        assert_eq!(
            decode(MessageType::Command1, &[0xFB, 0x05, 0x00, 0x07, 0x00, 0x09]).unwrap(),
            Message::SpeakToChatConfig {
                config: SpeakToChatConfig {
                    sensitivity: Speak2ChatSensitivity::Unknown(7),
                    timeout: Speak2ChatTimeout::Unknown(9)
                },
                focus_on_voice: Some(false),
                pushed: false
            }
        );
        let bad_time = Request::SetAutoPowerOff(AutoPowerOff::After(PowerOffTime::Unknown(5)));
        assert_eq!(
            bad_time.payload(&timed()),
            Err(MessageError::OutOfRange {
                what: "power off time",
                raw: 5
            })
        );
        assert!(matches!(
            auto_power_off_from(0x12, 0x00, false),
            Err(MessageError::OutOfRange { raw: 0x12, .. })
        ));
        assert!(matches!(
            auto_power_off_from(0x10, 0x01, false),
            Err(MessageError::OutOfRange { raw: 0x01, .. })
        ));
        assert!(matches!(
            auto_power_off_from(0x12, 0x00, true),
            Err(MessageError::OutOfRange { raw: 0x12, .. })
        ));
        assert!(matches!(
            auto_power_off_from(0x10, 0x00, true),
            Err(MessageError::OutOfRange { raw: 0x10, .. })
        ));
        assert!(matches!(
            auto_power_off_from(0x01, 0x07, true),
            Err(MessageError::OutOfRange { raw: 0x07, .. })
        ));
    }

    // derived-upstream: sonySocketV1.js:setAutomaticPowerOff (by-time branch only when _automaticPowerOffByTime); refusing instead of sending a different state: our deviation (rule A8), not upstream
    #[test]
    fn timed_power_off_not_on_model() {
        assert_eq!(
            Request::SetAutoPowerOff(AutoPowerOff::After(PowerOffTime::Min5)).payload(&caps(false)),
            Err(MessageError::NotOnModel {
                what: "timed auto power off"
            })
        );
        assert_eq!(
            Request::SetAutoPowerOff(AutoPowerOff::WhenTakenOff).payload(&timed()),
            Err(MessageError::NotOnModel {
                what: "auto power off when taken off"
            })
        );
    }

    // derived-upstream: sonySocketV1.js:_parseSpeakToChatEnable (len 4), _parseSpeakToChatConfig (len 6), _parsePauseWhenTakenOff (len 4), _parseAutomaticPowerOff (len 5), _parseAudioUpsampling (len 4), c7d169b
    #[test]
    fn wrong_length_is_an_error() {
        assert_eq!(
            decode(MessageType::Command1, &[0xF7, 0x05, 0x01]),
            Err(too_short_err(0xF7, 3))
        );
        assert_eq!(
            decode(MessageType::Command1, &[0xF7, 0x05, 0x01, 0x01, 0x00]),
            Err(too_short_err(0xF7, 5))
        );
        assert_eq!(
            decode(MessageType::Command1, &[0xFB, 0x05, 0x00, 0x01, 0x00]),
            Err(too_short_err(0xFB, 5))
        );
        assert_eq!(
            decode(
                MessageType::Command1,
                &[0xFB, 0x05, 0x00, 0x01, 0x00, 0x01, 0x00]
            ),
            Err(too_short_err(0xFB, 7))
        );
        assert_eq!(
            decode(MessageType::Command1, &[0xF7, 0x03, 0x00]),
            Err(too_short_err(0xF7, 3))
        );
        assert_eq!(
            decode(MessageType::Command1, &[0xF9, 0x03, 0x00, 0x01, 0x00]),
            Err(too_short_err(0xF9, 5))
        );
        assert_eq!(
            decode(MessageType::Command1, &[0xF7, 0x04, 0x01, 0x10]),
            Err(too_short_err(0xF7, 4))
        );
        assert_eq!(
            decode(MessageType::Command1, &[0xF7, 0x04, 0x01, 0x10, 0x00, 0x00]),
            Err(too_short_err(0xF7, 6))
        );
        assert_eq!(
            decode(MessageType::Command1, &[0xE7, 0x02, 0x00]),
            Err(too_short_err(0xE7, 3))
        );
        assert_eq!(
            decode(MessageType::Command1, &[0xE9, 0x02, 0x00, 0x01, 0x00]),
            Err(too_short_err(0xE9, 5))
        );
    }

    // provenance: observed, WH-1000XM3 firmware 4.5.2, 2026-10-08, mos9527 tests/ (6d6296a):
    // details 02 (language) and 03 (time) answer with the switch's opcode and length.
    #[test]
    fn voice_guidance_language_and_time_are_not_the_switch() {
        for bytes in [[0x47, 0x01, 0x02, 0x01], [0x47, 0x01, 0x03, 0x07]] {
            assert_eq!(
                decode(MessageType::Command2, &bytes),
                Ok(Message::Unknown {
                    opcode: 0x47,
                    len: 4
                })
            );
        }
    }

    // derived-upstream: sonySocketV1.js:_parseVoiceNotifications / handleMessageType2 dispatch, c7d169b
    #[test]
    fn voice_notifications_only_on_command_2() {
        assert_eq!(
            decode(MessageType::Command2, &[0x47, 0x01, 0x01, 0x01]).unwrap(),
            Message::VoiceNotifications {
                enabled: true,
                pushed: false
            }
        );
        assert_eq!(
            decode(MessageType::Command2, &[0x49, 0x01, 0x01, 0x00]).unwrap(),
            Message::VoiceNotifications {
                enabled: false,
                pushed: true
            }
        );
        assert_eq!(
            decode(MessageType::Command1, &[0x47, 0x01, 0x01, 0x01]).unwrap(),
            Message::Unknown {
                opcode: 0x47,
                len: 4
            }
        );
        assert_eq!(
            decode(MessageType::Command2, &[0x47, 0x01, 0x01]),
            Err(too_short_err(0x47, 3))
        );
        assert_eq!(
            decode(MessageType::Command2, &[0x47, 0x01, 0x01, 0x02]),
            Err(MessageError::OutOfRange {
                what: "voice notifications",
                raw: 2
            })
        );
        // every other command-2 opcode is unknown
        assert_eq!(
            decode(MessageType::Command2, &[0x11, 0x00, 0x48, 0x00]).unwrap(),
            Message::Unknown {
                opcode: 0x11,
                len: 4
            }
        );
    }

    // derived-upstream: sonySocketV1.js:_getVoiceNotifications/setVoiceNotifications, c7d169b
    #[test]
    fn voice_notifications_set_bytes() {
        let c = caps(true);
        assert_eq!(
            Request::VoiceNotifications.payload(&c).unwrap(),
            vec![0x46, 0x01, 0x01]
        );
        assert_eq!(
            Request::SetVoiceNotifications(true).payload(&c).unwrap(),
            vec![0x48, 0x01, 0x01, 0x01]
        );
        assert_eq!(
            Request::SetVoiceNotifications(false).payload(&c).unwrap(),
            vec![0x48, 0x01, 0x01, 0x00]
        );
    }

    fn host(addr: &str, conn: u8, name: &str) -> Vec<u8> {
        let mut out = addr.as_bytes().to_vec();
        out.push(conn);
        out.push(u8::try_from(name.len()).unwrap());
        out.extend_from_slice(name.as_bytes());
        out
    }

    fn host_list(op: u8, hosts: &[Vec<u8>], pb: u8) -> Vec<u8> {
        let mut out = vec![op, 0x01, u8::try_from(hosts.len()).unwrap()];
        for h in hosts {
            out.extend_from_slice(h);
        }
        out.push(pb);
        out
    }

    // derived-upstream: sonySocketV1.js:_parseDeviceList / _getDeviceList, c7d169b
    #[test]
    fn paired_hosts_two_hosts_one_playing() {
        assert_eq!(
            Request::PairedHosts.payload(&caps(true)).unwrap(),
            vec![0x36, 0x01]
        );
        let a = "02:00:00:00:00:0A";
        let b = "02:00:00:00:00:0B";
        let payload = host_list(
            0x37,
            &[host(a, 0x01, "Test Phone"), host(b, 0x00, "Test Laptop")],
            0x01,
        );
        let mut addr_a = [0u8; 17];
        addr_a.copy_from_slice(a.as_bytes());
        let mut addr_b = [0u8; 17];
        addr_b.copy_from_slice(b.as_bytes());
        assert_eq!(
            decode(MessageType::Command2, &payload).unwrap(),
            Message::PairedHosts {
                hosts: vec![
                    PairedHostRaw {
                        address: addr_a,
                        name: "Test Phone".to_string(),
                        connected: true,
                        playing: true
                    },
                    PairedHostRaw {
                        address: addr_b,
                        name: "Test Laptop".to_string(),
                        connected: false,
                        playing: false
                    },
                ],
                pushed: false
            }
        );
        let pushed = host_list(0x39, &[host(a, 0x01, "Test Phone")], 0x00);
        let Message::PairedHosts { hosts, pushed } =
            decode(MessageType::Command2, &pushed).unwrap()
        else {
            panic!("not hosts");
        };
        assert!(pushed);
        assert_eq!(hosts.len(), 1);
        assert!(hosts[0].connected);
        // trailing byte 0 is no host's play state: the connected host is not playing
        assert!(!hosts[0].playing);
    }

    // derived-upstream: sonySocketV1.js:_parseDeviceList (length check), c7d169b
    #[test]
    fn paired_hosts_bad_length_is_error() {
        let a = "02:00:00:00:00:0A";
        let good = host_list(0x37, &[host(a, 0x01, "Test Phone")], 0x01);
        // a byte too many
        let mut long = good.clone();
        long.push(0x00);
        assert_eq!(
            decode(MessageType::Command2, &long),
            Err(too_short_err(0x37, long.len()))
        );
        // trailing byte missing
        let short = &good[..good.len() - 1];
        assert_eq!(
            decode(MessageType::Command2, short),
            Err(too_short_err(0x37, short.len()))
        );
        // host cut inside its name
        let cut = &good[..good.len() - 4];
        assert_eq!(
            decode(MessageType::Command2, cut),
            Err(too_short_err(0x37, cut.len()))
        );
        // shorter than the 4-byte minimum
        assert_eq!(
            decode(MessageType::Command2, &[0x37, 0x01, 0x00]),
            Err(too_short_err(0x37, 3))
        );
        // non-UTF-8 name
        let mut bad = host_list(0x37, &[host(a, 0x01, "ab")], 0x01);
        let name_at = 3 + 17 + 2;
        bad[name_at] = 0xFF;
        assert_eq!(
            decode(MessageType::Command2, &bad),
            Err(MessageError::BadUtf8)
        );
    }

    // derived-upstream: sonySocketV1.js:_parseDeviceList (`connectedStatus === payload[last]`), c7d169b
    #[test]
    fn paired_hosts_play_byte_matches_conn_not_zero() {
        let a = "02:00:00:00:00:0A";
        let b = "02:00:00:00:00:0B";
        let payload = host_list(
            0x37,
            &[host(a, 0x01, "Test Phone"), host(b, 0x01, "Test Laptop")],
            0x01,
        );
        let Message::PairedHosts { hosts, .. } = decode(MessageType::Command2, &payload).unwrap()
        else {
            panic!("not hosts");
        };
        // upstream keeps the last match
        assert_eq!(
            hosts.iter().map(|h| h.playing).collect::<Vec<_>>(),
            vec![false, true]
        );
        // deliberate deviation from sonySocketV1.js:_parseDeviceList (the `connectedStatus ===
        // payload[payload.length - 1]` test, ~line 757): upstream matches conn 0 against a
        // trailing 0; we do not, because a disconnected host must never be shown as playing
        let payload = host_list(0x37, &[host(a, 0x00, "Test Phone")], 0x00);
        let Message::PairedHosts { hosts, .. } = decode(MessageType::Command2, &payload).unwrap()
        else {
            panic!("not hosts");
        };
        assert!(!hosts[0].connected);
        assert!(!hosts[0].playing);
    }

    // derived-upstream: sonySocketV1.js:_parseDeviceList (zero hosts), c7d169b
    #[test]
    fn paired_hosts_zero_hosts() {
        assert_eq!(
            decode(MessageType::Command2, &[0x37, 0x01, 0x00, 0x00]).unwrap(),
            Message::PairedHosts {
                hosts: Vec::new(),
                pushed: false
            }
        );
        // other sub-type: not a host list
        assert_eq!(
            decode(MessageType::Command2, &[0x37, 0x02, 0x00, 0x00]).unwrap(),
            Message::Unknown {
                opcode: 0x37,
                len: 4
            }
        );
    }

    #[test]
    fn paired_host_debug_hides_address_and_name() {
        let h = PairedHostRaw {
            address: *b"02:00:00:00:00:0A",
            name: "Test Phone".to_string(),
            connected: true,
            playing: false,
        };
        let text = format!("{h:?}");
        assert!(!text.contains("02:00"));
        assert!(!text.contains("Test"));
    }

    // derived-upstream: sonySocketV1.js:_getVoiceNotifications/setVoiceNotifications/_getDeviceList use COMMAND_2, all others COMMAND_1, c7d169b
    #[test]
    fn request_channels() {
        let c2 = [
            Request::VoiceNotifications,
            Request::SetVoiceNotifications(true),
            Request::PairedHosts,
        ];
        for r in c2 {
            assert_eq!(r.message_type(), MessageType::Command2);
        }
        let c1 = [
            Request::ProtocolInfo,
            Request::Firmware,
            Request::SupportFunctions,
            Request::Battery(BatteryKind::Single),
            Request::Equalizer,
            Request::NcAsm { asm_type: 2 },
            Request::SetNcAsm(NcAsmSetting {
                mode: ListeningMode::Off,
                ambient_level: 1,
                focus_on_voice: false,
            }),
            Request::SetEqPreset(EqPreset::Off),
            Request::SetEqBands {
                preset: EqPreset::Custom1,
                bands: [0; 6],
            },
            Request::SpeakToChat,
            Request::SetSpeakToChat(true),
            Request::SpeakToChatConfig,
            Request::SetSpeakToChatConfig {
                config: SpeakToChatConfig {
                    sensitivity: Speak2ChatSensitivity::Auto,
                    timeout: Speak2ChatTimeout::Standard,
                },
                focus_on_voice: Some(false),
            },
            Request::PauseWhenTakenOff,
            Request::SetPauseWhenTakenOff(true),
            Request::AutoPowerOff,
            Request::SetAutoPowerOff(AutoPowerOff::Off),
            Request::Dsee,
            Request::SetDsee(true),
        ];
        for r in c1 {
            assert_eq!(r.message_type(), MessageType::Command1);
        }
    }

    // derived-upstream: `sonySocketV1.js` has no `_getSupportInfoV2`; the Command-2 support list
    // is asked by `sonySocketV2.js` :188 only (commit c7d169b), so v1 never sends or decodes it.
    #[test]
    fn support_functions_2_is_not_asked_on_v1() {
        assert!(matches!(
            Request::SupportFunctions2.payload(&caps(false)),
            Err(MessageError::NotPorted { .. })
        ));
        assert_eq!(
            Request::SupportFunctions2.message_type(),
            MessageType::Command2
        );
        assert_eq!(
            decode(MessageType::Command2, &[0x07, 0x00, 0x00]).unwrap(),
            Message::Unknown {
                opcode: 0x07,
                len: 3
            }
        );
    }
}
