// Ported from BudsLink (https://github.com/maniacx/BudsLink), googleBuds/googleBudsConfig.js
// (the setting ids, ANC states and battery states :28-61) and
// googleBuds/googleBudsProtocol.js (the decoders :168-346, the request payloads :195-230) and googleBuds/googleBudsSocket.js (the packet routing :69-211,
// :484-508), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Pixel Buds messages: settings, runtime info, firmware and the requests we send.
//!
//! The equalizer's values are in [`super::eq`].

pub use super::eq::{EqBands, EqPreset};
pub use super::extra::{HoldAction, HoldActions, PixelSide, PixelSwitch};
use super::extra::{balance_from_wire, balance_wire, hold_actions, hold_payload};
use super::guard::{self, Refusal};
use super::hdlc::{CANDIDATE_CHANNELS, Channel};
use super::proto::{
    Field, ProtoError, WireValue, fields, find_bytes, find_fixed32, find_varint, put_bytes,
    put_fixed32, put_varint,
};
use super::rpc::{MAESTRO_SERVICE, Method, PacketType, RpcPacket, Status};

/// The call ids the buds put on the software info they send unasked: `0xffff_ffff`
/// (`googleBudsSocket.js:17`), and 0 on a Pixel Buds Pro with firmware 4.467 (derived-doc: issue 24
/// of github.com/qzed/pbpctrl, read 2026-12-05). We never ask for it, so neither is an answer.
pub const SOFTWARE_INFO_CALL_IDS: [u32; 2] = [0xffff_ffff, 0];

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
    /// The balance held a value above 200.
    #[error("balance field holds {0}")]
    BalanceOutOfRange(u64),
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
    /// 7: what press and hold does on each bud.
    HoldActions,
    /// 17: the balance between the buds.
    Balance,
    /// A setting that is on or off, by its own id.
    Switch(PixelSwitch),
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
            Self::HoldActions => 7,
            Self::Balance => 17,
            Self::Switch(switch) => switch.id(),
        }
    }
}

/// A noise mode the buds can be set to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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

/// The ANC state as reported: a known mode, none, or a raw value this app does not know.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AncState {
    /// A known mode.
    Known(NoiseMode),
    /// 0: no mode can be set right now. Seen with the buds in the case and with nobody wearing
    /// them (`captures/`); upstream passes the raw 0 on.
    Unavailable,
    /// Any other value.
    Unknown(u64),
}

impl AncState {
    fn from_wire(value: u64) -> Self {
        match value {
            0 => Self::Unavailable,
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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
    /// Setting 7.
    HoldActions(HoldActions),
    /// Setting 17: -100 (left) to 100 (right).
    Balance(i8),
    /// A setting that is on or off.
    Switch(PixelSwitch, bool),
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
    let mut bits = [0; 5];
    for (number, slot) in (1_u32..).zip(bits.iter_mut()) {
        if let Some(raw) = find_fixed32(&all, number) {
            *slot = u32::from_le_bytes(raw);
        }
    }
    EqBands::from_bits(bits)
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
    setting_in(&setting, id)
}

/// The setting `id` in a setting message, if it is there.
fn setting_in(setting: &[Field<'_>], id: SettingId) -> Result<Option<SettingValue>, MessageError> {
    Ok(match id {
        SettingId::AncGestureLoop => find_bytes(setting, 12)
            .map(gesture_loop)
            .transpose()?
            .map(SettingValue::GestureLoop),
        SettingId::CurrentAncState => anc_in(setting).map(SettingValue::AncState),
        SettingId::VolumeEqEnable => find_varint(setting, 15)
            .map(boolean)
            .transpose()?
            .map(SettingValue::VolumeEq),
        SettingId::CurrentUserEq => eq_in(setting, 16)?.map(SettingValue::CurrentEq),
        SettingId::LastSavedUserEq => eq_in(setting, 18)?.map(SettingValue::LastSavedEq),
        SettingId::HoldActions => find_bytes(setting, 7)
            .map(hold_actions)
            .transpose()?
            .map(SettingValue::HoldActions),
        SettingId::Balance => find_varint(setting, 17)
            .map(balance_from_wire)
            .transpose()?
            .map(SettingValue::Balance),
        SettingId::Switch(switch) => find_varint(setting, switch.id())
            .map(|value| switch.read_wire(value))
            .transpose()?
            .map(|on| SettingValue::Switch(switch, on)),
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
    /// The first of the other settings we read (not the last saved EQ), if the push carries one.
    /// The buds report one setting at a time.
    pub other: Option<SettingValue>,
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
            other: None,
        });
    };
    let others = [
        SettingId::AncGestureLoop,
        SettingId::HoldActions,
        SettingId::Balance,
    ];
    let mut other = None;
    for id in others
        .into_iter()
        .chain(PixelSwitch::ALL.map(SettingId::Switch))
    {
        if other.is_none() {
            other = setting_in(&setting, id)?;
        }
    }
    Ok(SettingsChange {
        anc: anc_in(&setting),
        volume_eq: find_varint(&setting, 15).map(boolean).transpose()?,
        eq: eq_in(&setting, 16)?,
        other,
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
    /// Turn a setting on or off.
    WriteSwitch(PixelSwitch, bool),
    /// Set what press and hold does, on the buds given.
    WriteHold {
        /// The left bud.
        left: Option<HoldAction>,
        /// The right bud.
        right: Option<HoldAction>,
    },
    /// Set the modes press and hold cycles through.
    WriteGestureLoop(GestureLoop),
    /// Set the balance, -100 (left) to 100 (right).
    WriteBalance(i8),
}

impl Request {
    fn payload(self) -> Vec<u8> {
        let mut out = Vec::new();
        match self {
            Self::SubscribeRuntimeInfo | Self::SubscribeSettingsChanges => {}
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
                for (number, bits) in (1_u32..).zip(bands.bits()) {
                    put_fixed32(&mut eq, number, bits.to_le_bytes());
                }
                let mut setting = Vec::new();
                put_bytes(&mut setting, 16, &eq);
                put_bytes(&mut out, 4, &setting);
            }
            Self::WriteSwitch(switch, on) => {
                let mut setting = Vec::new();
                put_varint(&mut setting, switch.id(), switch.wire(on));
                put_bytes(&mut out, 4, &setting);
            }
            Self::WriteHold { left, right } => {
                let mut setting = Vec::new();
                put_bytes(&mut setting, 7, &hold_payload(left, right));
                put_bytes(&mut out, 4, &setting);
            }
            Self::WriteGestureLoop(modes) => {
                let mut flags = Vec::new();
                // All four, the ones that are off too, as Google's app sends them.
                for (number, on) in
                    (1_u32..).zip([modes.active, modes.off, modes.aware, modes.adaptive])
                {
                    put_varint(&mut flags, number, u32::from(on));
                }
                let mut setting = Vec::new();
                put_bytes(&mut setting, 12, &flags);
                put_bytes(&mut out, 4, &setting);
            }
            Self::WriteBalance(balance) => {
                let mut setting = Vec::new();
                put_varint(&mut setting, 17, balance_wire(balance));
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
            Self::WriteAncState(_)
            | Self::WriteVolumeEq(_)
            | Self::WriteEq(_)
            | Self::WriteSwitch(..)
            | Self::WriteHold { .. }
            | Self::WriteGestureLoop(_)
            | Self::WriteBalance(_) => Method::WriteSetting,
        }
    }

    /// The full HDLC frame for this request on `channel` with `call_id`.
    ///
    /// # Errors
    /// [`Refusal`] when the wire guard does not allow the request.
    pub fn frame(&self, channel: Channel, call_id: u32) -> Result<Vec<u8>, Refusal> {
        guard::encode(
            channel,
            &RpcPacket {
                kind: PacketType::Request,
                channel: channel.id(),
                service: MAESTRO_SERVICE,
                method: self.method(),
                payload: self.payload(),
                status: Status::Ok,
                call_id,
            },
        )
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
            if candidate && SOFTWARE_INFO_CALL_IDS.contains(&packet.call_id) =>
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
        // Another client's stream included (the buds send those on our link too). Upstream answers it
        // with a CLIENT_ERROR, which ends that client's subscription; we never do.
        (
            PacketType::ServerStream
            | PacketType::Request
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
