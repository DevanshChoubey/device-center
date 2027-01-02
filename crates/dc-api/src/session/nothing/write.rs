// Ported from BudsLink (https://github.com/maniacx/BudsLink), nothingBuds/nothingBudsSocket.js
// (the setters setEnhancedBass :748-753 and the _set* functions that send ANC_SET, EQ_SET,
// LATENCY_SET, IN_EAR_SET, PERSONALIZED_ANC_SET, SPATIAL_SET and DUAL_SET; the replies and
// notifications that confirm them :190-270), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Writes in the Nothing session: refuse, mark pending, send once, confirm by what the device
//! reports.
//!
//! A write sends the SET once and then the matching GET: at once, or after a pause on the models that
//! need one ([`pace`]). It is `Confirmed` by the first
//! report of that setting that shows exactly the requested value: the reply that echoes the
//! GET's sequence number, or a later push of the setting. A report that shows another value ends
//! it as `NotConfirmed` and the reported value is shown; 5 s without a report ends it the same
//! way. The SET is never re-sent. On a model with a pause, a reply that still shows the old value
//! does not end the write yet: the GET, a read, is sent once more, and its reply decides.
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
use dc_protocol::nothing::custom_eq::Bands;
use dc_protocol::nothing::frame::Frame;
use dc_protocol::nothing::gesture::{self, Gesture, GestureWrite};
use dc_protocol::nothing::guard::{self, Refusal};
use dc_protocol::nothing::message::{POWER_OFF_MINUTES, Request, kind};
use dc_protocol::nothing::models::{EqPreset, NothingModel};
use tokio::sync::oneshot;
use tokio::time::Instant;
use tracing::debug;

use super::read::Feature;
use super::{Session, Stop};
use crate::nothing::{
    EnhancedBass, MULTIPOINT_RESTARTS, NothingReadings, NothingSetting, bass_max,
};
use crate::session::reading::{time_out, update};
use crate::{ApiError, Setting, WriteOutcome};

mod pace;
mod power_off;

/// How long a write waits for the device to report the value.
const WRITE_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

/// The feature named when a Nothing session is asked for a Sony setting.
const FEATURE_SONY: &str = "Sony headphone settings";
/// The feature named when a Nothing session is asked for a Galaxy Buds setting.
const FEATURE_GALAXY: &str = "Galaxy Buds settings";
/// The feature named when a Nothing session is asked for a Soundcore setting.
const FEATURE_SOUNDCORE: &str = "Soundcore settings";
/// The feature named when a Nothing session is asked for a Bose setting.
const FEATURE_BOSE: &str = "Bose settings";
/// The feature named when a Nothing session is asked for a Fast Pair setting.
const FEATURE_GFPS: &str = "Fast Pair settings";
/// The feature named when a Nothing session is asked for a Pixel Buds setting.
const FEATURE_PIXEL: &str = "Pixel Buds settings";
/// The feature named when a Nothing session is asked for an OPPO-family setting.
const FEATURE_OPPO: &str = "OPPO-family settings";
/// The feature named when a Nothing session is asked for a Cambridge Audio setting.
const FEATURE_CAMBRIDGE: &str = "Cambridge Audio settings";
/// The feature named when this session is asked for a Xiaomi or Redmi setting.
const FEATURE_XIAOMI: &str = "Xiaomi or Redmi settings";
/// The feature named when this session is asked for a Sennheiser setting.
const FEATURE_SENNHEISER: &str = "Sennheiser settings";
const FEATURE_AIRPODS: &str = "AirPods and Beats settings";
const FEATURE_EDIFIER: &str = "Edifier settings";
const FEATURE_VIVO: &str = "vivo and iQOO settings";
const FEATURE_EARBUDS: &str = "settings of another brand";
const FEATURE_JBL: &str = "JBL settings";
const FEATURE_HUAWEI: &str = "Huawei and Honor settings";
const FEATURE_JABRA: &str = "Jabra settings";

/// The write in flight.
#[derive(Debug)]
pub(super) struct PendingWrite {
    /// What was asked for; a report must show it.
    setting: NothingSetting,
    reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
    /// The sequence number of the read-back GET, once sent: only the reply that echoes it decides
    /// the write.
    read_back: Option<u8>,
    /// How many read-back GETs may still go out. While one may, a report of the old value does not
    /// decide the write (see [`pace`]).
    reads_left: u8,
    /// The reply to the last GET still showed the old value.
    read_old: bool,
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
        NothingSetting::PowerOffTime(_) | NothingSetting::PutBackPowerOffTime => "power-off timer",
        NothingSetting::InEarDetection(_) => "in-ear detection",
        NothingSetting::SpatialAudio(_) => "spatial audio",
        NothingSetting::Multipoint(_) => "multipoint",
        NothingSetting::CustomEq(_) => "custom equalizer curve",
        NothingSetting::Gesture(_) => "gestures",
    }
}

fn feature_of(setting: NothingSetting) -> Feature {
    match setting {
        NothingSetting::NoiseControl(_) => Feature::Noise,
        NothingSetting::PersonalizedAnc(_) => Feature::PersonalizedAnc,
        NothingSetting::EqPreset(_) => Feature::Eq,
        NothingSetting::EnhancedBass(_) => Feature::Bass,
        NothingSetting::LowLatency(_) => Feature::Latency,
        NothingSetting::PowerOffTime(_) | NothingSetting::PutBackPowerOffTime => Feature::PowerOff,
        NothingSetting::InEarDetection(_) => Feature::InEar,
        NothingSetting::SpatialAudio(_) => Feature::Spatial,
        NothingSetting::Multipoint(_) => Feature::Dual,
        NothingSetting::CustomEq(_) => Feature::CustomEq,
        NothingSetting::Gesture(_) => Feature::Gestures,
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

/// Whether the enhanced bass `reported` is the one asked for: off is off whatever level the device
/// reports with it.
pub(super) fn bass_met(want: EnhancedBass, reported: EnhancedBass) -> bool {
    reported.enabled == want.enabled && (!want.enabled || reported.level == want.level)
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
        NothingSetting::EnhancedBass(v) => run_op(
            &mut n.enhanced_bass,
            &v,
            |reported, want| bass_met(*want, *reported),
            op,
        ),
        NothingSetting::LowLatency(v) => run_op(&mut n.low_latency, &v, exact, op),
        NothingSetting::PowerOffTime(v) => run_op(&mut n.power_off, &v, exact, op),
        // Turned into the change above before it gets here.
        NothingSetting::PutBackPowerOffTime => false,
        NothingSetting::InEarDetection(v) => run_op(&mut n.in_ear_detection, &v, exact, op),
        NothingSetting::SpatialAudio(v) => run_op(&mut n.spatial_audio, &v, exact, op),
        NothingSetting::Multipoint(v) => run_op(&mut n.multipoint, &v, exact, op),
        NothingSetting::CustomEq(v) => run_op(&mut n.custom_eq, &v, exact, op),
        // The table shown with this press changed. Once the device reported, that is the reported
        // table itself exactly when the press does what was asked.
        NothingSetting::Gesture(change) => {
            let mut offered = n.choices.gestures.iter();
            let both = offered
                .any(|c| c.both_earbuds && c.control == change.control && c.press == change.press);
            let want = n
                .gestures
                .value()
                .map(|w| gesture::changed(both, w.shown(), change));
            want.is_some_and(|want| run_op(&mut n.gestures, &want, exact, op))
        }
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
        NothingSetting::PowerOffTime(_) | NothingSetting::PutBackPowerOffTime => {
            usable(&n.power_off, feature).map(drop)
        }
        NothingSetting::InEarDetection(_) => usable(&n.in_ear_detection, feature).map(drop),
        NothingSetting::SpatialAudio(_) => usable(&n.spatial_audio, feature).map(drop),
        NothingSetting::Multipoint(_) => usable(&n.multipoint, feature).map(drop),
        NothingSetting::CustomEq(_) => usable(&n.custom_eq, feature).map(drop),
        NothingSetting::Gesture(_) => usable(&n.gestures, feature).map(drop),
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
        NothingSetting::PowerOffTime(minutes) => {
            if !caps.power_off {
                return Err(lacks(feature, model));
            }
            if !POWER_OFF_MINUTES.contains(&minutes) {
                return Err(ApiError::InvalidValue {
                    what: "power-off timer",
                });
            }
            let standby = n
                .power_off_standby
                .ok_or(ApiError::StateUnknown { feature })?;
            (setting, Request::SetPowerOff { standby, minutes })
        }
        // Without an old value there is nothing to put back.
        NothingSetting::PutBackPowerOffTime => {
            return Err(ApiError::Refused {
                reason: "there is no old value of the power-off timer to put back",
            });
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
                    reason: MULTIPOINT_RESTARTS,
                });
            }
            (setting, Request::SetDual(on))
        }
        NothingSetting::CustomEq(curve) => {
            if !curve.in_range() {
                return Err(ApiError::InvalidValue {
                    what: "equalizer gain",
                });
            }
            let bands = Bands::of(model.id).ok_or_else(|| read_only(model, Feature::CustomEq))?;
            (setting, Request::SetCustomEq { curve, bands })
        }
        NothingSetting::Gesture(change) => (setting, gesture_request(change, model, n)?),
    };
    Ok((setting, set))
}

/// The refusal of a write that is not checked on `model`, with the guard's reason.
fn read_only(model: &NothingModel, feature: Feature) -> ApiError {
    let reason = feature
        .guarded()
        .and_then(|f| guard::read_only(model, f))
        .unwrap_or("this can only be read on this model");
    ApiError::NotSupported { reason }
}

/// The gesture SET: one that is on the model, with an action it takes, in the form checked there.
/// A Headphone (1) gets the table it reported with one action changed.
fn gesture_request(
    change: Gesture,
    model: &NothingModel,
    n: &NothingReadings,
) -> Result<Request, ApiError> {
    if guard::read_only(model, guard::Feature::Gestures).is_some() {
        return Err(read_only(model, Feature::Gestures));
    }
    let taken = gesture::accepted(model.id, change.control, change.press);
    if taken.is_empty() {
        return Err(ApiError::InvalidValue { what: "gesture" });
    }
    if change.action.needs_nothing_phone() || !taken.contains(&change.action) {
        return Err(ApiError::InvalidValue {
            what: "gesture action",
        });
    }
    let feature = "gestures";
    let table = usable(&n.gestures, feature)?.shown();
    if !table.iter().any(|g| g.same_press(&change)) {
        return Err(ApiError::StateUnknown { feature });
    }
    let write = if let Some(write) = gesture::single_write(model.id, change) {
        write
    } else {
        let whole = gesture::changed(false, table, change);
        GestureWrite::WholeHeadphone(
            whole
                .try_into()
                .map_err(|_| ApiError::StateUnknown { feature })?,
        )
    };
    Ok(Request::SetGesture(write))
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
        let Some(level) = asked
            .level
            .filter(|level| (1..=bass_max(cap)).contains(level))
        else {
            return Err(ApiError::InvalidValue {
                what: "enhanced bass level",
            });
        };
        let request = Request::SetBass { on: true, level };
        return Ok((NothingSetting::EnhancedBass(asked), request));
    }
    let Some(kept) = usable(&n.enhanced_bass, feature)?.shown().level else {
        return Err(ApiError::InvalidValue {
            what: "enhanced bass level",
        });
    };
    Ok((
        NothingSetting::EnhancedBass(EnhancedBass {
            enabled: false,
            level: Some(kept),
        }),
        Request::SetBass {
            on: false,
            level: kept,
        },
    ))
}

impl Session {
    /// One write: refuse it, or mark it pending, send the SET once, read it back, and answer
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
        let before = match self.before_power_off(setting).await {
            Ok(before) => before,
            // The link went during the read before the change: that is answered too.
            Err(stop) => {
                let _ = reply.send(Err(match stop {
                    Stop::LinkLost => ApiError::NotConnected,
                    Stop::Closed => ApiError::Shutdown,
                }));
                return Err(stop);
            }
        };
        let setting = match before {
            Ok(setting) => setting,
            Err(error) => {
                let _ = reply.send(Err(error));
                return Ok(());
            }
        };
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
            reads_left: 0,
            read_old: false,
        });
        self.send(&set).await?;
        let deadline = Instant::now()
            .checked_add(WRITE_WAIT)
            .unwrap_or_else(Instant::now);
        let reported = if let Some(pause) = pace::read_back_pause(self.model) {
            self.read_back_after(&get, pause, deadline).await?
        } else {
            // No frame is handled between these sends (the session awaits nothing else), so the
            // number is in place before anything can arrive.
            let read_back = self.send(&get).await?;
            if let Some(write) = self.write.as_mut() {
                write.read_back = read_back;
            }
            self.pump_until(deadline, Self::settled).await?
        };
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
            Setting::Soundcore(_) => return Err(self.not_on_model(FEATURE_SOUNDCORE)),
            Setting::Bose(_) => return Err(self.not_on_model(FEATURE_BOSE)),
            Setting::Gfps(_) => return Err(self.not_on_model(FEATURE_GFPS)),
            Setting::Pixel(_) => return Err(self.not_on_model(FEATURE_PIXEL)),
            Setting::Oppo(_) => return Err(self.not_on_model(FEATURE_OPPO)),
            Setting::Cambridge(_) => return Err(self.not_on_model(FEATURE_CAMBRIDGE)),
            Setting::Xiaomi(_) => return Err(self.not_on_model(FEATURE_XIAOMI)),
            Setting::Sennheiser(_) => return Err(self.not_on_model(FEATURE_SENNHEISER)),
            Setting::Airpods(_) => return Err(self.not_on_model(FEATURE_AIRPODS)),
            Setting::Edifier(_) => return Err(self.not_on_model(FEATURE_EDIFIER)),
            Setting::Vivo(_) => return Err(self.not_on_model(FEATURE_VIVO)),
            Setting::Earbuds(_) => return Err(self.not_on_model(FEATURE_EARBUDS)),
            Setting::Jbl(_) => return Err(self.not_on_model(FEATURE_JBL)),
            Setting::Huawei(_) => return Err(self.not_on_model(FEATURE_HUAWEI)),
            Setting::Jabra(_) => return Err(self.not_on_model(FEATURE_JABRA)),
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
mod tests;
