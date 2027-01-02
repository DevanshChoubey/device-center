//! How a report, a change and a missing answer show in the readings of a Huawei or Honor session.

use dc_core::{Battery, Freshness, Percent, ReadError, Reading, Timestamp, WriteState};
use dc_protocol::huawei::guard::Refusal;
use dc_protocol::huawei::models::OTHER_MODEL;

use crate::huawei::{Feature, HuaweiModel, HuaweiReadings, HuaweiSetting};
use crate::session::reading::{observe, time_out, update};
use crate::{ApiError, DeviceSnapshot, Setting};

/// Why the level is not shown in another mode.
pub(super) const ONLY_CANCELLING: &str = "available while noise cancelling is on";
/// The same where every change of the mode carries a level (`Second::Kept`).
pub(super) const NOT_SAID: &str = "available while noise cancelling is on. These earbuds have not \
    said their level since they connected, so a change of the mode sets it to Intelligent";
/// What a report means for the change in flight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Heard {
    /// It is about another setting, or none is in flight.
    Nothing,
    /// The value asked for.
    Wanted,
    /// Another value.
    Another,
}

/// The setting, if it is ours.
pub(super) fn own(
    setting: Setting,
    model: &'static HuaweiModel,
) -> Result<HuaweiSetting, ApiError> {
    let feature = match setting {
        Setting::Huawei(setting) => return Ok(setting),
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
        | Setting::VoiceNotifications(_) => "Sony headphone settings",
        Setting::Galaxy(_)
        | Setting::Pixel(_)
        | Setting::Nothing(_)
        | Setting::Soundcore(_)
        | Setting::Bose(_)
        | Setting::Gfps(_)
        | Setting::Oppo(_)
        | Setting::Cambridge(_)
        | Setting::Xiaomi(_)
        | Setting::Sennheiser(_)
        | Setting::Airpods(_)
        | Setting::Edifier(_)
        | Setting::Vivo(_)
        | Setting::Earbuds(_)
        | Setting::Jbl(_)
        | Setting::Jabra(_) => "settings of another brand",
    };
    Err(ApiError::FeatureNotOnModel {
        feature,
        model: model.name,
    })
}

/// A feature in the words of a refusal.
pub(super) const fn words(feature: Feature) -> &'static str {
    match feature {
        Feature::NoiseControl => "noise control",
        Feature::CancellingLevel => "noise cancelling level",
        Feature::InEar => "in-ear state",
        Feature::WearDetection => "wearing detection",
        Feature::LowLatency => "low latency",
        Feature::TouchControls => "touch controls",
        Feature::Equalizer => "equalizer",
        Feature::AiAwareness => "AI awareness",
        Feature::AwarenessTime => "time of AI awareness",
        Feature::DoubleTap => "double tap",
        Feature::Hold => "press and hold",
        Feature::HoldModes => "noise modes of press and hold",
        Feature::Gestures => "gesture",
    }
}

pub(super) fn refused(refusal: Refusal, feature: Feature) -> ApiError {
    match refusal {
        Refusal::NotOnModel(reason) => ApiError::Refused { reason },
        Refusal::Value(what) => ApiError::InvalidValue { what },
        Refusal::LevelUnknown => ApiError::StateUnknown {
            feature: words(feature),
        },
        Refusal::NotListed => ApiError::Refused {
            reason: "device-center does not send this command",
        },
    }
}

/// Marks the reading as waiting for `value`, if the device reported one on this link. `false` when
/// it is that value already, so nothing needs to be sent.
pub(super) fn start<T: Clone + PartialEq>(
    reading: &mut Reading<WriteState<T>>,
    value: T,
    now: Timestamp,
    feature: Feature,
) -> Result<bool, ApiError> {
    match reading {
        Reading::Value {
            value: state,
            freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
        } => {
            if *state == WriteState::Confirmed(value.clone()) {
                return Ok(false);
            }
            match state.clone().request(value, now) {
                Ok(pending) => {
                    *state = pending;
                    Ok(true)
                }
                Err(_) => Err(ApiError::WritePending),
            }
        }
        // The model has it, so only the level gets here, in another mode.
        Reading::Unsupported { .. } => Err(ApiError::Refused {
            reason: ONLY_CANCELLING,
        }),
        Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        }
        | Reading::Error(_) => Err(ApiError::StateUnknown {
            feature: words(feature),
        }),
    }
}

/// As [`start`], but a value that is shown already is waited for too, so that the caller asks the device before saying it is so.
pub(super) fn start_and_ask<T: Clone + PartialEq>(
    reading: &mut Reading<WriteState<T>>,
    value: T,
    now: Timestamp,
    feature: Feature,
) -> Result<bool, ApiError> {
    if let Reading::Value {
        value: state,
        freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
    } = reading
        && *state == WriteState::Confirmed(value.clone())
        && let Ok(pending) = state.clone().request(value.clone(), now)
    {
        *state = pending;
        return Ok(true);
    }
    start(reading, value, now, feature)
}

/// The device reported `value`: it confirms the change that asked for it, and keeps another waiting.
pub(super) fn report<T: Clone + PartialEq>(
    reading: &mut Reading<WriteState<T>>,
    value: T,
    now: Freshness,
    wanted: Option<T>,
) -> Heard {
    let heard = match wanted {
        None => Heard::Nothing,
        Some(wanted) if wanted == value => Heard::Wanted,
        Some(_) => Heard::Another,
    };
    match reading {
        Reading::Value {
            value: WriteState::Pending { last_confirmed, .. },
            freshness,
        } if heard == Heard::Another => {
            *last_confirmed = value;
            *freshness = now;
        }
        Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_) => {
            observe(reading, value, now);
        }
    }
    heard
}

/// The change was given up: not confirmed, with the value the device reported last.
pub(super) fn expire<T>(reading: &mut Reading<WriteState<T>>) {
    update(reading, time_out);
}

/// The earbuds are not the model their name says: what the model has cannot be read.
pub(super) fn other_model(h: &mut HuaweiReadings, model: &HuaweiModel) {
    fn no<T>(reading: &mut Reading<T>, lacks: Option<&str>) {
        if lacks.is_none() {
            *reading = Reading::Unsupported {
                reason: OTHER_MODEL.to_owned(),
            };
        }
    }
    no(&mut h.noise_control, model.lacks(Feature::NoiseControl));
    no(
        &mut h.cancelling_level,
        model.lacks(Feature::CancellingLevel),
    );
    for ear in &mut h.in_ear {
        no(&mut ear.reading, model.lacks(Feature::InEar));
    }
    no(&mut h.wear_detection, model.lacks(Feature::WearDetection));
    no(&mut h.low_latency, model.lacks(Feature::LowLatency));
    no(&mut h.touch_controls, model.lacks(Feature::TouchControls));
    no(&mut h.eq_preset, model.lacks(Feature::Equalizer));
    let r = &mut h.honor;
    no(&mut r.ai_awareness, model.lacks(Feature::AiAwareness));
    no(&mut r.awareness_time, model.lacks(Feature::AwarenessTime));
    no(&mut r.double_tap_left, model.lacks(Feature::DoubleTap));
    no(&mut r.double_tap_right, model.lacks(Feature::DoubleTap));
    no(&mut r.hold, model.lacks(Feature::Hold));
    no(&mut r.hold_modes, model.lacks(Feature::HoldModes));
    for one in &mut h.gestures {
        no(&mut one.reading, None);
    }
}

/// What failed on an earlier link, or was refused there, is not read yet, unless the model lacks it.
pub(super) fn not_read_yet<T>(reading: &mut Reading<T>, lacks: Option<&str>) {
    match reading {
        Reading::Error(_) | Reading::Unsupported { .. } if lacks.is_none() => {
            *reading = Reading::Error(ReadError::NotReadYet);
        }
        Reading::Value { .. } | Reading::Error(_) | Reading::Unsupported { .. } => {}
    }
}

/// Whether everything asked for on this link has an answer; which earbud is worn is never asked for.
pub(super) fn all_read(s: &DeviceSnapshot) -> bool {
    s.battery.iter().all(|part| read(&part.reading))
        && read(&s.firmware)
        && s.huawei.as_ref().is_none_or(|h| {
            read(&h.noise_control)
                && read(&h.cancelling_level)
                && read(&h.wear_detection)
                && read(&h.low_latency)
                && read(&h.touch_controls)
                && read(&h.eq_preset)
                && super::honor::all_read(&h.honor)
                && h.gestures.iter().all(|one| read(&one.reading))
        })
}

pub(super) fn read<T>(reading: &Reading<T>) -> bool {
    !matches!(
        reading,
        Reading::Error(ReadError::NotReadYet)
            | Reading::Value {
                freshness: Freshness::Stale { .. },
                ..
            }
    )
}

/// Nothing came: a value reported on this link stays, a reading still waiting is `why`.
pub(super) fn silent<T>(reading: &mut Reading<T>, why: ReadError) {
    if matches!(reading, Reading::Error(ReadError::NotReadYet)) {
        *reading = Reading::Error(why);
    }
}

pub(super) fn invalid<T>(what: &'static str, raw: u8) -> Reading<T> {
    Reading::Error(ReadError::InvalidValue {
        what,
        raw: u32::from(raw),
    })
}

pub(super) fn battery(level: u8, charging: Option<bool>, freshness: Freshness) -> Reading<Battery> {
    if level == 0 {
        return Reading::Error(ReadError::NotReported);
    }
    Percent::new(level).map_or(invalid("battery level", level), |percent| Reading::Value {
        value: Battery { percent, charging },
        freshness,
    })
}
