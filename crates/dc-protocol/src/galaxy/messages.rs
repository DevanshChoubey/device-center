// Ported from BudsLink (https://github.com/maniacx/BudsLink), galaxyBudsSocket.js (processData,
// _parseExtendedStatusUpdate, _parseStatusUpdate, _parseFirmwareVersion, _recvNoiseControlCycle,
// the set* encoders, lines 140-900), galaxyBudsConfig.js (GalaxyBudsMsgIds, GalaxyBudsAnc,
// EqPresets) and galaxyBudsDevice.js (value ranges), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Galaxy Buds messages: typed decoding of pushes and replies, and typed requests with their wire
//! forms.
//!
//! Status messages (0x61, 0x60) are decoded for every [`Layout`](super::models::Layout); the byte places of each layout are
//! in the private `layouts` module. The debug serial (0x29) is never requested.
//! [`Request::Find`] is find my earbuds (0xA0 start, 0xA1 stop). A start is a sensitive action
//! (rule A4): the caller asks for a confirmation first. The start that also rings worn earbuds
//! (0xA6) is never sent.

use thiserror::Error;

use super::frame::{Frame, FrameError};
use super::guard;
use super::models::{GalaxyCaps, GalaxyModel};

mod all_data;
mod find;
mod layouts;
mod more;
mod values;

pub use find::{FIND_NOT_INDEPENDENT, FIND_ONLY_WHILE_WORN};
pub use more::{
    BASES, Beside, CURVE_BANDS, CURVE_HZ, CURVE_LIMIT, Change, GalaxyCurve, GalaxySwitch, Kept,
    Switches, ambient_has_tone, basis, curve_first, gestures_known, has_curve, more_not_tried,
};
pub use values::{
    AmbientCustom, Charging, ConversationTimeout, CycleSet, GalaxyEq, NoiseControl, NoiseCycle,
    TouchAndHold, Wear, WearState,
};

/// Message ids (`GalaxyBudsMsgIds`, `galaxyBudsConfig.js:82-112`).
mod id {
    pub(super) const ACK: u8 = 0x42;
    pub(super) const STATUS: u8 = 0x60;
    pub(super) const EXTENDED_STATUS: u8 = 0x61;
    pub(super) const ONE_EARBUD: u8 = 0x6F;
    pub(super) const NOISE_CONTROL_UPDATE: u8 = 0x77;
    pub(super) const NOISE_CONTROL: u8 = 0x78;
    pub(super) const NOISE_CYCLE: u8 = 0x79;
    pub(super) const DETECT_CONVERSATIONS: u8 = 0x7A;
    pub(super) const CONVERSATION_TIMEOUT: u8 = 0x7B;
    /// Ambient sound on or off, Buds and Buds+ (`SET_AMBIENT_MODE`, `galaxyBudsConfig.js:93`).
    pub(super) const SET_AMBIENT_MODE: u8 = 0x80;
    pub(super) const AMBIENT_ON: u8 = 0x81;
    pub(super) const AMBIENT_CUSTOM: u8 = 0x82;
    pub(super) const ANC_LEVEL: u8 = 0x83;
    pub(super) const AMBIENT_LEVEL: u8 = 0x84;
    /// Low latency (`ADJUST_SOUND_SYNC = 133`, `GalaxyBudsClient`). On the 2019 Buds the same id is
    /// the ambient voice focus, so it is never sent to that model.
    pub(super) const LOW_LATENCY: u8 = 0x85;
    pub(super) const MANAGER_INFO: u8 = 0x88;
    pub(super) const SIDETONE: u8 = 0x8B;
    pub(super) const STEREO_BALANCE: u8 = 0x8F;
    pub(super) const TOUCH_LOCK: u8 = 0x90;
    pub(super) const TOUCH: u8 = 0x92;
    pub(super) const OUTSIDE_DOUBLE_TAP: u8 = 0x95;
    /// Noise cancelling on or off, Buds Live (`SET_NOISE_REDUCTION`, `galaxyBudsConfig.js:105`).
    pub(super) const SET_NOISE_REDUCTION: u8 = 0x98;
    pub(super) const NOISE_REDUCTION: u8 = 0x9B;
    /// Both earbuds start to beep (`FIND_MY_EARBUDS_START`, `galaxyBudsConfig.js:108`).
    pub(super) const FIND_START: u8 = 0xA0;
    /// They stop; the earbuds send it too (`FIND_MY_EARBUDS_STOP`, `galaxyBudsConfig.js:109`).
    pub(super) const FIND_STOP: u8 = 0xA1;
    /// The equalizer preset (`EQUALIZER = 134`, GalaxyBudsClient `SppMessageEnums.cs:164`, commit
    /// 9896f5eac3bee0a45e4e29f1fceb265dce0935f7; `galaxy/captures/*_equalizer.txt`).
    ///
    /// Never BudsLink's `EQUALIZER: 0x56`: that is Samsung's RF test-mode command
    /// (GalaxyBudsClient `RFTESTMODE = 86`), and sending it renamed real earbuds and dropped the
    /// link. Sent only to the models [`send_gate::equalizer`](super::send_gate::equalizer) lists.
    pub(super) const EQUALIZER: u8 = 0x86;
    pub(super) const FIRMWARE: u8 = 0x68;
    /// Sound fitted to the ear (`more.rs`), as the others below.
    pub(super) const SOUND_FIT: u8 = 0xDA;
    pub(super) const ADAPTIVE_VOLUME: u8 = 0xD9;
    pub(super) const SIREN: u8 = 0xDE;
    pub(super) const VOICE: u8 = 0x6A;
    pub(super) const CLEAR_CALLS: u8 = 0x48;
    pub(super) const PAUSE_MEDIA: u8 = 0x6C;
    pub(super) const CALLS_IN_EAR: u8 = 0x6E;
    /// Set the own equalizer curve.
    pub(super) const CURVE: u8 = 0x89;
    /// Ask for the equalizer curves, and the reply.
    pub(super) const CURVES: u8 = 0x69;
}

/// Largest stereo balance value (`configureWindow.js:306-315`, range `[0, 32]`).
const STEREO_MAX: u8 = 32;
/// Largest ambient-sound tone value (`configureWindow.js:722-733`, range `[0, 4]`).
const TONE_MAX: u8 = 4;
/// `[1, ClientSamsungDevice, AndroidSdkVersion]`, as the brief gives it (`:692-696`).
const MANAGER_INFO_PAYLOAD: [u8; 3] = [0x01, 0x01, 0x22];

/// Why a message could not be decoded, or a request could not be encoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum MessageError {
    /// The payload is shorter than the message needs.
    #[error("message {id:#04x} too short ({len} bytes)")]
    TooShort {
        /// Message id.
        id: u8,
        /// Payload length received.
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
    /// A request carries an `Unknown(raw)` value, which is never sent.
    #[error("{what} has an unknown value ({raw}) and is not sent")]
    Unknown {
        /// Which value.
        what: &'static str,
        /// The raw value.
        raw: u8,
    },
    /// The model does not have this feature.
    #[error("not available on this model: {what}")]
    NotOnModel {
        /// The missing feature.
        what: &'static str,
    },
    /// The model has the feature but its wire form is not ported yet.
    #[error("not ported yet: {what}")]
    NotPorted {
        /// The feature.
        what: &'static str,
    },
    /// The feature is turned off in this version while a safety fix is checked.
    #[error("{what} changes are turned off in this version while a safety fix is checked")]
    Disabled {
        /// The feature.
        what: &'static str,
    },
    /// The sources do not show a safe way to do this on this model.
    #[error("{what} is not sent to this model: {reason}")]
    Unproven {
        /// The feature.
        what: &'static str,
        /// Why, as a sentence fragment.
        reason: &'static str,
    },
    /// The message carries more than this setting, and the earbuds have not reported the rest of it.
    #[error("{what} is not known yet, so nothing is sent")]
    NotRead {
        /// What was not reported.
        what: &'static str,
    },
    /// The request encodes an id that is not on the list of ids we send (see [`super::guard`]).
    #[error("message {id:#04x} is not one this app sends")]
    NotSent {
        /// The id.
        id: u8,
    },
    /// The firmware version holds a byte that is not printable ASCII.
    #[error("firmware version is not printable ASCII")]
    NotAscii,
    /// The frame could not be encoded.
    #[error(transparent)]
    Frame(#[from] FrameError),
}

/// A value that may be missing, and why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field<T> {
    /// The device reported it.
    Present(T),
    /// The revision carries it, but the payload is too short to hold it.
    Absent,
    /// The firmware's revision does not carry it. Checked before [`Field::Absent`].
    NotInRevision,
    /// This model's status message has no such byte, or the sources disagree on its place.
    NotInLayout,
    /// The device sent a byte outside this field's allowed values; there is no value.
    OutOfRange {
        /// The raw byte (for a packed byte, the offending part).
        raw: u8,
    },
}

impl<T> Field<T> {
    fn map<U>(self, f: impl FnOnce(T) -> U) -> Field<U> {
        match self {
            Field::Present(v) => Field::Present(f(v)),
            Field::Absent => Field::Absent,
            Field::NotInRevision => Field::NotInRevision,
            Field::NotInLayout => Field::NotInLayout,
            Field::OutOfRange { raw } => Field::OutOfRange { raw },
        }
    }

    fn and_then<U>(self, f: impl FnOnce(T) -> Field<U>) -> Field<U> {
        match self {
            Field::Present(v) => f(v),
            Field::Absent => Field::Absent,
            Field::NotInRevision => Field::NotInRevision,
            Field::NotInLayout => Field::NotInLayout,
            Field::OutOfRange { raw } => Field::OutOfRange { raw },
        }
    }
}

/// The extended status of one model (`_parseExtendedStatusUpdate`, `:526-690`). The byte places
/// quoted on the fields are the Buds Pro's; the other layouts have their own places.
///
/// Every field is a [`Field`]: [`Field::NotInRevision`] when the firmware revision does not carry
/// it, [`Field::NotInLayout`] when this model's status has no such byte (or the sources disagree
/// on its place), [`Field::Absent`] when the payload is too short to hold it,
/// [`Field::OutOfRange`] when the byte is outside the field's allowed values or the model's caps
/// (never clamped).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtendedStatus {
    /// Firmware revision, byte 0.
    pub revision: Field<u8>,
    /// Left battery percent, byte 2. 0 means the earbud is not connected (`_processBattery`,
    /// `:251-262`).
    pub left: Field<u8>,
    /// Right battery percent, byte 3.
    pub right: Field<u8>,
    /// Wear state, byte 6: left high nibble, right low nibble.
    pub wear: Field<Wear>,
    /// Case battery percent, byte 7. Above 100 means no reading (`_processBattery`, `:251-262`).
    pub case: Field<u8>,
    /// Equalizer, byte 9.
    pub eq: Field<GalaxyEq>,
    /// Touchpad lock, byte 10 (0 or 1; upstream reads `=== 1`, `:603`).
    pub touch_lock: Field<bool>,
    /// Touch-and-hold, byte 11: left high nibble, right low nibble.
    pub touch: Field<TouchAndHold>,
    /// Noise control, byte 12.
    pub noise_control: Field<NoiseControl>,
    /// Noise cycle, byte 21.
    pub noise_cycle: Field<NoiseCycle>,
    /// Ambient level, byte 23.
    pub ambient_level: Field<u8>,
    /// Noise-cancelling level, byte 24.
    pub anc_level: Field<u8>,
    /// Voice detection, byte 26.
    pub detect_conversations: Field<bool>,
    /// Voice detection timeout, byte 27.
    pub conversation_timeout: Field<ConversationTimeout>,
    /// Stereo balance, byte 29, revision 5 and later.
    pub stereo_balance: Field<u8>,
    /// Double tap outside edge for volume, byte 31, revision 7 and later.
    pub outside_double_tap: Field<bool>,
    /// Noise control with one earbud, byte 32, revision 8 and later.
    pub one_earbud: Field<bool>,
    /// Custom ambient sound, bytes 33 to 35, revision 8 and later.
    pub ambient_custom: Field<AmbientCustom>,
    /// Sidetone, byte 36, revision 9 and later.
    pub sidetone: Field<bool>,
    /// Low latency, byte 8 (10 on the Buds+). Not on the 2019 Buds.
    pub low_latency: Field<bool>,
    /// Which parts are charging. Not on the Pro (no byte).
    pub charging: Field<Charging>,
    /// The on/off settings only Samsung's own apps show (`messages/more.rs`).
    pub switches: Switches,
    /// The bytes sent back unchanged beside a setting of the same message.
    pub kept: Kept,
}

/// A battery and wear push (0x60, `_parseStatusUpdate`, `:507-524`).
///
/// The charging byte (7) is read upstream only on models with `charging_state`. This message has
/// no revision: on a Buds2 (charging from revision 10) and Buds2 Pro (from 11) the caller must
/// check the revision it knows from the last 0x61 before it trusts [`StatusUpdate::charging`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatusUpdate {
    /// Left battery percent, byte 1.
    pub left: u8,
    /// Right battery percent, byte 2.
    pub right: u8,
    /// Wear state, byte 5: [`Field::OutOfRange`] for a byte of the first Buds that is not listed.
    pub wear: Field<Wear>,
    /// Case battery percent, byte 6. `None` on a model whose case reports no battery.
    pub case: Option<u8>,
    /// Which parts are charging, byte 7. `None` on a model without `charging_state`.
    pub charging: Option<Charging>,
}

/// A decoded message from the earbuds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// The full status (0x61).
    ExtendedStatus(ExtendedStatus),
    /// A battery and wear push (0x60).
    Status(StatusUpdate),
    /// The noise control mode changed (0x77).
    NoiseControl(NoiseControl),
    /// Ambient sound on or off (0x81).
    AmbientOn(bool),
    /// The ambient level changed (0x84).
    AmbientLevel(u8),
    /// Noise cancelling on or off (0x9B).
    NoiseReduction(bool),
    /// The touchpad lock changed (0x90).
    TouchLock(bool),
    /// The touch-and-hold options changed (0x92), raw values.
    Touch(TouchAndHold),
    /// The firmware version (0x68), pushed by the earbuds.
    Firmware(String),
    /// The firmware version in the reply to [`Request::AllData`] (0x26). Nothing else of the reply
    /// is kept: it also carries both earbuds' Bluetooth addresses.
    FirmwareRead(String),
    /// The own equalizer curve, from the reply to [`Request::Curves`] (0x69). The presets' curves in it are not kept.
    Curve(GalaxyCurve),
    /// The earbuds stopped beeping (0xA1). `GalaxyBudsClient` ends its search when it gets this
    /// (`SppMessageReceiver.cs:79-80`, 9896f5e).
    FindStopped,
    /// An acknowledgement (0x42): the id of the message the earbuds took, then the value they took
    /// (see [`Request::acknowledged_by`]). Upstream ignores it.
    Ack {
        /// The acknowledged message id.
        id: u8,
        /// What follows it: the value, in the layout of the request. Empty when there is none.
        value: Vec<u8>,
    },
    /// A message we do not decode; only the id and length are kept (rule A9).
    Unknown {
        /// Message id.
        id: u8,
        /// Payload length.
        len: usize,
    },
}

fn byte(payload: &[u8], i: usize) -> Field<u8> {
    payload.get(i).map_or(Field::Absent, |&b| Field::Present(b))
}

/// `NotInRevision` when the known revision is below `min`, else the field itself.
fn since<T>(revision: Field<u8>, min: u8, field: Field<T>) -> Field<T> {
    match revision {
        Field::Present(r) if r < min => Field::NotInRevision,
        Field::Present(_)
        | Field::Absent
        | Field::NotInRevision
        | Field::NotInLayout
        | Field::OutOfRange { .. } => field,
    }
}

fn wear_pair(b: u8) -> Wear {
    Wear {
        left: WearState::from_code(b >> 4),
        right: WearState::from_code(b & 0x0F),
    }
}

fn nibbles(b: u8) -> TouchAndHold {
    TouchAndHold {
        left: b >> 4,
        right: b & 0x0F,
    }
}

/// 0 is off, 1 is on, anything else is no reading (rule A1). Upstream reads `=== 1`.
fn on_off(b: u8) -> Field<bool> {
    match b {
        0 => Field::Present(false),
        1 => Field::Present(true),
        raw => Field::OutOfRange { raw },
    }
}

/// The byte, or no reading if it is above `max`. Never clamped.
fn at_most(b: u8, max: u8) -> Field<u8> {
    if b <= max {
        Field::Present(b)
    } else {
        Field::OutOfRange { raw: b }
    }
}

fn require(frame: &Frame, i: usize) -> Result<u8, MessageError> {
    frame.payload.get(i).copied().ok_or(MessageError::TooShort {
        id: frame.id,
        len: frame.payload.len(),
    })
}

fn flag(frame: &Frame, what: &'static str) -> Result<bool, MessageError> {
    match require(frame, 0)? {
        0 => Ok(false),
        1 => Ok(true),
        raw => Err(MessageError::OutOfRange { what, raw }),
    }
}

fn firmware(frame: &Frame) -> Result<String, MessageError> {
    let text = frame.payload.get(2..14).ok_or(MessageError::TooShort {
        id: frame.id,
        len: frame.payload.len(),
    })?;
    if !text.iter().all(|&b| b.is_ascii_graphic() || b == b' ') {
        return Err(MessageError::NotAscii);
    }
    Ok(text.iter().map(|&b| char::from(b)).collect())
}

fn uses_advanced_touch(caps: &GalaxyCaps) -> bool {
    caps.advanced_touch_lock || caps.advanced_touch_is_pinch
}

/// Decodes one frame from a model's earbuds.
///
/// Unknown ids decode to [`Message::Unknown`]; nothing is guessed. The reply to
/// [`Request::AllData`] (0x26) decodes to [`Message::FirmwareRead`] for a model it is asked of, and to
/// [`Message::Unknown`] for the others.
///
/// # Errors
/// [`MessageError::TooShort`] when a payload cannot hold its message (a 0x61 never fails this way:
/// a field its payload cannot hold is [`Field::Absent`]);
/// [`MessageError::OutOfRange`] for an on/off byte that is neither 0 nor 1, or a legacy wear byte
/// that is not 0, 1, 16 or 17 in a 0x60;
/// [`MessageError::NotPorted`] for a touch-lock push on a model with the advanced touch lock;
/// [`MessageError::NotAscii`] for a firmware version with non-printable bytes.
/// A 0x26 reply too short for its version bytes is [`MessageError::TooShort`], and one whose year,
/// month or release is past its table is [`MessageError::OutOfRange`].
pub fn decode(frame: &Frame, model: &GalaxyModel) -> Result<Message, MessageError> {
    Ok(match frame.id {
        id::EXTENDED_STATUS => {
            Message::ExtendedStatus(layouts::extended_status(&frame.payload, model))
        }
        id::STATUS => Message::Status(layouts::status_update(frame, model)?),
        id::NOISE_CONTROL_UPDATE => {
            Message::NoiseControl(NoiseControl::from_code(require(frame, 0)?))
        }
        id::AMBIENT_ON => Message::AmbientOn(flag(frame, "ambient on/off")?),
        id::AMBIENT_LEVEL => Message::AmbientLevel(within(
            "ambient level",
            require(frame, 0)?,
            model.caps.ambient_volume_max,
        )?),
        id::NOISE_REDUCTION => Message::NoiseReduction(flag(frame, "noise reduction on/off")?),
        id::TOUCH_LOCK => {
            if uses_advanced_touch(&model.caps) {
                return Err(MessageError::NotPorted {
                    what: "advanced touch lock",
                });
            }
            // Upstream reads `Boolean(payload[0])` (`_processTouchLock`, `:483-486`), which
            // folds 2..=255 into true; we refuse them.
            Message::TouchLock(flag(frame, "touch lock")?)
        }
        id::TOUCH => Message::Touch(TouchAndHold {
            left: require(frame, 0)?,
            right: require(frame, 1)?,
        }),
        id::FIRMWARE => Message::Firmware(firmware(frame)?),
        all_data::ALL_DATA => match all_data::build_prefix(model.id) {
            Some(prefix) => Message::FirmwareRead(all_data::version(prefix, &frame.payload)?),
            None => Message::Unknown {
                id: frame.id,
                len: frame.payload.len(),
            },
        },
        id::FIND_STOP => Message::FindStopped,
        id::CURVES if has_curve(model.id) => {
            Message::Curve(GalaxyCurve::from_reply(&frame.payload)?)
        }
        id::ACK => Message::Ack {
            id: require(frame, 0)?,
            value: frame.payload.get(1..).unwrap_or_default().to_vec(),
        },
        other => Message::Unknown {
            id: other,
            len: frame.payload.len(),
        },
    })
}

/// A request to the earbuds. Each carries its typed value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// Ask for the extended status (0x61).
    ExtendedStatus,
    /// Send the manager info the earbuds expect after the first status (0x88).
    ManagerInfo,
    /// Ask for the debug data (0x26), whose reply carries the firmware version. Only for models
    /// whose reply is decoded.
    AllData,
    /// Set the noise control mode: 0x78 on a model with the mode byte, 0x80 (ambient sound on or
    /// off) on the Buds and Buds+, 0x98 (noise cancelling on or off) on the Buds Live.
    SetNoiseControl(NoiseControl),
    /// Set the ambient level (0x84).
    SetAmbientLevel(u8),
    /// Set the noise-cancelling level (0x83).
    SetAncLevel(u8),
    /// Set the equalizer preset (0x86), only on the models it is shown to work on; on any other
    /// it is [`MessageError::Disabled`].
    SetEq(GalaxyEq),
    /// Lock or unlock the touchpad (0x90).
    SetTouchLock(bool),
    /// Set the touch-and-hold options, raw values (0x92).
    SetTouch(TouchAndHold),
    /// Set the touch-and-hold noise cycle (0x79).
    SetNoiseCycle(NoiseCycle),
    /// Voice detection on or off (0x7A).
    SetDetectConversations(bool),
    /// Voice detection timeout (0x7B).
    SetConversationTimeout(ConversationTimeout),
    /// Stereo balance, 0 to 32 (0x8F).
    SetStereoBalance(u8),
    /// Sidetone on or off (0x8B).
    SetSidetone(bool),
    /// Noise control with one earbud on or off (0x6F).
    SetOneEarbud(bool),
    /// Double tap outside edge for volume on or off (0x95).
    SetOutsideDoubleTap(bool),
    /// Custom ambient sound (0x82).
    SetAmbientCustom(AmbientCustom),
    /// Low latency on or off (0x85): the switch the earbuds keep. The phone's "a game is running"
    /// message (0x87) is not sent, see `docs/galaxy-id-audit.md`.
    SetLowLatency(bool),
    /// Find my earbuds: both earbuds start (`true`, 0xA0) or stop (`false`, 0xA1) beeping. A
    /// start is sensitive (rule A4) and only for the models in `messages/find.rs`; a stop goes to
    /// every model.
    Find(bool),
    /// Set the own equalizer curve (0x89), on the models that have one.
    SetCurve(GalaxyCurve),
    /// Ask for the equalizer curves (0x69).
    Curves,
    /// A change with what the earbuds reported beside it, for a message that carries several settings. Built by
    /// [`Request::beside`].
    SetBeside(Change, Beside),
}

/// The equalizer frame: the preset's number.
fn equalizer_payload(model: &GalaxyModel, eq: GalaxyEq) -> Result<(u8, Vec<u8>), MessageError> {
    send_gate::equalizer(model.id)?;
    if eq == GalaxyEq::Custom {
        needs(has_curve(model.id), "own equalizer curve")?;
    }
    Ok((id::EQUALIZER, vec![eq.wire()?]))
}

/// The plain touch lock's frame: one byte.
fn lock_payload(model: &GalaxyModel, locked: bool) -> Result<(u8, Vec<u8>), MessageError> {
    if uses_advanced_touch(&model.caps) {
        return Err(MessageError::NotPorted {
            what: "advanced touch lock",
        });
    }
    Ok((id::TOUCH_LOCK, vec![u8::from(locked)]))
}

/// The touch-and-hold frame: both earbuds' option codes, each through the model's table.
fn touch_payload(
    model: &GalaxyModel,
    disputes: send_gate::Disputes,
    touch: TouchAndHold,
) -> Result<(u8, Vec<u8>), MessageError> {
    disputes.touch()?;
    Ok((
        id::TOUCH,
        vec![
            send_gate::touch_option(model, touch.left)?,
            send_gate::touch_option(model, touch.right)?,
        ],
    ))
}

/// The custom ambient sound frame: on/off, both volumes and the tone.
fn custom_ambient_payload(
    model: &GalaxyModel,
    disputes: send_gate::Disputes,
    custom: AmbientCustom,
) -> Result<(u8, Vec<u8>), MessageError> {
    disputes.custom_ambient()?;
    needs(model.caps.ambient_customize, "custom ambient sound")?;
    let max = model.caps.ambient_customize_volume;
    Ok((
        id::AMBIENT_CUSTOM,
        vec![
            u8::from(custom.enabled),
            within("custom ambient left volume", custom.left, max)?,
            within("custom ambient right volume", custom.right, max)?,
            within("custom ambient tone", custom.tone, TONE_MAX)?,
        ],
    ))
}

/// The low latency frame: one byte, 1 on and 0 off.
fn low_latency_payload(
    model: &GalaxyModel,
    disputes: send_gate::Disputes,
    on: bool,
) -> Result<(u8, Vec<u8>), MessageError> {
    disputes.low_latency()?;
    needs(model.caps.low_latency, "low latency")?;
    Ok((id::LOW_LATENCY, vec![u8::from(on)]))
}

fn needs(has: bool, what: &'static str) -> Result<(), MessageError> {
    if has {
        Ok(())
    } else {
        Err(MessageError::NotOnModel { what })
    }
}

fn within(what: &'static str, raw: u8, max: u8) -> Result<u8, MessageError> {
    if raw <= max {
        Ok(raw)
    } else {
        Err(MessageError::OutOfRange { what, raw })
    }
}

impl Request {
    /// The frame for this request on `model`, after checking it against the model's capabilities.
    ///
    /// # Errors
    /// [`MessageError::NotOnModel`] when the model lacks the feature;
    /// [`MessageError::OutOfRange`] for a level outside the model's range or a noise cycle that
    /// leaves a side with no mode; [`MessageError::Unknown`] for an `Unknown(raw)` value;
    /// [`MessageError::NotPorted`] for a wire form that is not ported yet, and for a setting on a
    /// model where BudsLink, GalaxyBudsClient's data in PairFree and Samsung's own apps disagree
    /// (`send_gate.rs` lists each case);
    /// [`MessageError::Disabled`] for the equalizer on a model it is not shown to work on;
    /// [`MessageError::Unproven`] for a start of find my earbuds on a model the sources only show
    /// the start for that also rings worn earbuds, and on the Buds+, whose sources may not be
    /// independent.
    pub fn frame(&self, model: &GalaxyModel) -> Result<Frame, MessageError> {
        let caps = &model.caps;
        let disputes = send_gate::disputes(model.id);
        let (id, payload) = match self {
            Request::ExtendedStatus => (id::EXTENDED_STATUS, Vec::new()),
            Request::ManagerInfo => (id::MANAGER_INFO, MANAGER_INFO_PAYLOAD.to_vec()),
            Request::AllData => (all_data::ALL_DATA, all_data::request(model.id)?),
            Request::SetNoiseControl(mode) => noise::noise_frame(model, *mode)?,
            Request::SetAmbientLevel(level) => {
                disputes.ambient_level()?;
                needs(caps.ambient_sound_volume, "ambient sound volume")?;
                let level = within("ambient level", *level, caps.ambient_volume_max)?;
                (id::AMBIENT_LEVEL, vec![level])
            }
            Request::SetAncLevel(level) => {
                disputes.anc_level()?;
                needs(caps.noise_reduction_adjustments, "noise cancelling level")?;
                let level = within(
                    "noise cancelling level",
                    *level,
                    caps.noise_reduction_levels,
                )?;
                (id::ANC_LEVEL, vec![level])
            }
            Request::SetEq(eq) => equalizer_payload(model, *eq)?,
            Request::SetTouchLock(lock) => lock_payload(model, *lock)?,
            Request::SetTouch(touch) => touch_payload(model, disputes, *touch)?,
            Request::SetNoiseCycle(cycle) => {
                (id::NOISE_CYCLE, noise::cycle_payload(model, *cycle)?)
            }
            Request::SetDetectConversations(on) => {
                disputes.voice_detect()?;
                needs(caps.detect_conversations, "voice detection")?;
                (id::DETECT_CONVERSATIONS, vec![u8::from(*on)])
            }
            Request::SetConversationTimeout(timeout) => {
                disputes.voice_detect()?;
                needs(caps.detect_conversations, "voice detection")?;
                (id::CONVERSATION_TIMEOUT, vec![timeout.code()?])
            }
            Request::SetStereoBalance(bal) => {
                needs(caps.stereo_pan, "stereo balance")?;
                (
                    id::STEREO_BALANCE,
                    vec![within("stereo balance", *bal, STEREO_MAX)?],
                )
            }
            Request::SetSidetone(on) => {
                disputes.sidetone()?;
                needs(caps.ambient_sidetone, "sidetone")?;
                (id::SIDETONE, vec![u8::from(*on)])
            }
            Request::SetOneEarbud(on) => {
                disputes.one_earbud()?;
                needs(
                    caps.noise_controls_with_one_earbud,
                    "noise control with one earbud",
                )?;
                (id::ONE_EARBUD, vec![u8::from(*on)])
            }
            Request::SetOutsideDoubleTap(on) => {
                disputes.double_tap()?;
                needs(caps.double_tap_volume, "double tap for volume")?;
                (id::OUTSIDE_DOUBLE_TAP, vec![u8::from(*on)])
            }
            Request::SetAmbientCustom(custom) => custom_ambient_payload(model, disputes, *custom)?,
            Request::SetLowLatency(on) => low_latency_payload(model, disputes, *on)?,
            Request::Find(start) => (find::id(model.id, *start)?, Vec::new()),
            Request::SetCurve(curve) => (id::CURVE, more::curve(model, *curve)?),
            Request::Curves => {
                needs(has_curve(model.id), "own equalizer curve")?;
                (id::CURVES, Vec::new())
            }
            Request::SetBeside(change, beside) => more::frame(model, *change, beside)?,
        };
        check_sent(id)?;
        Ok(Frame { id, payload })
    }

    /// Whether an acknowledgement (0x42) of `id` with `value` says the earbuds took this setting.
    ///
    /// It must name this request's id and start with every byte this request sent; some carry
    /// more after them. Observed on a Galaxy Buds Pro for noise control (2026-12-05). For the
    /// other settings the value's place is `GalaxyBudsClient`'s `AcknowledgementDecoder`, commit
    /// da9da2783f865b97c560e78c5153bc0228c72674, which reads none for the stereo balance, so an
    /// acknowledgement does not confirm that one.
    ///
    /// The Buds Live's noise cancelling (0x98) is read from the acknowledgement's value, 1 on and
    /// 0 off (PairFree `SamsungSession.kt:691`, which lists the settings that decoder reads). The
    /// Buds and Buds+ ambient sound (0x80) is not on that list and no other source says what its
    /// acknowledgement holds, so an acknowledgement alone never confirms it: only the push
    /// (0x81) or the next extended status can.
    ///
    /// The equalizer (0x86): a real Galaxy Buds2 and a real Galaxy Buds4 Pro answered each of the
    /// six presets with its number (`galaxy/captures/*_equalizer.txt`), and sent no status of their
    /// own after it, so this acknowledgement is what confirms the write.
    #[must_use]
    pub fn acknowledged_by(&self, model: &GalaxyModel, id: u8, value: &[u8]) -> bool {
        match self {
            Request::SetNoiseControl(_)
            | Request::SetAmbientLevel(_)
            | Request::SetAncLevel(_)
            | Request::SetEq(_)
            | Request::SetTouchLock(_)
            | Request::SetTouch(_)
            | Request::SetNoiseCycle(_)
            | Request::SetDetectConversations(_)
            | Request::SetConversationTimeout(_)
            | Request::SetSidetone(_)
            | Request::SetOneEarbud(_)
            | Request::SetOutsideDoubleTap(_)
            | Request::SetAmbientCustom(_)
            | Request::SetLowLatency(_)
            | Request::SetCurve(_)
            | Request::SetBeside(..) => self.frame(model).is_ok_and(|sent| {
                sent.id == id
                    && sent.id != id::SET_AMBIENT_MODE
                    && !sent.payload.is_empty()
                    && value.starts_with(&sent.payload)
            }),
            Request::ExtendedStatus
            | Request::ManagerInfo
            | Request::AllData
            | Request::Curves
            | Request::SetStereoBalance(_)
            // No source says what an acknowledgement of these holds, or that one comes.
            | Request::Find(_) => false,
        }
    }
}

/// The wire guard on a request's id: only ids on [`guard::SENT_IDS`] may leave [`Request::frame`].
fn check_sent(id: u8) -> Result<(), MessageError> {
    if guard::is_sent(id) {
        Ok(())
    } else {
        Err(MessageError::NotSent { id })
    }
}

mod noise;
mod send_gate;

pub use send_gate::{CYCLE_BASIS, not_tried};

#[cfg(test)]
mod mode_tests;
#[cfg(test)]
mod tests;
