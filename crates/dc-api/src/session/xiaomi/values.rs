// Ported from BudsLink (https://github.com/maniacx/BudsLink), redmiBudsSocket.js (_parseVidPID
// :419-420, _parseBatteryInfo :366-392, _parseNoiseControl :658-682, _parseGestures :931-990,
// _parseSpatialAudioState :890-897, config replies :566-640), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Raw bytes to typed readings, through the model's tables (plan calls 7 and 8).

use dc_core::{Battery, Freshness, Part, PartReading, Percent, ReadError, Reading, WriteState};
use dc_protocol::xiaomi::messages::{
    BoolConfig, ConfigReply, ConfigType, battery_byte, eq_gain_from_wire, noise_cycle_bits,
};
use dc_protocol::xiaomi::models::{
    GestureAction, GestureKind, Immersive, NcStrength, NoiseMode, XiaomiCaps, XiaomiModel,
};

use crate::DeviceSnapshot;
use crate::session::galaxy::Visitor;
use crate::session::reading::observe;
use crate::xiaomi_snapshot::{
    ModeStrength, SidePair, Spatial, XiaomiNoise, XiaomiNoiseCycle, XiaomiReadings, visit_xiaomi,
};

/// A pass over every reading the session owns: the batteries, the firmware and the Xiaomi
/// readings.
pub(super) fn visit(s: &mut DeviceSnapshot, v: &mut impl Visitor) {
    for part in &mut s.battery {
        v.reading(&mut part.reading);
    }
    v.reading(&mut s.firmware);
    if let Some(x) = s.xiaomi.as_mut() {
        visit_xiaomi(x, v);
    }
}

fn invalid<T>(what: &'static str, raw: u8) -> Reading<T> {
    Reading::Error(ReadError::InvalidValue {
        what,
        raw: u32::from(raw),
    })
}

/// Sets `reading` to the value `result` holds, as the device's confirmed value, or to the error.
fn put<T>(
    reading: &mut Reading<WriteState<T>>,
    result: Result<T, ReadError>,
    freshness: Freshness,
) {
    match result {
        Ok(value) => observe(reading, value, freshness),
        Err(error) => *reading = Reading::Error(error),
    }
}

fn invalid_err(what: &'static str, raw: u8) -> ReadError {
    ReadError::InvalidValue {
        what,
        raw: u32::from(raw),
    }
}

/// An on/off byte: `00` or `01`, else invalid (plan call 7).
fn on_off(what: &'static str, raw: u8) -> Result<bool, ReadError> {
    match raw {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(invalid_err(what, raw)),
    }
}

/// The battery of one part from its byte of the device info or a report.
fn battery_of(byte: u8, freshness: Freshness) -> Reading<Battery> {
    match battery_byte(byte) {
        Ok(None) => Reading::Error(ReadError::NotReported),
        Ok(Some((level, charging))) => match Percent::new(level) {
            Some(percent) => Reading::Value {
                value: Battery {
                    percent,
                    charging: Some(charging),
                },
                freshness,
            },
            None => invalid("battery level", byte),
        },
        Err(_) => invalid("battery level", byte),
    }
}

/// Applies the three battery bytes (left, right, case) to the parts the model reports.
pub(super) fn apply_battery(
    s: &mut DeviceSnapshot,
    model: &XiaomiModel,
    bytes: [u8; 3],
    freshness: Freshness,
) {
    let [left, right, case] = bytes;
    s.battery = model
        .parts
        .iter()
        .map(|part| {
            let byte = match part {
                // Battery 1 is the left bud (`_parseBatteryInfo` :387).
                Part::Left | Part::Single => left,
                Part::Right => right,
                Part::Case => case,
            };
            PartReading {
                part: *part,
                reading: battery_of(byte, freshness),
            }
        })
        .collect();
}

/// The noise control of a `(mode, strength)` pair through the model's tables
/// (`_parseNoiseControl` :658-682). `None` when the model has no noise control.
pub(super) fn noise(
    model: &XiaomiModel,
    mode: u8,
    strength: u8,
) -> Option<Result<XiaomiNoise, ReadError>> {
    let caps = &model.caps;
    if caps.noise_modes.is_empty() {
        return None;
    }
    let mode = caps.noise_modes.value(mode);
    let strength = match mode {
        NoiseMode::Off | NoiseMode::Unknown(_) => Ok(ModeStrength::NotApplicable),
        NoiseMode::NoiseCancelling => match caps.nc_strength {
            NcStrength::None => Ok(ModeStrength::NotApplicable),
            NcStrength::Named(table) => Ok(ModeStrength::Nc(table.value(strength))),
            NcStrength::Level { max } if strength > max => {
                Err(invalid_err("noise-cancelling level", strength))
            }
            NcStrength::Level { .. } => Ok(ModeStrength::NcLevel(strength)),
        },
        NoiseMode::Transparency => {
            if caps.transparency.is_empty() {
                Ok(ModeStrength::NotApplicable)
            } else {
                Ok(ModeStrength::Transparency(
                    caps.transparency.value(strength),
                ))
            }
        }
    };
    Some(strength.map(|strength| XiaomiNoise { mode, strength }))
}

/// A noise-control pair from a run info, a report, a notify or a config reply.
pub(super) fn apply_noise(
    x: &mut XiaomiReadings,
    model: &XiaomiModel,
    pair: (u8, u8),
    freshness: Freshness,
) {
    if let Some(result) = noise(model, pair.0, pair.1) {
        put(&mut x.noise_control, result, freshness);
    }
}

/// The two in-ear bits of a notify (`0x08` left, `0x04` right).
pub(super) fn apply_in_ear(
    x: &mut XiaomiReadings,
    model: &XiaomiModel,
    byte: u8,
    freshness: Freshness,
) {
    if model.caps.in_ear {
        x.in_ear = Reading::Value {
            value: SidePair {
                left: byte & 0x08 != 0,
                right: byte & 0x04 != 0,
            },
            freshness,
        };
    }
}

fn cycle(bits: u8) -> Result<XiaomiNoiseCycle, ReadError> {
    match noise_cycle_bits(bits) {
        Ok(b) => Ok(XiaomiNoiseCycle {
            off: b & 0x01 != 0,
            transparency: b & 0x02 != 0,
            noise_cancelling: b & 0x04 != 0,
        }),
        Err(_) => Err(invalid_err("noise cycle", bits)),
    }
}

fn spatial(model: &XiaomiModel, raw: u8) -> Option<Result<Spatial, ReadError>> {
    match model.caps.immersive {
        Immersive::None | Immersive::Plain => None,
        Immersive::HeadTracking { .. } => Some(Ok(match raw {
            0x02 => Spatial::Off,
            0x03 => Spatial::On,
            0x0B => Spatial::OnWithHeadTracking,
            other => Spatial::Unknown(other),
        })),
    }
}

/// The gestures of a reply, in the model's kind order. Kinds the model lacks are skipped
/// (upstream logs them, :986); kinds it has that the reply lacks keep their previous value when it is current on this link.
fn gestures(
    model: &XiaomiModel,
    reply: &[(u8, u8, u8)],
    previous: Option<&[(GestureKind, SidePair<GestureAction>)]>,
) -> Vec<(GestureKind, SidePair<GestureAction>)> {
    model
        .caps
        .gestures
        .iter()
        .filter_map(|(kind, table)| {
            let from_reply = reply
                .iter()
                .find(|(t, _, _)| *t == kind.wire())
                .map(|(_, l, r)| SidePair {
                    left: table.value(*l),
                    right: table.value(*r),
                });
            from_reply
                .or_else(|| {
                    previous
                        .and_then(|p| p.iter().find(|(k, _)| k == kind))
                        .map(|(_, v)| *v)
                })
                .map(|v| (*kind, v))
        })
        .collect()
}

/// A bool config reply, for the models that have the feature.
fn apply_bool(
    x: &mut XiaomiReadings,
    caps: &XiaomiCaps,
    which: BoolConfig,
    raw: u8,
    freshness: Freshness,
) {
    let (has, reading, what) = match which {
        BoolConfig::AdaptiveNc => (
            caps.adaptive_nc,
            &mut x.adaptive_nc,
            "adaptive noise cancelling",
        ),
        BoolConfig::AutoAnswer => (caps.auto_answer, &mut x.auto_answer, "auto answer"),
        BoolConfig::DualConnection => (
            caps.dual_connection,
            &mut x.dual_connection,
            "dual connection",
        ),
        BoolConfig::AdaptiveSound => (caps.adaptive_sound, &mut x.adaptive_sound, "adaptive sound"),
        BoolConfig::LowLatency => (caps.low_latency, &mut x.low_latency, "low latency"),
    };
    if has {
        put(reading, on_off(what, raw), freshness);
    }
}

/// The ten custom EQ gains of a reply, each through `eq_gain_from_wire`.
fn custom_eq(raw: &[u8; 10]) -> Result<[i8; 10], ReadError> {
    let gains = raw
        .iter()
        .map(|wire| eq_gain_from_wire(*wire).map_err(|_| invalid_err("custom EQ gain", *wire)))
        .collect::<Result<Vec<i8>, ReadError>>()?;
    <[i8; 10]>::try_from(gains).map_err(|_| invalid_err("custom EQ gain", 0))
}

/// Applies a config reply. A reply for a feature the model lacks changes nothing.
pub(super) fn apply_config(
    x: &mut XiaomiReadings,
    model: &XiaomiModel,
    reply: &ConfigReply,
    freshness: Freshness,
) {
    let caps = &model.caps;
    match reply {
        ConfigReply::NoiseControl { mode, strength } => {
            apply_noise(x, model, (*mode, *strength), freshness);
        }
        ConfigReply::Bool(which, raw) => apply_bool(x, caps, *which, *raw, freshness),
        ConfigReply::EqPreset(raw) if !caps.eq.is_empty() => {
            put(&mut x.eq_preset, Ok(caps.eq.value(*raw)), freshness);
        }
        ConfigReply::CustomEq(raw) if caps.custom_eq() => {
            put(&mut x.custom_eq, custom_eq(raw), freshness);
        }
        ConfigReply::Gestures(triples) if !caps.gestures.is_empty() => {
            // A kind the reply lacks keeps its value only while that value is current on this
            // link: the table carries one freshness, so an older value must not borrow the new
            // reply's (review I4).
            let previous = match &x.gestures {
                Reading::Value {
                    value,
                    freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
                } => Some(value.shown().clone()),
                Reading::Value {
                    freshness: Freshness::Stale { .. },
                    ..
                }
                | Reading::Unsupported { .. }
                | Reading::Error(_) => None,
            };
            let value = gestures(model, triples, previous.as_deref());
            put(&mut x.gestures, Ok(value), freshness);
        }
        ConfigReply::NoiseCycle { left, right } if caps.noise_cycle => {
            let both =
                cycle(*left).and_then(|l| cycle(*right).map(|r| SidePair { left: l, right: r }));
            put(&mut x.noise_cycle, both, freshness);
        }
        ConfigReply::SpatialState(raw) => {
            if let Some(result) = spatial(model, *raw) {
                put(&mut x.immersive, result, freshness);
            }
        }
        ConfigReply::PlainImmersive(raw) if matches!(caps.immersive, Immersive::Plain) => {
            let result = on_off("immersive sound", *raw)
                .map(|on| if on { Spatial::On } else { Spatial::Off });
            put(&mut x.immersive, result, freshness);
        }
        ConfigReply::SpatialScene(raw) => {
            if let Immersive::HeadTracking {
                scenes: Some(table),
            } = caps.immersive
            {
                put(&mut x.spatial_scene, Ok(table.value(*raw)), freshness);
            }
        }
        // A reply for a feature the model lacks, or one we do not use (the serial is never kept).
        ConfigReply::EqPreset(_)
        | ConfigReply::CustomEq(_)
        | ConfigReply::Gestures(_)
        | ConfigReply::NoiseCycle { .. }
        | ConfigReply::PlainImmersive(_)
        | ConfigReply::Serial { .. }
        | ConfigReply::Unknown { .. } => {}
    }
}

/// Marks `reading` as one the device answered with something unreadable. A reading the model
/// does not have stays as it is.
fn unreadable_reply<T>(reading: &mut Reading<T>, what: &'static str, raw: u8) {
    if !matches!(reading, Reading::Unsupported { .. }) {
        *reading = invalid(what, raw);
    }
}

/// A GET reply for `config` that did not decode: the reading it was for is an invalid value, not
/// "not read yet" and not "no reply" (the cross-brand ruling; ours, not upstream's).
pub(super) fn apply_undecodable(x: &mut XiaomiReadings, config: ConfigType, raw: u8) {
    match config {
        ConfigType::Anc => unreadable_reply(&mut x.noise_control, "noise control reply", raw),
        ConfigType::AdaptiveAnc => {
            unreadable_reply(&mut x.adaptive_nc, "adaptive noise cancelling reply", raw);
        }
        ConfigType::AutoAnswer => unreadable_reply(&mut x.auto_answer, "auto answer reply", raw),
        ConfigType::DualConnection => {
            unreadable_reply(&mut x.dual_connection, "dual connection reply", raw);
        }
        ConfigType::AdaptiveSound => {
            unreadable_reply(&mut x.adaptive_sound, "adaptive sound reply", raw);
        }
        ConfigType::LowLatency => unreadable_reply(&mut x.low_latency, "low latency reply", raw),
        ConfigType::EqPreset => unreadable_reply(&mut x.eq_preset, "equalizer reply", raw),
        ConfigType::EqCurve => unreadable_reply(&mut x.custom_eq, "custom equalizer reply", raw),
        ConfigType::Gestures => unreadable_reply(&mut x.gestures, "gestures reply", raw),
        ConfigType::LongGestures => unreadable_reply(&mut x.noise_cycle, "noise cycle reply", raw),
        ConfigType::SpatialState | ConfigType::SpatialAudio => {
            unreadable_reply(&mut x.immersive, "immersive sound reply", raw);
        }
        ConfigType::SpatialScene => {
            unreadable_reply(&mut x.spatial_scene, "immersive sound scene reply", raw);
        }
        // Configs we never ask for, or do not use: nothing to say.
        ConfigType::SerialNumber | ConfigType::RingMyBuds | ConfigType::Unknown(_) => {}
    }
}
