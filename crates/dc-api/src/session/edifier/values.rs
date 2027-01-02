//! How the Edifier session turns bytes into readings and a change into a waiting one.

use dc_core::{Battery, Freshness, Percent, ReadError, Reading, WriteState};
use dc_protocol::edifier::catalog::Choices;
use dc_protocol::edifier::messages::{Ldac, Level};

use super::Begin;
use crate::edifier::EdifierSetting;
use crate::{ApiError, Setting};

/// The value a byte of the model stands for, or the reading that says why there is none.
pub(super) fn chosen<T: Copy + PartialEq>(
    choices: Option<Choices<T>>,
    byte: Result<u8, usize>,
    what: &'static str,
    length: &'static str,
) -> Result<T, Reading<WriteState<T>>> {
    let raw = byte.map_err(|len| bad_length(length, len))?;
    choices
        .and_then(|c| c.value(raw))
        .ok_or(Reading::Error(ReadError::InvalidValue {
            what,
            raw: u32::from(raw),
        }))
}

/// The LDAC setting of an answer.
pub(super) fn ldac(byte: Result<u8, usize>, freshness: Freshness) -> Reading<Ldac> {
    match byte {
        Ok(raw) => Ldac::of(raw).map_or(
            Reading::Error(ReadError::InvalidValue {
                what: "LDAC setting",
                raw: u32::from(raw),
            }),
            |value| Reading::Value { value, freshness },
        ),
        Err(len) => bad_length("LDAC setting length", len),
    }
}

pub(super) fn bad_length<T>(what: &'static str, len: usize) -> Reading<T> {
    Reading::Error(ReadError::InvalidValue {
        what,
        raw: u32::try_from(len).unwrap_or(u32::MAX),
    })
}

/// The setting, if it is ours.
pub(super) fn own(setting: Setting, model: &'static str) -> Result<EdifierSetting, ApiError> {
    let feature = match setting {
        Setting::Edifier(setting) => return Ok(setting),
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
        | Setting::Vivo(_)
        | Setting::Earbuds(_)
        | Setting::Huawei(_)
        | Setting::Jbl(_)
        | Setting::Jabra(_) => "settings of another brand",
    };
    Err(ApiError::FeatureNotOnModel { feature, model })
}

/// Marks the reading as waiting for `value`, if the device reported one on this link; a value it
/// reported already needs nothing sent. `None` when the device has none we can read.
pub(super) fn start<T: Copy + PartialEq>(
    reading: &mut Reading<WriteState<T>>,
    wanted: T,
    now: dc_core::Timestamp,
    feature: &'static str,
) -> Option<Result<Begin, ApiError>> {
    Some(match reading {
        Reading::Value {
            value,
            freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
        } => {
            if *value == WriteState::Confirmed(wanted) {
                return Some(Ok(Begin::AlreadySo));
            }
            match value.clone().request(wanted, now) {
                Ok(pending) => {
                    *value = pending;
                    Ok(Begin::Send)
                }
                Err(_) => Err(ApiError::WritePending),
            }
        }
        // Another group: its mode bytes mean something else, so nothing is sent.
        Reading::Unsupported { .. } => return None,
        Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        }
        | Reading::Error(_) => Err(ApiError::StateUnknown { feature }),
    })
}

/// As [`start`], but a value that is reported already is waited for too, so that the device is asked before it is called so.
pub(super) fn start_and_ask<T: Copy + PartialEq>(
    reading: &mut Reading<WriteState<T>>,
    wanted: T,
    now: dc_core::Timestamp,
    feature: &'static str,
) -> Option<Result<Begin, ApiError>> {
    let begun = start(reading, wanted, now, feature)?;
    if matches!(begun, Ok(Begin::AlreadySo))
        && let Reading::Value { value, .. } = reading
        && let Ok(pending) = value.clone().request(wanted, now)
    {
        *value = pending;
        return Some(Ok(Begin::Send));
    }
    Some(begun)
}

/// The device reported `reported`, and the write keeps waiting.
pub(super) fn keep_pending<T>(reading: &mut Reading<WriteState<T>>, reported: T, now: Freshness) {
    if let Reading::Value {
        value: WriteState::Pending { last_confirmed, .. },
        freshness,
    } = reading
    {
        *last_confirmed = reported;
        *freshness = now;
    }
}

pub(super) fn not_read_yet<T>(reading: &mut Reading<T>) {
    if matches!(reading, Reading::Error(_)) {
        *reading = Reading::Error(ReadError::NotReadYet);
    }
}

/// Nothing came: a value reported on this link stays, a reading still waiting is `NoReply`.
pub(super) fn no_reply<T>(reading: &mut Reading<T>) {
    if matches!(reading, Reading::Error(ReadError::NotReadYet)) {
        *reading = Reading::Error(ReadError::NoReply);
    }
}

pub(super) fn reading(level: Level, freshness: Freshness) -> Reading<Battery> {
    let invalid = |raw: u8| {
        Reading::Error(ReadError::InvalidValue {
            what: "battery level",
            raw: u32::from(raw),
        })
    };
    match level {
        Level::Percent(percent) => {
            Percent::new(percent).map_or(invalid(percent), |percent| Reading::Value {
                value: Battery {
                    percent,
                    charging: None,
                },
                freshness,
            })
        }
        Level::NotReported => Reading::Error(ReadError::NotReported),
        Level::Invalid(raw) => invalid(raw),
    }
}

/// What was read, where the change that waits is given up before it is sent: nothing waits any more.
pub(super) fn settle<T>(reading: &mut Reading<WriteState<T>>, value: T, freshness: Freshness) {
    *reading = Reading::Value {
        value: WriteState::Confirmed(value),
        freshness,
    };
}
