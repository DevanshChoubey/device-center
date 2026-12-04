// Ported from BudsLink (https://github.com/maniacx/BudsLink), nothingBuds/nothingBudsSocket.js
// (the setters setEnhancedBass :748-753 and the _set* functions that send ANC_SET, EQ_SET,
// LATENCY_SET, IN_EAR_SET, PERSONALIZED_ANC_SET, SPATIAL_SET and DUAL_SET; the replies and
// notifications that confirm them :190-270), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Writes in the Nothing session: refuse, mark pending, send once, confirm by what the device
//! reports.
//!
//! A write sends the SET once and then the matching GET once. It is `Confirmed` by the first
//! report of that setting that shows exactly the requested value: the reply that echoes the
//! GET's sequence number, or a later push of the setting. A report that shows another value ends
//! it as `NotConfirmed` and the reported value is shown; 5 s without a report ends it the same
//! way. The SET is never re-sent.
//!
//! The reply to the SET itself (`0x7051` bass state, `0x7040` latency state, which echo the SET's
//! sequence number: `0xF051 & 0x7FFF`) never confirms: it may only repeat the request. Bass and
//! latency are confirmed by the read-back reply (controller ruling, 2026-12-01).
//!
//! Ordering (cross-brand ruling, 2026-12-01): every frame that is already waiting is handled
//! first, the request is built from the readings after that, and the write is marked pending
//! and sent with nothing awaited between the two. A frame handled before the request is on the
//! wire can therefore never confirm or fail it.
//!
//! A late reply to an earlier request cannot confirm a write: replies are matched by the sequence
//! number they echo, so a reply of the setting's type with any other number is not the answer to
//! this write's GET and is left out while the write waits. Owed (unanswered) reads never block or
//! refuse a write: a device that dropped a reply costs one `NotConfirmed`, then works again.
//!
//! Refusals happen before a byte is sent, on the readings the device last reported on this link.
//! They are: a feature or preset the wire guard turned off on this model, a feature the model lacks, a value outside the model's table or range, multipoint on
//! a model that restarts when it changes, a write already in flight, and a reading that is stale,
//! unread or being read.

use dc_core::{Freshness, Reading, Timestamp, WriteState};
use dc_protocol::nothing::frame::Frame;
use dc_protocol::nothing::guard::{self, Refusal};
use dc_protocol::nothing::message::{Request, kind};
use dc_protocol::nothing::models::{EqPreset, NothingModel};
use tokio::sync::oneshot;
use tokio::time::Instant;
use tracing::debug;

use super::read::Feature;
use super::{Session, Stop};
use crate::nothing::{EnhancedBass, NothingReadings, NothingSetting, bass_max};
use crate::session::reading::{time_out, update};
use crate::{ApiError, Setting, WriteOutcome};

/// How long a write waits for the device to report the value.
const WRITE_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

/// The feature named when a Nothing session is asked for a Sony setting.
const FEATURE_SONY: &str = "Sony headphone settings";
/// The feature named when a Nothing session is asked for a Galaxy Buds setting.
const FEATURE_GALAXY: &str = "Galaxy Buds settings";

/// The write in flight.
#[derive(Debug)]
pub(super) struct PendingWrite {
    /// What was asked for; a report must show it.
    setting: NothingSetting,
    reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
    /// The sequence number of the read-back GET, once sent: only the reply that echoes it decides
    /// the write.
    read_back: Option<u8>,
}

/// A refusal because the model lacks `feature`.
fn lacks(feature: &'static str, model: &NothingModel) -> ApiError {
    ApiError::FeatureNotOnModel {
        feature,
        model: model.name,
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
        Reading::Unsupported { .. } | Reading::Error(_) => Err(ApiError::StateUnknown { feature }),
    }
}

/// What a front end calls the setting, as it sits in a sentence.
fn feature_name(setting: NothingSetting) -> &'static str {
    match setting {
        NothingSetting::NoiseControl(_) => "noise control",
        NothingSetting::PersonalizedAnc(_) => "personalised noise cancelling",
        NothingSetting::EqPreset(_) => "equalizer",
        NothingSetting::EnhancedBass(_) => "enhanced bass",
        NothingSetting::LowLatency(_) => "low latency mode",
        NothingSetting::InEarDetection(_) => "in-ear detection",
        NothingSetting::SpatialAudio(_) => "spatial audio",
        NothingSetting::Multipoint(_) => "multipoint",
    }
}

fn feature_of(setting: NothingSetting) -> Feature {
    match setting {
        NothingSetting::NoiseControl(_) => Feature::Noise,
        NothingSetting::PersonalizedAnc(_) => Feature::PersonalizedAnc,
        NothingSetting::EqPreset(_) => Feature::Eq,
        NothingSetting::EnhancedBass(_) => Feature::Bass,
        NothingSetting::LowLatency(_) => Feature::Latency,
        NothingSetting::InEarDetection(_) => Feature::InEar,
        NothingSetting::SpatialAudio(_) => Feature::Spatial,
        NothingSetting::Multipoint(_) => Feature::Dual,
    }
}

/// What a write does to its reading.
#[derive(Debug, Clone, Copy)]
enum Op {
    /// Mark it pending (`WriteState::request`).
    Start(Timestamp),
    /// Whether it still waits for the device.
    Pending,
    /// Whether the device confirmed exactly the requested value.
    Confirmed,
    /// No report came in time: a pending write becomes not confirmed.
    TimeOut,
}

fn run_op<T: Clone>(
    reading: &mut Reading<WriteState<T>>,
    want: &T,
    same: impl Fn(&T, &T) -> bool,
    op: Op,
) -> bool {
    match op {
        Op::Start(now) => match reading {
            Reading::Value { value, .. } => match value.clone().request(want.clone(), now) {
                Ok(pending) => {
                    *value = pending;
                    true
                }
                Err(_) => false,
            },
            Reading::Unsupported { .. } | Reading::Error(_) => false,
        },
        Op::Pending => matches!(
            reading,
            Reading::Value {
                value: WriteState::Pending { .. },
                ..
            }
        ),
        Op::Confirmed => matches!(
            reading,
            Reading::Value { value: WriteState::Confirmed(reported), .. } if same(reported, want)
        ),
        Op::TimeOut => {
            update(reading, time_out);
            true
        }
    }
}

/// Applies `op` to the reading `setting` writes.
fn on_slot(n: &mut NothingReadings, setting: NothingSetting, op: Op) -> bool {
    fn exact<T: PartialEq>(a: &T, b: &T) -> bool {
        a == b
    }
    match setting {
        NothingSetting::NoiseControl(v) => run_op(&mut n.noise_control, &v, exact, op),
        NothingSetting::PersonalizedAnc(v) => run_op(&mut n.personalized_anc, &v, exact, op),
        NothingSetting::EqPreset(v) => run_op(&mut n.eq_preset, &v, exact, op),
        // Off is off whatever level the device reports with it.
        NothingSetting::EnhancedBass(v) => run_op(
            &mut n.enhanced_bass,
            &v,
            |reported, want| {
                reported.enabled == want.enabled && (!want.enabled || reported.level == want.level)
            },
            op,
        ),
        NothingSetting::LowLatency(v) => run_op(&mut n.low_latency, &v, exact, op),
        NothingSetting::InEarDetection(v) => run_op(&mut n.in_ear_detection, &v, exact, op),
        NothingSetting::SpatialAudio(v) => run_op(&mut n.spatial_audio, &v, exact, op),
        NothingSetting::Multipoint(v) => run_op(&mut n.multipoint, &v, exact, op),
    }
}

/// The current state of the reading `setting` writes, if a write can be built on it.
fn ready(n: &NothingReadings, setting: NothingSetting) -> Result<(), ApiError> {
    let feature = feature_name(setting);
    match setting {
        NothingSetting::NoiseControl(_) => usable(&n.noise_control, feature).map(drop),
        NothingSetting::PersonalizedAnc(_) => usable(&n.personalized_anc, feature).map(drop),
        NothingSetting::EqPreset(_) => usable(&n.eq_preset, feature).map(drop),
        NothingSetting::EnhancedBass(_) => usable(&n.enhanced_bass, feature).map(drop),
        NothingSetting::LowLatency(_) => usable(&n.low_latency, feature).map(drop),
        NothingSetting::InEarDetection(_) => usable(&n.in_ear_detection, feature).map(drop),
        NothingSetting::SpatialAudio(_) => usable(&n.spatial_audio, feature).map(drop),
        NothingSetting::Multipoint(_) => usable(&n.multipoint, feature).map(drop),
    }
}

/// Checks `setting` against the model and builds the SET request and the GET that follows it.
/// Nothing is sent and nothing is changed.
///
/// `setting` itself is returned with the value a report must show: turning enhanced bass off
/// keeps the level the device last reported, as the device sent it.
///
/// # Errors
/// - [`ApiError::FeatureNotOnModel`] when the model lacks the feature.
/// - [`ApiError::InvalidValue`] for a value the model's table does not list (a noise mode, an
///   equalizer preset, never `Advanced`) or a bass level outside `1..=min(5, the model's cap)`.
/// - [`ApiError::NotSupported`] for multipoint on a model that restarts when it changes, and, with
///   the guard's reason, for a feature or preset turned off on this model.
/// - [`ApiError::StateUnknown`] when the reading is stale or unread.
/// - [`ApiError::WritePending`] when a write to this setting waits for the device.
pub(super) fn request_for(
    setting: NothingSetting,
    model: &'static NothingModel,
    n: &NothingReadings,
) -> Result<(NothingSetting, Request, Request), ApiError> {
    let feature = feature_name(setting);
    if let Some(reason) = feature_of(setting).off(model) {
        return Err(ApiError::NotSupported { reason });
    }
    let (setting, set) = set_request(setting, model, n)?;
    // Asked here too, not only when the frame is built: a refusal there would leave the write
    // waiting for a reply to a command that never left.
    guard::check_request(set, Some(model)).map_err(refused)?;
    ready(n, setting)?;
    let get = feature_of(setting)
        .request(model)
        .ok_or_else(|| lacks(feature, model))?;
    Ok((setting, set, get))
}

/// The wire guard's refusal, as the user reads it.
fn refused(refusal: Refusal) -> ApiError {
    match refusal {
        Refusal::Disabled { reason } => ApiError::NotSupported { reason },
        Refusal::NeverSent { .. } | Refusal::ModelNotKnown { .. } | Refusal::NotListed { .. } => {
            ApiError::NotSupported {
                reason: "this is not a command the app sends",
            }
        }
    }
}

/// The SET request of `setting`, checked against the model's features, tables and ranges.
fn set_request(
    setting: NothingSetting,
    model: &'static NothingModel,
    n: &NothingReadings,
) -> Result<(NothingSetting, Request), ApiError> {
    let caps = model.caps;
    let feature = feature_name(setting);
    let (setting, set) = match setting {
        NothingSetting::NoiseControl(mode) => {
            if model.noise.is_empty() {
                return Err(lacks(feature, model));
            }
            let raw = model.noise.raw(mode).ok_or(ApiError::InvalidValue {
                what: "noise control mode",
            })?;
            (setting, Request::SetAnc(raw))
        }
        NothingSetting::PersonalizedAnc(on) => {
            if !caps.personalized_anc {
                return Err(lacks(feature, model));
            }
            (setting, Request::SetPersonalizedAnc(on))
        }
        NothingSetting::EqPreset(preset) => (setting, eq_request(preset, model)?),
        NothingSetting::EnhancedBass(asked) => bass_request(asked, model, n)?,
        NothingSetting::LowLatency(on) => {
            if !caps.low_latency {
                return Err(lacks(feature, model));
            }
            (setting, Request::SetLatency(on))
        }
        NothingSetting::InEarDetection(on) => {
            if !caps.in_ear_detection {
                return Err(lacks(feature, model));
            }
            (setting, Request::SetInEar(on))
        }
        NothingSetting::SpatialAudio(on) => {
            if !caps.spatial_audio {
                return Err(lacks(feature, model));
            }
            (setting, Request::SetSpatial(on))
        }
        NothingSetting::Multipoint(on) => {
            if !caps.dual_connection {
                return Err(lacks(feature, model));
            }
            if caps.dual_connection_reboot {
                return Err(ApiError::NotSupported {
                    reason: "changing multipoint restarts this device, so it can only be read here",
                });
            }
            (setting, Request::SetDual(on))
        }
    };
    Ok((setting, set))
}

/// The equalizer SET: the model's own byte for the preset, through its own message.
fn eq_request(preset: EqPreset, model: &NothingModel) -> Result<Request, ApiError> {
    if model.eq.0.is_empty() {
        return Err(lacks("equalizer", model));
    }
    // Upstream's UI offers `Advanced`, but it is a state the device is in, not one it is told to
    // take.
    if preset == EqPreset::Advanced {
        return Err(ApiError::InvalidValue {
            what: "equalizer preset",
        });
    }
    let raw = model.eq.raw(preset).ok_or(ApiError::InvalidValue {
        what: "equalizer preset",
    })?;
    Ok(Request::SetEq {
        listening_mode: model.caps.eq_listening_mode_type,
        raw,
    })
}

/// The enhanced bass SET. On, the level is the user's and is range checked; off carries back the
/// level the device reported, as it sent it and unchecked: it is the device's.
fn bass_request(
    asked: EnhancedBass,
    model: &NothingModel,
    n: &NothingReadings,
) -> Result<(NothingSetting, Request), ApiError> {
    let feature = "enhanced bass";
    let Some(cap) = model.caps.enhanced_bass else {
        return Err(lacks(feature, model));
    };
    if asked.enabled {
        if asked.level == 0 || asked.level > bass_max(cap) {
            return Err(ApiError::InvalidValue {
                what: "enhanced bass level",
            });
        }
        let request = Request::SetBass {
            on: true,
            level: asked.level,
        };
        return Ok((NothingSetting::EnhancedBass(asked), request));
    }
    let kept = usable(&n.enhanced_bass, feature)?.shown().level;
    Ok((
        NothingSetting::EnhancedBass(EnhancedBass {
            enabled: false,
            level: kept,
        }),
        Request::SetBass {
            on: false,
            level: kept,
        },
    ))
}

impl Session {
    /// One write: refuse it, or mark it pending, send the SET once and the GET once, and answer
    /// when the device reports on it or 5 s have passed.
    pub(super) async fn set(
        &mut self,
        setting: Setting,
        reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
    ) -> Result<(), Stop> {
        // Frames already waiting come first: the SET is built from what they say.
        if let Err(stop) = self.drain() {
            let _ = reply.send(Err(match stop {
                Stop::LinkLost => ApiError::NotConnected,
                Stop::Closed => ApiError::Shutdown,
            }));
            return Err(stop);
        }
        // From here to the SET leaving nothing is awaited but the send itself.
        let (setting, set, get) = match self.begin(setting) {
            Ok(built) => built,
            Err(error) => {
                let _ = reply.send(Err(error));
                return Ok(());
            }
        };
        self.write = Some(PendingWrite {
            setting,
            reply,
            read_back: None,
        });
        // No frame is handled between these sends (the session awaits nothing else), so the
        // numbers are in place before anything can arrive.
        self.send(&set).await?;
        let read_back = self.send(&get).await?;
        if let Some(write) = self.write.as_mut() {
            write.read_back = read_back;
        }
        let deadline = Instant::now()
            .checked_add(WRITE_WAIT)
            .unwrap_or_else(Instant::now);
        let reported = self.pump_until(deadline, Self::settled).await?;
        self.conclude(reported);
        Ok(())
    }

    /// Handles every frame that is already waiting, without waiting for more.
    pub(super) fn drain(&mut self) -> Result<(), Stop> {
        loop {
            match self.rx.try_recv() {
                Ok(chunk) => self.receive(Some(chunk))?,
                Err(tokio::sync::mpsc::error::TryRecvError::Empty) => break,
                Err(tokio::sync::mpsc::error::TryRecvError::Disconnected) => {
                    return Err(Stop::LinkLost);
                }
            }
        }
        while let Some(frame) = self.inbox.pop_front() {
            self.handle_frame(&frame);
        }
        Ok(())
    }

    /// Checks the setting and, if it can be written, marks it pending, in one step.
    fn begin(&self, setting: Setting) -> Result<(NothingSetting, Request, Request), ApiError> {
        let nothing = match setting {
            Setting::Nothing(nothing) => nothing,
            Setting::Galaxy(_) => return Err(self.not_on_model(FEATURE_GALAXY)),
            Setting::Listening(_)
            | Setting::EqPreset(_)
            | Setting::EqBands(_)
            | Setting::SpeakToChat(_)
            | Setting::SpeakToChatConfig(_)
            | Setting::Dsee(_)
            | Setting::PauseWhenTakenOff(_)
            | Setting::AutoPowerOff(_)
            | Setting::VoiceNotifications(_) => return Err(self.not_on_model(FEATURE_SONY)),
        };
        let Some(model) = self.model else {
            return Err(ApiError::NotSupported {
                reason: "this device's model is not recognised",
            });
        };
        let now = self.clock.now();
        let mut result = Err(ApiError::StateUnknown {
            feature: feature_name(nothing),
        });
        self.state.send_if_modified(|s| {
            let Some(n) = s.nothing.as_mut() else {
                return false;
            };
            result = request_for(nothing, model, n).and_then(|built| {
                if on_slot(n, built.0, Op::Start(now)) {
                    Ok(built)
                } else {
                    Err(ApiError::WritePending)
                }
            });
            result.is_ok()
        });
        debug!(ok = result.is_ok(), "write requested");
        result
    }

    fn not_on_model(&self, feature: &'static str) -> ApiError {
        self.model.map_or(
            ApiError::NotSupported {
                reason: "this device's model is not recognised",
            },
            |model| ApiError::FeatureNotOnModel {
                feature,
                model: model.name,
            },
        )
    }

    /// Whether `frame` is a reading of the setting a write waits on that must not decide it: a
    /// reply whose sequence number is not the read-back GET's.
    pub(super) fn cannot_settle(&self, frame: &Frame) -> bool {
        let Some(write) = &self.write else {
            return false;
        };
        if Feature::of_kind(frame.kind) != Some(feature_of(write.setting)) {
            return false;
        }
        frame.kind & 0xF000 == 0x4000 && write.read_back != Some(frame.seq)
    }

    /// Whether `frame` is the state message that echoes one of this link's bass or latency SETs.
    pub(super) fn is_set_echo(&self, frame: &Frame) -> bool {
        matches!(frame.kind, kind::BASS_STATE | kind::LATENCY_STATE)
            && self.set_echoes.contains(&frame.seq)
    }

    /// Whether an equalizer reply is of the kind the model does not use: upstream parses `0x401F`
    /// only on models without `eqListeningModeType` and `0x4050` only on those with it
    /// (`nothingBudsSocket.js:218-225`), and the two decode with different tables.
    pub(super) fn wrong_eq_type(&self, kind_: u16) -> bool {
        eq_reply_unused(self.model, kind_)
    }

    /// Whether the write in flight no longer waits: the device reported on its reading.
    fn settled(&self) -> bool {
        let Some(write) = &self.write else {
            return true;
        };
        let mut settled = true;
        // Read-only: nothing is changed, so nobody is woken.
        self.state.send_if_modified(|s| {
            if let Some(n) = s.nothing.as_mut() {
                settled = !on_slot(n, write.setting, Op::Pending);
            }
            false
        });
        settled
    }

    /// Answers the write in flight: `reported` says whether the device reported in time.
    fn conclude(&mut self, reported: bool) {
        let Some(write) = self.write.take() else {
            return;
        };
        let mut confirmed = false;
        self.state.send_modify(|s| {
            if let Some(n) = s.nothing.as_mut() {
                if reported {
                    confirmed = on_slot(n, write.setting, Op::Confirmed);
                } else {
                    on_slot(n, write.setting, Op::TimeOut);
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

/// Whether `kind_` is the equalizer reply the model does not use (see `Session::wrong_eq_type`).
fn eq_reply_unused(model: Option<&NothingModel>, kind_: u16) -> bool {
    let Some(model) = model else {
        return false;
    };
    let listening = model.caps.eq_listening_mode_type;
    (kind_ == kind::EQ_RET && listening) || (kind_ == kind::LISTENING_MODE_RET && !listening)
}

#[cfg(test)]
mod tests {
    use dc_core::Timestamp;
    use dc_protocol::nothing::frame::encode;
    use dc_protocol::nothing::models::{NothingModel, model_by_id, model_by_name};

    use super::*;
    use crate::nothing::NothingNoise;

    fn live() -> Freshness {
        Freshness::Live {
            received_at: Timestamp::from_millis(5),
        }
    }

    fn confirmed<T>(value: T) -> Reading<WriteState<T>> {
        Reading::Value {
            value: WriteState::Confirmed(value),
            freshness: live(),
        }
    }

    /// Readings of `model` as a finished init leaves them.
    fn readings(model: &NothingModel) -> NothingReadings {
        let mut n = NothingReadings::for_model(Some(model), &dc_core::ReadError::NotReadYet);
        n.noise_control = confirmed(NothingNoise::Off);
        n.personalized_anc = confirmed(false);
        n.eq_preset = confirmed(EqPreset::Balanced);
        n.enhanced_bass = confirmed(EnhancedBass {
            enabled: true,
            level: 3,
        });
        n.low_latency = confirmed(false);
        n.in_ear_detection = confirmed(true);
        n.spatial_audio = confirmed(false);
        n.multipoint = confirmed(true);
        n
    }

    /// The bytes of the SET a setting builds, with sequence number 13.
    fn wire(model: &'static NothingModel, setting: NothingSetting) -> Result<String, ApiError> {
        let n = readings(model);
        let (_, set, _) = request_for(setting, model, &n)?;
        let bytes = encode(set.kind(), 13, &set.payload()).unwrap();
        Ok(bytes
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<Vec<_>>()
            .join(" "))
    }

    // derived-upstream: the setters (nothingBudsSocket.js), c7d169b; frames from an independent
    // script (plan task 8).
    #[test]
    fn latency_on_bytes() {
        let ear = model_by_id(0xB171).unwrap();
        assert_eq!(
            wire(ear, NothingSetting::LowLatency(true)).unwrap(),
            "55 60 01 40 f0 02 00 0d 01 00 b6 3f"
        );
    }

    #[test]
    fn in_ear_off_bytes() {
        let ear = model_by_id(0xB171).unwrap();
        assert_eq!(
            wire(ear, NothingSetting::InEarDetection(false)).unwrap(),
            "55 60 01 04 f0 03 00 0d 01 01 00 bb 34"
        );
    }

    #[test]
    fn multipoint_off_bytes() {
        let ear = model_by_id(0xB171).unwrap();
        assert_eq!(
            wire(ear, NothingSetting::Multipoint(false)).unwrap(),
            "55 60 01 1a f0 01 00 0d 00 98 08"
        );
    }

    // The EQ set follows the model: a listening-mode model uses F01D with its own byte for Rock.
    #[test]
    fn eq_write_uses_model_table() {
        let plus = model_by_name("CMF Buds 2 Plus").unwrap();
        assert_eq!(
            wire(plus, NothingSetting::EqPreset(EqPreset::Rock)).unwrap(),
            "55 60 01 1d f0 02 00 0d 01 00 3a fa"
        );
        // and the GET that follows asks the same message the parser reads
        let n = readings(plus);
        let (_, _, get) = request_for(NothingSetting::EqPreset(EqPreset::Rock), plus, &n).unwrap();
        assert_eq!(get.kind(), 0xC050);
    }

    // Turning bass off sends the level the device reported, as it sent it.
    #[test]
    fn bass_off_carries_the_reported_level() {
        let ear = model_by_id(0xB171).unwrap();
        let off = NothingSetting::EnhancedBass(EnhancedBass {
            enabled: false,
            level: 0,
        });
        assert_eq!(wire(ear, off).unwrap(), {
            let bytes = encode(0xF051, 13, &[0, 6]).unwrap();
            bytes
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<Vec<_>>()
                .join(" ")
        });
    }

    #[test]
    fn refusals_are_typed_and_build_nothing() {
        let ear = model_by_id(0xB171).unwrap();
        let buds_pro = model_by_id(0xB163).unwrap();
        let cmf_pro2 = model_by_id(0xB172).unwrap();
        let headphone = model_by_id(0xB198).unwrap();
        // a noise mode the model does not have
        assert_eq!(
            wire(
                buds_pro,
                NothingSetting::NoiseControl(NothingNoise::AncAdaptive)
            ),
            Err(ApiError::InvalidValue {
                what: "noise control mode"
            })
        );
        // a feature the model lacks
        assert_eq!(
            wire(ear, NothingSetting::SpatialAudio(true)),
            Err(ApiError::FeatureNotOnModel {
                feature: "spatial audio",
                model: "Nothing Ear"
            })
        );
        // multipoint on a model that restarts when it changes
        assert!(matches!(
            wire(cmf_pro2, NothingSetting::Multipoint(false)),
            Err(ApiError::NotSupported { .. })
        ));
        // a bass level above the model's cap, and level 0
        let bass = |level| {
            NothingSetting::EnhancedBass(EnhancedBass {
                enabled: true,
                level,
            })
        };
        // (enhanced bass is turned off on this model, so its range check is asked directly)
        assert_eq!(
            set_request(bass(4), headphone, &readings(headphone)).unwrap_err(),
            ApiError::InvalidValue {
                what: "enhanced bass level"
            }
        );
        assert_eq!(
            wire(ear, bass(0)),
            Err(ApiError::InvalidValue {
                what: "enhanced bass level"
            })
        );
        assert!(wire(ear, bass(5)).is_ok());
        assert_eq!(
            wire(ear, bass(6)),
            Err(ApiError::InvalidValue {
                what: "enhanced bass level"
            })
        );
        // Advanced is never written
        assert_eq!(
            wire(headphone, NothingSetting::EqPreset(EqPreset::Advanced)),
            Err(ApiError::InvalidValue {
                what: "equalizer preset"
            })
        );
    }

    // Rule H3: a feature or preset that is turned off on the model is refused with its reason, before
    // a byte is sent and whatever the reading says. The rows are `guard::OFF_ON_MODEL`.
    #[test]
    fn a_turned_off_feature_is_refused_with_its_reason() {
        let off = |id: u16, setting| {
            let model = model_by_id(id).unwrap();
            match wire(model, setting) {
                Err(ApiError::NotSupported { reason }) => reason,
                other => panic!("{}: {other:?}", model.name),
            }
        };
        let bass_off = NothingSetting::EnhancedBass(EnhancedBass {
            enabled: false,
            level: 0,
        });
        assert!(off(0xB186, bass_off).contains("enhanced bass is turned off for this model"));
        let anc = NothingSetting::NoiseControl(NothingNoise::NoiseCancelling);
        assert!(off(0xB185, anc).contains("noise control is turned off for this model"));
        let personal = NothingSetting::PersonalizedAnc(true);
        assert!(off(0xB171, personal).contains("personalised noise cancelling is turned off"));
        let dirac = NothingSetting::EqPreset(EqPreset::Dirac);
        assert!(off(0xB179, dirac).contains("the Dirac preset is turned off"));
        // and it is written where the sources agree
        assert!(wire(model_by_id(0xB155).unwrap(), personal).is_ok());
        assert!(wire(model_by_id(0xB172).unwrap(), dirac).is_ok());
    }

    // A reading that is stale, unread or pending cannot be written on.
    #[test]
    fn unusable_readings_refuse() {
        let ear = model_by_id(0xB171).unwrap();
        let setting = NothingSetting::LowLatency(true);
        let state = ApiError::StateUnknown {
            feature: "low latency mode",
        };
        let mut n = readings(ear);
        n.low_latency = Reading::Value {
            value: WriteState::Confirmed(false),
            freshness: Freshness::Stale {
                since: Timestamp::from_millis(9),
            },
        };
        assert_eq!(request_for(setting, ear, &n).unwrap_err(), state);
        n.low_latency = Reading::Error(dc_core::ReadError::NoReply);
        assert_eq!(request_for(setting, ear, &n).unwrap_err(), state);
        n.low_latency = Reading::Value {
            value: WriteState::Pending {
                requested: true,
                last_confirmed: false,
                since: Timestamp::from_millis(9),
            },
            freshness: live(),
        };
        assert_eq!(
            request_for(setting, ear, &n).unwrap_err(),
            ApiError::WritePending
        );
        // an unanswered read elsewhere never refuses a write: nothing here knows of one
        let n = readings(ear);
        assert!(request_for(setting, ear, &n).is_ok());
    }

    // Fix round 1 M1. derived-upstream: nothingBudsSocket.js:218-225, c7d169b (0x401F only
    // without eqListeningModeType, 0x4050 only with it); models from the table (CMFBuds2Plus.js).
    #[test]
    fn eq_replies_are_gated_by_the_models_type() {
        let ear = model_by_id(0xB171).unwrap();
        let plus = model_by_name("CMF Buds 2 Plus").unwrap();
        assert!(!eq_reply_unused(Some(ear), kind::EQ_RET));
        assert!(eq_reply_unused(Some(ear), kind::LISTENING_MODE_RET));
        assert!(eq_reply_unused(Some(plus), kind::EQ_RET));
        assert!(!eq_reply_unused(Some(plus), kind::LISTENING_MODE_RET));
        assert!(!eq_reply_unused(None, kind::EQ_RET));
        assert!(!eq_reply_unused(Some(ear), kind::BATTERY_RET));
    }
}
