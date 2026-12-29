// Ported from BudsLink (https://github.com/maniacx/BudsLink), boseBuds/boseBudsSocket.js (the
// setters :635-1067) and boseBudsDevice.js (`_setCustomEq` :1137-1142), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! What a Bose write is: the checks before it, the requests it sends, and the reading it changes.
//! Nothing here talks to the device; [`super::write`] sends the plan and judges the reports.

use dc_core::{Freshness, Reading, Timestamp, WriteState};
use dc_protocol::bose::guard::Refusal;
use dc_protocol::bose::messages::{
    AnrMode, Cnc, EqBand, MessageError, Request, Sidetone, SpatialMode, VoicePrompts,
    encode_request,
};
use dc_protocol::bose::models::BoseModel;
use dc_protocol::bose::own::Own;

use crate::ApiError;
use crate::bose_offer::{change_off, language_listed, prompt_switch_off};
use crate::bose_snapshot::{AudioMode, BoseReadings, BoseSetting, Has, audio_mode};
use crate::session::bose::values::NOT_READ_YET;
use crate::session::reading::{fail, reopen, waiting_since};

/// Why a setting the device has no reading for cannot be written.
const NOT_REPORTED: &str =
    "this device does not report this setting, so a change could not be confirmed";

/// Feature names in [`ApiError::StateUnknown`] and [`ApiError::FeatureNotOnModel`] (lower case,
/// they sit inside a sentence).
const ANR: &str = "noise reduction";
const NOISE_CANCELLING: &str = "noise cancelling";
const AUDIO_MODE: &str = "audio mode";
const EQUALIZER: &str = "equalizer";
const SPATIAL: &str = "spatial audio";
const MULTIPOINT: &str = "multipoint";
const SIDETONE: &str = "sidetone";
const AUTO_ANSWER: &str = "auto answer";
const AUTO_PAUSE: &str = "auto pause";
const AUTO_TRANSPARENCY: &str = "auto transparency";
const VOICE_PROMPTS: &str = "voice prompts";
const AUTO_POWER_OFF: &str = "auto power off";
const SETTING: &str = "this setting";
const SHORTCUT: &str = "shortcut";

/// What the device must report for a write to count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Target {
    Anr(AnrMode),
    Cnc(Cnc),
    Eq(Vec<EqBand>),
    AudioMode(AudioMode),
    Spatial(SpatialMode),
    Multipoint(bool),
    Sidetone(Sidetone),
    AutoAnswer(bool),
    AutoPause(bool),
    AutoTransparency(bool),
    VoicePrompts(VoicePrompts),
    AutoPowerOff(u8),
    Own(Own, bool),
    /// The button and its action.
    Shortcut(u8, u8),
}

/// A write that can be sent: its requests in order, and what must be reported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Plan {
    /// The SET (or, for the equalizer, one SET per changed band, or one GET if none changed; two to
    /// switch noise cancelling on at a level).
    pub(super) requests: Vec<Request>,
    /// The value the device must report.
    pub(super) target: Target,
}

/// A write the protocol refuses to encode.
fn refusal(error: &MessageError, model: &'static str) -> ApiError {
    match error {
        MessageError::NotOnModel { what } => ApiError::FeatureNotOnModel {
            feature: what,
            model,
        },
        MessageError::OutOfRange { what, .. } => ApiError::InvalidValue { what },
        // Decoding errors and encoding failures never come from a request this module builds;
        // each is still named for what it is.
        MessageError::TooShort { .. } | MessageError::BadLength { .. } => ApiError::InvalidValue {
            what: "setting (wrong length)",
        },
        MessageError::BadUtf8 { .. } => ApiError::InvalidValue {
            what: "setting (text is not valid UTF-8)",
        },
        MessageError::Refused(Refusal::Disabled { reason }) => ApiError::NotSupported { reason },
        MessageError::Refused(Refusal::NeverSent { .. } | Refusal::NotListed { .. })
        | MessageError::Frame(_) => ApiError::InvalidValue {
            what: "setting (does not fit a frame)",
        },
    }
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
            reason: NOT_REPORTED,
        }),
        Reading::Error(_) => Err(ApiError::StateUnknown { feature }),
    }
}

fn lacks(model: &BoseModel, has: bool, feature: &'static str) -> Result<(), ApiError> {
    if has {
        Ok(())
    } else {
        Err(ApiError::FeatureNotOnModel {
            feature,
            model: model.name,
        })
    }
}

/// Checks `setting` against the model and the readings and builds its requests. Nothing is sent
/// and nothing is changed.
///
/// A part of a setting left `None` keeps what the device last reported, taken from a `Live` or
/// `Snapshot` value only (plan call 8).
///
/// # Errors
/// - [`ApiError::FeatureNotOnModel`] when the model lacks the feature.
/// - [`ApiError::NotSupported`] when the wire guard turns the change off on this model: what
///   [`crate::bose::bose_support`] tells a front end.
/// - [`ApiError::NotSupported`] when the device errored its GET for this setting.
/// - [`ApiError::StateUnknown`] when the reading is stale or has no value.
/// - [`ApiError::InvalidValue`] for a value outside its range, a language the device does not
///   list, or a battery announcement on a device that did not report support for it.
/// - [`ApiError::WritePending`] when a write to this setting waits for the device.
#[expect(clippy::too_many_lines, reason = "one arm per setting")]
pub(super) fn plan_write(
    setting: BoseSetting,
    current: &BoseReadings,
    model: &'static BoseModel,
) -> Result<Plan, ApiError> {
    if let Some(reason) = change_off(model, setting.feature()) {
        return Err(ApiError::NotSupported { reason });
    }
    let has = Has::of(model);
    let (requests, target) = match setting {
        BoseSetting::Anr(mode) => {
            lacks(model, has.anr, ANR)?;
            usable(&current.anr, ANR)?;
            (vec![Request::SetAnr(mode)], Target::Anr(mode))
        }
        BoseSetting::NoiseCancelling { level, enabled } => {
            lacks(model, has.noise_cancelling, NOISE_CANCELLING)?;
            let kept = *usable(&current.noise_cancelling, NOISE_CANCELLING)?.shown();
            if level.is_none() && enabled.is_none() {
                return Err(ApiError::InvalidValue {
                    what: "noise cancelling (nothing to change)",
                });
            }
            let next = Cnc {
                level: level.unwrap_or(kept.level),
                enabled: enabled.unwrap_or(kept.enabled),
            };
            // While it is off the device keeps its level, whatever is asked (see below).
            if !next.enabled && next.level != kept.level {
                return Err(ApiError::InvalidValue {
                    what: "noise cancelling level (it changes only while noise cancelling is on)",
                });
            }
            let request = Request::SetCnc {
                level: next.level,
                enabled: next.enabled,
            };
            // Observed on a Noise Cancelling Headphones 700 (bosectl NOTES.md :79-86, 67386bf):
            // switching on ignores the level and recalls a stored one; the same request again,
            // now that it is on, sets the level. Both are always part of this one change: the
            // second goes out once the first is answered with "on", never because no answer came.
            let requests = if next.enabled && !kept.enabled {
                vec![request, request]
            } else {
                vec![request]
            };
            (requests, Target::Cnc(next))
        }
        BoseSetting::AudioMode(index) => {
            lacks(model, has.audio_mode, AUDIO_MODE)?;
            usable(&current.audio_mode, AUDIO_MODE)?;
            (
                vec![Request::SelectAudioMode(index)],
                Target::AudioMode(audio_mode(model, index)),
            )
        }
        BoseSetting::Eq(gains) => {
            lacks(model, has.eq, EQUALIZER)?;
            let mut next = usable(&current.eq, EQUALIZER)?.shown().clone();
            let mut requests = Vec::new();
            for (band, (index, given)) in next.iter_mut().zip((0_u8..).zip(gains)) {
                let Some(gain) = given else { continue };
                if !(band.min..=band.max).contains(&gain) {
                    return Err(ApiError::InvalidValue {
                        what: "equalizer gain",
                    });
                }
                if band.gain != gain {
                    band.gain = gain;
                    requests.push(Request::SetEqBand { band: index, gain });
                }
            }
            if requests.is_empty() {
                // Nothing differs: ask for the value, and confirm from the reply (plan call 7).
                requests.push(Request::GetEq);
            }
            (requests, Target::Eq(next))
        }
        BoseSetting::Spatial(mode) => {
            lacks(model, has.spatial, SPATIAL)?;
            usable(&current.spatial, SPATIAL)?;
            (vec![Request::SetSpatial(mode)], Target::Spatial(mode))
        }
        BoseSetting::Multipoint(on) => {
            lacks(model, has.multipoint, MULTIPOINT)?;
            usable(&current.multipoint, MULTIPOINT)?;
            (vec![Request::SetMultipoint(on)], Target::Multipoint(on))
        }
        BoseSetting::Sidetone(value) => {
            lacks(model, has.sidetone, SIDETONE)?;
            usable(&current.sidetone, SIDETONE)?;
            (vec![Request::SetSidetone(value)], Target::Sidetone(value))
        }
        BoseSetting::AutoAnswer(on) => {
            lacks(model, has.auto_answer, AUTO_ANSWER)?;
            usable(&current.auto_answer, AUTO_ANSWER)?;
            (vec![Request::SetAutoAnswer(on)], Target::AutoAnswer(on))
        }
        BoseSetting::AutoPause(on) => {
            lacks(model, has.auto_pause, AUTO_PAUSE)?;
            usable(&current.auto_pause, AUTO_PAUSE)?;
            (vec![Request::SetAutoPause(on)], Target::AutoPause(on))
        }
        BoseSetting::AutoTransparency(on) => {
            lacks(model, has.auto_transparency, AUTO_TRANSPARENCY)?;
            usable(&current.auto_transparency, AUTO_TRANSPARENCY)?;
            (
                vec![Request::SetAutoTransparency(on)],
                Target::AutoTransparency(on),
            )
        }
        BoseSetting::VoicePrompts {
            enabled,
            language,
            battery_announce,
        } => {
            lacks(model, has.voice_prompts, VOICE_PROMPTS)?;
            let kept = *usable(&current.voice_prompts, VOICE_PROMPTS)?.shown();
            if let Some(on) = enabled
                && on != kept.enabled
                && let Some(reason) = prompt_switch_off(model, &kept)
            {
                return Err(ApiError::NotSupported { reason });
            }
            let language = language.unwrap_or(kept.language);
            if !language_listed(language, kept.supported) {
                return Err(ApiError::InvalidValue {
                    what: "voice prompt language",
                });
            }
            // An announcement can only be asked for on a device that reported support for it.
            let announce = match (battery_announce, kept.battery_announce) {
                (Some(_), None) => {
                    return Err(ApiError::InvalidValue {
                        what: "voice prompt battery announcement",
                    });
                }
                (Some(asked), Some(_)) => Some(asked),
                (None, kept) => kept,
            };
            let next = VoicePrompts {
                enabled: enabled.unwrap_or(kept.enabled),
                language,
                supported: kept.supported,
                battery_announce: announce,
                may_switch: kept.may_switch,
            };
            (
                vec![Request::SetVoicePrompts {
                    enabled: next.enabled,
                    language: next.language,
                    battery_announce: next.battery_announce,
                }],
                Target::VoicePrompts(next),
            )
        }
        BoseSetting::AutoPowerOff(minutes) => {
            lacks(model, has.auto_power_off, AUTO_POWER_OFF)?;
            usable(&current.auto_power_off, AUTO_POWER_OFF)?;
            (
                vec![Request::SetAutoPowerOff(minutes)],
                Target::AutoPowerOff(minutes),
            )
        }
        BoseSetting::Own(own, on) => own_write(own, on, current)?,
        BoseSetting::Shortcut(button, action) => shortcut_write(button, action, current)?,
    };
    // The model's table and ranges are the protocol's to judge; the frames are not kept.
    for request in &requests {
        encode_request(request, model).map_err(|error| refusal(&error, model.name))?;
    }
    Ok(Plan { requests, target })
}

/// A setting the device never told of.
const NOT_THERE: ApiError = ApiError::NotSupported {
    reason: "this device does not have this setting",
};

/// One message sets every switch of the function, so each of them must have a current value.
fn own_write(
    own: Own,
    on: bool,
    current: &BoseReadings,
) -> Result<(Vec<Request>, Target), ApiError> {
    if !current.own.contains_key(&own) {
        return Err(NOT_THERE);
    }
    let mut kept = 0;
    for (other, reading) in &current.own {
        if other.function() == own.function() && *usable(reading, SETTING)?.shown() {
            kept |= other.bit();
        }
    }
    let request = Request::SetOwn { own, on, kept };
    Ok((vec![request], Target::Own(own, on)))
}

fn shortcut_write(
    button: u8,
    action: u8,
    current: &BoseReadings,
) -> Result<(Vec<Request>, Target), ApiError> {
    let told = current.shortcuts.iter().find(|s| s.button == button);
    let shortcut = told.ok_or(NOT_THERE)?;
    usable(&shortcut.action, SHORTCUT)?;
    // Only what the device itself lists.
    if !shortcut.offered.contains(&action) {
        return Err(ApiError::InvalidValue {
            what: "what the button does",
        });
    }
    let request = Request::SetShortcut {
        button,
        press: shortcut.press,
        action,
    };
    Ok((vec![request], Target::Shortcut(button, action)))
}

/// The reading a target writes, with the value a report must show to confirm it.
pub(super) trait Slot {
    /// Marks the write pending (`WriteState::request`).
    fn start(&mut self, now: Timestamp) -> Result<(), ApiError>;
    /// Whether the device confirmed exactly the requested value.
    fn is_confirmed(&self) -> bool;
    /// When the pending write was sent, for [`Self::reopen`].
    fn waiting_since(&self) -> Option<Timestamp>;
    /// What was just applied is not the answer: the write waits again.
    fn reopen(&mut self, since: Timestamp);
    /// The write ends without its value: not confirmed, beside what the device last reported.
    fn fail(&mut self);
}

struct Slotted<'a, T> {
    reading: &'a mut Reading<WriteState<T>>,
    want: T,
    feature: &'static str,
}

impl<T: Clone + PartialEq> Slot for Slotted<'_, T> {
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

    fn is_confirmed(&self) -> bool {
        matches!(
            &*self.reading,
            Reading::Value { value: WriteState::Confirmed(reported), .. }
                if *reported == self.want
        )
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

/// A button that is not in the readings: `plan_write` refuses it, so nothing waits on it.
struct Gone;

impl Slot for Gone {
    fn start(&mut self, _: Timestamp) -> Result<(), ApiError> {
        Err(NOT_THERE)
    }

    fn is_confirmed(&self) -> bool {
        false
    }

    fn waiting_since(&self) -> Option<Timestamp> {
        None
    }

    fn reopen(&mut self, _: Timestamp) {}

    fn fail(&mut self) {}
}

fn slotted<'a, T: Clone + PartialEq + 'a>(
    reading: &'a mut Reading<WriteState<T>>,
    want: T,
    feature: &'static str,
) -> Box<dyn Slot + 'a> {
    Box::new(Slotted {
        reading,
        want,
        feature,
    })
}

/// The reading a target writes.
pub(super) fn slot<'a>(b: &'a mut BoseReadings, target: &Target) -> Box<dyn Slot + 'a> {
    match target {
        Target::Anr(v) => slotted(&mut b.anr, *v, ANR),
        Target::Cnc(v) => slotted(&mut b.noise_cancelling, *v, NOISE_CANCELLING),
        Target::Eq(v) => slotted(&mut b.eq, v.clone(), EQUALIZER),
        Target::AudioMode(v) => slotted(&mut b.audio_mode, *v, AUDIO_MODE),
        Target::Spatial(v) => slotted(&mut b.spatial, *v, SPATIAL),
        Target::Multipoint(v) => slotted(&mut b.multipoint, *v, MULTIPOINT),
        Target::Sidetone(v) => slotted(&mut b.sidetone, *v, SIDETONE),
        Target::AutoAnswer(v) => slotted(&mut b.auto_answer, *v, AUTO_ANSWER),
        Target::AutoPause(v) => slotted(&mut b.auto_pause, *v, AUTO_PAUSE),
        Target::AutoTransparency(v) => slotted(&mut b.auto_transparency, *v, AUTO_TRANSPARENCY),
        Target::VoicePrompts(v) => slotted(&mut b.voice_prompts, *v, VOICE_PROMPTS),
        Target::AutoPowerOff(v) => slotted(&mut b.auto_power_off, *v, AUTO_POWER_OFF),
        Target::Own(own, v) => {
            let reading = b.own.entry(*own).or_insert(NOT_READ_YET);
            slotted(reading, *v, SETTING)
        }
        Target::Shortcut(button, action) => {
            match b.shortcuts.iter_mut().find(|s| s.button == *button) {
                Some(shortcut) => slotted(&mut shortcut.action, *action, SHORTCUT),
                None => Box::new(Gone),
            }
        }
    }
}
