// Ported from BudsLink (https://github.com/maniacx/BudsLink), redmiBuds/redmiBudsSocket.js
// (`_parseBatteryInfo` :366-392, `_parseNoiseControl` :658-682, `_parseEqPreset` :711-725,
// `_parseLowLatency` :857-864, `_parseGestures` :931), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Expressions also found in Gadgetbridge (AGPL-3.0); see NOTICE.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The values of the Xiaomi session: a setting's meaning, a battery byte, and how a reading turns
//! into an error.

use dc_core::{Battery, Freshness, Percent, ReadError, Reading, WriteState};
use dc_protocol::xiaomi::messages::{Cell, Config, GestureKind};

use crate::session::reading::update;
use crate::xiaomi::{EqPreset, Gesture, GestureAction, NoiseControl, XiaomiReadings};

/// A setting's value, named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Parsed {
    EqPreset(EqPreset),
    LowLatency(bool),
    AutoNoise(bool),
    AutoAnswer(bool),
    /// The mode, and the raw byte of its level if the earbuds sent one.
    NoiseControl(NoiseControl, Option<u8>),
    Gestures(Vec<Gesture>),
}

/// The meaning of a setting's value.
pub(super) fn parse(config: Config, value: &[u8]) -> Result<Parsed, ReadError> {
    let invalid = |what, raw: Option<&u8>| ReadError::InvalidValue {
        what,
        raw: u32::from(raw.copied().unwrap_or(0)),
    };
    match (config, value) {
        (Config::EqPreset, [p]) => Ok(Parsed::EqPreset(EqPreset::of(*p))),
        (Config::EqPreset, other) => Err(invalid("equalizer preset", other.first())),
        (Config::LowLatency, [on @ (0 | 1)]) => Ok(Parsed::LowLatency(*on == 1)),
        (Config::LowLatency, other) => Err(invalid("low latency setting", other.first())),
        (Config::AutoNoise, [on @ (0 | 1)]) => Ok(Parsed::AutoNoise(*on == 1)),
        (Config::AutoNoise, other) => Err(invalid("automatic noise cancelling", other.first())),
        (Config::AutoAnswer, [on @ (0 | 1)]) => Ok(Parsed::AutoAnswer(*on == 1)),
        (Config::AutoAnswer, other) => Err(invalid("auto answer setting", other.first())),
        (Config::NoiseControl, [mode, rest @ ..]) => Ok(Parsed::NoiseControl(
            NoiseControl::of(*mode),
            rest.first().copied(),
        )),
        (Config::NoiseControl, []) => Err(invalid("noise control mode", None)),
        (Config::Gestures, groups) if groups.len() % 3 == 0 => {
            let gestures = groups
                .as_chunks::<3>()
                .0
                .iter()
                .filter_map(|[kind, left, right]| {
                    // A slot of no known kind is skipped, as the vendor app does.
                    let kind = GestureKind::from_wire(*kind)?;
                    Some(Gesture {
                        kind,
                        left: GestureAction::of(*left),
                        right: GestureAction::of(*right),
                    })
                });
            Ok(Parsed::Gestures(gestures.collect()))
        }
        (Config::Gestures, other) => Err(ReadError::InvalidValue {
            what: "gesture list length",
            raw: u32::try_from(other.len()).unwrap_or(u32::MAX),
        }),
    }
}

pub(super) fn set_error(x: &mut XiaomiReadings, config: Config, why: &ReadError) {
    match config {
        Config::Gestures => x.gestures = Reading::Error(why.clone()),
        Config::EqPreset => x.eq_preset = Reading::Error(why.clone()),
        Config::NoiseControl => {
            x.noise_control = Reading::Error(why.clone());
            error_unless_unsupported(&mut x.noise_level, why);
        }
        Config::AutoNoise => x.auto_noise = Reading::Error(why.clone()),
        Config::AutoAnswer => x.auto_answer = Reading::Error(why.clone()),
        Config::LowLatency => x.low_latency = Reading::Error(why.clone()),
    }
}

pub(super) fn not_read_yet<T>(reading: &mut Reading<T>) {
    if matches!(reading, Reading::Error(_)) {
        *reading = Reading::Error(ReadError::NotReadYet);
    }
}

/// A reading still waiting on this link has no reply; a value read on it stays.
pub(super) fn no_reply<T>(reading: &mut Reading<T>) {
    unanswered(reading, &ReadError::NoReply);
}

/// A reading still waiting on this link gets `why` as its answer; a value read on it stays.
pub(super) fn unanswered<T>(reading: &mut Reading<T>, why: &ReadError) {
    update(reading, |old| match old {
        Reading::Error(_)
        | Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        } => Reading::Error(why.clone()),
        other @ (Reading::Value {
            freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
            ..
        }
        | Reading::Unsupported { .. }) => other,
    });
}

/// Every setting reading still waiting on this link gets `why`.
pub(super) fn settings_unanswered(x: &mut XiaomiReadings, why: &ReadError) {
    unanswered(&mut x.noise_control, why);
    unanswered(&mut x.noise_level, why);
    unanswered(&mut x.auto_noise, why);
    unanswered(&mut x.auto_answer, why);
    unanswered(&mut x.eq_preset, why);
    unanswered(&mut x.low_latency, why);
    unanswered(&mut x.gestures, why);
}

pub(super) fn error_unless_unsupported<T>(reading: &mut Reading<T>, why: &ReadError) {
    update(reading, |old| match old {
        unsupported @ Reading::Unsupported { .. } => unsupported,
        Reading::Value { .. } | Reading::Error(_) => Reading::Error(why.clone()),
    });
}

pub(super) fn level(cell: Cell, freshness: Freshness) -> Reading<Battery> {
    match cell {
        Cell::Level { percent, charging } => match Percent::new(percent) {
            Some(percent) => Reading::Value {
                value: Battery {
                    percent,
                    charging: Some(charging),
                },
                freshness,
            },
            None => Reading::Error(ReadError::InvalidValue {
                what: "battery level",
                raw: u32::from(percent),
            }),
        },
        Cell::NotReported => Reading::Error(ReadError::NotReported),
        Cell::Invalid(raw) => Reading::Error(ReadError::InvalidValue {
            what: "battery level",
            raw: u32::from(raw),
        }),
    }
}

/// The write state of a reading, if it holds a value read on this link.
pub(super) fn current<T: Clone>(reading: &Reading<WriteState<T>>) -> Option<WriteState<T>> {
    match reading {
        Reading::Value {
            value,
            freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
        } => Some(value.clone()),
        Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        }
        | Reading::Unsupported { .. }
        | Reading::Error(_) => None,
    }
}
