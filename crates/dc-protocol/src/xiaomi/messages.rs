// Ported from BudsLink (https://github.com/maniacx/BudsLink), redmiBudsSocket.js (message
// handling :195-300, decoders :395-660, GET/SET functions :640-1050) and redmiBudsConfig.js
// (MessageType :71-78, Opcode :80-91, ConfigType :93-112, DeviceInfoRetType :114-118), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Xiaomi messages: requests we send and the replies and pushes the earbuds send.
//!
//! Values stay raw bytes here, because their meaning is per model; `dc-api` maps them through
//! [`super::models`].

use thiserror::Error;

use super::frame::{Frame, FrameError, encode, is_request};
use super::models::GestureKind;

/// `PHONE_REQUEST` (`redmiBudsConfig.js:72`).
const PHONE_REQUEST: u8 = 0xC4;
/// `RESPONSE`.
const RESPONSE: u8 = 0x04;
/// `EARBUDS_RESPONSE`.
const EARBUDS_RESPONSE: u8 = 0x07;

const OP_DEVICE_INFO: u8 = 0x02;
const OP_RUN_INFO: u8 = 0x09;
const OP_REPORT: u8 = 0x0E;
const OP_AUTH_CHALLENGE: u8 = 0x50;
const OP_AUTH_CONFIRM: u8 = 0x51;
const OP_SET_CONFIG: u8 = 0xF2;
const OP_GET_CONFIG: u8 = 0xF3;
const OP_NOTIFY: u8 = 0xF4;

/// The EQ band frequencies of the custom curve in Hz (`setCustomEq` :770-782).
const EQ_FREQS: [u16; 10] = [62, 125, 250, 500, 1000, 2000, 4000, 8000, 12000, 16000];
/// Byte offsets of the ten gains in a custom EQ reply (`_parseCustomEq` :741-751).
const EQ_REPLY_OFFSETS: [usize; 10] = [9, 12, 15, 18, 21, 24, 27, 30, 33, 36];

/// A config type (`ConfigType`, `redmiBudsConfig.js:93-112`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigType {
    /// `27`: serial number. Never asked.
    SerialNumber,
    /// `02`: gestures.
    Gestures,
    /// `03`: auto answer.
    AutoAnswer,
    /// `04`: dual connection.
    DualConnection,
    /// `07`: EQ preset.
    EqPreset,
    /// `09`: ring my buds. Never sent.
    RingMyBuds,
    /// `0A`: long-press (noise cycle).
    LongGestures,
    /// `0B`: noise control.
    Anc,
    /// `25`: adaptive noise cancelling.
    AdaptiveAnc,
    /// `2F`: low latency.
    LowLatency,
    /// `29`: adaptive sound.
    AdaptiveSound,
    /// `37`: custom EQ curve.
    EqCurve,
    /// `4F`: plain immersive sound.
    SpatialAudio,
    /// `1D`: immersive sound state.
    SpatialState,
    /// `36`: immersive sound scene.
    SpatialScene,
    /// A type we do not use.
    Unknown(u8),
}

impl ConfigType {
    /// The wire byte.
    pub fn wire(self) -> u8 {
        match self {
            ConfigType::SerialNumber => 0x27,
            ConfigType::Gestures => 0x02,
            ConfigType::AutoAnswer => 0x03,
            ConfigType::DualConnection => 0x04,
            ConfigType::EqPreset => 0x07,
            ConfigType::RingMyBuds => 0x09,
            ConfigType::LongGestures => 0x0A,
            ConfigType::Anc => 0x0B,
            ConfigType::AdaptiveAnc => 0x25,
            ConfigType::LowLatency => 0x2F,
            ConfigType::AdaptiveSound => 0x29,
            ConfigType::EqCurve => 0x37,
            ConfigType::SpatialAudio => 0x4F,
            ConfigType::SpatialState => 0x1D,
            ConfigType::SpatialScene => 0x36,
            ConfigType::Unknown(raw) => raw,
        }
    }

    /// The type for a wire byte.
    pub fn from_wire(raw: u8) -> Self {
        [
            ConfigType::SerialNumber,
            ConfigType::Gestures,
            ConfigType::AutoAnswer,
            ConfigType::DualConnection,
            ConfigType::EqPreset,
            ConfigType::RingMyBuds,
            ConfigType::LongGestures,
            ConfigType::Anc,
            ConfigType::AdaptiveAnc,
            ConfigType::LowLatency,
            ConfigType::AdaptiveSound,
            ConfigType::EqCurve,
            ConfigType::SpatialAudio,
            ConfigType::SpatialState,
            ConfigType::SpatialScene,
        ]
        .into_iter()
        .find(|c| c.wire() == raw)
        .unwrap_or(ConfigType::Unknown(raw))
    }
}

/// A single on/off config.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoolConfig {
    /// Adaptive noise cancelling (`25`).
    AdaptiveNc,
    /// Auto answer (`03`).
    AutoAnswer,
    /// Dual connection (`04`).
    DualConnection,
    /// Adaptive sound (`29`).
    AdaptiveSound,
    /// Low latency (`2F`).
    LowLatency,
}

impl BoolConfig {
    /// The config type that carries it.
    pub fn config(self) -> ConfigType {
        match self {
            BoolConfig::AdaptiveNc => ConfigType::AdaptiveAnc,
            BoolConfig::AutoAnswer => ConfigType::AutoAnswer,
            BoolConfig::DualConnection => ConfigType::DualConnection,
            BoolConfig::AdaptiveSound => ConfigType::AdaptiveSound,
            BoolConfig::LowLatency => ConfigType::LowLatency,
        }
    }
}

/// A config change, as raw bytes (the meaning is per model).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigSet {
    /// Noise control `[mode, strength]` (`setNoiseControl` :684-687).
    NoiseControl {
        /// Mode byte.
        mode: u8,
        /// Strength byte.
        strength: u8,
    },
    /// An on/off config.
    Bool(BoolConfig, bool),
    /// EQ preset byte.
    EqPreset(u8),
    /// The ten custom EQ gains in dB.
    CustomEq([i8; 10]),
    /// One gesture kind; a side that is `None` is sent as `FF` (unchanged).
    Gesture {
        /// The kind.
        kind: GestureKind,
        /// Left action byte.
        left: Option<u8>,
        /// Right action byte.
        right: Option<u8>,
    },
    /// The touch-and-hold noise cycle bitmask per side; `None` is sent as `FF`.
    NoiseCycle {
        /// Left bitmask.
        left: Option<u8>,
        /// Right bitmask.
        right: Option<u8>,
    },
    /// Immersive sound state byte (`1D`).
    SpatialState(u8),
    /// Plain immersive sound switch (`4F`).
    PlainImmersive(bool),
    /// Immersive sound scene byte (`36`).
    SpatialScene(u8),
}

/// A message we send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// Our challenge.
    AuthChallenge([u8; 16]),
    /// Our answer to the earbuds' challenge, at their sequence number.
    AuthAnswer {
        /// The earbuds' sequence number.
        seq: u8,
        /// The computed response.
        response: [u8; 16],
    },
    /// Our confirmation after a valid response.
    AuthConfirm,
    /// Our answer to the earbuds' confirmation request.
    AuthConfirmAck {
        /// The earbuds' sequence number.
        seq: u8,
    },
    /// An empty acknowledgement of a status push or config notify.
    StatusAck {
        /// The opcode being acknowledged.
        opcode: u8,
        /// The earbuds' sequence number.
        seq: u8,
    },
    /// Ask for firmware, VID/PID and battery.
    DeviceInfo,
    /// Ask for the run info (noise control).
    RunInfo,
    /// Ask for one config.
    Get(ConfigType),
    /// Change one config.
    Set(ConfigSet),
}

/// A reply or push we could not decode, or a value outside its range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum MessageError {
    /// The payload is shorter than the message needs.
    #[error("{what} is too short")]
    TooShort {
        /// What was being read.
        what: &'static str,
    },
    /// A value is outside what the protocol allows.
    #[error("{what} out of range")]
    OutOfRange {
        /// What was being read or written.
        what: &'static str,
        /// The raw value.
        raw: u8,
    },
    /// A frame kind that this opcode does not use.
    #[error("opcode {opcode:#04x} with unexpected kind {kind:#04x}")]
    UnexpectedType {
        /// The opcode.
        opcode: u8,
        /// The kind.
        kind: u8,
    },
    /// The frame could not be built.
    #[error("frame error: {0}")]
    Frame(#[from] FrameError),
}

/// What device info carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DeviceInfo {
    /// Four firmware bytes (index `01`).
    pub firmware: Option<[u8; 4]>,
    /// Vendor and product id (index `03`, big endian).
    pub vid_pid: Option<(u16, u16)>,
    /// Battery bytes left, right, case (index `07`).
    pub battery: Option<[u8; 3]>,
}

impl ConfigReply {
    /// The config type this reply is for.
    #[must_use]
    pub fn config(&self) -> ConfigType {
        match self {
            ConfigReply::NoiseControl { .. } => ConfigType::Anc,
            ConfigReply::Bool(which, _) => which.config(),
            ConfigReply::EqPreset(_) => ConfigType::EqPreset,
            ConfigReply::CustomEq(_) => ConfigType::EqCurve,
            ConfigReply::Gestures(_) => ConfigType::Gestures,
            ConfigReply::NoiseCycle { .. } => ConfigType::LongGestures,
            ConfigReply::SpatialState(_) => ConfigType::SpatialState,
            ConfigReply::PlainImmersive(_) => ConfigType::SpatialAudio,
            ConfigReply::SpatialScene(_) => ConfigType::SpatialScene,
            ConfigReply::Serial { .. } => ConfigType::SerialNumber,
            ConfigReply::Unknown { config, .. } => ConfigType::from_wire(*config),
        }
    }
}

/// The config type of a GET reply that did not decode, and the first byte of its data (`0` when
/// there is none), when the frame is long enough to name one: so the reading it was for can say
/// the device answered with something unreadable, not that it did not answer. Ours, not upstream's.
#[must_use]
pub fn undecodable_config(frame: &Frame) -> Option<(ConfigType, u8)> {
    if frame.opcode != OP_GET_CONFIG || is_request(frame.kind) {
        return None;
    }
    let config = *frame.payload.get(2)?;
    let first = frame.payload.get(3).copied().unwrap_or(0);
    Some((ConfigType::from_wire(config), first))
}

/// A decoded config reply (raw bytes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigReply {
    /// Noise control `(mode, strength)`.
    NoiseControl {
        /// Mode byte.
        mode: u8,
        /// Strength byte.
        strength: u8,
    },
    /// An on/off config byte.
    Bool(BoolConfig, u8),
    /// EQ preset byte.
    EqPreset(u8),
    /// The ten raw gain bytes of the custom curve.
    CustomEq([u8; 10]),
    /// `(type, left, right)` triples.
    Gestures(Vec<(u8, u8, u8)>),
    /// Noise-cycle bitmask per side.
    NoiseCycle {
        /// Left bitmask.
        left: u8,
        /// Right bitmask.
        right: u8,
    },
    /// Immersive sound state byte.
    SpatialState(u8),
    /// Plain immersive sound byte.
    PlainImmersive(u8),
    /// Immersive sound scene byte.
    SpatialScene(u8),
    /// A serial-number reply; no bytes are kept.
    Serial {
        /// Number of data bytes.
        len: usize,
    },
    /// A config we do not use.
    Unknown {
        /// The config type byte.
        config: u8,
        /// Number of data bytes.
        len: usize,
    },
}

/// A message from the earbuds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// Their response to our challenge.
    AuthResponse([u8; 16]),
    /// Their own challenge.
    AuthChallenge {
        /// Their sequence number.
        seq: u8,
        /// The challenge.
        challenge: [u8; 16],
    },
    /// They acknowledged our confirmation.
    AuthConfirmed,
    /// They ask us to confirm.
    AuthConfirmRequest {
        /// Their sequence number.
        seq: u8,
    },
    /// Device info.
    DeviceInfo(DeviceInfo),
    /// Run info: noise control `(mode, strength)` when present.
    RunInfo {
        /// Noise control bytes.
        noise: Option<(u8, u8)>,
    },
    /// A status report push.
    Report {
        /// Their sequence number.
        seq: u8,
        /// Battery bytes left, right, case.
        battery: Option<[u8; 3]>,
        /// Noise control bytes.
        noise: Option<(u8, u8)>,
    },
    /// A config notify push.
    Notify {
        /// Their sequence number.
        seq: u8,
        /// In-ear state byte.
        in_ear: Option<u8>,
        /// Noise control bytes.
        noise: Option<(u8, u8)>,
    },
    /// A reply to a config GET.
    Config(ConfigReply),
    /// The response frame to a SET (it carries no value).
    SetAck {
        /// Their sequence number.
        seq: u8,
        /// The status byte.
        status: Option<u8>,
    },
    /// An opcode we do not use (opcode and length only, rule A9).
    Unknown {
        /// The opcode.
        opcode: u8,
        /// Payload length.
        len: usize,
    },
}

fn response_frame(opcode: u8, seq: u8, payload: Vec<u8>) -> Frame {
    Frame {
        kind: RESPONSE,
        opcode,
        status: Some(0),
        seq,
        payload,
    }
}

fn request_frame(opcode: u8, seq: u8, payload: Vec<u8>) -> Frame {
    Frame {
        kind: PHONE_REQUEST,
        opcode,
        status: None,
        seq,
        payload,
    }
}

fn bool_byte(on: bool) -> u8 {
    u8::from(on)
}

fn side_byte(side: Option<u8>) -> u8 {
    side.unwrap_or(0xFF)
}

/// The curve data of `setCustomEq` (:770-782).
fn curve_data(gains: &[i8; 10]) -> Result<Vec<u8>, MessageError> {
    let mut data = vec![0x05, 0x01, 0x01, 0x0A];
    for (freq, gain) in EQ_FREQS.iter().zip(gains) {
        data.extend_from_slice(&freq.to_be_bytes());
        data.push(eq_gain_to_wire(*gain)?);
    }
    Ok(data)
}

impl ConfigSet {
    /// The config type this change writes, and so the one to GET to read it back.
    #[must_use]
    pub fn config(&self) -> ConfigType {
        match self {
            ConfigSet::NoiseControl { .. } => ConfigType::Anc,
            ConfigSet::Bool(which, _) => which.config(),
            ConfigSet::EqPreset(_) => ConfigType::EqPreset,
            ConfigSet::CustomEq(_) => ConfigType::EqCurve,
            ConfigSet::Gesture { .. } => ConfigType::Gestures,
            ConfigSet::NoiseCycle { .. } => ConfigType::LongGestures,
            ConfigSet::SpatialState(_) => ConfigType::SpatialState,
            ConfigSet::PlainImmersive(_) => ConfigType::SpatialAudio,
            ConfigSet::SpatialScene(_) => ConfigType::SpatialScene,
        }
    }

    /// The config type and data bytes of the SET payload.
    fn parts(&self) -> Result<(ConfigType, Vec<u8>), MessageError> {
        Ok(match self {
            ConfigSet::NoiseControl { mode, strength } => (ConfigType::Anc, vec![*mode, *strength]),
            ConfigSet::Bool(which, on) => (which.config(), vec![bool_byte(*on)]),
            ConfigSet::EqPreset(p) => (ConfigType::EqPreset, vec![*p]),
            ConfigSet::CustomEq(gains) => (ConfigType::EqCurve, curve_data(gains)?),
            ConfigSet::Gesture { kind, left, right } => (
                ConfigType::Gestures,
                vec![kind.wire(), side_byte(*left), side_byte(*right)],
            ),
            ConfigSet::NoiseCycle { left, right } => (
                ConfigType::LongGestures,
                vec![side_byte(*left), side_byte(*right)],
            ),
            ConfigSet::SpatialState(v) => (ConfigType::SpatialState, vec![*v]),
            ConfigSet::PlainImmersive(on) => (ConfigType::SpatialAudio, vec![bool_byte(*on)]),
            ConfigSet::SpatialScene(s) => (ConfigType::SpatialScene, vec![0x01, *s]),
        })
    }
}

impl Request {
    /// Builds the frame for this request. `seq` is ignored by the variants that echo the
    /// earbuds' sequence number.
    ///
    /// # Errors
    /// [`MessageError::OutOfRange`] for a custom EQ gain outside -6..=6.
    pub fn frame(&self, seq: u8) -> Result<Frame, MessageError> {
        Ok(match self {
            Request::AuthChallenge(c) => {
                let mut p = vec![0x01];
                p.extend_from_slice(c);
                request_frame(OP_AUTH_CHALLENGE, seq, p)
            }
            Request::AuthAnswer { seq, response } => {
                let mut p = vec![0x01];
                p.extend_from_slice(response);
                response_frame(OP_AUTH_CHALLENGE, *seq, p)
            }
            Request::AuthConfirm => request_frame(OP_AUTH_CONFIRM, seq, vec![0x01, 0x00]),
            Request::AuthConfirmAck { seq } => response_frame(OP_AUTH_CONFIRM, *seq, vec![0x01]),
            Request::StatusAck { opcode, seq } => response_frame(*opcode, *seq, Vec::new()),
            Request::DeviceInfo => request_frame(OP_DEVICE_INFO, seq, vec![0xFF; 4]),
            Request::RunInfo => request_frame(OP_RUN_INFO, seq, vec![0xFF; 4]),
            Request::Get(config) => request_frame(OP_GET_CONFIG, seq, vec![0x00, config.wire()]),
            Request::Set(set) => {
                let (config, data) = set.parts()?;
                // `_setConfig` (:647-652): [len, 00, type, data...], len = 2 + data.len().
                let len = data.len().saturating_add(2);
                let mut p = vec![
                    u8::try_from(len).map_err(|_| FrameError::PayloadTooLong)?,
                    0x00,
                    config.wire(),
                ];
                p.extend_from_slice(&data);
                request_frame(OP_SET_CONFIG, seq, p)
            }
        })
    }

    /// Encodes this request to bytes.
    ///
    /// # Errors
    /// As [`Request::frame`], or a frame error.
    pub fn encode(&self, seq: u8) -> Result<Vec<u8>, MessageError> {
        Ok(encode(&self.frame(seq)?)?)
    }
}

/// Walks `[len, index, data…]` entries (step `len + 1`).
fn tlv(payload: &[u8]) -> Result<Vec<(u8, &[u8])>, MessageError> {
    let mut out = Vec::new();
    let mut rest = payload;
    while let Some((&len, tail)) = rest.split_first() {
        let len = usize::from(len);
        let (Some(entry), true) = (tail.get(..len), len >= 1) else {
            return Err(MessageError::TooShort { what: "entry" });
        };
        let [index, data @ ..] = entry else {
            return Err(MessageError::TooShort { what: "entry" });
        };
        out.push((*index, data));
        rest = tail.get(len..).unwrap_or_default();
    }
    Ok(out)
}

fn first_n<const N: usize>(data: &[u8], what: &'static str) -> Result<[u8; N], MessageError> {
    data.get(..N)
        .and_then(|s| <[u8; N]>::try_from(s).ok())
        .ok_or(MessageError::TooShort { what })
}

fn pair(data: &[u8], what: &'static str) -> Result<(u8, u8), MessageError> {
    let [a, b] = first_n::<2>(data, what)?;
    Ok((a, b))
}

fn decode_device_info(payload: &[u8]) -> Result<DeviceInfo, MessageError> {
    let mut info = DeviceInfo::default();
    for (index, data) in tlv(payload)? {
        match index {
            0x01 => info.firmware = Some(first_n(data, "firmware")?),
            0x03 => {
                let [a, b, c, d] = first_n::<4>(data, "vendor and product id")?;
                info.vid_pid = Some((u16::from_be_bytes([a, b]), u16::from_be_bytes([c, d])));
            }
            0x07 => info.battery = Some(first_n(data, "battery")?),
            _ => {}
        }
    }
    Ok(info)
}

fn decode_run_info(payload: &[u8]) -> Result<Option<(u8, u8)>, MessageError> {
    let mut noise = None;
    for (index, data) in tlv(payload)? {
        // Index 0A (in-ear setting) is commented out upstream.
        if index == 0x09 {
            noise = Some(pair(data, "noise control")?);
        }
    }
    Ok(noise)
}

type Report = (Option<[u8; 3]>, Option<(u8, u8)>);

fn decode_report(payload: &[u8]) -> Result<Report, MessageError> {
    let (mut battery, mut noise) = (None, None);
    for (index, data) in tlv(payload)? {
        match index {
            0x00 => battery = Some(first_n(data, "battery")?),
            0x04 => noise = Some(pair(data, "noise control")?),
            _ => {}
        }
    }
    Ok((battery, noise))
}

type Notify = (Option<u8>, Option<(u8, u8)>);

/// Notify entries are `[len, x, index, data…]` (`_decodeNotifyConfig` :528-560).
fn decode_notify(payload: &[u8]) -> Result<Notify, MessageError> {
    let (mut in_ear, mut noise) = (None, None);
    for (_x, rest) in tlv(payload)? {
        let [index, data @ ..] = rest else {
            return Err(MessageError::TooShort {
                what: "notify entry",
            });
        };
        match index {
            0x0C => in_ear = Some(first_n::<1>(data, "in-ear state")?[0]),
            0x0B => noise = Some(pair(data, "noise control")?),
            _ => {}
        }
    }
    Ok((in_ear, noise))
}

fn decode_config(payload: &[u8]) -> Result<ConfigReply, MessageError> {
    // The first two bytes are ignored, as upstream does (:566-567).
    let (Some(&config), Some(data)) = (payload.get(2), payload.get(3..)) else {
        return Err(MessageError::TooShort {
            what: "config reply",
        });
    };
    if data.is_empty() {
        return Err(MessageError::TooShort {
            what: "config reply",
        });
    }
    let byte = |what| first_n::<1>(data, what).map(|[b]| b);
    Ok(match ConfigType::from_wire(config) {
        ConfigType::Anc => {
            let (mode, strength) = pair(data, "noise control")?;
            ConfigReply::NoiseControl { mode, strength }
        }
        ConfigType::AdaptiveAnc => ConfigReply::Bool(BoolConfig::AdaptiveNc, byte("adaptive NC")?),
        ConfigType::AutoAnswer => ConfigReply::Bool(BoolConfig::AutoAnswer, byte("auto answer")?),
        ConfigType::DualConnection => {
            ConfigReply::Bool(BoolConfig::DualConnection, byte("dual connection")?)
        }
        ConfigType::AdaptiveSound => {
            ConfigReply::Bool(BoolConfig::AdaptiveSound, byte("adaptive sound")?)
        }
        ConfigType::LowLatency => ConfigReply::Bool(BoolConfig::LowLatency, byte("low latency")?),
        ConfigType::SpatialAudio => ConfigReply::PlainImmersive(byte("immersive sound")?),
        ConfigType::EqPreset => ConfigReply::EqPreset(byte("EQ preset")?),
        ConfigType::EqCurve => {
            let mut gains = [0u8; 10];
            for (g, off) in gains.iter_mut().zip(EQ_REPLY_OFFSETS) {
                *g = data
                    .get(off)
                    .copied()
                    .ok_or(MessageError::TooShort { what: "custom EQ" })?;
            }
            ConfigReply::CustomEq(gains)
        }
        ConfigType::Gestures => ConfigReply::Gestures(
            data.as_chunks::<3>()
                .0
                .iter()
                .map(|[t, l, r]| (*t, *l, *r))
                .collect(),
        ),
        ConfigType::LongGestures => {
            let (left, right) = pair(data, "noise cycle")?;
            ConfigReply::NoiseCycle { left, right }
        }
        ConfigType::SpatialState => ConfigReply::SpatialState(byte("immersive state")?),
        ConfigType::SpatialScene => {
            let (_, scene) = pair(data, "immersive scene")?;
            ConfigReply::SpatialScene(scene)
        }
        ConfigType::SerialNumber => ConfigReply::Serial { len: data.len() },
        ConfigType::RingMyBuds | ConfigType::Unknown(_) => ConfigReply::Unknown {
            config,
            len: data.len(),
        },
    })
}

fn challenge_of(payload: &[u8]) -> Result<[u8; 16], MessageError> {
    // `01 ‖ 16 bytes`, upstream takes `slice(1)` (:243, :259).
    let [_, rest @ ..] = payload else {
        return Err(MessageError::TooShort { what: "challenge" });
    };
    if rest.len() != 16 {
        return Err(MessageError::TooShort { what: "challenge" });
    }
    first_n(rest, "challenge")
}

/// Whether the frame is a response (to a request of ours), not a frame the earbuds start.
pub fn is_response(frame: &Frame) -> bool {
    frame.kind == RESPONSE || frame.kind == EARBUDS_RESPONSE
}

/// Decodes one frame from the earbuds.
///
/// # Errors
/// A [`MessageError`] when the payload is shorter than the message needs.
pub fn decode(frame: &Frame) -> Result<Message, MessageError> {
    let is_response = is_response(frame);
    let payload = frame.payload.as_slice();
    Ok(match frame.opcode {
        OP_AUTH_CHALLENGE if is_response => Message::AuthResponse(challenge_of(payload)?),
        OP_AUTH_CHALLENGE => Message::AuthChallenge {
            seq: frame.seq,
            challenge: challenge_of(payload)?,
        },
        OP_AUTH_CONFIRM if frame.kind == RESPONSE => Message::AuthConfirmed,
        OP_AUTH_CONFIRM => Message::AuthConfirmRequest { seq: frame.seq },
        OP_DEVICE_INFO => Message::DeviceInfo(decode_device_info(payload)?),
        OP_RUN_INFO => Message::RunInfo {
            noise: decode_run_info(payload)?,
        },
        OP_REPORT => {
            let (battery, noise) = decode_report(payload)?;
            Message::Report {
                seq: frame.seq,
                battery,
                noise,
            }
        }
        OP_NOTIFY => {
            let (in_ear, noise) = decode_notify(payload)?;
            Message::Notify {
                seq: frame.seq,
                in_ear,
                noise,
            }
        }
        OP_GET_CONFIG => Message::Config(decode_config(payload)?),
        OP_SET_CONFIG if !is_request(frame.kind) => Message::SetAck {
            seq: frame.seq,
            status: frame.status,
        },
        _ => Message::Unknown {
            opcode: frame.opcode,
            len: payload.len(),
        },
    })
}

/// Firmware text "a.b.c.d" from the nibbles of bytes 0 and 1 (`_parseFirmware` :398).
pub fn firmware_text(fw: [u8; 4]) -> String {
    let [a, b, ..] = fw;
    format!("{}.{}.{}.{}", a >> 4, a & 0xF, b >> 4, b & 0xF)
}

/// A battery byte: `None` for `FF` (not reported), else `(level, charging)`
/// (`_parseBatteryInfo` :366-392).
///
/// # Errors
/// [`MessageError::OutOfRange`] for a level above 100.
pub fn battery_byte(b: u8) -> Result<Option<(u8, bool)>, MessageError> {
    if b == 0xFF {
        return Ok(None);
    }
    let level = b & 0x7F;
    if level > 100 {
        return Err(MessageError::OutOfRange {
            what: "battery level",
            raw: b,
        });
    }
    Ok(Some((level, b & 0x80 != 0)))
}

/// The gain in dB for a custom EQ wire byte (`v >= 129` is `128 - v`, :752-757).
///
/// # Errors
/// [`MessageError::OutOfRange`] outside -6..=6 dB.
pub fn eq_gain_from_wire(v: u8) -> Result<i8, MessageError> {
    let gain = if v >= 129 {
        128i16.saturating_sub(i16::from(v))
    } else {
        i16::from(v)
    };
    i8::try_from(gain)
        .ok()
        .filter(|g| (-6..=6).contains(g))
        .ok_or(MessageError::OutOfRange {
            what: "custom EQ gain",
            raw: v,
        })
}

/// The wire byte for a gain in dB (`v < 0` is `128 - v`, :763-768).
///
/// # Errors
/// [`MessageError::OutOfRange`] outside -6..=6 dB (`configureWindow.js:320`).
pub fn eq_gain_to_wire(gain: i8) -> Result<u8, MessageError> {
    if !(-6..=6).contains(&gain) {
        return Err(MessageError::OutOfRange {
            what: "custom EQ gain",
            raw: gain.to_le_bytes()[0],
        });
    }
    let wire = if gain < 0 {
        128i16.saturating_sub(i16::from(gain))
    } else {
        i16::from(gain)
    };
    u8::try_from(wire).map_err(|_| MessageError::OutOfRange {
        what: "custom EQ gain",
        raw: gain.to_le_bytes()[0],
    })
}

/// A noise-cycle bitmask: bits 0-2 only, at least two set (`checkBoxesRowWidget.js:103-117`,
/// `minRequired: 2`, `configureWindow.js:514`).
///
/// # Errors
/// [`MessageError::OutOfRange`] otherwise.
pub fn noise_cycle_bits(b: u8) -> Result<u8, MessageError> {
    if b & !0x07 != 0 || b.count_ones() < 2 {
        return Err(MessageError::OutOfRange {
            what: "noise cycle",
            raw: b,
        });
    }
    Ok(b)
}

#[cfg(test)]
mod tests;
