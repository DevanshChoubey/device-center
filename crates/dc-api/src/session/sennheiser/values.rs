// Ported from BudsLink src/lib/devices/senhBuds/senhBudsSocket.js (c7d169b), GPL-3.0-or-later.
// Copyright (C) maniacx and BudsLink contributors.
// Upstream: the message handlers (`:520-598` the init order, `:605-1241` the parsers).
// Deviation: a count or value that does not fit the model is `Error(InvalidValue)`, never
// clamped or padded; upstream takes the first bytes it needs.
// Deviation: a level of 0 on an earbud or its case is `Error(NotReported)` (our rule, on the
// hardware checklist); upstream shows it as 0 %.

//! The pure mapping from Sennheiser messages to snapshot readings, and the passes the session
//! runs over every reading (not busy, no reply). No I/O, no clock: the caller says when.
//!
//! Rules:
//! - A feature the model lacks keeps the `Unsupported` it started with; a message about it is
//!   ignored.
//! - A reply or notification that does not decode sets the matching reading to
//!   `Error(InvalidValue)`, never leaves it "not read yet" and never clamps.
//! - An error reply to a read sets the reading to `Unsupported`, unless it already holds a value.
//! - Charging is unknown until the device says: a level never invents it.

use dc_core::{Battery, Freshness, PartReading, Percent, ReadError, Reading, WriteState};
use dc_protocol::sennheiser::message::{Message, MessageError};
use dc_protocol::sennheiser::model::{Form, SennheiserModel};
use dc_protocol::sennheiser::request::Request;
use dc_protocol::sennheiser::values::{ChargeState, Wear};

use crate::DeviceSnapshot;
use crate::sennheiser::{Has, SennheiserReadings, wear_parts};
use crate::session::reading::observe;

/// Why a read has no value when the device refuses it.
const REJECTED: &str = "the device rejected the request";

/// The charging state of each battery part as the device last said, in part order.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Charge([Option<bool>; 3]);

impl Charge {
    fn of(self, index: usize) -> Option<bool> {
        self.0.get(index).copied().flatten()
    }
}

/// What a reading says when there is no value.
#[derive(Debug, Clone)]
pub(super) enum Gap {
    /// A typed error.
    Error(ReadError),
    /// The device does not have or refuses the feature.
    Unsupported(&'static str),
}

fn put<T>(reading: &mut Reading<T>, gap: &Gap) {
    match gap {
        Gap::Error(error) => *reading = Reading::Error(error.clone()),
        Gap::Unsupported(reason) => {
            if !matches!(reading, Reading::Value { .. }) {
                *reading = Reading::Unsupported {
                    reason: (*reason).to_owned(),
                };
            }
        }
    }
}

fn value<T>(value: T, freshness: Freshness) -> Reading<T> {
    Reading::Value { value, freshness }
}

fn invalid(what: &'static str, raw: usize) -> ReadError {
    ReadError::InvalidValue {
        what,
        raw: u32::try_from(raw).unwrap_or(u32::MAX),
    }
}

/// Applies a decoded message the device sent (a reply to a read, or a notification).
pub(super) fn apply(
    s: &mut DeviceSnapshot,
    model: &SennheiserModel,
    charge: &mut Charge,
    message: &Message,
    freshness: Freshness,
) {
    let has = Has::of(&model.caps);
    match message {
        Message::Firmware([major, minor, patch]) => {
            s.firmware = value(format!("{major}.{minor}.{patch}"), freshness);
        }
        Message::BatteryLevel(levels) => battery_levels(s, model, *charge, levels, freshness),
        Message::BatteryStatus(states) => battery_status(s, charge, states),
        Message::InEarState(states) => wear(s, model, states, freshness),
        Message::ModelId(_)
        | Message::SetAck { .. }
        | Message::ErrorReply { .. }
        | Message::Unknown { .. } => {}
        Message::Anc(on) => setting(s, has.anc, |r| &mut r.anc, *on, freshness),
        Message::AncMode { wind, adaptive, .. } => {
            setting(s, has.anti_wind, |r| &mut r.anti_wind, *wind, freshness);
            setting(s, has.adaptive, |r| &mut r.adaptive, *adaptive, freshness);
        }
        Message::NoiseLevel(level) => {
            setting(
                s,
                has.noise_level,
                |r| &mut r.noise_level,
                *level,
                freshness,
            );
        }
        Message::AudioMode(mode) => {
            setting(s, has.audio_mode, |r| &mut r.audio_mode, *mode, freshness);
        }
        Message::EqBands(bands) => setting(s, has.eq, |r| &mut r.eq, *bands, freshness),
        Message::BassBoost(on) => setting(s, has.bass_boost, |r| &mut r.bass_boost, *on, freshness),
        Message::Crossfeed(level) => {
            setting(s, has.crossfeed, |r| &mut r.crossfeed, *level, freshness);
        }
        Message::Sidetone(level) if *level < model.caps.sidetone_levels => {
            setting(s, has.sidetone, |r| &mut r.sidetone, *level, freshness);
        }
        Message::Sidetone(level) => with(
            s,
            |r| r.sidetone = Reading::Error(invalid("sidetone level", usize::from(*level))),
            has.sidetone,
        ),
        Message::ComfortCall(on) => {
            setting(s, has.comfort_call, |r| &mut r.comfort_call, *on, freshness);
        }
        Message::PauseOnTransparency(on) => setting(
            s,
            has.pause_on_transparency,
            |r| &mut r.pause_on_transparency,
            *on,
            freshness,
        ),
        Message::OnHeadDetection(on) => setting(
            s,
            has.on_head_detection,
            |r| &mut r.on_head_detection,
            *on,
            freshness,
        ),
        Message::SmartPause(on) => {
            setting(s, has.smart_pause, |r| &mut r.smart_pause, *on, freshness);
        }
        Message::AutoAnswer(on) => {
            setting(s, has.auto_answer, |r| &mut r.auto_answer, *on, freshness);
        }
        Message::AutoPowerOff(delay) => setting(
            s,
            has.auto_power_off,
            |r| &mut r.auto_power_off,
            *delay,
            freshness,
        ),
        Message::Codec(codec) => with(s, |r| r.codec = value(*codec, freshness), has.codec),
    }
}

/// Observes `new` as the confirmed value of a setting, when the model has it.
fn setting<T: PartialEq>(
    s: &mut DeviceSnapshot,
    has: bool,
    field: fn(&mut SennheiserReadings) -> &mut Reading<WriteState<T>>,
    new: T,
    freshness: Freshness,
) {
    with(s, |r| observe(field(r), new, freshness), has);
}

/// Runs `f` on the Sennheiser readings when the model has the feature.
fn with(s: &mut DeviceSnapshot, f: impl FnOnce(&mut SennheiserReadings), has: bool) {
    if !has {
        return;
    }
    if let Some(r) = s.sennheiser.as_mut() {
        f(r);
    }
}

fn battery_levels(
    s: &mut DeviceSnapshot,
    model: &SennheiserModel,
    charge: Charge,
    levels: &[u8],
    freshness: Freshness,
) {
    if levels.len() != s.parts.len() {
        let error = invalid("battery level count", levels.len());
        for part in &mut s.battery {
            part.reading = Reading::Error(error.clone());
        }
        return;
    }
    s.battery = s
        .parts
        .iter()
        .zip(levels)
        .enumerate()
        .map(|(index, (part, &level))| PartReading {
            part: *part,
            reading: level_reading(model.form, level, charge.of(index), freshness),
        })
        .collect();
}

fn level_reading(
    form: Form,
    level: u8,
    charging: Option<bool>,
    freshness: Freshness,
) -> Reading<Battery> {
    // Our rule: an earbud or case that reports 0 is not reporting. A headband at 0 is a level.
    if level == 0 && form == Form::Earbuds {
        return Reading::Error(ReadError::NotReported);
    }
    match Percent::new(level) {
        Some(percent) => value(Battery { percent, charging }, freshness),
        None => Reading::Error(invalid("battery level", usize::from(level))),
    }
}

fn battery_status(s: &mut DeviceSnapshot, charge: &mut Charge, states: &[ChargeState]) {
    if states.len() == s.parts.len() {
        let mut next = [None; 3];
        for (slot, state) in next.iter_mut().zip(states) {
            *slot = match state {
                ChargeState::Charging => Some(true),
                ChargeState::NotCharging => Some(false),
                ChargeState::Unknown(_) => None,
            };
        }
        *charge = Charge(next);
    } else {
        // No reading holds charging by itself: it stays unknown.
        *charge = Charge::default();
    }
    for (index, part) in s.battery.iter_mut().enumerate() {
        if let Reading::Value { value, .. } = &mut part.reading {
            value.charging = charge.of(index);
        }
    }
}

fn wear(s: &mut DeviceSnapshot, model: &SennheiserModel, states: &[Wear], freshness: Freshness) {
    let parts = wear_parts(model);
    let Some(r) = s.sennheiser.as_mut() else {
        return;
    };
    if states.len() == parts.len() {
        r.wear = parts
            .iter()
            .zip(states)
            .map(|(part, wear)| PartReading {
                part: *part,
                reading: value(*wear, freshness),
            })
            .collect();
    } else {
        let error = invalid("in-ear state count", states.len());
        for part in &mut r.wear {
            part.reading = Reading::Error(error.clone());
        }
    }
}

/// The read an error reply to `command` (the request's GET command) refuses, if it is one.
pub(super) fn read_of_request(command: u16) -> Option<Request> {
    Request::READS.into_iter().find(|r| r.command() == command)
}

/// Marks the reading a read request fills as `gap`, if the model has it.
pub(super) fn mark(s: &mut DeviceSnapshot, model: &SennheiserModel, request: Request, gap: &Gap) {
    let has = Has::of(&model.caps);
    match request {
        Request::Firmware => put(&mut s.firmware, gap),
        Request::BatteryLevel => {
            for part in &mut s.battery {
                put(&mut part.reading, gap);
            }
        }
        Request::ModelId | Request::Register(_) | Request::BatteryStatus | Request::Set(_) => {}
        Request::InEarState => {
            if let Some(r) = s.sennheiser.as_mut() {
                for part in &mut r.wear {
                    put(&mut part.reading, gap);
                }
            }
        }
        Request::AncStatus => with(s, |r| put(&mut r.anc, gap), has.anc),
        Request::AncMode => {
            with(s, |r| put(&mut r.anti_wind, gap), has.anti_wind);
            with(s, |r| put(&mut r.adaptive, gap), has.adaptive);
        }
        Request::NoiseLevel => with(s, |r| put(&mut r.noise_level, gap), has.noise_level),
        Request::AudioMode => with(s, |r| put(&mut r.audio_mode, gap), has.audio_mode),
        Request::EqBands => with(s, |r| put(&mut r.eq, gap), has.eq),
        Request::BassBoost => with(s, |r| put(&mut r.bass_boost, gap), has.bass_boost),
        Request::Crossfeed => with(s, |r| put(&mut r.crossfeed, gap), has.crossfeed),
        Request::Sidetone => with(s, |r| put(&mut r.sidetone, gap), has.sidetone),
        Request::ComfortCall => with(s, |r| put(&mut r.comfort_call, gap), has.comfort_call),
        Request::PauseOnTransparency => with(
            s,
            |r| put(&mut r.pause_on_transparency, gap),
            has.pause_on_transparency,
        ),
        Request::OnHeadDetection => with(
            s,
            |r| put(&mut r.on_head_detection, gap),
            has.on_head_detection,
        ),
        Request::SmartPause => with(s, |r| put(&mut r.smart_pause, gap), has.smart_pause),
        Request::AutoAnswer => with(s, |r| put(&mut r.auto_answer, gap), has.auto_answer),
        Request::AutoPowerOff => with(s, |r| put(&mut r.auto_power_off, gap), has.auto_power_off),
        Request::Codec => with(s, |r| put(&mut r.codec, gap), has.codec),
    }
}

/// An error reply to read `request`.
pub(super) fn rejected(s: &mut DeviceSnapshot, model: &SennheiserModel, request: Request) {
    mark(s, model, request, &Gap::Unsupported(REJECTED));
}

/// A reply to the read `request` (its reply command, or a notification of it) did not decode.
pub(super) fn undecodable(
    s: &mut DeviceSnapshot,
    model: &SennheiserModel,
    request: Request,
    error: MessageError,
) {
    let error = match error {
        MessageError::WrongLength { len, .. } => invalid("payload length", len),
        MessageError::InvalidValue { what, raw, .. } => invalid(what, usize::from(raw)),
        MessageError::TooLong => invalid("payload length", usize::MAX),
    };
    mark(s, model, request, &Gap::Error(error));
}

/// A pass over every reading of the snapshot.
pub(super) trait Visitor {
    fn reading<T>(&mut self, reading: &mut Reading<T>);
}

/// Visits every reading a Sennheiser session fills.
pub(super) fn visit(s: &mut DeviceSnapshot, v: &mut impl Visitor) {
    v.reading(&mut s.firmware);
    for part in &mut s.battery {
        v.reading(&mut part.reading);
    }
    if let Some(r) = s.sennheiser.as_mut() {
        for part in &mut r.wear {
            v.reading(&mut part.reading);
        }
        v.reading(&mut r.anc);
        v.reading(&mut r.anti_wind);
        v.reading(&mut r.adaptive);
        v.reading(&mut r.noise_level);
        v.reading(&mut r.audio_mode);
        v.reading(&mut r.eq);
        v.reading(&mut r.bass_boost);
        v.reading(&mut r.crossfeed);
        v.reading(&mut r.sidetone);
        v.reading(&mut r.comfort_call);
        v.reading(&mut r.pause_on_transparency);
        v.reading(&mut r.on_head_detection);
        v.reading(&mut r.smart_pause);
        v.reading(&mut r.auto_answer);
        v.reading(&mut r.auto_power_off);
        v.reading(&mut r.codec);
    }
}

/// The link is up: an error the last link left on a reading (not connected, channel busy, no
/// reply, dropped, not reported, invalid value) is not about this link. It is "not read yet".
/// Errors that do not depend on the link (model not recognised, feature not on the model) stay.
pub(super) struct NotBusy;

impl Visitor for NotBusy {
    fn reading<T>(&mut self, reading: &mut Reading<T>) {
        if let Reading::Unsupported { reason } = reading
            && reason == REJECTED
        {
            *reading = Reading::Error(ReadError::NotReadYet);
        }
        if matches!(
            reading,
            Reading::Error(
                ReadError::NotConnected
                    | ReadError::ControlChannelBusy
                    | ReadError::NoReply
                    | ReadError::LinkDropped
                    | ReadError::NotReported
                    | ReadError::InvalidValue { .. }
            )
        ) {
            *reading = Reading::Error(ReadError::NotReadYet);
        }
    }
}

/// The device did not answer in time: what was never read on this link says so, and so does a
/// value from the last link that was never read again. A late reply still applies.
pub(super) struct NoReply;

impl Visitor for NoReply {
    fn reading<T>(&mut self, reading: &mut Reading<T>) {
        let unanswered = matches!(
            reading,
            Reading::Error(ReadError::NotReadYet)
                | Reading::Value {
                    freshness: Freshness::Stale { .. },
                    ..
                }
        );
        if unanswered {
            *reading = Reading::Error(ReadError::NoReply);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A new link starts with nothing read: every error the last link left on a reading is gone.
    /// What does not depend on the link (the model is not recognised) stays.
    #[test]
    fn a_new_link_clears_the_errors_of_the_last_one() {
        // observed: not applicable; the cases are the ReadError variants of dc-core
        let per_link = [
            ReadError::NotConnected,
            ReadError::ControlChannelBusy,
            ReadError::NoReply,
            ReadError::LinkDropped,
            ReadError::NotReported,
            ReadError::InvalidValue {
                what: "battery level",
                raw: 200,
            },
        ];
        for error in per_link {
            let mut reading: Reading<u8> = Reading::Error(error.clone());
            NotBusy.reading(&mut reading);
            assert_eq!(reading, Reading::Error(ReadError::NotReadYet), "{error:?}");
        }
        for error in [ReadError::ModelNotRecognised, ReadError::FeatureNotOnModel] {
            let mut reading: Reading<u8> = Reading::Error(error.clone());
            NotBusy.reading(&mut reading);
            assert_eq!(reading, Reading::Error(error));
        }
    }
    /// The device did not answer: a value from the last link that was never read again says so,
    /// instead of staying stale for the whole link.
    #[test]
    fn a_stale_value_that_is_never_re_read_is_no_reply() {
        let stale: Reading<u8> = Reading::Value {
            value: 3,
            freshness: Freshness::Stale {
                since: dc_core::Timestamp::from_millis(1),
            },
        };
        let mut reading = stale;
        NoReply.reading(&mut reading);
        assert_eq!(reading, Reading::Error(ReadError::NoReply));
        // a value read on this link stays
        let live: Reading<u8> = Reading::Value {
            value: 3,
            freshness: Freshness::Snapshot {
                read_at: dc_core::Timestamp::from_millis(2),
            },
        };
        let mut reading = live.clone();
        NoReply.reading(&mut reading);
        assert_eq!(reading, live);
    }

    /// "The device rejected the request" was the last link's answer; the new link has not been
    /// asked yet. A reason that is about the model stays.
    #[test]
    fn a_new_link_forgets_the_last_links_rejection() {
        let mut rejected: Reading<u8> = Reading::Unsupported {
            reason: REJECTED.to_owned(),
        };
        NotBusy.reading(&mut rejected);
        assert_eq!(rejected, Reading::Error(ReadError::NotReadYet));
        let model: Reading<u8> = Reading::Unsupported {
            reason: "not available on this model".to_owned(),
        };
        let mut reading = model.clone();
        NotBusy.reading(&mut reading);
        assert_eq!(reading, model);
    }
}
