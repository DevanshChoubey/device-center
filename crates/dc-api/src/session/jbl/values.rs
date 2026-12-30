//! What the JBL session's settings are called and asked with, and how a reading changes.

use std::convert::Infallible;

use dc_core::{Battery, Freshness, Percent, ReadError, Reading, Timestamp, WriteState};
use dc_protocol::jbl::guard::encode;
use dc_protocol::jbl::messages::{Ear, Level, Request, TouchKeys, Unit, Unreadable, VoiceLevel};
use dc_protocol::jbl::models::JblModel;

use crate::jbl::{JblSetting, MODES_NOT_PROVEN, NOT_PROVEN};
use crate::{ApiError, Setting};

/// What the device reported last that goes back with a change.
#[derive(Debug, Clone, Copy)]
pub(super) struct Kept {
    /// The level of `VoiceAware`.
    pub(super) voice: VoiceLevel,
    /// What the touch controls of the left and the right earbud do.
    pub(super) touch: [Option<TouchKeys>; 2],
}

/// The request that makes `setting` on `model`; `None` when the device has not said what goes with it.
pub(super) fn set_request(model: &JblModel, setting: JblSetting, kept: Kept) -> Option<Request> {
    let touch = |ear, set| {
        let keys = TouchKeys::of(set, kept.touch, model.touch?)?;
        Some(Request::SetTouch(ear, keys))
    };
    Some(match setting {
        JblSetting::NoiseControl(v) => Request::SetNoiseMode(v),
        JblSetting::NoiseCancellingLevel(v) => Request::SetAncLevel(v),
        JblSetting::Equalizer(v) => Request::SetEqualizer(v),
        JblSetting::SpatialSound(v) => Request::SetSpatial(v),
        JblSetting::LowVolumeEqualizer(v) => Request::SetLowVolumeEq(v),
        JblSetting::VoicePrompts(v) => Request::SetVoicePrompts(v),
        JblSetting::VoiceAware(v) => v.request(kept.voice),
        JblSetting::Balance(v) => Request::SetBalance(v),
        JblSetting::PowerOff(v) => Request::SetPowerOff(v),
        JblSetting::AdaptiveNoiseCancelling(v) => Request::SetAdaptive(v),
        JblSetting::AutoCompensation(v) => Request::SetCompensation(v),
        JblSetting::AutoPlay(v) => Request::SetAutoPlay(v),
        JblSetting::LeftTouch(set) => touch(Ear::Left, set)?,
        JblSetting::RightTouch(set) => touch(Ear::Right, set)?,
    })
}

/// The request that reads `setting`.
pub(super) fn read_request(setting: JblSetting) -> Request {
    match setting {
        JblSetting::NoiseControl(_) => Request::NoiseMode,
        JblSetting::NoiseCancellingLevel(_) => Request::AncLevel,
        JblSetting::Equalizer(_) => Request::Equalizer,
        JblSetting::SpatialSound(_) => Request::Spatial,
        JblSetting::LowVolumeEqualizer(_) => Request::LowVolumeEq,
        JblSetting::VoicePrompts(_) => Request::VoicePrompts,
        JblSetting::VoiceAware(_) => Request::VoiceAware,
        JblSetting::Balance(_) => Request::Balance,
        JblSetting::PowerOff(_) => Request::Status,
        JblSetting::AdaptiveNoiseCancelling(_) => Request::Adaptive,
        JblSetting::AutoCompensation(_) => Request::Compensation,
        JblSetting::AutoPlay(_) => Request::AutoPlay,
        JblSetting::LeftTouch(_) | JblSetting::RightTouch(_) => Request::Touch,
    }
}

/// The command byte of `request`; `00`, which nothing refuses, when it cannot be built.
pub(super) fn command_of(model: &JblModel, request: Request) -> u8 {
    encode(model, request)
        .ok()
        .and_then(|bytes| bytes.get(1).copied())
        .unwrap_or_default()
}

/// What a setting is called inside a sentence.
pub(super) fn feature(setting: JblSetting) -> &'static str {
    match setting {
        JblSetting::NoiseControl(_) => "noise control",
        JblSetting::NoiseCancellingLevel(_) => "noise cancelling level",
        JblSetting::Equalizer(_) => "equalizer",
        JblSetting::SpatialSound(_) => "spatial sound",
        JblSetting::LowVolumeEqualizer(_) => "low-volume equalizer",
        JblSetting::VoicePrompts(_) => "voice prompts",
        JblSetting::VoiceAware(_) => "VoiceAware",
        JblSetting::Balance(_) => "balance",
        JblSetting::PowerOff(_) => "automatic power off",
        JblSetting::AdaptiveNoiseCancelling(_) => "adaptive noise cancelling",
        JblSetting::AutoCompensation(_) => "automatic compensation",
        JblSetting::AutoPlay(_) => "automatic play and pause",
        JblSetting::LeftTouch(_) | JblSetting::RightTouch(_) => "touch controls",
    }
}

/// The error for a setting that is not proven on the model.
pub(super) fn not_on_model(setting: JblSetting) -> ApiError {
    ApiError::NotSupported {
        reason: match setting {
            JblSetting::NoiseControl(_) => MODES_NOT_PROVEN,
            JblSetting::NoiseCancellingLevel(_)
            | JblSetting::Equalizer(_)
            | JblSetting::SpatialSound(_)
            | JblSetting::LowVolumeEqualizer(_)
            | JblSetting::VoicePrompts(_)
            | JblSetting::VoiceAware(_)
            | JblSetting::Balance(_)
            | JblSetting::PowerOff(_)
            | JblSetting::AdaptiveNoiseCancelling(_)
            | JblSetting::AutoCompensation(_)
            | JblSetting::AutoPlay(_)
            | JblSetting::LeftTouch(_)
            | JblSetting::RightTouch(_) => NOT_PROVEN,
        },
    }
}

/// The setting, if it is ours.
pub(super) fn own(setting: Setting, model: &'static JblModel) -> Result<JblSetting, ApiError> {
    let feature = match setting {
        Setting::Jbl(setting) => return Ok(setting),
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
        Setting::Galaxy(_) => "Galaxy Buds settings",
        Setting::Pixel(_)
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
        | Setting::Huawei(_)
        | Setting::Jabra(_) => "settings of another brand",
    };
    Err(ApiError::FeatureNotOnModel {
        feature,
        model: model.name,
    })
}

/// Marks the reading as waiting for `value`, if the device reported one on this link. `false`: it
/// reported this value already, so nothing needs to be sent.
pub(super) fn start<T: Clone + PartialEq>(
    reading: &mut Reading<WriteState<T>>,
    value: T,
    now: Timestamp,
    feature: &'static str,
) -> Result<bool, ApiError> {
    match reading {
        Reading::Value {
            value: state,
            freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
        } => {
            if matches!(state, WriteState::Confirmed(shown) if *shown == value) {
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
        Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        }
        | Reading::Unsupported { .. }
        | Reading::Error(_) => Err(ApiError::StateUnknown { feature }),
    }
}

pub(super) fn not_read_yet<T>(reading: &mut Reading<T>) {
    if matches!(reading, Reading::Error(_)) {
        *reading = Reading::Error(ReadError::NotReadYet);
    }
}

/// `shown`, which has no value, as a reading of another type.
pub(super) fn no_value<T>(shown: &Reading<Infallible>) -> Reading<T> {
    match shown {
        Reading::Value { value, .. } => match *value {},
        Reading::Unsupported { reason } => Reading::Unsupported {
            reason: reason.clone(),
        },
        Reading::Error(error) => Reading::Error(error.clone()),
    }
}

/// Nothing came: a value reported on this link stays, a reading still waiting is `shown`.
pub(super) fn unanswered<T>(reading: &mut Reading<T>, shown: &Reading<Infallible>) {
    if matches!(reading, Reading::Error(ReadError::NotReadYet)) {
        *reading = no_value(shown);
    }
}

pub(super) fn error_of(error: Unreadable) -> ReadError {
    ReadError::InvalidValue {
        what: error.what,
        raw: error.raw,
    }
}

pub(super) fn invalid<T>(error: Unreadable) -> Reading<T> {
    Reading::Error(error_of(error))
}

pub(super) fn raw_level(unit: Unit) -> u32 {
    match unit.level {
        Level::Percent(raw) | Level::Invalid(raw) => u32::from(raw),
        Level::NotReported => 0,
    }
}

pub(super) fn level(unit: Unit, freshness: Freshness) -> Reading<Battery> {
    let wrong = |raw: u8| {
        Reading::Error(ReadError::InvalidValue {
            what: "battery level",
            raw: u32::from(raw),
        })
    };
    match unit.level {
        Level::Percent(percent) => {
            Percent::new(percent).map_or(wrong(percent), |percent| Reading::Value {
                value: Battery {
                    percent,
                    charging: unit.charging,
                },
                freshness,
            })
        }
        Level::NotReported => Reading::Error(ReadError::NotReported),
        Level::Invalid(raw) => wrong(raw),
    }
}
