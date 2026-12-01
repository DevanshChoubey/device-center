// Ported from BudsLink (https://github.com/maniacx/BudsLink), googleBuds/googleBudsConfig.js
// (the setting ids, ANC states, battery states and EQ presets :28-71) and
// googleBuds/googleBudsProtocol.js (the decoders :168-346, the request payloads :195-230, the
// float fields :298-320, :443-460) and googleBuds/googleBudsSocket.js (the packet routing :69-211,
// :484-508), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Pixel Buds messages: settings, runtime info, firmware and the requests we send.
//!
//! EQ gains are whole decibels in `i8`, -6 to 6. On the wire they are IEEE-754 binary32; this
//! module never uses a float type. Encoding goes through a table of bit patterns and decoding is
//! integer arithmetic on the bits.

use super::hdlc::{CANDIDATE_CHANNELS, Channel, encode as encode_frame};
use super::proto::{
    Field, ProtoError, WireValue, fields, find_bytes, find_fixed32, find_varint, put_bytes,
    put_fixed32, put_varint,
};
use super::rpc::{self, MAESTRO_SERVICE, Method, PacketType, RpcPacket, Status};

/// The call id of the software-info response (`googleBudsSocket.js:17`).
pub const SOFTWARE_INFO_CALL_ID: u32 = 0xffff_ffff;

/// Why a message could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum MessageError {
    /// The protobuf was malformed.
    #[error(transparent)]
    Proto(#[from] ProtoError),
    /// An EQ gain was NaN or infinite.
    #[error("EQ gain is not a finite number")]
    NotFinite,
    /// An EQ gain was finite but outside -6 to 6 dB.
    #[error("EQ gain is outside -6 to 6 dB")]
    GainOutOfRange,
    /// A boolean field held a value other than 0 or 1.
    #[error("boolean field holds {0}")]
    BoolOutOfRange(u64),
}

/// A setting the buds expose over `ReadSetting`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingId {
    /// 12: the noise modes the gesture cycles through.
    AncGestureLoop,
    /// 13: the current noise mode.
    CurrentAncState,
    /// 15: volume-dependent EQ.
    VolumeEqEnable,
    /// 16: the current user EQ.
    CurrentUserEq,
    /// 18: the last saved user EQ.
    LastSavedUserEq,
}

impl SettingId {
    /// The id on the wire.
    #[must_use]
    pub fn id(self) -> u32 {
        match self {
            Self::AncGestureLoop => 12,
            Self::CurrentAncState => 13,
            Self::VolumeEqEnable => 15,
            Self::CurrentUserEq => 16,
            Self::LastSavedUserEq => 18,
        }
    }
}

/// A noise mode the buds can be set to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoiseMode {
    /// Wire value 1.
    Off,
    /// Wire value 2 ("active").
    NoiseCancelling,
    /// Wire value 3 ("aware").
    Transparency,
    /// Wire value 4.
    Adaptive,
}

impl NoiseMode {
    /// The ANC-state wire value.
    #[must_use]
    pub fn wire(self) -> u32 {
        match self {
            Self::Off => 1,
            Self::NoiseCancelling => 2,
            Self::Transparency => 3,
            Self::Adaptive => 4,
        }
    }
}

/// The ANC state as reported: a known mode, or a raw value this app does not know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AncState {
    /// A known mode.
    Known(NoiseMode),
    /// A value outside 1 to 4.
    Unknown(u64),
}

impl AncState {
    fn from_wire(value: u64) -> Self {
        match value {
            1 => Self::Known(NoiseMode::Off),
            2 => Self::Known(NoiseMode::NoiseCancelling),
            3 => Self::Known(NoiseMode::Transparency),
            4 => Self::Known(NoiseMode::Adaptive),
            other => Self::Unknown(other),
        }
    }
}

/// Which noise modes the gesture cycles through (setting 12).
#[allow(
    clippy::struct_excessive_bools,
    reason = "mirrors the four independent wire flags of setting 12"
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GestureLoop {
    /// Noise cancelling is in the loop (field 1).
    pub active: bool,
    /// Off is in the loop (field 2).
    pub off: bool,
    /// Transparency is in the loop (field 3).
    pub aware: bool,
    /// Adaptive is in the loop (field 4).
    pub adaptive: bool,
}

/// Five EQ band gains in whole decibels, each -6 to 6.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EqBands([i8; 5]);

impl EqBands {
    /// The bands, or `None` when any gain is outside -6 to 6.
    #[must_use]
    pub fn new(bands: [i8; 5]) -> Option<Self> {
        bands
            .iter()
            .all(|g| (-6..=6).contains(g))
            .then_some(Self(bands))
    }

    /// The gains.
    #[must_use]
    pub fn bands(self) -> [i8; 5] {
        self.0
    }
}

/// A named EQ preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EqPreset {
    /// Flat.
    Default,
    /// Upstream "heavy-bass".
    BassBoost,
    /// Upstream "light-bass".
    BassReducer,
    /// Upstream "balanced".
    Balanced,
    /// Upstream "vocal-boost".
    VocalBoost,
    /// Upstream "clarity".
    Clarity,
}

impl EqPreset {
    /// Every preset, in upstream's order.
    pub const ALL: [Self; 6] = [
        Self::Default,
        Self::BassBoost,
        Self::BassReducer,
        Self::Balanced,
        Self::VocalBoost,
        Self::Clarity,
    ];

    /// The preset's bands.
    #[must_use]
    pub fn bands(self) -> EqBands {
        EqBands(match self {
            Self::Default => [0, 0, 0, 0, 0],
            Self::BassBoost => [5, 3, 0, 0, 0],
            Self::BassReducer => [-5, -1, 0, 0, 0],
            Self::Balanced => [-3, 1, 1, -1, 3],
            Self::VocalBoost => [-1, 0, 4, 2, 0],
            Self::Clarity => [-2, 0, 2, 3, 5],
        })
    }

    /// The preset whose bands equal these, if any.
    #[must_use]
    pub fn of(bands: EqBands) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.bands() == bands)
    }
}

/// The IEEE-754 binary32 bit patterns of 0 to 6.
const GAIN_BITS: [u32; 7] = [
    0x0000_0000,
    0x3f80_0000,
    0x4000_0000,
    0x4040_0000,
    0x4080_0000,
    0x40a0_0000,
    0x40c0_0000,
];
/// The magnitude bits of 6.0.
const SIX_BITS: u32 = 0x40c0_0000;

/// The binary32 bits of a whole-dB gain, or `None` outside -6 to 6.
#[must_use]
pub fn bits_of_gain(gain: i8) -> Option<u32> {
    let magnitude = *GAIN_BITS.get(usize::from(gain.unsigned_abs()))?;
    Some(if gain < 0 {
        magnitude | 0x8000_0000
    } else {
        magnitude
    })
}

/// Decodes a binary32 gain to whole dB, rounding half toward +infinity like `Math.round`.
///
/// # Errors
/// [`MessageError::NotFinite`] for NaN or infinity; [`MessageError::GainOutOfRange`] for a finite
/// value beyond 6 dB in either direction.
pub fn gain_from_bits(bits: u32) -> Result<i8, MessageError> {
    let negative = bits >> 31 == 1;
    let magnitude = bits & 0x7fff_ffff;
    let exponent = magnitude >> 23;
    if exponent == 0xff {
        return Err(MessageError::NotFinite);
    }
    // Finite magnitudes order like their bit patterns.
    if magnitude > SIX_BITS {
        return Err(MessageError::GainOutOfRange);
    }
    // Below 0.5 (and zero and subnormals, exponent 0) every value rounds to 0.
    let exp = i64::from(exponent).saturating_sub(127);
    if exp < -1 {
        return Ok(0);
    }
    let significand = u64::from((magnitude & 0x007f_ffff) | 0x0080_0000);
    // value = significand * 2^(exp - 23); exp is -1 to 2, so the shift is 21 to 24.
    let shift = u32::try_from(23_i64.saturating_sub(exp)).unwrap_or(24);
    let whole = significand.checked_shr(shift).unwrap_or(0);
    let fraction = significand & 1_u64.checked_shl(shift).unwrap_or(0).saturating_sub(1);
    let half = 1_u64.checked_shl(shift.saturating_sub(1)).unwrap_or(0);
    let rounded = if negative {
        // -x rounds up: ties go toward zero.
        whole.saturating_add(u64::from(fraction > half))
    } else {
        whole.saturating_add(u64::from(fraction >= half))
    };
    let value = i8::try_from(rounded).map_err(|_| MessageError::GainOutOfRange)?;
    Ok(if negative {
        value.saturating_neg()
    } else {
        value
    })
}

/// The charging state of one part (`googleBudsConfig.js:30-34`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChargeState {
    /// 0, or the field is absent.
    Unknown,
    /// 1.
    NotCharging,
    /// 2.
    Charging,
    /// Any other value.
    Other(u64),
}

impl ChargeState {
    fn from_wire(value: Option<u64>) -> Self {
        match value {
            None | Some(0) => Self::Unknown,
            Some(1) => Self::NotCharging,
            Some(2) => Self::Charging,
            Some(other) => Self::Other(other),
        }
    }
}

/// The battery of one part as a push reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartBattery {
    /// A level of 1 to 100.
    Level {
        /// The percentage.
        percent: u8,
        /// The charging state.
        state: ChargeState,
    },
    /// The sub-message has no level.
    NoLevel,
    /// A level of 0, which means "not measured".
    ZeroLevel,
    /// A level above 100.
    LevelOutOfRange(u64),
}

/// The batteries one runtime-info push carries. `None` means the push did not carry that part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeBattery {
    /// The left bud (sub-field 2).
    pub left: Option<PartBattery>,
    /// The right bud (sub-field 3).
    pub right: Option<PartBattery>,
    /// The case (sub-field 1).
    pub case: Option<PartBattery>,
}

fn part_battery(bytes: &[u8]) -> Result<PartBattery, MessageError> {
    let all = fields(bytes)?;
    Ok(match find_varint(&all, 1) {
        None => PartBattery::NoLevel,
        Some(0) => PartBattery::ZeroLevel,
        Some(level) => match u8::try_from(level).ok().filter(|p| *p <= 100) {
            Some(percent) => PartBattery::Level {
                percent,
                state: ChargeState::from_wire(find_varint(&all, 2)),
            },
            None => PartBattery::LevelOutOfRange(level),
        },
    })
}

/// Reads a runtime-info push. `None` when it has no battery field (field 6).
///
/// # Errors
/// [`MessageError::Proto`] for malformed protobuf.
pub fn decode_runtime_info(payload: &[u8]) -> Result<Option<RuntimeBattery>, MessageError> {
    let outer = fields(payload)?;
    let Some(battery) = find_bytes(&outer, 6) else {
        return Ok(None);
    };
    let inner = fields(battery)?;
    let part = |number| find_bytes(&inner, number).map(part_battery).transpose();
    Ok(Some(RuntimeBattery {
        left: part(2)?,
        right: part(3)?,
        case: part(1)?,
    }))
}

/// A decoded setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingValue {
    /// Setting 12.
    GestureLoop(GestureLoop),
    /// Setting 13.
    AncState(AncState),
    /// Setting 15.
    VolumeEq(bool),
    /// Setting 16.
    CurrentEq(EqBands),
    /// Setting 18.
    LastSavedEq(EqBands),
}

fn boolean(value: u64) -> Result<bool, MessageError> {
    match value {
        0 => Ok(false),
        1 => Ok(true),
        other => Err(MessageError::BoolOutOfRange(other)),
    }
}

fn gesture_loop(bytes: &[u8]) -> Result<GestureLoop, MessageError> {
    let all = fields(bytes)?;
    let flag = |number| {
        find_varint(&all, number)
            .map(boolean)
            .transpose()
            .map(|v| v.unwrap_or(false))
    };
    Ok(GestureLoop {
        active: flag(1)?,
        off: flag(2)?,
        aware: flag(3)?,
        adaptive: flag(4)?,
    })
}

fn eq_bands(bytes: &[u8]) -> Result<EqBands, MessageError> {
    let all = fields(bytes)?;
    let mut bands = [0_i8; 5];
    for (number, slot) in (1_u32..).zip(bands.iter_mut()) {
        if let Some(raw) = find_fixed32(&all, number) {
            *slot = gain_from_bits(u32::from_le_bytes(raw))?;
        }
    }
    Ok(EqBands(bands))
}

/// The setting message inside a reply or stream payload (field 4).
fn setting_message(payload: &[u8]) -> Result<Option<Vec<Field<'_>>>, MessageError> {
    let outer = fields(payload)?;
    find_bytes(&outer, 4)
        .map(|bytes| fields(bytes).map_err(Into::into))
        .transpose()
}

fn anc_in(setting: &[Field<'_>]) -> Option<AncState> {
    find_varint(setting, 13).map(AncState::from_wire)
}

fn eq_in(setting: &[Field<'_>], number: u32) -> Result<Option<EqBands>, MessageError> {
    find_bytes(setting, number).map(eq_bands).transpose()
}

/// Reads one setting from a `ReadSetting` reply. `None` when the reply does not carry it.
///
/// # Errors
/// [`MessageError`] for malformed protobuf, a bad boolean or a bad gain.
pub fn decode_setting(payload: &[u8], id: SettingId) -> Result<Option<SettingValue>, MessageError> {
    let Some(setting) = setting_message(payload)? else {
        return Ok(None);
    };
    Ok(match id {
        SettingId::AncGestureLoop => find_bytes(&setting, 12)
            .map(gesture_loop)
            .transpose()?
            .map(SettingValue::GestureLoop),
        SettingId::CurrentAncState => anc_in(&setting).map(SettingValue::AncState),
        SettingId::VolumeEqEnable => find_varint(&setting, 15)
            .map(boolean)
            .transpose()?
            .map(SettingValue::VolumeEq),
        SettingId::CurrentUserEq => eq_in(&setting, 16)?.map(SettingValue::CurrentEq),
        SettingId::LastSavedUserEq => eq_in(&setting, 18)?.map(SettingValue::LastSavedEq),
    })
}

/// The settings one change push carries (`googleBudsSocket.js:484-496`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingsChange {
    /// The ANC state, if the push carries it.
    pub anc: Option<AncState>,
    /// Volume EQ, if the push carries it.
    pub volume_eq: Option<bool>,
    /// The current EQ, if the push carries it.
    pub eq: Option<EqBands>,
}

/// Reads a settings-change push. Other settings in it are skipped.
///
/// # Errors
/// [`MessageError`] for malformed protobuf, a bad boolean or a bad gain.
pub fn decode_settings_change(payload: &[u8]) -> Result<SettingsChange, MessageError> {
    let Some(setting) = setting_message(payload)? else {
        return Ok(SettingsChange {
            anc: None,
            volume_eq: None,
            eq: None,
        });
    };
    Ok(SettingsChange {
        anc: anc_in(&setting),
        volume_eq: find_varint(&setting, 15).map(boolean).transpose()?,
        eq: eq_in(&setting, 16)?,
    })
}

/// The leftmost greedy match of `\d+(\.\d+)+` in `text`, matched by hand.
#[must_use]
pub fn version_in(text: &[u8]) -> Option<&str> {
    let mut start = 0;
    while start < text.len() {
        if !text.get(start).is_some_and(u8::is_ascii_digit) {
            start = start.saturating_add(1);
            continue;
        }
        let mut end = start;
        let mut dots = 0_usize;
        loop {
            while text.get(end).is_some_and(u8::is_ascii_digit) {
                end = end.saturating_add(1);
            }
            let next_is_group = text.get(end) == Some(&b'.')
                && text
                    .get(end.saturating_add(1))
                    .is_some_and(u8::is_ascii_digit);
            if !next_is_group {
                break;
            }
            dots = dots.saturating_add(1);
            end = end.saturating_add(1);
        }
        if dots > 0 {
            return text
                .get(start..end)
                .and_then(|b| std::str::from_utf8(b).ok());
        }
        // No match from this digit run; no later start inside it can match either.
        start = end;
    }
    None
}

/// Every version string in a software-info payload (`googleBudsProtocol.js:322-346`): each
/// length-delimited sub-field of each length-delimited top-level field. A top-level field that is
/// not itself a protobuf message is skipped.
///
/// # Errors
/// [`MessageError::Proto`] when the payload's top level is malformed.
pub fn decode_firmware(payload: &[u8]) -> Result<Vec<String>, MessageError> {
    let mut versions = Vec::new();
    for field in fields(payload)? {
        let WireValue::Bytes(inner) = field.value else {
            continue;
        };
        let Ok(subs) = fields(inner) else {
            continue;
        };
        for sub in subs {
            if let WireValue::Bytes(text) = sub.value
                && let Some(version) = version_in(text)
            {
                versions.push(version.to_owned());
            }
        }
    }
    Ok(versions)
}

/// The most frequent version, the first one on a tie (`googleBudsDevice.js:291-321`).
#[must_use]
pub fn pick_firmware(versions: &[String]) -> Option<&str> {
    let mut best: Option<(&str, usize)> = None;
    for version in versions {
        let count = versions.iter().filter(|v| *v == version).count();
        if best.is_none_or(|(_, n)| count > n) {
            best = Some((version.as_str(), count));
        }
    }
    best.map(|(version, _)| version)
}

/// A request we send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// Subscribe to runtime info (battery).
    SubscribeRuntimeInfo,
    /// Subscribe to settings changes.
    SubscribeSettingsChanges,
    /// Read one setting.
    Read(SettingId),
    /// Set the noise mode.
    WriteAncState(NoiseMode),
    /// Set volume EQ.
    WriteVolumeEq(bool),
    /// Set the current EQ.
    WriteEq(EqBands),
    /// Answer an unknown server stream with `FAILED_PRECONDITION`.
    ClientError {
        /// The method of the stream being refused.
        method: Method,
    },
}

impl Request {
    fn payload(self) -> Vec<u8> {
        let mut out = Vec::new();
        match self {
            Self::SubscribeRuntimeInfo
            | Self::SubscribeSettingsChanges
            | Self::ClientError { .. } => {}
            Self::Read(id) => put_varint(&mut out, 4, id.id()),
            Self::WriteAncState(mode) => {
                let mut setting = Vec::new();
                put_varint(&mut setting, 13, mode.wire());
                put_bytes(&mut out, 4, &setting);
            }
            Self::WriteVolumeEq(on) => {
                let mut setting = Vec::new();
                put_varint(&mut setting, 15, u32::from(on));
                put_bytes(&mut out, 4, &setting);
            }
            Self::WriteEq(bands) => {
                let mut eq = Vec::new();
                for (number, gain) in (1_u32..).zip(bands.bands()) {
                    let bits = bits_of_gain(gain).unwrap_or(0);
                    put_fixed32(&mut eq, number, bits.to_le_bytes());
                }
                let mut setting = Vec::new();
                put_bytes(&mut setting, 16, &eq);
                put_bytes(&mut out, 4, &setting);
            }
        }
        out
    }

    fn method(self) -> Method {
        match self {
            Self::SubscribeRuntimeInfo => Method::SubscribeRuntimeInfo,
            Self::SubscribeSettingsChanges => Method::SubscribeSettingsChanges,
            Self::Read(_) => Method::ReadSetting,
            Self::WriteAncState(_) | Self::WriteVolumeEq(_) | Self::WriteEq(_) => {
                Method::WriteSetting
            }
            Self::ClientError { method } => method,
        }
    }

    /// The full HDLC frame for this request on `channel` with `call_id`.
    #[must_use]
    pub fn frame(&self, channel: Channel, call_id: u32) -> Vec<u8> {
        let (kind, status) = match self {
            Self::ClientError { .. } => (PacketType::ClientError, Status::FailedPrecondition),
            Self::SubscribeRuntimeInfo
            | Self::SubscribeSettingsChanges
            | Self::Read(_)
            | Self::WriteAncState(_)
            | Self::WriteVolumeEq(_)
            | Self::WriteEq(_) => (PacketType::Request, Status::Ok),
        };
        let packet = RpcPacket {
            kind,
            channel: channel.id(),
            service: MAESTRO_SERVICE,
            method: self.method(),
            payload: self.payload(),
            status,
            call_id,
        };
        encode_frame(channel, &rpc::encode(&packet))
    }
}

/// What an incoming packet is, before the session checks its channel and call id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Inbound {
    /// The software-info response that names the channel.
    SoftwareInfo,
    /// A runtime-info push.
    RuntimeInfo,
    /// A `ReadSetting` reply, a response or a `SERVER_ERROR`.
    ReadReply,
    /// A settings-change push.
    SettingsChange,
    /// The buds refused the runtime-info subscription (a `SERVER_ERROR` answer to it).
    RuntimeRefused,
    /// A `WriteSetting` reply.
    WriteReply {
        /// It was a `SERVER_ERROR` packet.
        server_error: bool,
    },
    /// A server stream this app does not know; it is answered with a client error.
    OtherStream,
    /// Anything else.
    Other,
}

/// Classifies a packet (`googleBudsSocket.js:69-211`). Only the Maestro service counts.
#[must_use]
pub fn classify(packet: &RpcPacket) -> Inbound {
    if packet.service != MAESTRO_SERVICE {
        return Inbound::Other;
    }
    let candidate = u8::try_from(packet.channel).is_ok_and(|c| CANDIDATE_CHANNELS.contains(&c));
    match (packet.kind, packet.method) {
        (PacketType::Response, Method::GetSoftwareInfo)
            if candidate && packet.call_id == SOFTWARE_INFO_CALL_ID =>
        {
            Inbound::SoftwareInfo
        }
        (PacketType::ServerStream, Method::SubscribeRuntimeInfo) => Inbound::RuntimeInfo,
        (PacketType::ServerStream, Method::SubscribeSettingsChanges) => Inbound::SettingsChange,
        // A SERVER_ERROR answer to a read is still an answer: the buds refused it.
        (PacketType::Response | PacketType::ServerError, Method::ReadSetting) => Inbound::ReadReply,
        (PacketType::ServerError, Method::SubscribeRuntimeInfo) => Inbound::RuntimeRefused,
        (PacketType::Response, Method::WriteSetting) => Inbound::WriteReply {
            server_error: false,
        },
        (PacketType::ServerError, Method::WriteSetting) => {
            Inbound::WriteReply { server_error: true }
        }
        (PacketType::ServerStream, _) => Inbound::OtherStream,
        (
            PacketType::Request
            | PacketType::Response
            | PacketType::ClientError
            | PacketType::ServerError
            | PacketType::Unknown(_),
            _,
        ) => Inbound::Other,
    }
}

#[cfg(test)]
mod tests;
