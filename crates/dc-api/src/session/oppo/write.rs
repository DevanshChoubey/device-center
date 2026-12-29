// Ported from BudsLink (https://github.com/maniacx/BudsLink), opoBuds/opoBudsSocket.js (the
// setters :761-985, bass :605-640, spatial audio :954-961) and opoBuds/opoBudsDevice.js (bass
// level needs dynamic bass :790-796), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Writes in the OPPO-family session: refuse, mark pending, send once, confirm by what the device
//! reports.
//!
//! A write sends its SET once and waits for the acknowledgement. A status other than 0 is a refusal.
//! Then it asks for the setting, and again a second after an answer with another value, until the
//! earbuds report what was asked for or 5 s have passed. `docs/oppo-id-audit.md` names the captures:
//! real earbuds answer that question after a change, and game mode changes up to a second after the
//! acknowledgement. Some changes are also reported without being asked for; that counts too. An
//! acknowledgement, or a report of another value, never ends a write as `Confirmed`. Nothing is
//! written again.
//!
//! Order matters: frames waiting on the link are handled BEFORE the write is marked pending, and
//! the SET goes out with no `.await` between the two, so nothing that arrived earlier can confirm,
//! fail or feed the write. A reply to an earlier request whose wait has expired is dropped by the
//! session and cannot confirm a later write.
//!
//! Every refusal of ours happens before a byte is sent, on the readings the device last reported on
//! this link. The noise mode is compared as the mode the device's own event bytes name, so on a
//! model whose set bytes differ from its event bytes (Buds 4) a read-back that reports the set
//! bytes is not a confirmation.

use std::time::Duration;

use dc_core::{Freshness, Reading, Timestamp, WriteState};
use dc_protocol::oppo::bass::{Tone, Tones};
use dc_protocol::oppo::bitmap::{Capabilities, DUAL_HOSTS};
use dc_protocol::oppo::gestures::{Gesture, GestureAction, GestureEntry, Hold, Side, buttons_of};
use dc_protocol::oppo::guard::{NOT_CONFIRMED, set_eq_preset, write_off_on_link};
use dc_protocol::oppo::messages::Request;
use dc_protocol::oppo::models::{
    Bass, FAMILY_LABEL, Feature, HEARING_PROFILE_QUERY, OppoModel, SPEAKER_NOT_SUPPORTED,
};
use tokio::sync::oneshot;
use tokio::time::Instant;
use tracing::debug;

use super::identity::refuse_change;
use super::{Identity, Session, Stop};
use crate::oppo::{
    BASS_NO_RANGE, CUSTOM_EQ_NOT_NAMED, CustomCurve, FindAction, GestureGap, OppoReadings,
    OppoSetting, bass_locked, gesture_gap, gesture_request, offered,
};
use crate::session::SessionCommand;
use crate::session::reading::{time_out, update};
use crate::{ApiError, REPLY_WAIT, Setting, WriteOutcome};

/// How long the device has to report the new value (the window Galaxy uses; owner ruling 5).
pub(super) const CONFIRM_WINDOW: Duration = Duration::from_secs(5);
/// How long a write waits for its acknowledgement. Captured ones took up to 1.4 s.
const ACK_WAIT: Duration = Duration::from_secs(2);
/// How long after an answer with another value the setting is asked for again.
const ASK_AGAIN: Duration = Duration::from_secs(1);

/// The feature named when an OPPO-family session is asked for a Sony setting.
const FEATURE_SONY: &str = "Sony headphone settings";
/// The feature named when an OPPO-family session is asked for a Galaxy Buds setting.
const FEATURE_GALAXY: &str = "Galaxy Buds settings";
/// The feature named when an OPPO-family session is asked for any other brand's setting.
const FEATURE_OTHER: &str = "settings of another brand";

/// Why a model that is not in the table cannot be written.
const NOT_IN_TABLE: &str = "this OPPO-family model is not in the model table";
/// Why a change the wire guard refuses is not sent.
const NOT_SENT: &str = "this app does not send that change";
/// Why the earbuds refuse noise control, by status `0E` (captured).
const NOT_WORN: &str = "the earbuds change noise control only while one of them is in an ear";
/// Why the earbuds refuse a switch, by status `01` (captured).
const NOT_THERE: &str = "these earbuds do not have this setting";
/// Any other refusal.
const REFUSED: &str = "the earbuds refused the change";
/// Why find my earbuds did not ring: the earbuds answered with a status other than 0.
const FIND_REFUSED: &str = "the earbuds refused to play the tone";
/// Why nothing rings while only the name says which model the earbuds are: the sound has no reading,
/// so nothing they reported shows that they have it.
const FIND_NEEDS_THE_MODEL: &str =
    "the earbuds have not said which model they are, so Device Center does not ring them";
/// Why a gesture is not changed while only the name says which model the earbuds are, and they
/// report an action that model does not have.
const NOT_OF_THE_MODEL: &str = "the earbuds report an action their model is not known to have, so it is changed only once they say which model they are";
/// Why the bass level is refused while dynamic bass is off.
const BASS_NEEDS_DYNAMIC: &str = "the bass level can only be changed while dynamic bass is on";

/// Feature names in [`ApiError::StateUnknown`] (lower case, they sit inside a sentence).
const NOISE_CONTROL: &str = "noise control";
const EQUALIZER: &str = "equalizer";
const BASS_LEVEL: &str = "bass level";
const DYNAMIC_BASS: &str = "dynamic bass";
const CUSTOM_EQ: &str = "custom equalizer";

/// Why the hold of a model whose hold cycles noise control is not changed: which modes it cycles is
/// another command, not sent.
const HOLD_CYCLES: &str = "this hold cycles noise control; changing which modes it cycles is not supported yet, so it is only read";
/// Why voice assistant is never written: the sources disagree on its byte (`03` in the capture and
/// the maker's table, `04` in BudsLink), and a disputed byte is never written.
const VOICE_ASSISTANT_DISPUTED: &str =
    "not confirmed on this model yet, so Device Center does not set it";
/// Why a gesture is not changed while the gesture table has not been read on this link: the write
/// takes its buttons from it.
const NO_TABLE: &str = "gestures";

/// The write in flight.
#[derive(Debug)]
pub(super) struct PendingWrite {
    /// What was asked; the reading it names must show this value.
    setting: OppoSetting,
    reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
}

/// The confirmed state of a reading a write can be built on: a value the device reported on this
/// link, with no write waiting.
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
        Reading::Unsupported { .. } => Err(ApiError::NotSupported {
            reason: "this model does not report this setting, so a change could not be confirmed",
        }),
        Reading::Error(_) => Err(ApiError::StateUnknown { feature }),
    }
}

/// Whether what the earbuds report for `setting` is something `model` has. Every other reading that is a
/// value is one already: the other tables refuse what they do not list.
fn fits(model: &OppoModel, current: &OppoReadings, setting: OppoSetting) -> bool {
    let OppoSetting::Gesture(side, gesture, _) = setting else {
        return true;
    };
    match current.gestures.get(side, gesture) {
        Reading::Value { value, .. } => offered(model, gesture).contains(value.shown()),
        Reading::Unsupported { .. } | Reading::Error(_) => true,
    }
}

/// Whether dynamic bass is on, as the device last reported it: a change of it that was not
/// confirmed does not take that away.
fn dynamic_bass_on(current: &OppoReadings) -> Result<(), ApiError> {
    if *usable(&current.dynamic_bass, DYNAMIC_BASS)?.shown() {
        Ok(())
    } else {
        Err(ApiError::NotSupported {
            reason: BASS_NEEDS_DYNAMIC,
        })
    }
}

/// Checks that `request` may be sent to `model` on a link whose command bitmap is `link`.
fn allowed(
    model: &OppoModel,
    request: &Request,
    link: Option<&Capabilities>,
) -> Result<(), ApiError> {
    if let Some(reason) = write_off_on_link(model, request, link) {
        return Err(ApiError::NotSupported { reason });
    }
    match request.encode(0) {
        Ok(_) => Ok(()),
        Err(_) => Err(ApiError::NotSupported { reason: NOT_SENT }),
    }
}

/// Checks `setting` against the model, the readings, the command bitmap read on this link (`link`)
/// and the gesture table read on it (`table`), and builds the SET request. Nothing is sent and
/// nothing is changed.
///
/// # Errors
/// - [`ApiError::NotSupported`] with [`NOT_CONFIRMED`], first, on a model no owner has confirmed, for
///   every setting the guard does not open there.
/// - [`ApiError::FeatureNotOnModel`] when the model lacks the feature.
/// - [`ApiError::InvalidValue`] for a noise mode or EQ preset the model's table does not list,
///   a bass level outside the range the earbuds reported, or a gesture action the model does not offer for that gesture.
/// - [`ApiError::NotSupported`] when the change is not made on this model, the setting is not
///   ported yet, the bass level is asked for while dynamic bass is off, or
///   the model does not report the setting.
/// - [`ApiError::StateUnknown`] when the reading (or dynamic bass, for the bass level) is stale
///   or has no value, or no gesture table read on this link names the gesture's buttons.
/// - [`ApiError::WritePending`] when a write to this setting waits for the device.
///
/// A custom equalizer curve is always refused ([`custom_eq_refusal`]).
pub(crate) fn request_for(
    setting: OppoSetting,
    model: &'static OppoModel,
    current: &OppoReadings,
    link: Option<&Capabilities>,
    table: Option<&[GestureEntry]>,
) -> Result<Request, ApiError> {
    // Of these models only what a real pair was seen to take, or two public sources open, is changed (the guard's
    // `READ_BACK`, `PRESETS_READ_BACK` and `TWO_SOURCES`); the checks below still ask what the link says.
    if model.is_unconfirmed() && !crate::oppo::may_change(model, setting) {
        return Err(ApiError::NotSupported {
            reason: NOT_CONFIRMED,
        });
    }
    let not_on_model = |feature: &'static str| ApiError::FeatureNotOnModel {
        feature,
        model: model.name,
    };
    match setting {
        OppoSetting::NoiseControl(mode) => {
            if model.noise.is_empty() {
                return Err(not_on_model(NOISE_CONTROL));
            }
            let bytes = model.noise_of(mode).ok_or(ApiError::InvalidValue {
                what: "noise control mode",
            })?;
            let request = Request::SetNoiseControl(bytes.set);
            allowed(model, &request, link)?;
            usable(&current.noise_control, NOISE_CONTROL)?;
            Ok(request)
        }
        OppoSetting::EqPreset(preset) => {
            if model.eq_not_ported() {
                return Err(ApiError::NotSupported {
                    reason: crate::oppo::EQ_NOT_PORTED,
                });
            }
            if model.eq_presets.is_empty() {
                return Err(not_on_model(EQUALIZER));
            }
            let id = model.preset_id(preset).ok_or(ApiError::InvalidValue {
                what: "equalizer preset",
            })?;
            let request = set_eq_preset(model, id);
            allowed(model, &request, link)?;
            usable(&current.eq_preset, EQUALIZER)?;
            Ok(request)
        }
        OppoSetting::BassLevel(level) => bass_for(model, current, link, None, level),
        OppoSetting::BassTone(tone, level) => bass_for(model, current, link, Some(tone), level),
        OppoSetting::Switch(feature, on) => {
            if model.switch_not_ported(feature) {
                return Err(ApiError::NotSupported {
                    reason: crate::oppo::NOT_PORTED,
                });
            }
            if !model.has(feature) {
                return Err(not_on_model(feature.name()));
            }
            let request = Request::SetFeatureSwitch(feature, on);
            allowed(model, &request, link)?;
            usable(current.switch(feature), feature.name())?;
            Ok(request)
        }
        OppoSetting::Gesture(side, gesture, action) => {
            gesture_for(model, current, link, table, (side, gesture, action))
        }
        OppoSetting::CustomEq(curve) => Err(custom_eq_refusal(model, current, curve)),
        OppoSetting::Find(action) => find_for(model, link, action),
    }
}

/// [`request_for`] of the bass: one level, or one of three (`tone`). The equalizer in use must be a ready-made preset, dynamic
/// bass must be on, and the range is the one the earbuds reported.
fn bass_for(
    model: &OppoModel,
    current: &OppoReadings,
    link: Option<&Capabilities>,
    tone: Option<Tone>,
    level: i8,
) -> Result<Request, ApiError> {
    let form = if tone.is_some() {
        Bass::Tones
    } else {
        Bass::Level
    };
    if model.bass() != Some(form) {
        return Err(ApiError::FeatureNotOnModel {
            feature: BASS_LEVEL,
            model: model.name,
        });
    }
    let Some(range) = current.bass_range else {
        // No answer yet, or one with a range that makes no sense.
        let read = match form {
            Bass::Level => usable(&current.bass_level, BASS_LEVEL).map(|_| ()),
            Bass::Tones => usable(&current.bass_tones, BASS_LEVEL).map(|_| ()),
        };
        return Err(read.err().unwrap_or(ApiError::NotSupported {
            reason: BASS_NO_RANGE,
        }));
    };
    // A value the user typed: this is the one place a range is checked on input.
    if !range.contains(level) {
        return Err(ApiError::InvalidValue { what: BASS_LEVEL });
    }
    let request = Request::SetBass { range, level, tone };
    allowed(model, &request, link)?;
    if let Some(reason) = bass_locked(current) {
        return Err(ApiError::NotSupported { reason });
    }
    match form {
        Bass::Level => usable(&current.bass_level, BASS_LEVEL).map(|_| ())?,
        Bass::Tones => usable(&current.bass_tones, BASS_LEVEL).map(|_| ())?,
    }
    // Not every model with levels has the switch (the realme Buds Air 8 has none).
    if model.has(Feature::DynamicBass) {
        dynamic_bass_on(current)?;
    }
    Ok(request)
}

/// [`request_for`] of find my earbuds: only the guard on this link decides; it has no reading.
fn find_for(
    model: &OppoModel,
    link: Option<&Capabilities>,
    action: FindAction,
) -> Result<Request, ApiError> {
    let request = Request::Find(action == FindAction::Start);
    allowed(model, &request, link)?;
    Ok(request)
}

/// Why a custom equalizer curve is not written, checked in this order: the model has no custom
/// curves ([`ApiError::FeatureNotOnModel`]); no list was read on this link
/// ([`ApiError::StateUnknown`]); the preset is not in the list, or the curve's band count is not
/// the preset's, or a gain is outside the range the preset reported ([`ApiError::InvalidValue`]);
/// else [`CUSTOM_EQ_NOT_NAMED`], as no curve is ever written. Nothing is sent.
fn custom_eq_refusal(
    model: &'static OppoModel,
    current: &OppoReadings,
    curve: CustomCurve,
) -> ApiError {
    if !model.has_custom_eq() {
        return ApiError::FeatureNotOnModel {
            feature: CUSTOM_EQ,
            model: model.name,
        };
    }
    let presets = match &current.custom_eq {
        Reading::Value {
            value,
            freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
        } => value,
        Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_) => {
            return ApiError::StateUnknown { feature: CUSTOM_EQ };
        }
    };
    let Some(preset) = presets.iter().find(|p| p.id == curve.preset()) else {
        return ApiError::InvalidValue {
            what: "custom equalizer preset",
        };
    };
    if preset.bands.len() != curve.gains().len() {
        return ApiError::InvalidValue {
            what: "custom equalizer band count",
        };
    }
    if curve
        .gains()
        .iter()
        .any(|gain| !(preset.min..=preset.max).contains(gain))
    {
        return ApiError::InvalidValue {
            what: "custom equalizer gain",
        };
    }
    ApiError::NotSupported {
        reason: CUSTOM_EQ_NOT_NAMED,
    }
}

/// [`request_for`] of a gesture: the gesture and the action must be the model's, the change must
/// pass the guard on this link, the reading must be a value, and the table read on this link must
/// name the gesture's buttons, in that order.
fn gesture_for(
    model: &'static OppoModel,
    current: &OppoReadings,
    link: Option<&Capabilities>,
    table: Option<&[GestureEntry]>,
    (side, gesture, action): (Side, Gesture, GestureAction),
) -> Result<Request, ApiError> {
    match gesture_gap(model, gesture) {
        GestureGap::Has => {}
        GestureGap::NotOnModel => {
            return Err(ApiError::FeatureNotOnModel {
                feature: gesture.name(),
                model: model.name,
            });
        }
        GestureGap::NotPorted => {
            return Err(ApiError::NotSupported {
                reason: crate::oppo::NOT_PORTED,
            });
        }
    }
    if gesture == Gesture::LongPress
        && model
            .gestures()
            .is_some_and(|row| row.hold == Hold::NoiseCycle)
    {
        return Err(ApiError::NotSupported {
            reason: HOLD_CYCLES,
        });
    }
    // An action the model's list does not offer is refused before anything of the link is looked at.
    let not_offered = ApiError::InvalidValue {
        what: "gesture action",
    };
    let probe = gesture_request(model, side, gesture, action, 0b10).ok_or(not_offered.clone())?;
    if action == GestureAction::VoiceAssistant {
        return Err(ApiError::NotSupported {
            reason: VOICE_ASSISTANT_DISPUTED,
        });
    }
    allowed(model, &probe, link)?;
    usable(current.gestures.get(side, gesture), gesture.name())?;
    let buttons = table
        .and_then(|t| buttons_of(t, side, gesture))
        .ok_or(ApiError::StateUnknown { feature: NO_TABLE })?;
    let request = gesture_request(model, side, gesture, action, buttons).ok_or(not_offered)?;
    allowed(model, &request, link)?;
    Ok(request)
}

/// Why the earbuds refused a change, by the status of their answer.
const fn refusal(setting: OppoSetting, status: u8) -> &'static str {
    match setting {
        OppoSetting::NoiseControl(_) if status == 0x0E => NOT_WORN,
        OppoSetting::Switch(..) if status == 0x01 => NOT_THERE,
        OppoSetting::NoiseControl(_)
        | OppoSetting::EqPreset(_)
        | OppoSetting::BassLevel(_)
        | OppoSetting::BassTone(..)
        | OppoSetting::Switch(..)
        | OppoSetting::Gesture(..)
        | OppoSetting::CustomEq(_) => REFUSED,
        OppoSetting::Find(_) => FIND_REFUSED,
    }
}

/// The GET that reads `setting` back; `None` for find my earbuds, which has no reading.
fn read_back(setting: OppoSetting, model: &'static OppoModel) -> Option<Request> {
    Some(match setting {
        OppoSetting::NoiseControl(_) => Request::NoiseControl,
        OppoSetting::EqPreset(_) => Request::EqPreset,
        OppoSetting::BassLevel(_) => Request::BassLevel,
        OppoSetting::BassTone(..) => Request::BassTones,
        OppoSetting::Switch(Feature::HearingProfile, _) => {
            Request::FeatureSwitches(&HEARING_PROFILE_QUERY)
        }
        OppoSetting::Switch(..) => Request::FeatureSwitches(model.features),
        OppoSetting::Gesture(..) => Request::Gestures,
        OppoSetting::CustomEq(_) => Request::CustomEqList,
        OppoSetting::Find(_) => return None,
    })
}

/// The reading a setting writes, with the value a report must show to confirm it.
trait Slot {
    /// Marks the write pending (`WriteState::request`).
    fn start(&mut self, now: Timestamp) -> Result<(), ApiError>;
    /// Whether the write still waits for the device.
    fn is_pending(&self) -> bool;
    /// Whether the device confirmed exactly the requested value.
    fn is_confirmed(&self) -> bool;
    /// The write ends without its value: not confirmed, beside what the device last reported.
    fn time_out(&mut self);
}

struct Target<'a, T> {
    reading: &'a mut Reading<WriteState<T>>,
    want: T,
    feature: &'static str,
}

impl<T: Clone + PartialEq> Slot for Target<'_, T> {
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

    fn time_out(&mut self) {
        update(self.reading, time_out);
    }
}

/// The slot of a custom curve, which is never written ([`request_for`] refuses it first), and of
/// find my earbuds, which has no reading ([`Session::find`] sends it without a slot): it never
/// starts, so nothing waits on it.
struct NeverWritten;

impl Slot for NeverWritten {
    fn start(&mut self, _now: Timestamp) -> Result<(), ApiError> {
        Err(ApiError::NotSupported {
            reason: CUSTOM_EQ_NOT_NAMED,
        })
    }

    fn is_pending(&self) -> bool {
        false
    }

    fn is_confirmed(&self) -> bool {
        false
    }

    fn time_out(&mut self) {}
}

/// The reading `setting` writes.
fn slot(o: &mut OppoReadings, setting: OppoSetting) -> Box<dyn Slot + '_> {
    fn target<'a, T: Clone + PartialEq + 'a>(
        reading: &'a mut Reading<WriteState<T>>,
        want: T,
        feature: &'static str,
    ) -> Box<dyn Slot + 'a> {
        Box::new(Target {
            reading,
            want,
            feature,
        })
    }
    match setting {
        OppoSetting::NoiseControl(mode) => target(&mut o.noise_control, mode, NOISE_CONTROL),
        OppoSetting::EqPreset(preset) => target(&mut o.eq_preset, preset, EQUALIZER),
        OppoSetting::BassLevel(level) => target(&mut o.bass_level, level, BASS_LEVEL),
        OppoSetting::BassTone(tone, level) => {
            // The other two stay as the earbuds last reported them.
            let known = o.bass_tones.value().map(|w| *w.shown());
            let nothing = Tones {
                low: 0,
                middle: 0,
                high: 0,
            };
            let want = known.unwrap_or(nothing).with(tone, level);
            target(&mut o.bass_tones, want, BASS_LEVEL)
        }
        OppoSetting::Switch(feature, on) => target(o.switch_mut(feature), on, feature.name()),
        OppoSetting::Gesture(side, gesture, action) => {
            target(o.gestures.get_mut(side, gesture), action, gesture.name())
        }
        OppoSetting::CustomEq(_) | OppoSetting::Find(_) => Box::new(NeverWritten),
    }
}

impl Session {
    /// One write: refuse it, or mark it pending, send the SET once, read the setting back, and
    /// answer when the device reports the value, refuses it, or 5 s have passed.
    pub(super) async fn set(
        &mut self,
        setting: Setting,
        reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
    ) -> Result<(), Stop> {
        let asked_as = self.by_name;
        // Frames waiting on the link are handled first, so none of them is taken for a report
        // on this write.
        if let Err(stop) = self.drain() {
            let _ = reply.send(Err(match stop {
                Stop::LinkLost | Stop::Silent => ApiError::NotConnected,
                Stop::Closed => ApiError::Shutdown,
            }));
            return Err(stop);
        }
        // One of them named another model than the change was asked for.
        let command = if asked_as.is_some() && self.by_name.or(self.model) != asked_as {
            refuse_change(SessionCommand::Set(setting, reply))
        } else {
            Some(SessionCommand::Set(setting, reply))
        };
        let Some(SessionCommand::Set(setting, reply)) = command else {
            return Ok(());
        };
        let setting = match self.own(setting) {
            Ok(setting) => setting,
            Err(error) => {
                let _ = reply.send(Err(error));
                return Ok(());
            }
        };
        if let OppoSetting::Find(action) = setting {
            return self.find(action, reply).await;
        }
        let preset = match self.preset_for_bass(setting).await? {
            Ok(preset) => preset,
            Err(error) => {
                let _ = reply.send(Err(error));
                return Ok(());
            }
        };
        let (model, request) = match self.begin(setting) {
            Ok(begun) => begun,
            Err(error) => {
                let _ = reply.send(Err(error));
                return Ok(());
            }
        };
        let due = Instant::now()
            .checked_add(CONFIRM_WINDOW)
            .unwrap_or_else(Instant::now);
        self.write = Some(PendingWrite { setting, reply });
        // No await since `begin`: the SET is the next thing that happens.
        self.refused = None;
        self.exchange(request, ACK_WAIT).await?;
        if let Some(status) = self.refused.take() {
            self.conclude(Some(ApiError::Refused {
                reason: refusal(setting, status),
            }));
            return Ok(());
        }
        self.read_back_until(setting, model, due).await?;
        if self.preset_changed_since(preset).await? {
            self.forget_bass();
            self.not_confirmed();
            return Ok(());
        }
        self.conclude(None);
        // Dual connection changed: the earbuds may have dropped or taken a device, so their list is
        // read again where this link reads it (bit 29), after the write is answered.
        if let OppoSetting::Switch(Feature::DualConnection, _) = setting
            && self.changed_as() == Some(model)
            && self.caps.as_ref().is_some_and(|c| c.has_bit(DUAL_HOSTS))
        {
            self.ask(Request::Hosts, REPLY_WAIT).await?;
        }
        Ok(())
    }

    /// Reads the setting back until the device reported it, or `due`.
    async fn read_back_until(
        &mut self,
        setting: OppoSetting,
        model: &'static OppoModel,
        due: Instant,
    ) -> Result<(), Stop> {
        while let Some(back) = read_back(setting, model)
            && !self.settled()
            && Instant::now() < due
        {
            let left = due.saturating_duration_since(Instant::now());
            self.send_held_stop().await?;
            self.drain()?;
            // Ended meanwhile: the earbuds are another model than this one.
            if self.write.is_none() {
                break;
            }
            self.exchange(back, left).await?;
            let again = Instant::now().checked_add(ASK_AGAIN).unwrap_or(due);
            self.pump_until(again.min(due), |s| s.settled() || s.stop_held().is_some())
                .await?;
        }
        Ok(())
    }

    /// Before a change of the bass: asks the earbuds which equalizer is in use, once everything else allows the change. The bass
    /// belongs to it, a person's own one too ([`bass_locked`]). `None` for every other setting.
    async fn preset_for_bass(
        &mut self,
        setting: OppoSetting,
    ) -> Result<Result<Option<u8>, ApiError>, Stop> {
        if !matches!(
            setting,
            OppoSetting::BassLevel(_) | OppoSetting::BassTone(..)
        ) {
            return Ok(Ok(None));
        }
        if let Err(error) = self.checked(setting) {
            return Ok(Err(error));
        }
        // An older answer is not the equalizer in use now.
        let shown_for = self.eq_id.take();
        let answered = self.ask(Request::EqPreset, REPLY_WAIT).await?;
        let Some(id) = self.eq_id.filter(|_| answered) else {
            return Ok(Err(ApiError::StateUnknown { feature: EQUALIZER }));
        };
        if shown_for.is_some_and(|old| old != id) {
            // The level on the page was that of another equalizer: `begin` finds none, and it is read again.
            self.forget_bass();
        }
        Ok(Ok(Some(id)))
    }

    /// After a confirmed change of the bass: whether another equalizer than `before` is in use now, or none was reported.
    async fn preset_changed_since(&mut self, before: Option<u8>) -> Result<bool, Stop> {
        if before.is_none() || self.write.is_none() {
            return Ok(false);
        }
        let same = self
            .exchange_until(Request::EqPreset, REPLY_WAIT, |_| false)
            .await?
            && self.eq_id == before;
        Ok(!same)
    }

    /// Find my earbuds: refused before any byte where it may not be sent, else sent once. Only the
    /// earbuds' acknowledgement with status 0 confirms it; another status refuses it; no answer, or
    /// one with no status byte, leaves it not confirmed. Nothing is sent again and no reading
    /// changes; the snapshot says what is known of the sound ([`super::find`]).
    pub(super) async fn find(
        &mut self,
        action: FindAction,
        reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
    ) -> Result<(), Stop> {
        let setting = OppoSetting::Find(action);
        let request = match self.find_request(setting) {
            Ok(request) => request,
            Err(error) => {
                let _ = reply.send(Err(error));
                return Ok(());
            }
        };
        self.refused = None;
        self.ack_status = None;
        let before = self.sound_asked(action);
        // A write that settles meanwhile does not end this wait.
        let answered = self.exchange_until(request, ACK_WAIT, |_| false).await?;
        self.refused = None;
        let outcome = match self.ack_status.take().filter(|_| answered) {
            Some(0) => Ok(WriteOutcome::Confirmed),
            Some(status) => Err(ApiError::Refused {
                reason: refusal(setting, status),
            }),
            None => Ok(WriteOutcome::NotConfirmed),
        };
        debug!(?outcome, "find finished");
        self.sound_answered(action, before, &outcome);
        let _ = reply.send(outcome);
        Ok(())
    }

    /// The request of find my earbuds, checked as [`Self::begin`] checks a write; nothing is marked.
    pub(super) fn find_request(&self, setting: OppoSetting) -> Result<Request, ApiError> {
        let Some(model) = self.model else {
            return Err(self.no_model());
        };
        let state = self.state.borrow();
        let Some(o) = state.oppo.as_ref() else {
            return Err(ApiError::StateUnknown {
                feature: "settings",
            });
        };
        request_for(setting, model, o, self.caps.as_ref(), None)
    }

    /// Why nothing is changed while no model of the table is known.
    fn no_model(&self) -> ApiError {
        match self.identity {
            Identity::NotInTable => ApiError::NotSupported {
                reason: match crate::oppo::speaker_of(&self.state.borrow()) {
                    Some(_) => SPEAKER_NOT_SUPPORTED,
                    None => NOT_IN_TABLE,
                },
            },
            Identity::Known | Identity::Unknown => match self.changed_as() {
                Some(_) => ApiError::NotSupported {
                    reason: FIND_NEEDS_THE_MODEL,
                },
                None => ApiError::StateUnknown { feature: "model" },
            },
        }
    }

    /// The OPPO setting inside `setting`; another brand's is refused.
    fn own(&self, setting: Setting) -> Result<OppoSetting, ApiError> {
        let model = self.model.map_or(FAMILY_LABEL, |m| m.name);
        match setting {
            Setting::Oppo(oppo) => Ok(oppo),
            Setting::Galaxy(_) => Err(ApiError::FeatureNotOnModel {
                feature: FEATURE_GALAXY,
                model,
            }),
            Setting::Pixel(_)
            | Setting::Nothing(_)
            | Setting::Soundcore(_)
            | Setting::Bose(_)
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
            | Setting::Gfps(_) => Err(ApiError::FeatureNotOnModel {
                feature: FEATURE_OTHER,
                model,
            }),
            Setting::Listening(_)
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
            | Setting::VoiceNotifications(_) => Err(ApiError::FeatureNotOnModel {
                feature: FEATURE_SONY,
                model,
            }),
        }
    }

    /// Whether a write of `setting` could begin now; nothing is marked.
    fn checked(&self, setting: OppoSetting) -> Result<(), ApiError> {
        let Some(model) = self.changed_as() else {
            return Err(self.no_model());
        };
        let state = self.state.borrow();
        let Some(o) = state.oppo.as_ref() else {
            return Err(ApiError::StateUnknown {
                feature: "settings",
            });
        };
        request_for(setting, model, o, self.caps.as_ref(), self.table.as_deref()).map(|_| ())
    }

    /// Checks the setting and, if it can be written, marks it pending, in one step.
    fn begin(&self, setting: OppoSetting) -> Result<(&'static OppoModel, Request), ApiError> {
        let Some(model) = self.changed_as() else {
            return Err(self.no_model());
        };
        let by_name = self.model.is_none();
        let now = self.clock.now();
        let mut result = Err(ApiError::StateUnknown {
            feature: "settings",
        });
        self.state.send_if_modified(|s| {
            let Some(o) = s.oppo.as_mut() else {
                return false;
            };
            let table = self.table.as_deref();
            if by_name && !fits(model, o, setting) {
                result = Err(ApiError::NotSupported {
                    reason: NOT_OF_THE_MODEL,
                });
                return false;
            }
            result =
                request_for(setting, model, o, self.caps.as_ref(), table).and_then(|request| {
                    slot(o, setting).start(now)?;
                    Ok((model, request))
                });
            result.is_ok()
        });
        debug!(ok = result.is_ok(), "write requested");
        result
    }

    /// Whether the write in flight no longer waits: the device reported its value, or one that
    /// cannot be read.
    pub(super) fn settled(&self) -> bool {
        let Some(write) = &self.write else {
            return true;
        };
        let mut settled = true;
        // Read-only: nothing is changed, so nobody is woken.
        self.state.send_if_modified(|s| {
            if let Some(o) = s.oppo.as_mut() {
                settled = !slot(o, write.setting).is_pending();
            }
            false
        });
        settled
    }

    /// Answers the write in flight. `refused` is the device's refusal.
    fn conclude(&mut self, refused: Option<ApiError>) {
        let Some(write) = self.write.take() else {
            return;
        };
        let mut confirmed = false;
        self.state.send_modify(|s| {
            if let Some(o) = s.oppo.as_mut() {
                let mut slot = slot(o, write.setting);
                confirmed = slot.is_confirmed();
                slot.time_out();
            }
        });
        let outcome = match refused {
            Some(refused) => Err(refused),
            None if confirmed => Ok(WriteOutcome::Confirmed),
            None => Ok(WriteOutcome::NotConfirmed),
        };
        debug!(?outcome, "write finished");
        let _ = write.reply.send(outcome);
    }

    /// The write in flight ends as not confirmed, whatever the earbuds reported.
    fn not_confirmed(&mut self) {
        if let Some(write) = self.write.take() {
            debug!("write finished: another equalizer is in use now");
            let _ = write.reply.send(Ok(WriteOutcome::NotConfirmed));
        }
    }

    /// The write in flight ends as not confirmed, now.
    pub(super) fn end_write_unconfirmed(&mut self) {
        self.conclude(None);
    }

    /// The write in flight is not confirmed: the session ends.
    pub(super) fn abandon_write(&mut self) {
        if let Some(write) = self.write.take() {
            let _ = write.reply.send(Ok(WriteOutcome::NotConfirmed));
        }
    }
}
