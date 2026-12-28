// Ported from BudsLink (https://github.com/maniacx/BudsLink), boseBuds/boseBudsSocket.js
// (_handleMessage and the _parse* and set* functions), boseBuds/boseBudsConfig.js (CommandType,
// BudId, VoicePrompt), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Bose messages: the requests we send and the replies we decode.
//!
//! Payload lengths are minimums, as upstream reads them (call 1 of the plan): bytes beyond the
//! ones read are ignored, a payload shorter than the minimum is [`MessageError::TooShort`] and
//! never partly applied. EQ and non-legacy battery payloads are exact.

use thiserror::Error;

use super::frame::{Frame, FrameError, Operator, encode};
use super::guard::{Refusal, check_model, cnc_switch_off, read_off};
use super::models::{AnrValues, BoseCaps, BoseModel, SidetoneValues};
use super::own::{self, ACTIONS, Own, Shortcut};

/// Function ids (`CommandType`, `boseBudsConfig.js:38-77`).
pub mod function {
    /// Init packet (legacy models only).
    pub const INIT: u16 = 0x0001;
    /// Firmware version.
    pub const FIRMWARE: u16 = 0x0005;
    /// Serial number (never asked).
    pub const SERIAL: u16 = 0x0007;
    /// Product name (never asked).
    pub const PRODUCT_NAME: u16 = 0x0102;
    /// Voice prompts.
    pub const VOICE_PROMPTS: u16 = 0x0103;
    /// Auto power off.
    pub const AUTO_POWER_OFF: u16 = 0x0104;
    /// Noise-cancelling level.
    pub const CNC: u16 = 0x0105;
    /// Active noise reduction.
    pub const ANR: u16 = 0x0106;
    /// Equalizer.
    pub const EQ: u16 = 0x0107;
    /// How a call is told.
    pub const ALERTS: u16 = 0x0108;
    /// Buttons.
    pub const BUTTONS: u16 = 0x0109;
    /// Multipoint (`DUALCONNECTION`).
    pub const DUAL_CONNECTION: u16 = 0x010A;
    /// Sidetone.
    pub const SIDETONE: u16 = 0x010B;
    /// The noise cancelling level is kept.
    pub const KEEP_LEVEL: u16 = 0x010E;
    /// In-ear settings.
    pub const IN_EAR_SETTINGS: u16 = 0x0110;
    /// Off when it lies still.
    pub const OFF_WHEN_STILL: u16 = 0x0114;
    /// Off when it is turned upside down.
    pub const FLIP_TO_OFF: u16 = 0x0116;
    /// Auto pause.
    pub const AUTO_PAUSE: u16 = 0x0118;
    /// Auto answer.
    pub const AUTO_ANSWER: u16 = 0x011B;
    /// Auto transparency.
    pub const AUTO_TRANSPARENCY: u16 = 0x011D;
    /// The volume follows the noise around.
    pub const AUTO_VOLUME: u16 = 0x0120;
    /// The touch surface.
    pub const TOUCH_CONTROLS: u16 = 0x0122;
    /// Battery.
    pub const BATTERY: u16 = 0x0202;
    /// Charging state.
    pub const CHARGING: u16 = 0x0205;
    /// In-ear state.
    pub const IN_EAR: u16 = 0x0209;
    /// Device management, first id (`0x0401..=0x040C`).
    pub const DEVICE_MANAGEMENT_FIRST: u16 = 0x0401;
    /// Device management, last id.
    pub const DEVICE_MANAGEMENT_LAST: u16 = 0x040C;
    /// Spatial audio.
    pub const SPATIAL: u16 = 0x050F;
    /// Notification blocks.
    pub const NOTIFICATIONS: u16 = 0x0902;
    /// Audio modes, first id (`0x1F01..=0x1F0A`).
    pub const AUDIO_MODES_FIRST: u16 = 0x1F01;
    /// Current audio mode.
    pub const AUDIO_MODE_CURRENT: u16 = 0x1F03;
    /// Audio modes, last id.
    pub const AUDIO_MODES_LAST: u16 = 0x1F0A;
}

/// Which part a battery record is for (`BudId`, `boseBudsConfig.js:79-84`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudId {
    /// 0: the one battery of a headset.
    Single,
    /// 1.
    Right,
    /// 2.
    Left,
    /// 3.
    Case,
    /// Any other id.
    Unknown(u8),
}

impl BudId {
    /// The id for a raw byte.
    #[must_use]
    pub const fn from_code(raw: u8) -> Self {
        match raw {
            0 => Self::Single,
            1 => Self::Right,
            2 => Self::Left,
            3 => Self::Case,
            n => Self::Unknown(n),
        }
    }
}

/// One battery record: which part and the raw level (0 and above 100 are judged by the session).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BatteryRecord {
    /// The part.
    pub bud: BudId,
    /// The raw level byte.
    pub level: u8,
}

/// The charging byte (`_parseBatteryStatus` :557-571; call 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChargeState {
    /// `01`.
    Charging,
    /// `00`.
    NotCharging,
    /// Anything else.
    Unknown(u8),
}

/// Active noise reduction on the `QuietComfort` 35 family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AnrMode {
    /// Off.
    Off,
    /// Low.
    Low,
    /// High.
    High,
    /// A code the model's table does not name.
    Unknown(u8),
}

impl AnrMode {
    fn from_code(raw: u8, v: AnrValues) -> Self {
        if raw == v.off {
            Self::Off
        } else if raw == v.low {
            Self::Low
        } else if raw == v.high {
            Self::High
        } else {
            Self::Unknown(raw)
        }
    }

    fn code(self, v: AnrValues) -> Option<u8> {
        match self {
            Self::Off => Some(v.off),
            Self::Low => Some(v.low),
            Self::High => Some(v.high),
            Self::Unknown(_) => None,
        }
    }
}

/// Noise-cancelling level and switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Cnc {
    /// Level, 0 to the model's maximum.
    pub level: u8,
    /// Whether it is on.
    pub enabled: bool,
}

/// One equalizer band as reported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct EqBand {
    /// Lowest gain.
    pub min: i8,
    /// Highest gain.
    pub max: i8,
    /// Current gain.
    pub gain: i8,
}

/// Spatial audio (`boseBudsDevice.js:763-774`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SpatialMode {
    /// 0.
    Off,
    /// 1.
    Still,
    /// 2.
    Motion,
    /// Above 2 (upstream ignores it).
    Unknown(u8),
}

impl SpatialMode {
    const fn from_code(raw: u8) -> Self {
        match raw {
            0 => Self::Off,
            1 => Self::Still,
            2 => Self::Motion,
            n => Self::Unknown(n),
        }
    }
}

/// Sidetone level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Sidetone {
    /// Off.
    Off,
    /// Low.
    Low,
    /// Medium.
    Medium,
    /// High.
    High,
    /// A code the model's table does not name.
    Unknown(u8),
}

impl Sidetone {
    fn from_code(raw: u8, v: SidetoneValues) -> Self {
        if raw == v.off {
            Self::Off
        } else if raw == v.low {
            Self::Low
        } else if raw == v.mid {
            Self::Medium
        } else if raw == v.high {
            Self::High
        } else {
            Self::Unknown(raw)
        }
    }

    fn code(self, v: SidetoneValues) -> Option<u8> {
        match self {
            Self::Off => Some(v.off),
            Self::Low => Some(v.low),
            Self::Medium => Some(v.mid),
            Self::High => Some(v.high),
            Self::Unknown(_) => None,
        }
    }
}

/// A voice-prompt language (`VoicePrompt`, `boseBudsConfig.js:103-127`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Language {
    /// 0x00.
    EnglishUk,
    /// 0x01.
    EnglishUs,
    /// 0x02.
    French,
    /// 0x03.
    Italian,
    /// 0x04.
    German,
    /// 0x05.
    SpanishEu,
    /// 0x06.
    SpanishMx,
    /// 0x07.
    Portuguese,
    /// 0x08.
    Mandarin,
    /// 0x09.
    Korean,
    /// 0x0A.
    Russian,
    /// 0x0B.
    Polish,
    /// 0x0C.
    Hebrew,
    /// 0x0D.
    Turkish,
    /// 0x0E.
    Dutch,
    /// 0x0F.
    Japanese,
    /// 0x10.
    Cantonese,
    /// 0x11.
    Arabic,
    /// 0x12.
    Swedish,
    /// 0x13.
    Danish,
    /// 0x14.
    Norwegian,
    /// 0x15.
    Finnish,
    /// 0x16.
    Hindi,
    /// Any other 5-bit code.
    Unknown(u8),
}

const LANGUAGES: [Language; 23] = [
    Language::EnglishUk,
    Language::EnglishUs,
    Language::French,
    Language::Italian,
    Language::German,
    Language::SpanishEu,
    Language::SpanishMx,
    Language::Portuguese,
    Language::Mandarin,
    Language::Korean,
    Language::Russian,
    Language::Polish,
    Language::Hebrew,
    Language::Turkish,
    Language::Dutch,
    Language::Japanese,
    Language::Cantonese,
    Language::Arabic,
    Language::Swedish,
    Language::Danish,
    Language::Norwegian,
    Language::Finnish,
    Language::Hindi,
];

impl Language {
    /// The language for a code.
    #[must_use]
    pub fn from_code(raw: u8) -> Self {
        LANGUAGES
            .iter()
            .copied()
            .find(|l| l.code() == raw)
            .unwrap_or(Self::Unknown(raw))
    }

    /// The code of a language.
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::EnglishUk => 0x00,
            Self::EnglishUs => 0x01,
            Self::French => 0x02,
            Self::Italian => 0x03,
            Self::German => 0x04,
            Self::SpanishEu => 0x05,
            Self::SpanishMx => 0x06,
            Self::Portuguese => 0x07,
            Self::Mandarin => 0x08,
            Self::Korean => 0x09,
            Self::Russian => 0x0A,
            Self::Polish => 0x0B,
            Self::Hebrew => 0x0C,
            Self::Turkish => 0x0D,
            Self::Dutch => 0x0E,
            Self::Japanese => 0x0F,
            Self::Cantonese => 0x10,
            Self::Arabic => 0x11,
            Self::Swedish => 0x12,
            Self::Danish => 0x13,
            Self::Norwegian => 0x14,
            Self::Finnish => 0x15,
            Self::Hindi => 0x16,
            Self::Unknown(n) => n,
        }
    }

    /// Every named language, in code order.
    #[must_use]
    pub const fn all() -> &'static [Language] {
        &LANGUAGES
    }
}

/// Voice prompts as the device reports them (`_parseVoicePrompt` :1037-1057).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct VoicePrompts {
    /// Prompts on (bit 5 of byte 0).
    pub enabled: bool,
    /// Language (low 5 bits of byte 0).
    pub language: Language,
    /// Bit mask of the languages the device supports (big-endian u32, bytes 1-4).
    pub supported: u32,
    /// Battery announcement: `None` when the device does not report support.
    pub battery_announce: Option<bool>,
    /// The user may switch the prompts on and off (bit 7 of byte 0, as the vendor's app reads it).
    #[serde(default)]
    pub may_switch: bool,
}

/// A request we send. One variant per GET and SET.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// Legacy init packet (`0001` GET).
    Init,
    /// Subscribe to notification blocks (`0902` SETGET), blocks from the model's caps.
    Notifications,
    /// Firmware GET.
    GetFirmware,
    /// Battery GET.
    GetBattery,
    /// Charging GET.
    GetCharging,
    /// In-ear GET.
    GetInEar,
    /// EQ GET.
    GetEq,
    /// ANR GET.
    GetAnr,
    /// Current audio mode GET.
    GetAudioMode,
    /// Noise-cancelling GET.
    GetCnc,
    /// Spatial audio GET.
    GetSpatial,
    /// Multipoint GET.
    GetMultipoint,
    /// Sidetone GET.
    GetSidetone,
    /// Auto answer GET.
    GetAutoAnswer,
    /// Auto pause GET.
    GetAutoPause,
    /// Auto transparency GET.
    GetAutoTransparency,
    /// Voice prompts GET.
    GetVoicePrompts,
    /// Auto power off GET.
    GetAutoPowerOff,
    /// What a shortcut does, GET.
    GetShortcut,
    /// The switches of one function ([`own::FUNCTIONS`]), GET.
    GetOwn(u16),
    /// ANR SETGET.
    SetAnr(AnrMode),
    /// Noise-cancelling SETGET.
    SetCnc {
        /// Level.
        level: u8,
        /// On or off.
        enabled: bool,
    },
    /// One EQ band SETGET (the band id is the record index, as upstream).
    SetEqBand {
        /// Band index.
        band: u8,
        /// Gain.
        gain: i8,
    },
    /// Select an audio mode (`1F03` START).
    SelectAudioMode(u8),
    /// Spatial audio SETGET.
    SetSpatial(SpatialMode),
    /// Multipoint SETGET.
    SetMultipoint(bool),
    /// Sidetone SETGET.
    SetSidetone(Sidetone),
    /// Auto answer SETGET.
    SetAutoAnswer(bool),
    /// Auto pause SETGET.
    SetAutoPause(bool),
    /// Auto transparency SETGET.
    SetAutoTransparency(bool),
    /// Voice prompts SETGET. `battery_announce` is sent only when `Some`; the session checks the
    /// device reported support.
    SetVoicePrompts {
        /// On or off.
        enabled: bool,
        /// Language.
        language: Language,
        /// Battery announcement, if the device supports it.
        battery_announce: Option<bool>,
    },
    /// Auto power off SETGET, minutes.
    SetAutoPowerOff(u8),
    /// What a shortcut does, SETGET.
    SetShortcut {
        /// The button, as reported.
        button: u8,
        /// How it is pressed, as reported.
        press: u8,
        /// The action, one of [`ACTIONS`].
        action: u8,
    },
    /// A switch, SETGET.
    SetOwn {
        /// Which.
        own: Own,
        /// On or off.
        on: bool,
        /// The switches that are on now, by [`Own::bit`]: one message sets all of a function.
        kept: u16,
    },
}

/// A decoded reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// Firmware text.
    Firmware(String),
    /// Battery records.
    Battery(Vec<BatteryRecord>),
    /// Charging byte.
    Charging(ChargeState),
    /// In-ear state.
    InEar {
        /// Left bud in the ear.
        left: bool,
        /// Right bud in the ear.
        right: bool,
    },
    /// Equalizer bands.
    Eq(Vec<EqBand>),
    /// ANR mode.
    Anr(AnrMode),
    /// Current audio mode index.
    AudioMode(u8),
    /// Noise-cancelling.
    Cnc(Cnc),
    /// Spatial audio.
    Spatial(SpatialMode),
    /// Multipoint.
    DualConnection(bool),
    /// Sidetone.
    Sidetone(Sidetone),
    /// Auto answer.
    AutoAnswer(bool),
    /// Auto pause.
    AutoPause(bool),
    /// Auto transparency.
    AutoTransparency(bool),
    /// Voice prompts.
    VoicePrompts(VoicePrompts),
    /// Auto power off, minutes.
    AutoPowerOff(u8),
    /// What a shortcut does.
    Shortcut(Shortcut),
    /// Every switch of one function; never empty.
    Own(Vec<(Own, bool)>),
    /// The notification blocks the device holds.
    Notifications([u8; 4]),
    /// The device answered an ERROR frame for this function.
    DeviceError {
        /// The function.
        function: u16,
        /// The first payload byte, if any.
        code: Option<u8>,
    },
    /// A known function we do not read on this operator, or on this model, or empty.
    Ignored {
        /// The function.
        function: u16,
        /// The operator.
        operator: Operator,
        /// Payload length.
        len: usize,
    },
    /// A function we do not decode.
    Unknown {
        /// The function.
        function: u16,
        /// The operator.
        operator: Operator,
        /// Payload length.
        len: usize,
    },
}

/// Why a request could not be built or a reply could not be decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum MessageError {
    /// The payload is shorter than the layout needs.
    #[error("{what} payload of {len} bytes is too short")]
    TooShort {
        /// What was being read.
        what: &'static str,
        /// The payload length.
        len: usize,
    },
    /// The payload length is not the layout's.
    #[error("{what} payload of {len} bytes has the wrong length")]
    BadLength {
        /// What was being read.
        what: &'static str,
        /// The payload length.
        len: usize,
    },
    /// A value outside its set.
    #[error("{what} value {raw} is out of range")]
    OutOfRange {
        /// What was being read or written.
        what: &'static str,
        /// The raw value.
        raw: i32,
    },
    /// Text that is not UTF-8.
    #[error("{what} is not valid UTF-8")]
    BadUtf8 {
        /// What was being read.
        what: &'static str,
    },
    /// The model's table does not list this feature.
    #[error("{what} is not on this model")]
    NotOnModel {
        /// The feature.
        what: &'static str,
    },
    /// The frame could not be built.
    #[error(transparent)]
    Frame(#[from] FrameError),
    /// The wire guard turns the request off on this model.
    #[error(transparent)]
    Refused(#[from] Refusal),
}

fn bool_byte(b: bool) -> u8 {
    u8::from(b)
}

fn out_of_range(what: &'static str, raw: impl Into<i32>) -> MessageError {
    MessageError::OutOfRange {
        what,
        raw: raw.into(),
    }
}

/// The framed bytes of a request to `model`.
///
/// # Errors
/// [`MessageError::NotOnModel`] for a feature the model lacks, [`MessageError::OutOfRange`] for a
/// value outside its set, [`MessageError::Refused`] for a request the wire guard turns off on this
/// model.
pub fn encode_request(request: &Request, model: &BoseModel) -> Result<Vec<u8>, MessageError> {
    let (function, operator, payload) = parts(*request, &model.caps)?;
    check_model(function, operator, model)?;
    let by_answer = function == function::BUTTONS || own::FUNCTIONS.contains(&function);
    if by_answer && !own::asked(model, function) {
        return Err(MessageError::NotOnModel { what: "setting" });
    }
    if let Request::SetCnc { enabled: false, .. } = request
        && let Some(reason) = cnc_switch_off(model)
    {
        return Err(Refusal::Disabled { reason }.into());
    }
    Ok(encode(function, operator, &payload)?)
}

/// The function, operator and payload of a request.
#[expect(clippy::too_many_lines, reason = "one arm per request")]
fn parts(request: Request, caps: &BoseCaps) -> Result<(u16, Operator, Vec<u8>), MessageError> {
    use function as f;
    Ok(match request {
        Request::Init => (f::INIT, Operator::Get, vec![]),
        Request::Notifications => {
            let mut p = vec![0x01];
            p.extend_from_slice(&notification_blocks(caps));
            (f::NOTIFICATIONS, Operator::SetGet, p)
        }
        Request::GetFirmware => (f::FIRMWARE, Operator::Get, vec![]),
        Request::GetBattery => (f::BATTERY, Operator::Get, vec![]),
        Request::GetCharging => (f::CHARGING, Operator::Get, vec![]),
        Request::GetInEar => (f::IN_EAR, Operator::Get, vec![]),
        Request::GetEq => (f::EQ, Operator::Get, vec![]),
        Request::GetAnr => (f::ANR, Operator::Get, vec![]),
        Request::GetAudioMode => (f::AUDIO_MODE_CURRENT, Operator::Get, vec![]),
        Request::GetCnc => (f::CNC, Operator::Get, vec![]),
        Request::GetSpatial => (f::SPATIAL, Operator::Get, vec![]),
        Request::GetMultipoint => (f::DUAL_CONNECTION, Operator::Get, vec![]),
        Request::GetSidetone => (f::SIDETONE, Operator::Get, vec![]),
        Request::GetAutoAnswer => (f::AUTO_ANSWER, Operator::Get, vec![]),
        Request::GetAutoPause => (f::AUTO_PAUSE, Operator::Get, vec![]),
        Request::GetAutoTransparency => (f::AUTO_TRANSPARENCY, Operator::Get, vec![]),
        Request::GetVoicePrompts => (f::VOICE_PROMPTS, Operator::Get, vec![]),
        Request::GetAutoPowerOff => (f::AUTO_POWER_OFF, Operator::Get, vec![]),
        Request::GetShortcut => (f::BUTTONS, Operator::Get, vec![]),
        Request::GetOwn(function) if own::FUNCTIONS.contains(&function) => {
            (function, Operator::Get, vec![])
        }
        Request::GetOwn(_) => return Err(MessageError::NotOnModel { what: "setting" }),
        Request::SetShortcut {
            button,
            press,
            action,
        } => {
            if !ACTIONS.contains(&action) {
                return Err(out_of_range("shortcut action", action));
            }
            (f::BUTTONS, Operator::SetGet, vec![button, press, action])
        }
        Request::SetOwn { own, on, kept } => {
            (own.function(), Operator::SetGet, own::change(own, on, kept))
        }
        Request::SetAnr(mode) => {
            let v = caps.anr.ok_or(MessageError::NotOnModel {
                what: "noise cancelling",
            })?;
            let code = mode
                .code(v)
                .ok_or_else(|| out_of_range("anr", unknown_raw(mode)))?;
            (f::ANR, Operator::SetGet, vec![code])
        }
        Request::SetCnc { level, enabled } => {
            let range = caps.cnc().ok_or(MessageError::NotOnModel {
                what: "noise-cancelling level",
            })?;
            let on_step = level.checked_rem(range.step).is_some_and(|r| r == 0);
            if level > range.max || !on_step {
                return Err(out_of_range("noise-cancelling level", level));
            }
            let sent = range.max.saturating_sub(level);
            (f::CNC, Operator::SetGet, vec![sent, bool_byte(enabled)])
        }
        Request::SetEqBand { band, gain } => {
            let eq = caps
                .eq
                .ok_or(MessageError::NotOnModel { what: "equalizer" })?;
            if band >= eq.bands {
                return Err(out_of_range("eq band", band));
            }
            if gain.unsigned_abs() > eq.range {
                return Err(out_of_range("eq gain", gain));
            }
            (
                f::EQ,
                Operator::SetGet,
                vec![u8::from_ne_bytes(gain.to_ne_bytes()), band],
            )
        }
        Request::SelectAudioMode(index) => {
            let m = caps.audio_modes.ok_or(MessageError::NotOnModel {
                what: "audio modes",
            })?;
            if index >= m.total_modes {
                return Err(out_of_range("audio mode", index));
            }
            (f::AUDIO_MODE_CURRENT, Operator::Start, vec![index, 0])
        }
        Request::SetSpatial(mode) => {
            if !caps.audio_modes.is_some_and(|m| m.spatial) {
                return Err(MessageError::NotOnModel {
                    what: "spatial audio",
                });
            }
            let code = match mode {
                SpatialMode::Off => 0,
                SpatialMode::Still => 1,
                SpatialMode::Motion => 2,
                SpatialMode::Unknown(n) => return Err(out_of_range("spatial audio", n)),
            };
            (f::SPATIAL, Operator::SetGet, vec![code])
        }
        Request::SetMultipoint(on) => {
            flag(caps.dual_connection, "multipoint")?;
            (f::DUAL_CONNECTION, Operator::SetGet, vec![bool_byte(on)])
        }
        Request::SetSidetone(s) => {
            let v = caps
                .sidetone
                .ok_or(MessageError::NotOnModel { what: "sidetone" })?;
            let code = s
                .code(v)
                .ok_or_else(|| out_of_range("sidetone", sidetone_raw(s)))?;
            (f::SIDETONE, Operator::SetGet, vec![0x01, code])
        }
        Request::SetAutoAnswer(on) => {
            flag(caps.auto_answer, "auto answer")?;
            (f::AUTO_ANSWER, Operator::SetGet, vec![bool_byte(on)])
        }
        Request::SetAutoPause(on) => {
            flag(caps.auto_pause, "auto pause")?;
            (f::AUTO_PAUSE, Operator::SetGet, vec![bool_byte(on)])
        }
        Request::SetAutoTransparency(on) => {
            flag(caps.auto_transparency, "auto transparency")?;
            (f::AUTO_TRANSPARENCY, Operator::SetGet, vec![bool_byte(on)])
        }
        Request::SetVoicePrompts {
            enabled,
            language,
            battery_announce,
        } => {
            flag(caps.voice_prompt, "voice prompts")?;
            let code = language.code();
            if code > 0x1F {
                return Err(out_of_range("voice prompt language", code));
            }
            let mut p = vec![(bool_byte(enabled) << 5) | code];
            if let Some(b) = battery_announce {
                p.push(bool_byte(b));
            }
            (f::VOICE_PROMPTS, Operator::SetGet, p)
        }
        Request::SetAutoPowerOff(minutes) => {
            let table = caps.auto_power_off.ok_or(MessageError::NotOnModel {
                what: "auto power off",
            })?;
            if !table.contains(&minutes) {
                return Err(out_of_range("auto power off", minutes));
            }
            (f::AUTO_POWER_OFF, Operator::SetGet, vec![minutes])
        }
    })
}

fn flag(on: bool, what: &'static str) -> Result<(), MessageError> {
    if on {
        Ok(())
    } else {
        Err(MessageError::NotOnModel { what })
    }
}

fn unknown_raw(mode: AnrMode) -> u8 {
    match mode {
        AnrMode::Unknown(n) => n,
        AnrMode::Off | AnrMode::Low | AnrMode::High => 0,
    }
}

fn sidetone_raw(s: Sidetone) -> u8 {
    match s {
        Sidetone::Unknown(n) => n,
        Sidetone::Off | Sidetone::Low | Sidetone::Medium | Sidetone::High => 0,
    }
}

/// The function whose reply releases the request in flight (call 4).
#[must_use]
pub fn request_function(request: &Request) -> u16 {
    use function as f;
    match request {
        Request::Init => f::INIT,
        Request::Notifications => f::NOTIFICATIONS,
        Request::GetFirmware => f::FIRMWARE,
        Request::GetBattery => f::BATTERY,
        Request::GetCharging => f::CHARGING,
        Request::GetInEar => f::IN_EAR,
        Request::GetEq | Request::SetEqBand { .. } => f::EQ,
        Request::GetAnr | Request::SetAnr(_) => f::ANR,
        Request::GetAudioMode | Request::SelectAudioMode(_) => f::AUDIO_MODE_CURRENT,
        Request::GetCnc | Request::SetCnc { .. } => f::CNC,
        Request::GetSpatial | Request::SetSpatial(_) => f::SPATIAL,
        Request::GetMultipoint | Request::SetMultipoint(_) => f::DUAL_CONNECTION,
        Request::GetSidetone | Request::SetSidetone(_) => f::SIDETONE,
        Request::GetAutoAnswer | Request::SetAutoAnswer(_) => f::AUTO_ANSWER,
        Request::GetAutoPause | Request::SetAutoPause(_) => f::AUTO_PAUSE,
        Request::GetAutoTransparency | Request::SetAutoTransparency(_) => f::AUTO_TRANSPARENCY,
        Request::GetVoicePrompts | Request::SetVoicePrompts { .. } => f::VOICE_PROMPTS,
        Request::GetAutoPowerOff | Request::SetAutoPowerOff(_) => f::AUTO_POWER_OFF,
        Request::GetShortcut | Request::SetShortcut { .. } => f::BUTTONS,
        Request::GetOwn(function) => *function,
        Request::SetOwn { own, .. } => own.function(),
    }
}

/// The notification blocks to subscribe (`_setNotificationByBlock` :433-455): blocks 0, 1, 5, 9,
/// plus 31 with audio modes. Block b sets bit `b % 8` of byte `3 - b / 8`. Our deviations: block 2
/// (battery and in-ear) is added, as the vendor's app subscribes it, and upstream's block 4
/// (models with multipoint) is left out (call 5): nothing ported reads it and its pushes carry
/// other devices' identities.
#[must_use]
pub fn notification_blocks(caps: &BoseCaps) -> [u8; 4] {
    let mut out = [0u8; 4];
    let mut blocks = vec![0u8, 1, 2, 5, 9];
    if caps.audio_modes.is_some() {
        blocks.push(31);
    }
    for b in blocks {
        let slot = usize::from(3u8.saturating_sub(b / 8));
        if let Some(byte) = out.get_mut(slot) {
            *byte |= 1u8.checked_shl(u32::from(b % 8)).unwrap_or(0);
        }
    }
    out
}

/// What a function needs to be read at all, and on which operators.
enum Gate {
    /// Not a function we decode.
    NotInTable,
    /// In the table; read on these operators when the model has the feature.
    Table { enabled: bool, result_too: bool },
}

fn gate(function: u16, model: &BoseModel) -> Gate {
    use self::function as f;
    let c = &model.caps;
    let single = model.parts.len() == 1;
    let audio = c.audio_modes;
    // A function turned off on this model is not read from a push either (guard `OFF`).
    let on = |enabled| Gate::Table {
        enabled: enabled && read_off(model, function).is_none(),
        result_too: false,
    };
    match function {
        f::FIRMWARE | f::BATTERY | f::CHARGING | f::NOTIFICATIONS => on(true),
        f::IN_EAR => on(!single),
        f::EQ => on(c.eq.is_some()),
        f::ANR => on(c.anr.is_some()),
        f::AUDIO_MODE_CURRENT => Gate::Table {
            enabled: audio.is_some(),
            result_too: true,
        },
        f::CNC => on(c.cnc().is_some()),
        f::SPATIAL => on(audio.is_some_and(|m| m.spatial)),
        f::DUAL_CONNECTION => on(c.dual_connection),
        f::SIDETONE => on(c.sidetone.is_some()),
        f::AUTO_ANSWER => on(c.auto_answer),
        f::AUTO_PAUSE => on(c.auto_pause),
        f::AUTO_TRANSPARENCY => on(c.auto_transparency),
        f::VOICE_PROMPTS => on(c.voice_prompt),
        f::AUTO_POWER_OFF => on(c.auto_power_off.is_some()),
        _ if function == f::BUTTONS || own::FUNCTIONS.contains(&function) => {
            on(own::asked(model, function))
        }
        _ => Gate::NotInTable,
    }
}

/// Decodes a frame for a model.
///
/// # Errors
/// A [`MessageError`] when the payload does not fit the layout; nothing is partly applied.
pub fn decode(frame: &Frame, model: &BoseModel) -> Result<Message, MessageError> {
    let function = frame.function;
    let operator = frame.operator;
    let len = frame.payload.len();
    if operator == Operator::Error {
        return Ok(Message::DeviceError {
            function,
            code: frame.payload.first().copied(),
        });
    }
    let ignored = Message::Ignored {
        function,
        operator,
        len,
    };
    let Gate::Table {
        enabled,
        result_too,
    } = gate(function, model)
    else {
        return Ok(Message::Unknown {
            function,
            operator,
            len,
        });
    };
    let operator_ok = operator == Operator::Status || (result_too && operator == Operator::Result);
    if !enabled || !operator_ok || frame.payload.is_empty() {
        return Ok(ignored);
    }
    decode_payload(function, &frame.payload, model)
}

#[expect(
    clippy::many_single_char_names,
    reason = "p is the payload, c the caps, f the function table"
)]
fn decode_payload(function: u16, p: &[u8], model: &BoseModel) -> Result<Message, MessageError> {
    use self::function as f;
    let c = &model.caps;
    let len = p.len();
    let first = p.first().copied().unwrap_or(0);
    let flag0 = first & 1 == 1;
    if own::FUNCTIONS.contains(&function) {
        return own::read(function, p).map(Message::Own);
    }
    Ok(match function {
        f::BUTTONS => Message::Shortcut(own::read_shortcut(p)?),
        f::NOTIFICATIONS => match p {
            // A big-endian list, five bytes on some models (`captures/qc_headphones_1.0.6.txt`):
            // blocks 0 to 31 are its last four.
            [a, b, c2, d] | [_, a, b, c2, d] => Message::Notifications([*a, *b, *c2, *d]),
            _ => {
                return Err(MessageError::BadLength {
                    what: "notifications",
                    len,
                });
            }
        },
        f::FIRMWARE => Message::Firmware(
            String::from_utf8(p.to_vec())
                .map_err(|_| MessageError::BadUtf8 { what: "firmware" })?,
        ),
        f::BATTERY => Message::Battery(decode_battery(p, c.legacy)?),
        f::CHARGING => Message::Charging(match first {
            1 => ChargeState::Charging,
            0 => ChargeState::NotCharging,
            n => ChargeState::Unknown(n),
        }),
        f::IN_EAR => Message::InEar {
            left: first & 1 == 1,
            right: first & 2 == 2,
        },
        f::EQ => Message::Eq(decode_eq(p, c.eq.map_or(0, |e| e.bands))?),
        f::ANR => match c.anr {
            Some(v) => Message::Anr(AnrMode::from_code(first, v)),
            None => {
                return Err(MessageError::NotOnModel {
                    what: "noise cancelling",
                });
            }
        },
        f::AUDIO_MODE_CURRENT => Message::AudioMode(first),
        f::CNC => decode_cnc(p, c)?,
        f::SPATIAL => Message::Spatial(SpatialMode::from_code(first)),
        f::DUAL_CONNECTION => Message::DualConnection(flag0),
        f::SIDETONE => match (p, c.sidetone) {
            ([_, v, ..], Some(t)) => Message::Sidetone(Sidetone::from_code(*v, t)),
            (_, _) => {
                return Err(MessageError::TooShort {
                    what: "sidetone",
                    len,
                });
            }
        },
        f::AUTO_ANSWER => Message::AutoAnswer(flag0),
        f::AUTO_PAUSE => Message::AutoPause(strict_bool(first, "auto pause")?),
        f::AUTO_TRANSPARENCY => Message::AutoTransparency(strict_bool(first, "auto transparency")?),
        f::VOICE_PROMPTS => Message::VoicePrompts(decode_voice(p)?),
        // The vendor's app reads a longer reply as a two-byte time, low byte first and high byte
        // third. Only one that fits our minutes is read.
        f::AUTO_POWER_OFF => match p {
            [minutes] | [minutes, _, 0, ..] => Message::AutoPowerOff(*minutes),
            _ => {
                return Err(MessageError::BadLength {
                    what: "auto power off",
                    len,
                });
            }
        },
        _ => {
            return Ok(Message::Unknown {
                function,
                operator: Operator::Status,
                len,
            });
        }
    })
}

fn strict_bool(raw: u8, what: &'static str) -> Result<bool, MessageError> {
    match raw {
        0 => Ok(false),
        1 => Ok(true),
        n => Err(out_of_range(what, n)),
    }
}

fn decode_battery(p: &[u8], legacy: bool) -> Result<Vec<BatteryRecord>, MessageError> {
    if legacy {
        let level = p.first().copied().unwrap_or(0);
        return Ok(vec![BatteryRecord {
            bud: BudId::Single,
            level,
        }]);
    }
    let (rows, rest) = p.as_chunks::<4>();
    if !rest.is_empty() {
        return Err(MessageError::BadLength {
            what: "battery",
            len: p.len(),
        });
    }
    Ok(rows
        .iter()
        .map(|&[level, _, _, id]| BatteryRecord {
            bud: BudId::from_code(id),
            level,
        })
        .collect())
}

fn decode_eq(p: &[u8], bands: u8) -> Result<Vec<EqBand>, MessageError> {
    let want = usize::from(bands).saturating_mul(4);
    if p.len() != want {
        return Err(MessageError::BadLength {
            what: "eq",
            len: p.len(),
        });
    }
    let (rows, _) = p.as_chunks::<4>();
    let mut out = Vec::new();
    for (i, &[min, max, gain, id]) in rows.iter().enumerate() {
        if usize::from(id) != i {
            return Err(out_of_range("eq band id", id));
        }
        out.push(EqBand {
            min: i8::from_ne_bytes([min]),
            max: i8::from_ne_bytes([max]),
            gain: i8::from_ne_bytes([gain]),
        });
    }
    Ok(out)
}

fn decode_cnc(p: &[u8], c: &BoseCaps) -> Result<Message, MessageError> {
    let [_, sent, en, ..] = p else {
        return Err(MessageError::TooShort {
            what: "noise-cancelling level",
            len: p.len(),
        });
    };
    let max = c.cnc().map_or(0, |range| range.max);
    let level = max
        .checked_sub(*sent)
        .ok_or_else(|| out_of_range("noise-cancelling level", *sent))?;
    Ok(Message::Cnc(Cnc {
        level,
        enabled: en & 1 == 1,
    }))
}

fn decode_voice(p: &[u8]) -> Result<VoicePrompts, MessageError> {
    let [b0, s0, s1, s2, s3, rest @ ..] = p else {
        return Err(MessageError::TooShort {
            what: "voice prompts",
            len: p.len(),
        });
    };
    let battery_announce = match rest {
        [1, state, ..] => Some(*state == 1),
        _ => None,
    };
    Ok(VoicePrompts {
        enabled: (b0 >> 5) & 1 == 1,
        language: Language::from_code(b0 & 0x1F),
        supported: u32::from_be_bytes([*s0, *s1, *s2, *s3]),
        battery_announce,
        may_switch: b0 >> 7 == 1,
    })
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::bose::frame::layout;
    use crate::bose::models::{BOSE_MODELS, BoseModelId, model_by_id};

    fn qcue() -> &'static BoseModel {
        model_by_id(BoseModelId::QcUltraEarbuds)
    }
    fn qc35() -> &'static BoseModel {
        model_by_id(BoseModelId::Qc35)
    }
    fn qc35ii() -> &'static BoseModel {
        model_by_id(BoseModelId::Qc35Ii)
    }
    fn qcuh() -> &'static BoseModel {
        model_by_id(BoseModelId::QcUltraHeadphones)
    }

    fn frame(function: u16, operator: Operator, payload: &[u8]) -> Frame {
        Frame {
            function,
            operator,
            flags: 0,
            payload: payload.to_vec(),
        }
    }
    fn status(function: u16, payload: &[u8]) -> Frame {
        frame(function, Operator::Status, payload)
    }
    fn dec(f: &Frame, m: &BoseModel) -> Result<Message, MessageError> {
        decode(f, m)
    }
    fn req(r: Request, m: &BoseModel) -> Result<Vec<u8>, MessageError> {
        encode_request(&r, m)
    }

    // derived-upstream: boseBudsSocket.js _setNotificationByBlock (:433-455), c7d169b, computed
    // by hand: block b sets bit b%8 of byte 3-b/8; blocks 0,1,5,9 = 00 00 02 23, block 31 = 80.
    // derived-doc: the vendor's app also subscribes block 2 (battery, in-ear): its mask is
    // 80 04 22 B7 (earshot bmap-from-bose-app-13.3.4.md, 2da98aa, read 2026-12-05), so 23 is 27.
    // Which models have block 31 is in docs/bose-id-audit.md, "Models".
    #[test]
    fn notification_blocks_per_model() {
        for id in [
            BoseModelId::QcUltraEarbuds,
            BoseModelId::QcEarbudsIi,
            BoseModelId::QcUltraEarbuds2,
            BoseModelId::QcUltraHeadphones2,
            BoseModelId::QcUltraHeadphones,
            BoseModelId::Qc45,
            BoseModelId::QcHeadphones,
            BoseModelId::QcEarbuds,
            BoseModelId::UltraOpen,
            // Its modes are offered since 2026-12-25, so their block is listened to.
            BoseModelId::QcHeadphones2,
        ] {
            let caps = &model_by_id(id).caps;
            assert_eq!(notification_blocks(caps), [0x80, 0x00, 0x02, 0x27]);
        }
        for id in [
            BoseModelId::Qc35,
            BoseModelId::Qc35Ii,
            BoseModelId::SportEarbuds,
            BoseModelId::Nc700,
        ] {
            assert_eq!(
                notification_blocks(&model_by_id(id).caps),
                [0, 0, 0x02, 0x27]
            );
        }
    }

    // derived-doc: plan call 5 (owner ruling 2026-11-30: block 4 is not subscribed; upstream
    // :433-455 adds it with dualConnection). Block 4 would be bit 4 of byte 3.
    #[test]
    fn block_4_is_never_subscribed() {
        for m in &BOSE_MODELS {
            assert_eq!(notification_blocks(&m.caps)[3] & 0x10, 0, "{}", m.name);
        }
    }

    // derived-upstream: the _get* functions of boseBudsSocket.js (:475-1030), each
    // `_encode(CommandType, Operator.GET)`, c7d169b, computed by hand.
    #[test]
    fn get_requests_match_upstream() {
        let cases: [(Request, [u8; 4]); 17] = [
            (Request::Init, [0x00, 0x01, 0x01, 0]),
            (Request::GetFirmware, [0x00, 0x05, 0x01, 0]),
            (Request::GetBattery, [0x02, 0x02, 0x01, 0]),
            (Request::GetCharging, [0x02, 0x05, 0x01, 0]),
            (Request::GetInEar, [0x02, 0x09, 0x01, 0]),
            (Request::GetEq, [0x01, 0x07, 0x01, 0]),
            (Request::GetAnr, [0x01, 0x06, 0x01, 0]),
            (Request::GetAudioMode, [0x1f, 0x03, 0x01, 0]),
            (Request::GetCnc, [0x01, 0x05, 0x01, 0]),
            (Request::GetSpatial, [0x05, 0x0f, 0x01, 0]),
            (Request::GetMultipoint, [0x01, 0x0a, 0x01, 0]),
            (Request::GetSidetone, [0x01, 0x0b, 0x01, 0]),
            (Request::GetAutoAnswer, [0x01, 0x1b, 0x01, 0]),
            (Request::GetAutoPause, [0x01, 0x18, 0x01, 0]),
            (Request::GetAutoTransparency, [0x01, 0x1d, 0x01, 0]),
            (Request::GetVoicePrompts, [0x01, 0x03, 0x01, 0]),
            (Request::GetAutoPowerOff, [0x01, 0x04, 0x01, 0]),
        ];
        for (r, want) in cases {
            // Earbuds are not asked whether they charge (guard `OFF`); the bytes are the same.
            let model = if r == Request::GetCharging {
                qcuh()
            } else {
                qcue()
            };
            assert_eq!(encode_request(&r, model).as_deref(), Ok(&want[..]), "{r:?}");
            assert_eq!(
                u16::from_be_bytes([want[0], want[1]]),
                request_function(&r),
                "{r:?}"
            );
        }
        assert_eq!(
            req(Request::Notifications, qcue()).as_deref(),
            Ok(&[0x09, 0x02, 0x02, 0x05, 0x01, 0x80, 0x00, 0x02, 0x27][..])
        );
    }

    // derived-upstream: the set* functions of boseBudsSocket.js and the payloads in
    // boseBudsDevice.js (:1137-1142), c7d169b, computed by hand.
    #[test]
    fn set_requests_match_upstream() {
        let b = |r, m| req(r, m).unwrap();
        // The level, sidetone and voice prompts are not written on these earbuds (guard `OFF`), so
        // only their layouts are checked here.
        let unsent = |r: Request| {
            let (function, operator, payload) = parts(r, &qcue().caps).unwrap();
            layout(function, operator, &payload).unwrap()
        };
        assert_eq!(b(Request::SetAnr(AnrMode::High), qc35()), [1, 6, 2, 1, 1]);
        assert_eq!(b(Request::SetAnr(AnrMode::Low), qc35()), [1, 6, 2, 1, 3]);
        assert_eq!(b(Request::SetAnr(AnrMode::Off), qc35()), [1, 6, 2, 1, 0]);
        assert_eq!(
            unsent(Request::SetCnc {
                level: 7,
                enabled: true
            }),
            [1, 5, 2, 2, 3, 1]
        );
        assert_eq!(
            unsent(Request::SetCnc {
                level: 10,
                enabled: false
            }),
            [1, 5, 2, 2, 0, 0]
        );
        assert_eq!(
            b(Request::SetEqBand { band: 2, gain: -2 }, qcue()),
            [1, 7, 2, 2, 0xfe, 2]
        );
        assert_eq!(
            b(Request::SelectAudioMode(1), qcue()),
            [0x1f, 3, 5, 2, 1, 0]
        );
        assert_eq!(
            b(Request::SetSpatial(SpatialMode::Motion), qcue()),
            [5, 0x0f, 2, 1, 2]
        );
        assert_eq!(
            unsent(Request::SetSidetone(Sidetone::Low)),
            [1, 0x0b, 2, 2, 1, 3]
        );
        assert_eq!(
            unsent(Request::SetVoicePrompts {
                enabled: true,
                language: Language::EnglishUs,
                battery_announce: None
            }),
            [1, 3, 2, 1, 0x21]
        );
        assert_eq!(
            unsent(Request::SetVoicePrompts {
                enabled: true,
                language: Language::EnglishUs,
                battery_announce: Some(false)
            }),
            [1, 3, 2, 2, 0x21, 0]
        );
        assert_eq!(
            b(Request::SetAutoPowerOff(20), qc35ii()),
            [1, 4, 2, 1, 0x14]
        );
        assert_eq!(b(Request::SetAutoPause(true), qcue()), [1, 0x18, 2, 1, 1]);
        assert_eq!(b(Request::SetAutoAnswer(true), qcue()), [1, 0x1b, 2, 1, 1]);
        assert_eq!(
            b(Request::SetAutoTransparency(false), qcue()),
            [1, 0x1d, 2, 1, 0]
        );
        // Not written on these earbuds either (guard `OFF`); the bytes are upstream's.
        assert_eq!(unsent(Request::SetMultipoint(true)), [1, 0x0a, 2, 1, 1]);
    }

    // derived-doc: plan Task 4 refusals (the model tables and the value sets of the plan).
    #[test]
    fn set_refusals() {
        assert_eq!(
            req(Request::SetAnr(AnrMode::High), qcue()),
            Err(MessageError::NotOnModel {
                what: "noise cancelling"
            })
        );
        let oor = |r, m| matches!(req(r, m), Err(MessageError::OutOfRange { .. }));
        assert!(oor(
            Request::SetCnc {
                level: 11,
                enabled: true
            },
            qcue()
        ));
        assert!(oor(Request::SelectAudioMode(10), qcue()));
        assert!(oor(Request::SetEqBand { band: 0, gain: 9 }, qcue()));
        assert!(oor(Request::SetEqBand { band: 3, gain: 0 }, qcue()));
        assert!(oor(Request::SetAutoPowerOff(30), qc35()));
        assert!(oor(
            Request::SetVoicePrompts {
                enabled: true,
                language: Language::Unknown(0x20),
                battery_announce: None
            },
            qcue()
        ));
        assert!(oor(Request::SetAnr(AnrMode::Unknown(5)), qc35()));
        assert!(matches!(
            req(Request::SetAutoPowerOff(5), qcue()),
            Err(MessageError::NotOnModel { .. })
        ));
    }

    // derived-upstream: _parseBatteryLevel (:510-550), c7d169b, computed by hand.
    #[test]
    fn battery_records() {
        let rec = |bud, level| BatteryRecord { bud, level };
        let p = [0x46, 0, 0, 2, 0x41, 0, 0, 1, 0x32, 0, 0, 3];
        assert_eq!(
            dec(&status(0x0202, &p), qcue()),
            Ok(Message::Battery(vec![
                rec(BudId::Left, 70),
                rec(BudId::Right, 65),
                rec(BudId::Case, 50)
            ]))
        );
        assert_eq!(
            dec(&status(0x0202, &[0x50]), qc35()),
            Ok(Message::Battery(vec![rec(BudId::Single, 80)]))
        );
        assert_eq!(
            dec(&status(0x0202, &[0x3c, 0, 0, 0]), qcuh()),
            Ok(Message::Battery(vec![rec(BudId::Single, 60)]))
        );
        assert_eq!(
            dec(&status(0x0202, &[0x10, 0, 0, 7]), qcue()),
            Ok(Message::Battery(vec![rec(BudId::Unknown(7), 16)]))
        );
        assert_eq!(
            dec(&status(0x0202, &[0; 6]), qcue()),
            Err(MessageError::BadLength {
                what: "battery",
                len: 6
            })
        );
    }

    // derived-upstream: _parseBatteryStatus (:557-571) with plan call 2, c7d169b.
    #[test]
    fn charging_bytes() {
        let c = |b| dec(&status(0x0205, &[b]), qcuh());
        assert_eq!(c(1), Ok(Message::Charging(ChargeState::Charging)));
        assert_eq!(c(0), Ok(Message::Charging(ChargeState::NotCharging)));
        assert_eq!(c(2), Ok(Message::Charging(ChargeState::Unknown(2))));
    }

    // derived-upstream: _parseInEarState (:578-588), c7d169b: left bit 0, right bit 1.
    #[test]
    fn in_ear_bits() {
        let c = |b| dec(&status(0x0209, &[b]), qcue());
        assert_eq!(
            c(3),
            Ok(Message::InEar {
                left: true,
                right: true
            })
        );
        assert_eq!(
            c(1),
            Ok(Message::InEar {
                left: true,
                right: false
            })
        );
        assert_eq!(
            c(2),
            Ok(Message::InEar {
                left: false,
                right: true
            })
        );
    }

    // derived-upstream: _parseEq (:595-633), c7d169b: records [min max gain id].
    #[test]
    fn eq_layout() {
        let p = [0xf8, 8, 0, 0, 0xf8, 8, 2, 1, 0xf8, 8, 0xfe, 2];
        let b = |gain| EqBand {
            min: -8,
            max: 8,
            gain,
        };
        assert_eq!(
            dec(&status(0x0107, &p), qcue()),
            Ok(Message::Eq(vec![b(0), b(2), b(-2)]))
        );
        assert_eq!(
            dec(&status(0x0107, &p[..11]), qcue()),
            Err(MessageError::BadLength {
                what: "eq",
                len: 11
            })
        );
        let bad = [0xf8, 8, 0, 0, 0xf8, 8, 2, 2, 0xf8, 8, 0xfe, 1];
        assert_eq!(
            dec(&status(0x0107, &bad), qcue()),
            Err(MessageError::OutOfRange {
                what: "eq band id",
                raw: 2
            })
        );
    }

    // derived-upstream: _parseCnc (:840-849), c7d169b: level = max - p1, enabled = p2 & 1.
    #[test]
    fn cnc_layout() {
        let c = |p: &[u8]| dec(&status(0x0105, p), qcue());
        assert_eq!(
            c(&[0x0a, 0, 1]),
            Ok(Message::Cnc(Cnc {
                level: 10,
                enabled: true
            }))
        );
        assert_eq!(
            c(&[0x0a, 3, 0]),
            Ok(Message::Cnc(Cnc {
                level: 7,
                enabled: false
            }))
        );
        assert!(matches!(
            c(&[0x0a, 0x0b, 1]),
            Err(MessageError::OutOfRange { .. })
        ));
        assert!(matches!(
            c(&[0x0a, 0]),
            Err(MessageError::TooShort { len: 2, .. })
        ));
    }

    // derived-upstream: _parseVoicePrompt (:1037-1057), c7d169b.
    #[test]
    fn voice_prompts_layout() {
        let v = |p: &[u8]| dec(&status(0x0103, p), qcue());
        let want = |enabled, language, announce| {
            Ok(Message::VoicePrompts(VoicePrompts {
                enabled,
                language,
                supported: 3,
                may_switch: false,
                battery_announce: announce,
            }))
        };
        assert_eq!(
            v(&[0x21, 0, 0, 0, 3, 1, 0]),
            want(true, Language::EnglishUs, Some(false))
        );
        assert_eq!(
            v(&[0x01, 0, 0, 0, 3]),
            want(false, Language::EnglishUs, None)
        );
        assert_eq!(
            v(&[0x21, 0, 0, 0, 3, 0, 1]),
            want(true, Language::EnglishUs, None)
        );
        assert!(matches!(
            v(&[0x21, 0, 0, 0]),
            Err(MessageError::TooShort { len: 4, .. })
        ));
        assert_eq!(
            v(&[0x1f, 0, 0, 0, 3]),
            want(false, Language::Unknown(0x1f), None)
        );
    }

    // derived-upstream: _parseSideTone (:902-909) and _parseAnr (:646-653), c7d169b.
    #[test]
    fn sidetone_and_anr_values() {
        let s = |p: &[u8]| dec(&status(0x010b, p), qcue());
        assert_eq!(s(&[1, 2]), Ok(Message::Sidetone(Sidetone::Medium)));
        assert_eq!(s(&[1, 7]), Ok(Message::Sidetone(Sidetone::Unknown(7))));
        let a = |p: &[u8]| dec(&status(0x0106, p), qc35());
        assert_eq!(a(&[3]), Ok(Message::Anr(AnrMode::Low)));
        assert_eq!(a(&[2]), Ok(Message::Anr(AnrMode::Unknown(2))));
        assert_eq!(a(&[1, 0x0b]), Ok(Message::Anr(AnrMode::High)));
    }

    // derived-upstream: _parseAutoPause (:977-984), _parseAutoAnswer (:957-964) with call 2.
    #[test]
    fn auto_pause_out_of_set_is_an_error() {
        assert!(matches!(
            dec(&status(0x0118, &[2]), qcue()),
            Err(MessageError::OutOfRange { .. })
        ));
        assert!(matches!(
            dec(&status(0x011d, &[2]), qcue()),
            Err(MessageError::OutOfRange { .. })
        ));
        assert_eq!(
            dec(&status(0x011b, &[3]), qcue()),
            Ok(Message::AutoAnswer(true))
        );
    }

    // derived-upstream: _parseSpatialAudio (:861-868), c7d169b, with call 2.
    #[test]
    fn spatial_values() {
        let s = |b| dec(&status(0x050f, &[b]), qcue());
        assert_eq!(s(0), Ok(Message::Spatial(SpatialMode::Off)));
        assert_eq!(s(1), Ok(Message::Spatial(SpatialMode::Still)));
        assert_eq!(s(2), Ok(Message::Spatial(SpatialMode::Motion)));
        assert_eq!(s(3), Ok(Message::Spatial(SpatialMode::Unknown(3))));
    }

    // derived-upstream: _handleMessage (:224-228) STATUS or RESULT for AUDIOMODE_CURRENT.
    #[test]
    fn audio_mode_on_status_and_result() {
        assert_eq!(
            dec(&status(0x1f03, &[2]), qcue()),
            Ok(Message::AudioMode(2))
        );
        assert_eq!(
            dec(&frame(0x1f03, Operator::Result, &[2]), qcue()),
            Ok(Message::AudioMode(2))
        );
        assert!(matches!(
            dec(&frame(0x1f03, Operator::Processing, &[2]), qcue()),
            Ok(Message::Ignored { .. })
        ));
    }

    // derived-upstream: _handleMessage (:158-359) gating; deviations in plan call 3, c7d169b.
    #[test]
    fn operators_and_gating() {
        assert!(matches!(
            dec(&frame(0x0106, Operator::Result, &[1]), qc35()),
            Ok(Message::Ignored { .. })
        ));
        assert_eq!(
            dec(&frame(0x0105, Operator::Error, &[5]), qcue()),
            Ok(Message::DeviceError {
                function: 0x0105,
                code: Some(5)
            })
        );
        assert_eq!(
            dec(&frame(0x0105, Operator::Error, &[]), qcue()),
            Ok(Message::DeviceError {
                function: 0x0105,
                code: None
            })
        );
        assert!(matches!(
            dec(&status(0x0107, &[0; 12]), qc35()),
            Ok(Message::Ignored { .. })
        ));
        assert!(matches!(
            dec(&status(0x0209, &[3]), qc35()),
            Ok(Message::Ignored { .. })
        ));
        assert!(matches!(
            dec(&status(0x0202, &[]), qcue()),
            Ok(Message::Ignored { .. })
        ));
        assert!(matches!(
            dec(&status(0x0404, &[1]), qcue()),
            Ok(Message::Unknown { .. })
        ));
        assert!(matches!(
            dec(&status(0x1f06, &[1]), qcue()),
            Ok(Message::Unknown { .. })
        ));
    }

    // derived-upstream: _parseFirmware (:480-489), c7d169b; call 2 (not UTF-8 is an error).
    #[test]
    fn firmware_text() {
        assert_eq!(
            dec(&status(0x0005, b"1.2.3"), qcue()),
            Ok(Message::Firmware("1.2.3".to_owned()))
        );
        assert_eq!(
            dec(&status(0x0005, &[0xff]), qcue()),
            Err(MessageError::BadUtf8 { what: "firmware" })
        );
    }

    // derived-doc: language codes 0x00..=0x16 of boseBudsConfig.js:103-127, c7d169b.
    #[test]
    fn language_codes_round_trip() {
        for (i, l) in Language::all().iter().enumerate() {
            assert_eq!(usize::from(l.code()), i);
            assert_eq!(Language::from_code(l.code()), *l);
        }
        assert_eq!(Language::from_code(0x16), Language::Hindi);
    }

    proptest! {
        #[test]
        fn decode_never_panics(
            function in any::<u16>(),
            op in any::<u8>(),
            payload in proptest::collection::vec(any::<u8>(), 0..40),
        ) {
            let f = Frame {
                function,
                operator: Operator::from_nibble(op),
                flags: op >> 4,
                payload,
            };
            for m in &BOSE_MODELS {
                let _ = decode(&f, m);
            }
        }

        #[test]
        fn known_functions_never_panic(
            idx in 0usize..20,
            payload in proptest::collection::vec(any::<u8>(), 0..40),
        ) {
            let fns = [
                0x0902u16, 0x0005, 0x0202, 0x0205, 0x0209, 0x0107, 0x0106, 0x1f03, 0x0105, 0x050f,
                0x010a, 0x010b, 0x011b, 0x0118, 0x011d, 0x0103, 0x0104, 0x0001, 0x0404, 0x1f06,
            ];
            let f = Frame {
                function: fns[idx],
                operator: Operator::Status,
                flags: 0,
                payload,
            };
            for m in &BOSE_MODELS {
                let _ = decode(&f, m);
            }
        }
    }
}
