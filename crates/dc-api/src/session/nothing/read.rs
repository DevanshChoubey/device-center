// Ported from BudsLink (https://github.com/maniacx/BudsLink), nothingBuds/nothingBudsSocket.js
// (_processBattery :456-500, _parseEnhancedBass :735-746, the reply handlers :190-270), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! What a decoded Nothing message does to the snapshot, and what a missing, short or unmappable
//! reply turns a reading into.
//!
//! Our rules, not upstream's:
//! - A value the device reports and the model's table does not list is `Error(InvalidValue)` with
//!   the raw byte, never mapped to a default (cross-brand ruling, 2026-12-01).
//! - A reply that does not decode becomes `Error(InvalidValue)` when the reading has no value yet;
//!   a reading that holds a value keeps it, with the time it was read.
//! - A request that got no reply in time makes a reading that was never read on this link
//!   `Error(NoReply)`: one not read at all, or a stale value of an earlier link (a value that
//!   stays stale for the whole link would refuse writes and hold `dcx status` at its settle
//!   limit).
//! - A bud or the case at 0 is `Error(NotReported)`; a part the reply leaves out is too. The one
//!   battery of a headphone at 0 is 0%.

use dc_core::{Battery, Freshness, Part, Percent, ReadError, Reading, WriteState};
use dc_protocol::nothing::frame::Frame;
use dc_protocol::nothing::guard;
use dc_protocol::nothing::hosts;
use dc_protocol::nothing::message::{self, BatteryLevel, Message, MessageError, kind};
use dc_protocol::nothing::models::NothingModel;
use tracing::debug;

use super::write::bass_met;
use dc_protocol::nothing::message::POWER_OFF_MINUTES;

use crate::DeviceSnapshot;
use crate::nothing::{EnhancedBass, NothingReadings};
use crate::session::reading::{observe, observe_as};

/// One thing the session reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Feature {
    Battery,
    Firmware,
    Eq,
    InEar,
    Latency,
    PowerOff,
    PersonalizedAnc,
    Noise,
    Bass,
    Spatial,
    Dual,
    CustomEq,
    Gestures,
    PairedDevices,
}

impl Feature {
    /// In the order upstream asks for them after the model is known
    /// (`_onModelInitialized`, `nothingBudsSocket.js:295-332`), then ours. The requests upstream
    /// makes for the serial number and the clock are never sent.
    pub(super) const IN_ORDER: [Feature; 14] = [
        Feature::Battery,
        Feature::Eq,
        Feature::Firmware,
        Feature::InEar,
        Feature::Latency,
        Feature::PowerOff,
        Feature::PersonalizedAnc,
        Feature::Noise,
        Feature::Bass,
        Feature::Spatial,
        Feature::Dual,
        Feature::CustomEq,
        Feature::Gestures,
        Feature::PairedDevices,
    ];

    /// The wire guard's name for this; `None` for what every model answers alike.
    pub(super) fn guarded(self) -> Option<guard::Feature> {
        match self {
            Self::Battery | Self::Firmware => None,
            Self::Eq => Some(guard::Feature::Eq),
            Self::InEar => Some(guard::Feature::InEar),
            Self::Latency => Some(guard::Feature::Latency),
            Self::PowerOff => Some(guard::Feature::PowerOff),
            Self::PersonalizedAnc => Some(guard::Feature::PersonalizedAnc),
            Self::Noise => Some(guard::Feature::Noise),
            Self::Bass => Some(guard::Feature::Bass),
            Self::Spatial => Some(guard::Feature::Spatial),
            Self::Dual => Some(guard::Feature::Multipoint),
            Self::CustomEq => Some(guard::Feature::CustomEq),
            Self::Gestures => Some(guard::Feature::Gestures),
            Self::PairedDevices => Some(guard::Feature::PairedDevices),
        }
    }

    /// Why this is turned off on the model, if it is.
    pub(super) fn off(self, model: &NothingModel) -> Option<&'static str> {
        self.guarded().and_then(|f| guard::off(model, f))
    }

    /// The request that reads this, when the model has the feature and it is not turned off there.
    pub(super) fn request(self, model: &NothingModel) -> Option<message::Request> {
        use message::Request;
        if self.off(model).is_some() {
            return None;
        }
        let caps = model.caps;
        match self {
            Self::Battery => Some(Request::Battery),
            Self::Firmware => Some(Request::Firmware),
            Self::Eq if model.eq.0.is_empty() => None,
            Self::Eq => Some(Request::Eq {
                listening_mode: caps.eq_listening_mode_type,
            }),
            Self::InEar => caps.in_ear_detection.then_some(Request::InEar),
            Self::Latency => caps.low_latency.then_some(Request::Latency),
            Self::PowerOff => caps.power_off.then_some(Request::PowerOff),
            Self::PersonalizedAnc => caps.personalized_anc.then_some(Request::PersonalizedAnc),
            Self::Noise => (!model.noise.is_empty()).then_some(Request::Anc),
            Self::Bass => caps.enhanced_bass.map(|_| Request::Bass),
            Self::Spatial => caps.spatial_audio.then_some(Request::Spatial),
            Self::Dual => caps.dual_connection.then_some(Request::Dual),
            // In no model table: `off` above decides.
            Self::CustomEq => Some(Request::CustomEq),
            Self::Gestures => Some(Request::Gestures),
            Self::PairedDevices => Some(Request::PairedDevices),
        }
    }

    /// What the reading is called in an invalid-value error.
    fn what(self) -> &'static str {
        match self {
            Self::Battery => "battery level",
            Self::Firmware => "firmware version",
            Self::Eq => "equalizer preset",
            Self::InEar => "in-ear detection",
            Self::Latency => "low latency mode",
            Self::PowerOff => "power-off timer",
            Self::PersonalizedAnc => "personalised noise cancelling",
            Self::Noise => "noise control",
            Self::Bass => "enhanced bass",
            Self::Spatial => "spatial audio",
            Self::Dual => "multipoint",
            Self::CustomEq => "custom equalizer curve",
            Self::Gestures => "gestures",
            Self::PairedDevices => "paired devices",
        }
    }

    /// Which feature a message type carries; `None` for a type the app does not read (and for the
    /// model reply, which the session handles itself).
    pub(super) fn of_kind(kind_: u16) -> Option<Self> {
        match kind_ {
            kind::BATTERY_RET | kind::BATTERY_PUSH => Some(Self::Battery),
            kind::FIRMWARE_RET => Some(Self::Firmware),
            kind::ANC_RET | kind::ANC_PUSH | kind::ANC_PUSH_LOW => Some(Self::Noise),
            kind::PERSONALIZED_ANC_RET => Some(Self::PersonalizedAnc),
            kind::EQ_RET | kind::LISTENING_MODE_RET => Some(Self::Eq),
            kind::BASS_RET | kind::BASS_STATE => Some(Self::Bass),
            kind::LATENCY_RET | kind::LATENCY_STATE => Some(Self::Latency),
            kind::POWER_OFF_RET => Some(Self::PowerOff),
            kind::IN_EAR_RET => Some(Self::InEar),
            kind::SPATIAL_RET => Some(Self::Spatial),
            kind::DUAL_RET | kind::DUAL_PUSH => Some(Self::Dual),
            kind::CUSTOM_EQ_RET => Some(Self::CustomEq),
            kind::GESTURES_RET => Some(Self::Gestures),
            kind::DUAL_DEVICES_RET => Some(Self::PairedDevices),
            _ => None,
        }
    }

    /// The payload index of the byte that decides the value, for the raw kept in an error.
    fn raw_index(self) -> usize {
        match self {
            Self::InEar => 2,
            Self::Noise | Self::Bass => 1,
            Self::Battery
            | Self::Firmware
            | Self::Eq
            | Self::Latency
            | Self::PowerOff
            | Self::PersonalizedAnc
            | Self::Spatial
            | Self::Dual
            | Self::CustomEq
            | Self::Gestures
            | Self::PairedDevices => 0,
        }
    }
}

/// When [`fill`] replaces a reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum When {
    /// Only a reading nothing has answered on this link yet: not read, or a value of an earlier
    /// link that this one has not re-read (stale).
    Unread,
    /// Any reading that has no value.
    NoValue,
    /// Whatever it holds: the device reported something that cannot be shown.
    Always,
}

fn fill<T>(reading: &mut Reading<T>, when: When, error: ReadError) {
    let hit = match reading {
        // The model lacks the feature: nothing about it can go wrong.
        Reading::Unsupported { .. } => false,
        Reading::Error(old) => when != When::Unread || *old == ReadError::NotReadYet,
        Reading::Value { freshness, .. } => match when {
            When::Always => true,
            When::Unread => matches!(freshness, Freshness::Stale { .. }),
            When::NoValue => false,
        },
    };
    if hit {
        *reading = Reading::Error(error);
    }
}

fn invalid(feature: Feature, raw: u32) -> ReadError {
    ReadError::InvalidValue {
        what: feature.what(),
        raw,
    }
}

/// Every reading of `feature` becomes `error` where `when` allows.
fn fill_feature(s: &mut DeviceSnapshot, feature: Feature, when: When, error: &ReadError) {
    match feature {
        Feature::Battery => {
            for part in &mut s.battery {
                fill(&mut part.reading, when, error.clone());
            }
        }
        Feature::Firmware => fill(&mut s.firmware, when, error.clone()),
        Feature::Eq => on_nothing(s, |n| fill(&mut n.eq_preset, when, error.clone())),
        Feature::InEar => on_nothing(s, |n| fill(&mut n.in_ear_detection, when, error.clone())),
        Feature::Latency => on_nothing(s, |n| fill(&mut n.low_latency, when, error.clone())),
        Feature::PowerOff => on_nothing(s, |n| fill(&mut n.power_off, when, error.clone())),
        Feature::PersonalizedAnc => {
            on_nothing(s, |n| fill(&mut n.personalized_anc, when, error.clone()));
        }
        Feature::Noise => on_nothing(s, |n| fill(&mut n.noise_control, when, error.clone())),
        Feature::Bass => on_nothing(s, |n| fill(&mut n.enhanced_bass, when, error.clone())),
        Feature::Spatial => on_nothing(s, |n| fill(&mut n.spatial_audio, when, error.clone())),
        Feature::Dual => on_nothing(s, |n| fill(&mut n.multipoint, when, error.clone())),
        Feature::CustomEq => on_nothing(s, |n| fill(&mut n.custom_eq, when, error.clone())),
        Feature::Gestures => on_nothing(s, |n| fill(&mut n.gestures, when, error.clone())),
        Feature::PairedDevices => {
            on_nothing(s, |n| fill(&mut n.paired_devices, when, error.clone()));
        }
    }
}

fn on_nothing(s: &mut DeviceSnapshot, f: impl FnOnce(&mut NothingReadings)) {
    if let Some(n) = s.nothing.as_mut() {
        f(n);
    }
}

/// The request for `feature` got no reply in time: a reading never read says so.
pub(super) fn no_reply(s: &mut DeviceSnapshot, feature: Feature) {
    fill_feature(s, feature, When::Unread, &ReadError::NoReply);
}

/// A reply of `kind_` with `payload` did not decode: the reading says why unless it holds a value.
pub(super) fn bad_reply(s: &mut DeviceSnapshot, kind_: u16, payload: &[u8], error: MessageError) {
    let Some(feature) = Feature::of_kind(kind_) else {
        return;
    };
    // A device answers a read it does not support with an empty payload: it reported nothing.
    if payload.is_empty() {
        fill_feature(s, feature, When::NoValue, &ReadError::NotReported);
        return;
    }
    let raw = match error {
        MessageError::TooShort { len, .. } => u32::try_from(len).unwrap_or(u32::MAX),
        MessageError::UnknownPart { id } => u32::from(id),
        // The byte that is wrong is on or off, not the level.
        MessageError::InvalidValue { .. }
            if feature == Feature::Bass && payload.first() > Some(&1) =>
        {
            payload.first().map_or(0, |byte| u32::from(*byte))
        }
        MessageError::InvalidValue { .. } => payload
            .get(feature.raw_index())
            .map_or(0, |byte| u32::from(*byte)),
    };
    fill_feature(s, feature, When::NoValue, &invalid(feature, raw));
}

/// After the last request: nothing may stay "not read yet" for the rest of the link. A reading
/// the init did not manage to ask for is a missing reply.
pub(super) fn settle(s: &mut DeviceSnapshot) {
    for feature in Feature::IN_ORDER {
        no_reply(s, feature);
    }
}

/// Sets a readable value, unless the model lacks the feature (the reading stays `Unsupported`).
fn put<T: PartialEq>(reading: &mut Reading<WriteState<T>>, value: T, freshness: Freshness) {
    if !matches!(reading, Reading::Unsupported { .. }) {
        observe(reading, value, freshness);
    }
}

fn core_part(part: message::Part) -> Part {
    match part {
        message::Part::Left => Part::Left,
        message::Part::Right => Part::Right,
        message::Part::Case => Part::Case,
        message::Part::Single => Part::Single,
    }
}

fn battery_reading(part: Part, level: BatteryLevel, freshness: Freshness) -> Reading<Battery> {
    // A bud or the case at 0 is not there; the one battery of a headphone at 0 is 0%.
    if level.percent == 0 && part != Part::Single {
        return Reading::Error(ReadError::NotReported);
    }
    match Percent::new(level.percent) {
        Some(percent) => Reading::Value {
            value: Battery {
                percent,
                charging: Some(level.charging),
            },
            freshness,
        },
        None => Reading::Error(ReadError::InvalidValue {
            what: Feature::Battery.what(),
            raw: u32::from(level.percent),
        }),
    }
}

fn apply_battery(
    s: &mut DeviceSnapshot,
    model: &NothingModel,
    levels: &[(message::Part, BatteryLevel)],
    freshness: Freshness,
) {
    for part in crate::nothing::parts(model) {
        let reading = levels
            .iter()
            .rev()
            .find(|(p, _)| core_part(*p) == *part)
            .map_or(Reading::Error(ReadError::NotReported), |(_, level)| {
                battery_reading(*part, *level, freshness)
            });
        if let Some(entry) = s.battery.iter_mut().find(|entry| entry.part == *part) {
            entry.reading = reading;
        }
    }
}

/// Decodes `frame` as `model` means it: where the enhanced bass level is disputed, only on or off is
/// read (rule A1), and the level byte goes to the debug log for a later capture to settle.
pub(super) fn decoded(
    model: Option<&NothingModel>,
    frame: &Frame,
) -> Result<Message, MessageError> {
    if Feature::of_kind(frame.kind) == Some(Feature::Bass)
        && model.is_some_and(guard::bass_level_disputed)
    {
        debug!(level_byte = ?frame.payload.get(1), "enhanced bass level not known on this model");
        return message::bass_switch(frame);
    }
    message::decode(frame)
}

/// The equalizer preset with this number. A number whose preset is disputed on this model is not named
/// (rule A: never a guess).
fn apply_eq(s: &mut DeviceSnapshot, model: &NothingModel, raw: u8, freshness: Freshness) {
    match model
        .eq
        .mode(raw)
        .filter(|preset| guard::preset_off(model, *preset).is_none())
    {
        Some(preset) => on_nothing(s, |n| put(&mut n.eq_preset, preset, freshness)),
        None => fill_feature(
            s,
            Feature::Eq,
            When::Always,
            &invalid(Feature::Eq, u32::from(raw)),
        ),
    }
}

/// Applies a decoded message that carries a reading. `freshness` is `Snapshot` for the reply to
/// our request and `Live` for a push.
/// A number that is not one of the app's is not shown as a value, and so not written over.
fn apply_power_off(s: &mut DeviceSnapshot, standby: bool, minutes: u16, freshness: Freshness) {
    if POWER_OFF_MINUTES.contains(&minutes) {
        on_nothing(s, |n| {
            n.power_off_standby = Some(standby);
            put(&mut n.power_off, minutes, freshness);
        });
    } else {
        let error = invalid(Feature::PowerOff, u32::from(minutes));
        fill_feature(s, Feature::PowerOff, When::Always, &error);
    }
}

pub(super) fn apply(
    s: &mut DeviceSnapshot,
    model: &NothingModel,
    message: Message,
    freshness: Freshness,
) {
    match message {
        Message::Battery(levels) => apply_battery(s, model, &levels, freshness),
        Message::Firmware(text) if text.is_empty() => {
            fill_feature(
                s,
                Feature::Firmware,
                When::Always,
                &invalid(Feature::Firmware, 0),
            );
        }
        Message::Firmware(text) => {
            s.firmware = Reading::Value {
                value: text,
                freshness,
            };
        }
        Message::Anc(raw) => match model.noise.mode(raw) {
            Some(mode) => on_nothing(s, |n| put(&mut n.noise_control, mode, freshness)),
            None => fill_feature(
                s,
                Feature::Noise,
                When::Always,
                &invalid(Feature::Noise, u32::from(raw)),
            ),
        },
        Message::Eq(raw) => apply_eq(s, model, raw, freshness),
        Message::Bass { on, level } => match model.caps.enhanced_bass {
            Some(cap) if level <= cap => on_nothing(s, |n| {
                if !matches!(n.enhanced_bass, Reading::Unsupported { .. }) {
                    let value = EnhancedBass {
                        enabled: on,
                        level: Some(level),
                    };
                    observe_as(&mut n.enhanced_bass, value, freshness, |want, got| {
                        bass_met(*want, *got)
                    });
                }
            }),
            // Above the model's highest level, or a model that has no enhanced bass at all.
            Some(_) | None => fill_feature(
                s,
                Feature::Bass,
                When::Always,
                &invalid(Feature::Bass, u32::from(level)),
            ),
        },
        Message::BassSwitch(enabled) => on_nothing(s, |n| {
            put(
                &mut n.enhanced_bass,
                EnhancedBass {
                    enabled,
                    level: None,
                },
                freshness,
            );
        }),
        Message::Latency(on) => on_nothing(s, |n| put(&mut n.low_latency, on, freshness)),
        Message::PowerOff { standby, minutes } => apply_power_off(s, standby, minutes, freshness),
        Message::InEar(on) => on_nothing(s, |n| put(&mut n.in_ear_detection, on, freshness)),
        Message::PersonalizedAnc(on) => {
            on_nothing(s, |n| put(&mut n.personalized_anc, on, freshness));
        }
        Message::Spatial(on) => on_nothing(s, |n| put(&mut n.spatial_audio, on, freshness)),
        Message::Dual(on) => on_nothing(s, |n| put(&mut n.multipoint, on, freshness)),
        Message::CustomEq(curve) => on_nothing(s, |n| put(&mut n.custom_eq, curve, freshness)),
        Message::Gestures(table) => on_nothing(s, |n| put(&mut n.gestures, table, freshness)),
        Message::PairedDevices { list, more } => on_nothing(s, |n| {
            if !matches!(n.paired_devices, Reading::Unsupported { .. }) {
                n.paired_devices = Reading::Value {
                    value: hosts::named(model.id, list, more),
                    freshness,
                };
            }
        }),
        // The session handles the model reply; a type the app does not read changes nothing.
        Message::Model(_) | Message::Unknown { .. } => {}
    }
}

#[cfg(test)]
mod tests {
    use dc_core::{DeviceId, Timestamp};
    use dc_protocol::nothing::models::model_by_id;

    use super::*;
    use crate::nothing::{NothingEq, NothingNoise, set_identity};

    fn ear() -> (DeviceSnapshot, &'static NothingModel) {
        // derived-upstream: deviceConfigs/NothingEar.js (B171), c7d169b, via the model table.
        let model = model_by_id(0xB171).unwrap();
        let mut s = DeviceSnapshot::not_connected(DeviceId::from_bytes([1; 16]), None, None, None);
        crate::nothing::apply(&mut s, None, &ReadError::NotReadYet);
        set_identity(&mut s, model);
        (s, model)
    }

    fn live() -> Freshness {
        Freshness::Live {
            received_at: Timestamp::from_millis(9),
        }
    }

    fn raw_of<T>(reading: &Reading<T>) -> Option<u32> {
        match reading {
            Reading::Error(ReadError::InvalidValue { raw, .. }) => Some(*raw),
            Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_) => None,
        }
    }

    // derived-doc: preset 03 is "more bass" on a real Ear (2) (Zyrecx/noctalia-plugins PROTOCOL.md
    // L176, 3018710). On the CMF Buds Neo the sources disagree on 06 (`guard::OFF_PRESETS`): not named.
    #[test]
    fn a_preset_is_named_only_where_its_number_is_settled() {
        let ear_2 = model_by_id(0xB155).unwrap();
        let neo = model_by_id(0xB193).unwrap();
        let (mut s, _) = ear();
        set_identity(&mut s, neo);
        apply(&mut s, neo, Message::Eq(6), live());
        assert_eq!(raw_of(&s.nothing.as_ref().unwrap().eq_preset), Some(6));
        set_identity(&mut s, ear_2);
        apply(&mut s, ear_2, Message::Eq(3), live());
        assert_eq!(
            s.nothing.as_ref().unwrap().eq_preset,
            Reading::Value {
                value: WriteState::Confirmed(NothingEq::MoreBass),
                freshness: live()
            }
        );
    }

    // Cross-brand ruling 2026-12-01: an unknown byte is InvalidValue with the raw kept, never
    // mapped to a default such as "off".
    #[test]
    fn unlisted_noise_and_eq_bytes_are_invalid_values() {
        let (mut s, model) = ear();
        apply(&mut s, model, Message::Anc(0x6B), live());
        apply(&mut s, model, Message::Eq(0x6C), live());
        let n = s.nothing.as_ref().unwrap();
        assert_eq!(raw_of(&n.noise_control), Some(0x6B));
        assert_eq!(raw_of(&n.eq_preset), Some(0x6C));
        // a good value afterwards replaces the error
        apply(&mut s, model, Message::Anc(0x05), live());
        assert_eq!(
            s.nothing.as_ref().unwrap().noise_control,
            Reading::Value {
                value: WriteState::Confirmed(NothingNoise::Off),
                freshness: live()
            }
        );
    }

    // Range check on a device value: above the model's highest level, never clamped.
    #[test]
    fn bass_above_the_cap_is_invalid() {
        let (mut s, model) = ear();
        apply(&mut s, model, Message::Bass { on: true, level: 6 }, live());
        assert_eq!(raw_of(&s.nothing.as_ref().unwrap().enhanced_bass), Some(6));
    }

    // The sources of the CMF Buds Neo agree on the first byte and on no level (`WRITES_OFF`).
    // The bytes are derived-doc: 02, 05, 06 and 0A are each a level in at least one of them, and a real pair said 05.
    #[test]
    fn a_disputed_bass_level_is_never_read() {
        let neo = model_by_id(0xB193).unwrap();
        let (mut s, _) = ear();
        set_identity(&mut s, neo);
        for kind_ in [kind::BASS_RET, kind::BASS_STATE] {
            for (enabled, byte) in [(true, 2), (true, 5), (true, 6), (true, 0x0A), (false, 0)] {
                let frame = Frame {
                    control: 0x0160,
                    kind: kind_,
                    seq: 1,
                    payload: vec![u8::from(enabled), byte],
                };
                let message = decoded(Some(neo), &frame).unwrap();
                apply(&mut s, neo, message, live());
                assert_eq!(
                    s.nothing.as_ref().unwrap().enhanced_bass,
                    Reading::Value {
                        value: WriteState::Confirmed(EnhancedBass {
                            enabled,
                            level: None
                        }),
                        freshness: live()
                    },
                    "{byte:#04x}"
                );
            }
        }
        // A first byte that is neither says so, and does not pass the level off as the fault.
        let (mut s, _) = ear();
        let bad = MessageError::InvalidValue {
            kind: kind::BASS_RET,
        };
        bad_reply(&mut s, kind::BASS_RET, &[9, 6], bad);
        assert_eq!(raw_of(&s.nothing.as_ref().unwrap().enhanced_bass), Some(9));
    }

    // A reply that does not decode: a reading with no value says why; one that holds a value
    // keeps it (with the time it was read).
    #[test]
    fn undecodable_reply_is_typed_and_keeps_a_value() {
        let (mut s, model) = ear();
        let bad = MessageError::InvalidValue {
            kind: kind::BASS_RET,
        };
        bad_reply(&mut s, kind::BASS_RET, &[1, 7], bad);
        assert_eq!(raw_of(&s.nothing.as_ref().unwrap().enhanced_bass), Some(7));
        apply(&mut s, model, Message::Latency(true), live());
        bad_reply(
            &mut s,
            kind::LATENCY_RET,
            &[],
            MessageError::TooShort {
                kind: kind::LATENCY_RET,
                len: 0,
            },
        );
        assert!(s.nothing.as_ref().unwrap().low_latency.value().is_some());
        // an empty battery reply leaves no part "not read yet"
        apply(&mut s, model, Message::Battery(Vec::new()), live());
        assert!(
            s.battery
                .iter()
                .all(|p| p.reading == Reading::Error(ReadError::NotReported))
        );
    }

    // derived-doc: Zyrecx/noctalia-plugins `nothing-ear/PROTOCOL.md` L304, commit 3018710 (a read
    // the model does not support is answered with an empty payload), read 2026-12-05.
    #[test]
    fn an_empty_reply_is_not_reported() {
        let (mut s, _) = ear();
        let kind_ = kind::IN_EAR_RET;
        let short = MessageError::TooShort {
            kind: kind_,
            len: 0,
        };
        bad_reply(&mut s, kind_, &[], short);
        assert_eq!(
            s.nothing.as_ref().unwrap().in_ear_detection,
            Reading::Error(ReadError::NotReported)
        );
    }

    // A bud at 0 is not reported; the single battery of a headphone at 0 is 0%.
    #[test]
    fn zero_battery_depends_on_the_part() {
        let zero = BatteryLevel {
            percent: 0,
            charging: false,
        };
        assert_eq!(
            battery_reading(Part::Left, zero, live()),
            Reading::Error(ReadError::NotReported)
        );
        assert_eq!(
            battery_reading(Part::Single, zero, live())
                .value()
                .map(|b| b.percent.get()),
            Some(0)
        );
    }

    #[test]
    fn settle_leaves_nothing_not_read_yet() {
        let (mut s, _) = ear();
        settle(&mut s);
        let n = s.nothing.as_ref().unwrap();
        assert_eq!(n.noise_control, Reading::Error(ReadError::NoReply));
        assert!(matches!(n.spatial_audio, Reading::Unsupported { .. }));
        assert!(
            s.battery
                .iter()
                .all(|p| p.reading == Reading::Error(ReadError::NoReply))
        );
        assert_eq!(s.firmware, Reading::Error(ReadError::NoReply));
    }

    // Fix round 1 I1: a value kept from an earlier link whose re-read got no reply must not stay
    // "Stale" forever (it would refuse writes and hold `dcx status` for the whole link).
    #[test]
    fn a_stale_value_whose_re_read_is_unanswered_becomes_no_reply() {
        let (mut s, _) = ear();
        let stale = Freshness::Stale {
            since: Timestamp::from_millis(3),
        };
        let value = |v| Reading::Value {
            value: WriteState::Confirmed(v),
            freshness: stale,
        };
        on_nothing(&mut s, |n| {
            n.noise_control = value(NothingNoise::Transparency);
            n.personalized_anc = Reading::Value {
                value: WriteState::Confirmed(true),
                freshness: live(),
            };
        });
        s.firmware = Reading::Value {
            value: "2.0.9.98".to_owned(),
            freshness: stale,
        };
        no_reply(&mut s, Feature::Noise);
        settle(&mut s);
        let n = s.nothing.as_ref().unwrap();
        assert_eq!(n.noise_control, Reading::Error(ReadError::NoReply));
        // a value this link did read is never replaced
        assert!(matches!(n.personalized_anc, Reading::Value { .. }));
        assert_eq!(s.firmware, Reading::Error(ReadError::NoReply));
    }
}
