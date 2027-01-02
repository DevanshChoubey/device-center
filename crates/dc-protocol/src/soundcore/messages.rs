// Ported from BudsLink (https://github.com/maniacx/BudsLink), soundcoreSocket.js (_handleFrame :120-131,
// _handleState :133-171, _handleDualDevices :173-181, _emitSettings :234-253, setFlag :255-259,
// setAutoPowerOff :261-266, _emitTouchControls :276-289, setGesture :291-306, setAmbientCycle :308-310,
// _readStateString :349-359), soundcoreConfig.js (Cmd :21-32, CmdDual :34-40, Rsp :42-47, decodeSoundModes :89-99,
// encodeSoundModes :102-113, decodeDualDevices :120-139, ButtonId :145-150, ButtonSide :152-155, TouchActionId
// :158-167), soundcoreDevice.js (updateAmbientCycle :520-530) and deviceConfigs/Liberty-4-NC.js, commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Soundcore messages: the state, the sound modes push, the LDAC reply and the dual connection
//! pages, and the typed requests with their wire forms.
//!
//! No sensitive request exists here: there is no connect, disconnect or forget for a host, no LDAC
//! or dual connection set, and no volume limiter write (owner ruling 1). Those commands
//! (`0b 81` to `0b 84`, `01 ff`, `20 81`, `20 82`) need a confirmation flow first (rule A4).

use thiserror::Error;

use super::eq::{EqBlock, EqChange, EqError, EqLayout, EqSet, Equalizer, HearingBytes, encode_set};
use super::frame::Frame;
use super::guard::{self, Refusal};
use super::models::{Body, Button, Feature, Flag, SoundcoreModel, StateLayout};

mod buttons;
mod modes;
mod values;

pub use buttons::{ActionIds, ButtonFormat, OnByte};
pub use modes::{
    LevelAt, MODE_FIELD_NAMES, ModeField, ModesFormat, SOUND_MODES_LENGTH, SoundModes, WindByte,
};
pub use values::{
    AmbientMode, CycleSet, Gesture, GestureAction, Immersive, NcMode, RefreshRate,
    SoundcoreAutoPowerOff, SoundcoreHost, TransparencyMode, TransportMode, VolumeLimit,
};

/// Commands (`Cmd`, `CmdDual`, `Rsp`; `soundcoreConfig.js:21-47`).
mod cmd {
    pub(super) const STATE: u16 = 0x0101;
    pub(super) const LDAC: u16 = 0x017F;
    pub(super) const DUAL_DEVICES: u16 = 0x0B01;
    pub(super) const SOUND_MODES_CHANGED: u16 = 0x0601;
    pub(super) const SET_SOUND_MODES: u16 = 0x0681;
    pub(super) const SET_AUTO_POWER_OFF: u16 = 0x0186;
    pub(super) const SET_IMMERSIVE: u16 = 0x1281;
    pub(super) const SET_BUTTON_ACTION: u16 = 0x0481;
    pub(super) const SET_AMBIENT_CYCLE: u16 = 0x0682;
    pub(super) const SET_EQUALIZER: u16 = 0x0387;
    pub(super) const SET_EQUALIZER_DRC: u16 = 0x0283;
    pub(super) const SET_EQUALIZER_PLAIN: u16 = 0x0281;
}

/// Why a message could not be decoded, or a request could not be encoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum MessageError {
    /// The body is shorter than the message needs.
    #[error("message {command:#06x} too short ({len} bytes)")]
    TooShort {
        /// The command.
        command: u16,
        /// The body length received.
        len: usize,
    },
    /// A value is outside the range the earbuds accept.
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
    /// The model does not have this setting or this value of it.
    #[error("{what} is not available on this model")]
    NotOnModel {
        /// Which setting.
        what: &'static str,
    },
    /// The equalizer change cannot be built.
    #[error(transparent)]
    Equalizer(#[from] EqError),
    /// The wire guard refused the request on this model.
    #[error(transparent)]
    Refused(#[from] Refusal),
}

/// A text field of the state that cannot be shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum FieldError {
    /// The bytes are not UTF-8 text.
    #[error("the field is not text")]
    NotText,
    /// The field is empty.
    #[error("the field is empty")]
    Empty,
}

/// The decoded `01 01` state of a model with a ported layout. A value the model's layout does not
/// have ([`super::models::StateLayout`]) is `None`, or absent from a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    /// The link bytes, raw: the host earbud, then whether the other one is connected. See
    /// [`State::earbuds`].
    pub earbud_link: Option<(u8, u8)>,
    /// Left battery level, raw (0 to the model's maximum); the one level of headphones.
    pub left: u8,
    /// Right battery level, raw. `None` for headphones.
    pub right: Option<u8>,
    /// Case battery level, raw.
    pub case: Option<u8>,
    /// Left charging byte, raw (`1` is charging); the one byte of headphones. `None` when the state has none.
    pub left_charging: Option<u8>,
    /// Right charging byte, raw. `None` for headphones too.
    pub right_charging: Option<u8>,
    /// Left firmware version, or the one of headphones; [`FieldError::Empty`] when the state has none.
    pub firmware_left: Result<String, FieldError>,
    /// Right firmware version.
    pub firmware_right: Result<String, FieldError>,
    /// The dual connection byte, raw (`1` is on).
    pub dual_enabled: Option<u8>,
    /// Each flag of the model with its raw byte.
    pub flags: Vec<(Flag, u8)>,
    /// The auto power off setting.
    pub auto_power_off: Option<SoundcoreAutoPowerOff>,
    /// The immersive experience, on a model that has it.
    pub immersive: Option<Immersive>,
    /// The volume limiter bytes: enabled, dB, refresh rate (raw).
    pub volume_limit: Option<(u8, u8, u8)>,
    /// Each gesture with its action; empty when the layout has no gestures.
    pub gestures: Vec<(Button, Gesture)>,
    /// The ambient cycle byte, raw.
    pub cycle: Option<u8>,
    /// The sound modes.
    pub sound_modes: Option<SoundModes>,
    /// The equalizer.
    pub equalizer: Option<Equalizer>,
    /// The LDAC byte of a model that reports it in the state, raw (`1` is on).
    pub ldac: Option<u8>,
    /// Whether spatial audio is on, raw (`1` is on), on a model whose equalizer write turns it off.
    pub spatial_audio: Option<u8>,
}

/// What a state says about one earbud being there to report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EarbudPresence {
    /// Its values are its own.
    Present,
    /// The other earbud reports that this one is not connected, so its values are old or empty.
    NotConnected,
    /// The bytes that say it have a value with no known meaning.
    Unknown {
        /// Which byte.
        what: &'static str,
        /// The raw value.
        raw: u8,
    },
}

impl State {
    /// Whether the left and the right earbud are there. The host sends the state, so it is; the
    /// other one is only when the flag says so (`OpenSCQ30` `common/structures/tws_status.rs:12-58`,
    /// b9d2bab: host 0 is left and 1 is right, flag 0 is not connected and 1 is connected). A model
    /// whose row does not read the link bytes is taken to have both.
    #[must_use]
    pub fn earbuds(&self) -> (EarbudPresence, EarbudPresence) {
        use EarbudPresence::{NotConnected, Present, Unknown};
        let Some((host, connected)) = self.earbud_link else {
            return (Present, Present);
        };
        let other = match connected {
            1 => return (Present, Present),
            0 => NotConnected,
            raw => Unknown {
                what: "earbud connection",
                raw,
            },
        };
        match host {
            0 => (Present, other),
            1 => (other, Present),
            raw => {
                let unknown = Unknown {
                    what: "host earbud",
                    raw,
                };
                (unknown, unknown)
            }
        }
    }
}

/// A decoded message from the earbuds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// The state (`01 01`).
    State(Box<State>),
    /// A state body this model's layout does not cover: another length (call 4), or another
    /// arrangement ([`super::models::StateLayout::marker`]).
    StateLayoutNotPorted {
        /// The body length.
        len: usize,
    },
    /// A state whose serial number starts with another code than the model's ([`SoundcoreModel::names_another`]).
    /// It has no data: the serial number is not kept.
    StateOfAnotherModel,
    /// The LDAC reply (`01 7f`): the first byte, `1` is on.
    Ldac(u8),
    /// The sound modes push (`06 01`).
    SoundModes(SoundModes),
    /// One page of the dual connection hosts (`0b 01`).
    HostsPage {
        /// How many pages.
        total: u8,
        /// This page, from 1.
        index: u8,
        /// The hosts on the page.
        hosts: Vec<SoundcoreHost>,
    },
    /// A command this port does not read.
    Unknown {
        /// The command.
        command: u16,
        /// The body length.
        len: usize,
    },
}

fn byte_at(body: &[u8], offset: usize, command: u16) -> Result<u8, MessageError> {
    body.get(offset).copied().ok_or(MessageError::TooShort {
        command,
        len: body.len(),
    })
}

/// The text at this offset and length; a field the layout does not have is empty.
fn text_field(body: &[u8], field: Option<(usize, usize)>) -> Result<String, FieldError> {
    let (offset, len) = field.ok_or(FieldError::Empty)?;
    let end = offset.saturating_add(len);
    let bytes = body.get(offset..end).ok_or(FieldError::Empty)?;
    let text = std::str::from_utf8(bytes).map_err(|_| FieldError::NotText)?;
    let text = text.trim_end_matches('\0').trim();
    if text.is_empty() {
        Err(FieldError::Empty)
    } else {
        Ok(text.to_owned())
    }
}

fn auto_power_off(model: &SoundcoreModel, enabled: u8, index: u8) -> SoundcoreAutoPowerOff {
    match enabled {
        0 => SoundcoreAutoPowerOff::Off,
        1 => model.auto_power_off_minutes.get(usize::from(index)).map_or(
            SoundcoreAutoPowerOff::Unknown { enabled, index },
            |minutes| SoundcoreAutoPowerOff::Minutes(*minutes),
        ),
        _ => SoundcoreAutoPowerOff::Unknown { enabled, index },
    }
}

/// The gestures of the model's button order, or none when its layout has no gestures. A link flag with
/// no known meaning picks the actions for both earbuds: the caller knows the flag ([`State::earbud_link`]).
fn decode_gestures(
    body: &[u8],
    model: &SoundcoreModel,
    alone: bool,
) -> Result<Vec<(Button, Gesture)>, MessageError> {
    let Some((start, format)) = model.layout.buttons else {
        return Ok(Vec::new());
    };
    model
        .button_order
        .iter()
        .enumerate()
        .map(|(i, button)| {
            let (at, len) = format.at(i);
            let from = start.saturating_add(at);
            body.get(from..from.saturating_add(len))
                .and_then(|bytes| format.decode(bytes, alone))
                .map(|gesture| (*button, gesture))
                .ok_or(MessageError::TooShort {
                    command: cmd::STATE,
                    len: body.len(),
                })
        })
        .collect()
}

/// The immersive experience of a state, on a model that has it: none where the state is shorter than the model's, and
/// `too_short` where it has that length and no such byte.
fn decode_immersive(
    body: &[u8],
    l: &StateLayout,
    too_short: MessageError,
) -> Result<Option<Immersive>, MessageError> {
    let Some(offset) = l.immersive.filter(|_| body.len() >= l.body_len) else {
        return Ok(None);
    };
    let byte = body.get(offset).ok_or(too_short)?;
    Ok(Some(Immersive::of_state(*byte)))
}

fn decode_state(body: &[u8], model: &SoundcoreModel) -> Result<State, MessageError> {
    let l = &model.layout;
    let second = |offset: usize| (model.body == Body::Earbuds).then(|| offset.saturating_add(1));
    let at = |offset: usize| byte_at(body, offset, cmd::STATE);
    let opt = |offset: Option<usize>| offset.map(at).transpose();
    let too_short = MessageError::TooShort {
        command: cmd::STATE,
        len: body.len(),
    };
    let flags = l
        .flags
        .iter()
        // An older, shorter state may end before later optional flags.
        .filter(|slot| body.len() >= l.body_len || slot.offset < body.len())
        .map(|slot| Ok((slot.flag, at(slot.offset)?)))
        .collect::<Result<Vec<_>, MessageError>>()?;
    let sound_modes = l
        .sound_modes
        .map(|(offset, format)| {
            body.get(offset..)
                .and_then(|block| SoundModes::decode(block, format))
                .ok_or(too_short)
        })
        .transpose()?;
    let equalizer = l
        .equalizer
        .map(|(offset, layout)| {
            body.get(offset..)
                .and_then(|bytes| layout.decode(bytes))
                .ok_or(too_short)
        })
        .transpose()?;
    let auto_power_off = l
        .auto_power_off
        // a shorter state of older firmware (`StateLayout::other_lens`) ends before it
        .filter(|_| body.len() >= l.body_len)
        .map(|offset| {
            Ok::<_, MessageError>(auto_power_off(
                model,
                at(offset)?,
                at(offset.saturating_add(1))?,
            ))
        })
        .transpose()?;
    let immersive = decode_immersive(body, l, too_short)?;
    let volume_limit = l
        .limit_volume
        .map(|offset| {
            Ok::<_, MessageError>((
                at(offset)?,
                at(offset.saturating_add(1))?,
                at(offset.saturating_add(2))?,
            ))
        })
        .transpose()?;
    let earbud_link = l
        .earbud_link
        .map(|offset| Ok::<_, MessageError>((at(offset)?, at(offset.saturating_add(1))?)))
        .transpose()?;
    let gestures = decode_gestures(body, model, matches!(earbud_link, Some((_, 0))))?;
    Ok(State {
        earbud_link,
        left: at(l.battery)?,
        right: opt(second(l.battery))?,
        case: opt(l
            .case_battery
            .filter(|&offset| body.len() >= l.body_len || offset < body.len()))?,
        left_charging: opt(l.charging)?,
        right_charging: opt(l.charging.and_then(second))?,
        firmware_left: text_field(body, l.firmware_left),
        firmware_right: text_field(body, l.firmware_right),
        dual_enabled: opt(l.dual_enabled)?,
        flags,
        auto_power_off,
        immersive,
        volume_limit,
        gestures,
        cycle: opt(l.ambient_cycle)?,
        sound_modes,
        equalizer,
        ldac: opt(l.ldac)?,
        spatial_audio: opt(l.spatial_audio)?,
    })
}

/// Reads one dual connection page (`decodeDualDevices`); an entry shorter than 8 bytes, or one that
/// runs past the body, ends the page, as upstream's loop does. The address is not kept.
fn decode_hosts(body: &[u8]) -> Result<Message, MessageError> {
    let too_short = MessageError::TooShort {
        command: cmd::DUAL_DEVICES,
        len: body.len(),
    };
    let total = *body.first().ok_or(too_short)?;
    let index = *body.get(1).ok_or(too_short)?;
    let mut hosts = Vec::new();
    let mut pos = 2usize;
    while let Some(&length) = body.get(pos) {
        let length = usize::from(length);
        let end = pos.saturating_add(length);
        if length < 8 || end > body.len() {
            break;
        }
        let connected = body.get(pos.saturating_add(1)).copied() == Some(1);
        let name_bytes = body.get(pos.saturating_add(8)..end).unwrap_or_default();
        let name_bytes = name_bytes.split(|b| *b == 0).next().unwrap_or_default();
        hosts.push(SoundcoreHost {
            name: String::from_utf8_lossy(name_bytes).into_owned(),
            connected,
        });
        pos = end;
    }
    Ok(Message::HostsPage {
        total,
        index,
        hosts,
    })
}

/// Decodes a frame from the earbuds.
///
/// # Errors
/// [`MessageError::TooShort`] when a body is shorter than its message needs.
pub fn decode(frame: &Frame, model: &SoundcoreModel) -> Result<Message, MessageError> {
    let body = frame.body.as_slice();
    match frame.command {
        cmd::STATE if model.layout.covers(body) && model.names_another(body) => {
            Ok(Message::StateOfAnotherModel)
        }
        cmd::STATE if model.layout.covers(body) => {
            Ok(Message::State(Box::new(decode_state(body, model)?)))
        }
        cmd::STATE => Ok(Message::StateLayoutNotPorted { len: body.len() }),
        cmd::LDAC => body
            .first()
            .map(|b| Message::Ldac(*b))
            .ok_or(MessageError::TooShort {
                command: cmd::LDAC,
                len: 0,
            }),
        cmd::DUAL_DEVICES => decode_hosts(body),
        // only a model whose sound modes are read has a format for the push
        command => match model.layout.sound_modes {
            Some((_, format)) if command == cmd::SOUND_MODES_CHANGED => {
                SoundModes::decode(body, format)
                    .map(Message::SoundModes)
                    .ok_or(MessageError::TooShort {
                        command,
                        len: body.len(),
                    })
            }
            Some(_) | None => Ok(Message::Unknown {
                command,
                len: body.len(),
            }),
        },
    }
}

/// A request to the earbuds. Every variant is safe to send; none needs a confirmation (rule A4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// Ask for the state (`01 01`).
    GetState,
    /// Ask for the LDAC setting (`01 7f`).
    GetLdac,
    /// Ask for the dual connection hosts (`0b 01`).
    GetHosts,
    /// Set the sound modes (`06 81`).
    SetSoundModes(SoundModes),
    /// Set a flag (the model's command).
    SetFlag(Flag, bool),
    /// Set the auto power off (`01 86`).
    SetAutoPowerOff(SoundcoreAutoPowerOff),
    /// Set the immersive experience (`12 81`).
    SetImmersive(Immersive),
    /// Set a gesture (`04 81`). `current_raw` is the byte as reported, whose high nibble is kept.
    SetGesture {
        /// Which gesture.
        button: Button,
        /// The new action.
        action: GestureAction,
        /// The gesture byte as reported.
        current_raw: u8,
    },
    /// Set the ambient cycle used while both earbuds are worn (`06 82`). `current_raw` is the byte
    /// as reported: its high nibble is the cycle for one earbud alone, and is kept.
    SetCycle {
        /// The modes to cycle through.
        set: CycleSet,
        /// The cycle byte as reported.
        current_raw: u8,
    },
    /// Set the equalizer (`03 87`), from a block built by [`super::eq::apply`].
    SetEqualizer(Box<EqBlock>),
    /// Set the equalizer of a model whose state is not carried back (`02 83`, or `02 81` on the Life Q30: [`EqSet`]).
    SetEqualizerDrc(EqChange),
    /// Set the equalizer of a model whose write carries the hearing test back (`03 87`, in other arrangements than the block's).
    SetEqualizerWithHearing {
        /// The change.
        change: EqChange,
        /// The `HearID` bytes as reported, which go back.
        hearing: HearingBytes,
    },
}

fn frame(command: u16, body: Vec<u8>) -> Frame {
    Frame { command, body }
}

impl Request {
    /// The frame to send.
    ///
    /// # Errors
    /// [`MessageError::Unknown`] for an unknown value, [`MessageError::OutOfRange`] for a manual
    /// level outside the model's range or a cycle with fewer than two modes (call 7),
    /// [`MessageError::NotOnModel`] for a flag or duration the model lacks,
    /// [`MessageError::Refused`] when the wire guard turns the request off or does not list it for
    /// this model.
    pub fn frame(&self, model: &SoundcoreModel) -> Result<Frame, MessageError> {
        guard::check_request(self, model)?;
        let frame = self.build(model)?;
        guard::check_model(model, frame.command)?;
        guard::check(frame.command)?;
        Ok(frame)
    }

    /// The frame, before the guard has checked the model and the command.
    pub(super) fn build(&self, model: &SoundcoreModel) -> Result<Frame, MessageError> {
        match self {
            Request::GetState => Ok(frame(cmd::STATE, Vec::new())),
            Request::GetLdac => Ok(frame(cmd::LDAC, Vec::new())),
            Request::GetHosts => Ok(frame(cmd::DUAL_DEVICES, Vec::new())),
            Request::SetSoundModes(set) => Ok(frame(cmd::SET_SOUND_MODES, set.encode()?)),
            Request::SetFlag(flag, on) => {
                let slot = model
                    .layout
                    .flags
                    .iter()
                    .find(|slot| slot.flag == *flag)
                    .ok_or_else(|| match model.unported(Feature::Flag(*flag)) {
                        Some(reason) => MessageError::Refused(Refusal::Disabled { reason }),
                        None => MessageError::NotOnModel { what: "setting" },
                    })?;
                Ok(frame(u16::from_be_bytes(slot.command), vec![u8::from(*on)]))
            }
            Request::SetAutoPowerOff(setting) => {
                let body = auto_power_off_body(*setting, model)?;
                Ok(frame(cmd::SET_AUTO_POWER_OFF, body))
            }
            Request::SetImmersive(value) => immersive_frame(*value, model),
            Request::SetGesture {
                button,
                action,
                current_raw,
            } => {
                let id = action.wire(model)?;
                Ok(frame(
                    cmd::SET_BUTTON_ACTION,
                    vec![
                        button.side.wire(),
                        button.press.wire(),
                        (current_raw & 0xF0) | id,
                    ],
                ))
            }
            Request::SetCycle { set, current_raw } => {
                if set.count() < 2 {
                    return Err(MessageError::OutOfRange {
                        what: "ambient cycle (needs two modes)",
                        raw: set.mask(),
                    });
                }
                let body = vec![(current_raw & 0xF0) | set.mask()];
                Ok(frame(cmd::SET_AMBIENT_CYCLE, body))
            }
            // two arrangements share this command, so the row decides which one a model takes
            Request::SetEqualizer(block) => match model.layout.equalizer {
                Some((_, EqLayout::Block)) => Ok(frame(cmd::SET_EQUALIZER, encode_set(block))),
                Some((_, EqLayout::Shown(_) | EqLayout::ShownWithHearing(..))) | None => {
                    Err(MessageError::NotOnModel { what: "equalizer" })
                }
            },
            Request::SetEqualizerWithHearing { change, hearing } => match model.layout.equalizer {
                Some((_, EqLayout::ShownWithHearing(_, write))) if hearing.is_for(write) => {
                    Ok(frame(cmd::SET_EQUALIZER, hearing.set_body(*change)?))
                }
                Some(_) | None => Err(MessageError::NotOnModel { what: "equalizer" }),
            },
            Request::SetEqualizerDrc(change) => {
                let Some((_, EqLayout::Shown(format))) = model.layout.equalizer else {
                    return Err(MessageError::NotOnModel { what: "equalizer" });
                };
                let id = match format.set {
                    EqSet::Compressed | EqSet::CompressedTwice => cmd::SET_EQUALIZER_DRC,
                    EqSet::Plain => cmd::SET_EQUALIZER_PLAIN,
                };
                Ok(frame(id, format.set_body(*change)?))
            }
        }
    }
}

/// `12 81` with the value, for a model that has the immersive experience.
fn immersive_frame(value: Immersive, model: &SoundcoreModel) -> Result<Frame, MessageError> {
    const WHAT: &str = "immersive experience";
    if model.layout.immersive.is_none() {
        return Err(MessageError::NotOnModel { what: WHAT });
    }
    let byte = value.wire().ok_or(MessageError::Unknown {
        what: WHAT,
        raw: match value {
            Immersive::Unknown(raw) => raw,
            Immersive::Off | Immersive::Game | Immersive::Movie => 0,
        },
    })?;
    Ok(frame(cmd::SET_IMMERSIVE, vec![byte]))
}

/// The body of an auto power off request: on or off, then the index of the time in the model's
/// list.
fn auto_power_off_body(
    setting: SoundcoreAutoPowerOff,
    model: &SoundcoreModel,
) -> Result<Vec<u8>, MessageError> {
    match setting {
        SoundcoreAutoPowerOff::Off => Ok(vec![0, model.power_off_index_of_off()]),
        SoundcoreAutoPowerOff::Minutes(minutes) => {
            let index = model
                .auto_power_off_minutes
                .iter()
                .position(|m| *m == minutes)
                .and_then(|i| u8::try_from(i).ok())
                .ok_or(MessageError::NotOnModel {
                    what: "this auto power off time",
                })?;
            Ok(vec![1, index])
        }
        SoundcoreAutoPowerOff::Unknown { enabled, .. } => Err(MessageError::Unknown {
            what: "auto power off",
            raw: enabled,
        }),
    }
}

#[cfg(test)]
mod tests;
