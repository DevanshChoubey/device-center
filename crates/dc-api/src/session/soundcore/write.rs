// Ported from BudsLink (https://github.com/maniacx/BudsLink), soundcoreSocket.js (the setters setFlag :255-259, setAutoPowerOff :261-266, setGesture :291-306, setAmbientCycle :308-310; the state that confirms them, _handleState :133-171), soundcoreConfig.js (encodeSoundModes :102-113, encodeEqualizer :334-365, equalizerForMode :372-404), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Writes in the Soundcore session: refuse, mark pending, send once, confirm by asking again.
//!
//! The earbuds acknowledge a setter with nothing we can read, so a write sends its SET once,
//! waits one TX gap (250 ms), sends `01 01` (owner ruling 2) and counts as applied only when
//! the device's report shows the requested value. A report that still has the old value is not
//! the last word: `01 01` is sent again after each of `READ_AGAIN`, within one reply wait. A sound modes push (`06 01`) settles the
//! sound-mode readings the same way. A report of a third value, the old value in the last report, or
//! no report within the reply wait, ends it as `NotConfirmed`. The SET is never re-sent. There is one write at a
//! time, and none starts while a state request is unanswered: its reply might predate the SET
//! and could not be told from the confirmation.
//!
//! A write waits out the TX gap and takes in every frame that is waiting before it is built, so
//! it is built on the newest readings and no frame older than the SET can count as its
//! confirmation; it is marked pending and its SET goes out with no await in between. A state
//! that arrives while replies are owed to earlier state requests is the reply to one of them,
//! oldest first, so the write is decided only by the state that pays off its own read-back
//! request (`owed_states`, `paid_upto`) or by a sound-modes push that settles it (brief
//! amendment 3a). A state that pays off nothing updates the readings and decides nothing; owed
//! replies never hold or refuse the write. While a ghost is live (an entry the hand-over forgot
//! early, until the time it would have been forgotten) no state confirms the write either: its
//! reply cannot be told from the reply to the write's own read-back (brief amendment 3b). A
//! write a ghost quarantined leaves a short ghost until its window end plus one reply wait, and
//! a write sent inside it is quarantined too (ruling 3b-d; residual accepted: its own reply
//! later than that, behind a late ghost reply, needs two late replies in a row, and a run of
//! back-to-back writes whose replies are each slower than one write slot after a single late
//! ghost reply is the accepted "one slot late" run). If its window
//! closes first it ends
//! `NotConfirmed`.
//! A reply owed for more than 30 s after its wait is forgotten, and the entry behind a paid one
//! takes the earlier forget time of the two (brief amendment 3).
//!
//! Every refusal happens before a byte is sent, on the readings the device last reported on this
//! link. The volume limiter, LDAC and the host list have no setting (owner ruling 1).

use std::time::Duration;
use tokio::time::Instant;

use dc_core::{Freshness, Reading, Timestamp, WriteState};
use dc_protocol::soundcore::eq::{
    EqBlock, EqChange, EqError, EqLayout, EqState, HearingBytes, apply,
};
use dc_protocol::soundcore::guard::{Refusal, mode_field_off, mode_only, read_only};
use dc_protocol::soundcore::messages::{
    AmbientMode, CycleSet, Gesture, GestureAction, Immersive, MessageError, ModeField, NcMode,
    OnByte, Request, SoundModes, SoundcoreAutoPowerOff, State, TransparencyMode, TransportMode,
};
use dc_protocol::soundcore::models::{Button, Feature, Flag, SoundcoreModel};
use tokio::sync::oneshot;
use tracing::debug;

use super::mode_gap::option_off;
use super::values::{ANOTHER_MODEL, NO_PROMPT, PROMPT_FIRMWARE_UNKNOWN, apply_state};
use super::{Session, Stop};
use crate::session::reading::{fail, reopen, waiting_since};
use crate::soundcore::{SoundcoreReadings, SoundcoreSetting};
use crate::{ApiError, Setting, WriteOutcome};

/// The feature named when a Soundcore session is asked for a Sony or Galaxy setting.
const FEATURE_OTHER: &str = "settings of another brand";

/// Why a setting of a state this app cannot read is not changed. Its reading says the length too.
const LAYOUT_NOT_PORTED: &str =
    "this firmware's status layout is not supported yet, so a change could not be confirmed";

/// Why a touch control is not changed while it shows the action for one earbud alone: a write changes
/// the action for both, so it would not show up.
const ONE_EARBUD_ALONE: &str = "these are the actions for one earbud alone: take both earbuds out of the case to change a \
     touch control";

/// The same for the equalizer of a model whose write carries `HearID`: the recording has both earbuds connected, and `OpenSCQ30` offers no
/// change without them.
const EQUALIZER_ONE_EARBUD: &str =
    "take both earbuds out of the case to change the equalizer of this model";

/// A change of the equalizer while `HearID` is on: no source shows what the device plays then.
pub(super) const HEAR_ID_ON: &str =
    "HearID is on, and this app does not change the equalizer while it is";

/// The earbuds turn spatial audio off when the equalizer changes (`OpenSCQ30` `d1202/modules/equalizer/state_modifier.rs:113-117`, and seen on a real
/// R60i NC), and this app has no reading for it, so the change would do more than it says.
const SPATIAL_AUDIO_ON: &str = "spatial audio is on, and a change of the equalizer would turn it off: turn it off in the Soundcore app first";

/// Why the equalizer is not changed when the `HearID` bytes are not those of a device without a test.
pub(super) const HEARING_TEST: &str = "this device reports HearID data, and it is not known how to send that back, so this app does not change its \
                            equalizer: that could damage a hearing profile";

/// Why no equalizer write that carries `HearID` is built on `state`, whatever those bytes are.
pub(super) fn hearing_off(state: &State) -> Option<&'static str> {
    match (state.earbud_link, state.spatial_audio) {
        (Some((_, connected)), _) if connected != 1 => Some(EQUALIZER_ONE_EARBUD),
        (_, Some(on)) if on != 0 => Some(SPATIAL_AUDIO_ON),
        _ => None,
    }
}

/// Why the equalizer is not changed when its block has no channel to carry the change on.
pub(super) const NO_CHANNEL: &str = "these earbuds report no equalizer channel to carry the change";

/// Why a touch control is not turned on or off on a model with a byte for that: the command for the byte is
/// one this app never sends.
const SWITCHED_OFF_APART: &str =
    "this app cannot turn a touch control of this model on or off, only change what it does";

/// Feature names in [`ApiError::StateUnknown`] (lower case, they sit inside a sentence).
const SOUND_MODES: &str = "noise control";
const EQUALIZER: &str = "equalizer";
const GESTURE: &str = "touch control";
const CYCLE: &str = "noise control cycle";
const FLAG: &str = "setting";
const AUTO_POWER_OFF: &str = "auto power off";
const IMMERSIVE: &str = "immersive experience";

/// What the device must report to confirm the write in flight.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Want {
    Ambient(AmbientMode),
    NcMode(NcMode),
    ManualLevel(u8),
    Transparency(TransparencyMode),
    Transport(TransportMode),
    WindNoise(bool),
    EnvironmentDetection(bool),
    Equalizer(EqState),
    Gesture(Button, Gesture),
    Cycle(CycleSet),
    Flag(Flag, bool),
    AutoPowerOff(SoundcoreAutoPowerOff),
    Immersive(Immersive),
}

/// How long after a state that still has the old value the state is asked for again, each time. A `soundcore R50i VI`
/// (firmware 18.46) acknowledges `02 83` at once and may still report the old equalizer 250 ms after the change.
const READ_AGAIN: [Duration; 3] = [
    Duration::from_millis(500),
    Duration::from_secs(1),
    Duration::from_secs(2),
];

/// The write in flight.
#[derive(Debug)]
pub(super) struct PendingWrite {
    want: Want,
    /// What the setting was when the write was sent.
    before: Option<Want>,
    /// Whether the state is asked for again when the read-back in flight still has [`Self::before`].
    again: bool,
    /// The id of its last read-back request: only the state that pays it off decides the write.
    own: u64,
    reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
}

/// The bytes a write is built on that the readings do not keep.
#[derive(Debug, Clone, Copy)]
pub(super) struct Carry<'a> {
    /// The sound modes as the state or the last push reported them.
    pub(super) sound_modes: Option<&'a SoundModes>,
    /// The equalizer block as the state reported it.
    pub(super) equalizer: Option<&'a EqBlock>,
    /// The `HearID` bytes as the state reported them, and why no write is built on that state, on a model whose write needs them.
    pub(super) hearing: Option<(HearingBytes, Option<&'static str>)>,
    /// The noise control cycle byte as the state reported it.
    pub(super) cycle: Option<u8>,
}

/// Checks `setting` against the model and the readings and builds its request and the value the
/// device must report. Nothing is sent and nothing is changed.
///
/// # Errors
/// - [`ApiError::FeatureNotOnModel`] when the model lacks the feature.
/// - [`ApiError::InvalidValue`] for a value outside the model's range, a cycle of fewer than two
///   modes, or a value we cannot name.
/// - [`ApiError::NotSupported`] when the model is read only, when this app cannot read the setting on the model or the state of its firmware,
///   or when the earbuds report no equalizer channel.
/// - [`ApiError::StateUnknown`] when a reading the write is built on is stale or has no value.
/// - [`ApiError::WritePending`] when a write to a reading it is built on waits for the device.
pub(super) fn request_for(
    setting: SoundcoreSetting,
    readings: &SoundcoreReadings,
    carry: Carry<'_>,
    model: &SoundcoreModel,
) -> Result<(Request, Want), ApiError> {
    if let Some(reason) = read_only(model) {
        return Err(ApiError::NotSupported { reason });
    }
    // such a model answers every other setting alike, whether it has it or not: its row does not say what this app leaves out
    if !matches!(setting, SoundcoreSetting::Ambient(_))
        && let Some(reason) = mode_only(model)
    {
        return Err(ApiError::NotSupported { reason });
    }
    if let Some(reason) = mode_field(setting).and_then(|field| mode_field_off(model, field)) {
        return Err(ApiError::NotSupported { reason });
    }
    if let SoundcoreSetting::NcMode(mode) = setting
        && let Some(off) = dc_protocol::soundcore::guard::OFF_NC_MODES
            .iter()
            .find(|off| off.model == model.id && off.mode == mode)
    {
        return Err(ApiError::NotSupported { reason: off.reason });
    }
    let sound = |change: &dyn Fn(&mut SoundModes)| modes(readings, carry, model, change);
    let (request, want) = match setting {
        SoundcoreSetting::Ambient(v) => (sound(&|m| m.ambient = v)?, Want::Ambient(v)),
        SoundcoreSetting::NcMode(v) => (sound(&|m| m.nc_mode = Some(v))?, Want::NcMode(v)),
        SoundcoreSetting::ManualLevel(v) => {
            level_offered(v, model)?;
            (sound(&|m| m.manual_level = Some(v))?, Want::ManualLevel(v))
        }
        SoundcoreSetting::Transparency(v) => {
            (sound(&|m| m.transparency = Some(v))?, Want::Transparency(v))
        }
        SoundcoreSetting::Transport(v) => (sound(&|m| m.transport = Some(v))?, Want::Transport(v)),
        SoundcoreSetting::WindNoise(v) => (sound(&|m| m.wind_noise = Some(v))?, Want::WindNoise(v)),
        SoundcoreSetting::EnvironmentDetection(v) => (
            sound(&|m| m.environment_detection = Some(v))?,
            Want::EnvironmentDetection(v),
        ),
        SoundcoreSetting::EqPreset(preset) => {
            equalizer(readings, carry, model, EqChange::Preset(preset))?
        }
        SoundcoreSetting::EqCustom(bands) => {
            equalizer(readings, carry, model, EqChange::Custom(bands))?
        }
        SoundcoreSetting::Gesture { button, action } => gesture(readings, model, button, action)?,
        SoundcoreSetting::NoiseCycle(set) => {
            on_model(model.layout.ambient_cycle, CYCLE, model)?;
            usable(&readings.cycle, CYCLE)?;
            let current_raw = carry
                .cycle
                .ok_or(ApiError::StateUnknown { feature: CYCLE })?;
            (Request::SetCycle { set, current_raw }, Want::Cycle(set))
        }
        SoundcoreSetting::Flag(flag, on) => {
            usable(flag_reading(readings, model, flag)?, FLAG)?;
            (Request::SetFlag(flag, on), Want::Flag(flag, on))
        }
        SoundcoreSetting::AutoPowerOff(v) => {
            on_model(model.layout.auto_power_off, AUTO_POWER_OFF, model)?;
            usable(&readings.auto_power_off, AUTO_POWER_OFF)?;
            (Request::SetAutoPowerOff(v), Want::AutoPowerOff(v))
        }
        SoundcoreSetting::Immersive(v) => {
            on_model(model.layout.immersive, IMMERSIVE, model)?;
            let now = usable(&readings.immersive, IMMERSIVE)?;
            // A value the app does not have is not written over.
            if matches!(now.shown(), Immersive::Unknown(_)) {
                return Err(ApiError::Refused {
                    reason: "the immersive experience says something device-center does not set, so it is not changed",
                });
            }
            (Request::SetImmersive(v), Want::Immersive(v))
        }
    };
    // The model's table and ranges are the protocol's to judge; the frame is not kept.
    request
        .frame(model)
        .map_err(|error| refusal(&error, model.name))?;
    Ok((request, want))
}

/// Refuses a setting that the model's state has no place for, as its reading says.
fn on_model(
    offset: Option<usize>,
    feature: &'static str,
    model: &SoundcoreModel,
) -> Result<(), ApiError> {
    offset.map(drop).ok_or(ApiError::FeatureNotOnModel {
        feature,
        model: model.name,
    })
}

/// The reading of an on/off setting. Without one the model lacks it, or its row says why this app does not read it. A setting
/// that is not shown for its firmware is refused with the reason that its reading gives.
fn flag_reading<'a>(
    r: &'a SoundcoreReadings,
    model: &SoundcoreModel,
    flag: Flag,
) -> Result<&'a Reading<WriteState<bool>>, ApiError> {
    let Some(slot) = r.flags.iter().find(|f| f.flag == flag) else {
        return Err(match model.unported(Feature::Flag(flag)) {
            Some(reason) => ApiError::NotSupported { reason },
            None => ApiError::FeatureNotOnModel {
                feature: FLAG,
                model: model.name,
            },
        });
    };
    if let Reading::Unsupported { reason: shown } = &slot.reading
        && let Some(reason) = [PROMPT_FIRMWARE_UNKNOWN, NO_PROMPT]
            .into_iter()
            .chain(model.flag_firmware(flag).map(|needs| needs.outside))
            .find(|known| known == shown)
    {
        return Err(ApiError::NotSupported { reason });
    }
    Ok(&slot.reading)
}

/// The part of noise control a setting changes, if it is one. The guard checks the bytes of the request too, but a value the device already has
/// changes none.
fn mode_field(setting: SoundcoreSetting) -> Option<ModeField> {
    match setting {
        SoundcoreSetting::Ambient(_) => Some(ModeField::Ambient),
        SoundcoreSetting::NcMode(_) => Some(ModeField::NcMode),
        SoundcoreSetting::ManualLevel(_) => Some(ModeField::ManualLevel),
        SoundcoreSetting::Transparency(_) => Some(ModeField::Transparency),
        SoundcoreSetting::Transport(_) => Some(ModeField::Transport),
        SoundcoreSetting::WindNoise(_) => Some(ModeField::WindNoise),
        SoundcoreSetting::EnvironmentDetection(_) => Some(ModeField::EnvironmentDetection),
        SoundcoreSetting::EqPreset(_)
        | SoundcoreSetting::EqCustom(_)
        | SoundcoreSetting::Gesture { .. }
        | SoundcoreSetting::NoiseCycle(_)
        | SoundcoreSetting::Flag(..)
        | SoundcoreSetting::AutoPowerOff(_)
        | SoundcoreSetting::Immersive(_) => None,
    }
}

/// A sound modes request: the block the device last reported with `change` applied. Every field the
/// model's format has must be one the device reported on this link, with no write waiting. The
/// rest comes back as the device reported it: only a field `change` sets is a new value. A wind
/// noise or environment detection byte with no known meaning is an `InvalidValue` reading, so the
/// write is refused here.
fn modes(
    r: &SoundcoreReadings,
    carry: Carry<'_>,
    model: &SoundcoreModel,
    change: &dyn Fn(&mut SoundModes),
) -> Result<Request, ApiError> {
    let Some((_, format)) = model.layout.sound_modes else {
        return Err(match model.unported(Feature::SoundModes) {
            Some(reason) => ApiError::NotSupported { reason },
            None => ApiError::FeatureNotOnModel {
                feature: SOUND_MODES,
                model: model.name,
            },
        });
    };
    usable(&r.ambient, SOUND_MODES)?;
    if format.nc_mode.is_some() {
        usable(&r.nc_mode, SOUND_MODES)?;
    }
    if format.manual.is_some() {
        usable(&r.manual_level, SOUND_MODES)?;
    }
    if format.adaptive.is_some() {
        usable(&r.adaptive_level, SOUND_MODES)?;
    }
    if format.transparency.is_some() {
        usable(&r.transparency, SOUND_MODES)?;
    }
    if format.transport.is_some() {
        usable(&r.transport, SOUND_MODES)?;
    }
    if format.wind.is_some() {
        usable(&r.wind_noise, SOUND_MODES)?;
    }
    if format.environment.is_some() {
        usable(&r.environment_detection, SOUND_MODES)?;
    }
    let mut current = *carry.sound_modes.ok_or(ApiError::StateUnknown {
        feature: SOUND_MODES,
    })?;
    change(&mut current);
    match (current.encode(), model.unported(Feature::SoundModes)) {
        // the model may have it, in bytes this app cannot read yet
        (Err(MessageError::NotOnModel { .. }), Some(reason)) => {
            Err(ApiError::NotSupported { reason })
        }
        (Ok(_) | Err(_), _) => Ok(Request::SetSoundModes(current)),
    }
}

/// Whether the model offers this manual level (Liberty 4 NC: 1 to 5, `configureWindow.js:171`). A level
/// the device reported is carried back as reported, whatever it is, but a level the user types is
/// checked. A model without manual levels is refused when the request is built.
fn level_offered(level: u8, model: &SoundcoreModel) -> Result<(), ApiError> {
    let range = model.layout.sound_modes.and_then(|(_, f)| f.manual);
    if range.is_some_and(|(_, (low, high))| !(low..=high).contains(&level)) {
        return Err(ApiError::InvalidValue {
            what: "manual noise cancelling level",
        });
    }
    Ok(())
}

/// A touch control request: the new action for both earbuds, with the one for a single earbud as it was.
fn gesture(
    r: &SoundcoreReadings,
    model: &SoundcoreModel,
    button: Button,
    action: GestureAction,
) -> Result<(Request, Want), ApiError> {
    let current =
        r.gestures
            .iter()
            .find(|g| g.button == button)
            .ok_or(ApiError::FeatureNotOnModel {
                feature: GESTURE,
                model: model.name,
            })?;
    let Gesture {
        action: now,
        raw,
        alone,
    } = *usable(&current.reading, GESTURE)?.shown();
    if alone {
        return Err(ApiError::NotSupported {
            reason: ONE_EARBUD_ALONE,
        });
    }
    let switched = model
        .layout
        .buttons
        .is_some_and(|(_, format)| format.on == OnByte::Used);
    let off = |action| matches!(action, GestureAction::NoAction | GestureAction::Unknown(_));
    if switched && (off(now) || off(action)) {
        return Err(ApiError::NotSupported {
            reason: SWITCHED_OFF_APART,
        });
    }
    let id = action.wire(model).map_err(|e| refusal(&e, model.name))?;
    let raw_after = (raw & 0xF0) | id;
    Ok((
        Request::SetGesture {
            button,
            action,
            current_raw: raw,
        },
        Want::Gesture(
            button,
            Gesture {
                action,
                raw: raw_after,
                alone,
            },
        ),
    ))
}

/// An equalizer request: built on the block the state carried, or on nothing where the model needs none of it.
fn equalizer(
    r: &SoundcoreReadings,
    carry: Carry<'_>,
    model: &SoundcoreModel,
    change: EqChange,
) -> Result<(Request, Want), ApiError> {
    usable(&r.equalizer, EQUALIZER)?;
    if let Some((_, EqLayout::Shown(_) | EqLayout::ShownWithHearing(..))) = model.layout.equalizer {
        let want = change
            .state()
            .map_err(|e| refusal(&MessageError::Equalizer(e), model.name))?;
        let request = if let Some((_, EqLayout::ShownWithHearing(..))) = model.layout.equalizer {
            let (hearing, off) = carry
                .hearing
                .ok_or(ApiError::StateUnknown { feature: EQUALIZER })?;
            if let Some(reason) = off {
                return Err(ApiError::NotSupported { reason });
            }
            Request::SetEqualizerWithHearing { change, hearing }
        } else {
            let on = |r: &WriteState<EqState>| matches!(r.shown(), EqState::HearId { .. });
            if r.equalizer.value().is_some_and(on) {
                return Err(ApiError::NotSupported { reason: HEAR_ID_ON });
            }
            Request::SetEqualizerDrc(change)
        };
        return Ok((request, Want::Equalizer(want)));
    }
    let block = carry
        .equalizer
        .ok_or(ApiError::StateUnknown { feature: EQUALIZER })?;
    let applied = apply(block, change).map_err(|e| refusal(&MessageError::Equalizer(e), ""))?;
    let want = applied
        .state()
        .map_err(|_| ApiError::InvalidValue { what: "equalizer" })?;
    Ok((
        Request::SetEqualizer(Box::new(applied)),
        Want::Equalizer(want),
    ))
}

/// A write the protocol refuses to encode.
pub(super) fn refusal(error: &MessageError, model: &'static str) -> ApiError {
    match error {
        MessageError::NotOnModel { what } => ApiError::FeatureNotOnModel {
            feature: what,
            model,
        },
        MessageError::OutOfRange { what, .. } | MessageError::Unknown { what, .. } => {
            ApiError::InvalidValue { what }
        }
        MessageError::Equalizer(EqError::NoChannel) => {
            ApiError::NotSupported { reason: NO_CHANNEL }
        }
        MessageError::Equalizer(EqError::OutOfRange) => ApiError::InvalidValue {
            what: "equalizer band",
        },
        MessageError::Equalizer(EqError::HearIdSwitch(_)) => {
            ApiError::InvalidValue { what: "HearID" }
        }
        MessageError::Equalizer(EqError::HearingTest) => ApiError::NotSupported {
            reason: HEARING_TEST,
        },
        MessageError::Equalizer(EqError::Unknown) => ApiError::InvalidValue {
            what: "equalizer preset",
        },
        MessageError::Refused(
            Refusal::Disabled { reason } | Refusal::NotForModel { reason, .. },
        ) => ApiError::NotSupported { reason },
        MessageError::Refused(Refusal::NeverSent { .. } | Refusal::NotListed { .. }) => {
            ApiError::NotSupported {
                reason: "this app does not send this command",
            }
        }
        // Decoding errors never come from a request this module builds.
        MessageError::TooShort { .. } => ApiError::InvalidValue {
            what: "setting (message too short)",
        },
    }
}

/// The confirmed state of a reading a write can be built on: a value the device reported on this
/// link, with no write waiting. The model has the setting (the callers check that), so a reading that is not supported is one of a state
/// this app cannot read.
fn usable<'a, T>(
    reading: &'a Reading<WriteState<T>>,
    feature: &'static str,
) -> Result<&'a WriteState<T>, ApiError> {
    match reading {
        Reading::Value { value, freshness } => match freshness {
            Freshness::Stale { .. } => Err(ApiError::StateUnknown { feature }),
            Freshness::Live { .. } | Freshness::Snapshot { .. } => match value {
                WriteState::Pending { .. } => Err(ApiError::WritePending),
                WriteState::Confirmed(_) | WriteState::NotConfirmed { .. } => Ok(value),
            },
        },
        Reading::Unsupported { reason } => Err(ApiError::NotSupported {
            reason: if reason == ANOTHER_MODEL {
                ANOTHER_MODEL
            } else {
                LAYOUT_NOT_PORTED
            },
        }),
        Reading::Error(_) => Err(ApiError::StateUnknown { feature }),
    }
}

/// The reading a write targets, with the value a report must show to confirm it.
trait Slot {
    /// Marks the write pending (`WriteState::request`).
    fn start(&mut self, now: Timestamp) -> Result<(), ApiError>;
    /// Whether the write still waits for the device.
    fn is_pending(&self) -> bool;
    /// Whether the device confirmed exactly the requested value.
    fn is_confirmed(&self) -> bool;
    /// The value the device last reported, as a write would want it.
    fn shown(&self) -> Option<Want>;
    /// When the pending write was sent, for [`Self::reopen`].
    fn waiting_since(&self) -> Option<Timestamp>;
    /// What was just applied is not the answer: the write waits again.
    fn reopen(&mut self, since: Timestamp);
    /// The write ends without its value: not confirmed, beside what the device last reported.
    fn fail(&mut self);
}

struct Target<'a, T, W> {
    reading: &'a mut Reading<WriteState<T>>,
    want: T,
    feature: &'static str,
    /// Makes a [`Want`] of a value of this reading.
    wrap: W,
}

impl<T: Clone + PartialEq, W: Fn(T) -> Want> Slot for Target<'_, T, W> {
    fn start(&mut self, now: Timestamp) -> Result<(), ApiError> {
        let feature = self.feature;
        match &mut *self.reading {
            Reading::Value { value, .. } => {
                *value = value
                    .clone()
                    .request(self.want.clone(), now)
                    .map_err(|_| ApiError::WritePending)?;
                Ok(())
            }
            Reading::Unsupported { .. } | Reading::Error(_) => {
                Err(ApiError::StateUnknown { feature })
            }
        }
    }

    fn is_pending(&self) -> bool {
        matches!(
            &*self.reading,
            Reading::Value {
                value: WriteState::Pending { .. },
                ..
            }
        )
    }

    fn is_confirmed(&self) -> bool {
        matches!(
            &*self.reading,
            Reading::Value { value: WriteState::Confirmed(reported), .. }
                if *reported == self.want
        )
    }

    fn shown(&self) -> Option<Want> {
        self.reading
            .value()
            .map(|value| (self.wrap)(value.shown().clone()))
    }

    fn waiting_since(&self) -> Option<Timestamp> {
        waiting_since(self.reading)
    }

    fn reopen(&mut self, since: Timestamp) {
        reopen(self.reading, since);
    }

    fn fail(&mut self) {
        fail(self.reading, self.want.clone());
    }
}

fn target<'a, T: Clone + PartialEq + 'a>(
    reading: &'a mut Reading<WriteState<T>>,
    want: T,
    feature: &'static str,
    wrap: impl Fn(T) -> Want + 'a,
) -> Box<dyn Slot + 'a> {
    Box::new(Target {
        reading,
        want,
        feature,
        wrap,
    })
}

/// The reading `want` is about. `None` when the model has no such gesture or flag.
fn slot<'a>(r: &'a mut SoundcoreReadings, want: &Want) -> Option<Box<dyn Slot + 'a>> {
    let slot = match want {
        Want::Ambient(v) => target(&mut r.ambient, *v, SOUND_MODES, Want::Ambient),
        Want::NcMode(v) => target(&mut r.nc_mode, *v, SOUND_MODES, Want::NcMode),
        Want::ManualLevel(v) => target(&mut r.manual_level, *v, SOUND_MODES, Want::ManualLevel),
        Want::Transparency(v) => target(&mut r.transparency, *v, SOUND_MODES, Want::Transparency),
        Want::Transport(v) => target(&mut r.transport, *v, SOUND_MODES, Want::Transport),
        Want::WindNoise(v) => target(&mut r.wind_noise, *v, SOUND_MODES, Want::WindNoise),
        Want::EnvironmentDetection(v) => target(
            &mut r.environment_detection,
            *v,
            SOUND_MODES,
            Want::EnvironmentDetection,
        ),
        Want::Equalizer(v) => target(&mut r.equalizer, *v, EQUALIZER, Want::Equalizer),
        Want::Gesture(button, v) => {
            let g = r.gestures.iter_mut().find(|g| g.button == *button)?;
            let button = *button;
            target(&mut g.reading, *v, GESTURE, move |v| {
                Want::Gesture(button, v)
            })
        }
        Want::Cycle(v) => target(&mut r.cycle, *v, CYCLE, Want::Cycle),
        Want::Flag(flag, v) => {
            let f = r.flags.iter_mut().find(|f| f.flag == *flag)?;
            let flag = *flag;
            target(&mut f.reading, *v, FLAG, move |v| Want::Flag(flag, v))
        }
        Want::AutoPowerOff(v) => target(
            &mut r.auto_power_off,
            *v,
            AUTO_POWER_OFF,
            Want::AutoPowerOff,
        ),
        Want::Immersive(v) => target(&mut r.immersive, *v, IMMERSIVE, Want::Immersive),
    };
    Some(slot)
}

impl Session {
    /// One write: refuse it, or mark it pending, send the SET once, wait the TX gap, send
    /// `01 01` (see [`Self::read_back`]) and answer when the device reports or the reply wait is over.
    pub(super) async fn set(
        &mut self,
        setting: Setting,
        reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
    ) -> Result<(), Stop> {
        // The write is not in flight while it waits, so `finish` cannot answer it: say why it
        // will never run (a lost link is not a shutdown).
        let refuse = |reply: oneshot::Sender<Result<WriteOutcome, ApiError>>, stop: Stop| {
            let _ = reply.send(Err(match stop {
                Stop::LinkLost | Stop::NotThisModel => ApiError::NotConnected,
                Stop::Closed => ApiError::Shutdown,
            }));
            stop
        };
        // Wait out the gap and take in what has arrived first: the SET is built on the newest
        // readings, and no frame older than it can count as its confirmation.
        if let Err(stop) = self.ready().await {
            return Err(refuse(reply, stop));
        }
        // Replies owed to earlier state requests (a refresh, the read-back of a write before,
        // one that never came) never hold or refuse this write. The device answers in order,
        // so the write is decided only by the state that pays off its own read-back request,
        // or by a sound-modes push that settles it (brief amendment 3a): a state that pays off
        // nothing, or something older, updates the readings but decides nothing.
        let pushes = self.push_settled;
        // A write sent inside the short ghost of a quarantined write (brief ruling 3b-d) is
        // quarantined whatever happens to it meanwhile.
        let echo_at_send = self.echo_live();
        // `begin` and the send are one step: no await, so no frame is handled in between.
        let (request, want, before) = match self.begin(setting) {
            Ok(planned) => planned,
            Err(error) => {
                let _ = reply.send(Err(error));
                return Ok(());
            }
        };
        let own = self.next_owed_id;
        self.write = Some(PendingWrite {
            want,
            before,
            again: false,
            own,
            reply,
        });
        self.send_now(&request).await?;
        let (reported, due) = self.read_back(pushes).await?;
        // A ghost live at the decision quarantines it (brief amendment 3b): the reply may be one
        // that was forgotten early, not the answer to this write's read-back.
        // A sound-modes push is never a reply to a request: it may decide inside a ghost.
        let ghost_hit = self.ghost_live();
        let quarantined = (echo_at_send || ghost_hit) && self.push_settled == pushes;
        // Only a ghost leaves a short one: a write quarantined by a short ghost alone does not,
        // or writes retried inside each other's short ghosts would never heal (ruling 3b-c).
        if reported && ghost_hit && quarantined {
            // It owes no debt (its reply was received), but its own reply may still come a
            // little late: a short ghost of its own, until its window end plus one reply wait
            // (brief ruling 3b-d), so that reply cannot decide the next write.
            let until = due.checked_add(self.reply_wait()).unwrap_or(due);
            self.echo_until = Some(self.echo_until.map_or(until, |g| g.max(until)));
        }
        let reported = reported && !quarantined;
        self.conclude(reported);
        Ok(())
    }

    /// Asks for the state until it decides the write in flight. One that still has the value from before the change is
    /// asked for again after each of [`READ_AGAIN`], all within the reply wait of the first time: a read is repeated, never
    /// the change. Returns whether the device reported, and until when its last reply counts.
    async fn read_back(&mut self, pushes: u32) -> Result<(bool, Instant), Stop> {
        let mut gaps = READ_AGAIN.iter();
        let mut end = None;
        loop {
            let gap = gaps.next();
            let id = self.next_owed_id;
            if let Some(write) = &mut self.write {
                (write.own, write.again) = (id, gap.is_some());
            }
            let asked = self.request(&Request::GetState).await?;
            let last = *end.get_or_insert(asked);
            let due = asked.min(last);
            self.state_due = Some(due);
            // The request is owed only when it was sent: a request that was not sent has no reply.
            let sent = self.next_owed_id > id;
            let reported = self
                .pump_until(due, move |s| {
                    sent && s.paid_upto > id || s.push_settled != pushes
                })
                .await?;
            // still pending: the state had the old value. While a ghost is live no later state would confirm either.
            let next = gap.and_then(|gap| Instant::now().checked_add(*gap));
            let Some(next) =
                next.filter(|&at| reported && !self.settled() && !self.ghost_live() && at < last)
            else {
                return Ok((reported, due));
            };
            // no state decides the write until it is asked for again
            let unasked = self.next_owed_id;
            if let Some(write) = &mut self.write {
                write.own = unasked;
            }
            if self
                .pump_until(next, move |s| s.push_settled != pushes)
                .await?
            {
                return Ok((true, due));
            }
        }
    }

    /// Checks the setting and, if it can be written, marks it pending, in one step.
    fn begin(&self, setting: Setting) -> Result<(Request, Want, Option<Want>), ApiError> {
        let setting = match setting {
            Setting::Soundcore(setting) => setting,
            // A Soundcore session has no settings of another brand.
            Setting::Galaxy(_)
            | Setting::Nothing(_)
            | Setting::Bose(_)
            | Setting::Gfps(_)
            | Setting::Pixel(_)
            | Setting::Oppo(_)
            | Setting::Cambridge(_)
            | Setting::Xiaomi(_)
            | Setting::Sennheiser(_)
            | Setting::Airpods(_)
            | Setting::Edifier(_)
            | Setting::Vivo(_)
            | Setting::Earbuds(_)
            | Setting::Jbl(_)
            | Setting::Huawei(_)
            | Setting::Jabra(_)
            | Setting::Listening(_)
            | Setting::EqPreset(_)
            | Setting::EqBands(_)
            | Setting::TenBandEqBands(_)
            | Setting::TenBandEqPreset(_)
            | Setting::SpeakToChat(_)
            | Setting::SpeakToChatConfig(_)
            | Setting::TouchFunctions(_)
            | Setting::NcCycle(_)
            | Setting::Listed(..)
            | Setting::Dsee(_)
            | Setting::PauseWhenTakenOff(_)
            | Setting::AutoPowerOff(_)
            | Setting::VoiceNotifications(_) => {
                return Err(ApiError::FeatureNotOnModel {
                    feature: FEATURE_OTHER,
                    model: self.model.name,
                });
            }
        };
        let now = self.clock.now();
        let model = self.model;
        let carry = Carry {
            sound_modes: self.sound_modes.as_ref(),
            equalizer: self.equalizer.as_ref(),
            hearing: self.hearing,
            cycle: self.cycle,
        };
        let mut result = Err(ApiError::StateUnknown {
            feature: "settings",
        });
        self.state.send_if_modified(|s| {
            let Some(r) = s.soundcore.as_mut() else {
                return false;
            };
            result = request_for(setting, r, carry, model).and_then(|(request, want)| {
                if let Some(reason) = option_off(model, r, setting) {
                    return Err(ApiError::NotSupported { reason });
                }
                let mut slot = slot(r, &want).ok_or(ApiError::InvalidValue { what: "setting" })?;
                let before = slot.shown();
                slot.start(now)?;
                Ok((request, want, before))
            });
            result.is_ok()
        });
        debug!(ok = result.is_ok(), "write requested");
        result
    }

    /// Whether the write in flight no longer waits: the device reported on its reading.
    pub(super) fn settled(&self) -> bool {
        let Some(write) = &self.write else {
            return true;
        };
        let mut settled = true;
        // Read-only: nothing is changed, so nobody is woken.
        self.state.send_if_modified(|s| {
            if let Some(slot) = s.soundcore.as_mut().and_then(|r| slot(r, &write.want)) {
                settled = !slot.is_pending();
            }
            false
        });
        settled
    }

    /// Shows a state. One that is not the reply to the read-back of the write in flight leaves it
    /// waiting, and so does one that still has the old value while the state is to be asked for again.
    pub(super) fn show_state(&mut self, state: &State, freshness: Freshness) {
        let model = self.model;
        let write = self.write.as_ref();
        let early = write.is_some_and(|w| self.paid_upto <= w.own);
        self.state.send_modify(|s| {
            let since = write
                .and_then(|w| slot(s.soundcore.as_mut()?, &w.want))
                .and_then(|slot| slot.waiting_since());
            apply_state(s, model, state, freshness);
            if let Some((w, since)) = write.zip(since)
                && let Some(mut slot) = s.soundcore.as_mut().and_then(|r| slot(r, &w.want))
            {
                let old = w.again && w.before.as_ref() != Some(&w.want) && slot.shown() == w.before;
                if early || old {
                    slot.reopen(since);
                }
            }
        });
    }

    /// Answers the write in flight: `reported` says whether the device reported in time.
    fn conclude(&mut self, reported: bool) {
        let Some(write) = self.write.take() else {
            return;
        };
        let mut confirmed = false;
        self.state.send_modify(|s| {
            if let Some(mut slot) = s.soundcore.as_mut().and_then(|r| slot(r, &write.want)) {
                confirmed = reported && slot.is_confirmed();
                if !confirmed {
                    slot.fail();
                }
            }
        });
        let outcome = if confirmed {
            WriteOutcome::Confirmed
        } else {
            WriteOutcome::NotConfirmed
        };
        debug!(?outcome, "write finished");
        let _ = write.reply.send(Ok(outcome));
    }

    /// The write in flight is not confirmed: the session ends.
    pub(super) fn abandon_write(&mut self) {
        if let Some(write) = self.write.take() {
            let _ = write.reply.send(Ok(WriteOutcome::NotConfirmed));
        }
    }
}
