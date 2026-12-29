// Ported from BudsLink (https://github.com/maniacx/BudsLink), galaxyBudsSocket.js (the setters
// :715-889, `_encode` :140; the extended status and updates that confirm them, processData
// :142-218, `_parseExtendedStatusUpdate` :526-690), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Writes in the Galaxy session: refuse, mark pending, send once, confirm by what the device
//! reports.
//!
//! The same for every model: a noise control write is the 0x78 mode byte, 0x80 (ambient sound on or
//! off, Buds and Buds+) or 0x98 (noise cancelling on or off, Buds Live), as `Request::frame` picks
//! it from the model, and its 0x42 acknowledgement, 0x77, 0x81 or 0x9B push, or a status that shows the
//! mode confirms it. The equalizer (0x86) is confirmed by its 0x42 acknowledgement, or by a status that
//! shows the preset. A request the protocol refuses (a mode the model lacks, a wire form not ported,
//! the equalizer on a model it is not shown to work on) is refused before a byte is sent, as `FeatureNotOnModel`, `InvalidValue` or an honest
//! `NotSupported`.
//!
//! Galaxy has no per-setting GET (plan call 1). A write sends the SET once and then one 0x61. It
//! is `Confirmed` by the earbuds' acknowledgement (0x42) of exactly that setting and value, or by
//! the first report of that setting, an extended status or its update push (0x77, 0x84, 0x90,
//! 0x92), when the report equals the request. A report that differs ends it as `NotConfirmed` and
//! the reported value is shown; 5 s without either ends it the same way. The SET is never
//! re-sent. An acknowledgement with no value, or another one, settles nothing.
//!
//! A write of the value a reading already shows is still sent: any report that follows shows
//! the device's value, so `Confirmed` says the device holds it now, which is what the user
//! asked for; it does not claim the SET changed anything.
//!
//! Every refusal happens before a byte is sent, on the readings the device last reported on
//! this link. A 0x61 still owed never refuses or holds a write: only a status after every 0x61
//! sent before the write's own decides it, and a write that ends undecided after one was paid
//! keeps its own 0x61 owed for 5 s more (a dropped reply costs one `NotConfirmed`).

use dc_core::{Freshness, Reading, Timestamp, WriteState};
use dc_protocol::galaxy::messages::{
    Change, GalaxyEq, MessageError, Request, TouchAndHold, curve_first, has_curve,
};
use dc_protocol::galaxy::models::{GalaxyModel, TouchAction};
use tokio::sync::oneshot;
use tokio::time::Instant;
use tracing::debug;

use super::find::not_worn;
use super::values::{NOT_IN_LAYOUT, touch_hold};
use super::{Session, Stop};
use crate::galaxy_snapshot::GalaxyReadings;
use crate::oppo::FindAction;
use crate::session::reading::{observe, time_out, update};
use crate::{ApiError, GALAXY_EQ_OFF, GalaxySetting, Setting, WriteOutcome};

/// The feature named when a Galaxy session is asked for a Sony setting.
const FEATURE_SONY: &str = "Sony headphone settings";
/// The feature named when a Galaxy session is asked for a Pixel Buds setting.
const FEATURE_PIXEL: &str = "Pixel Buds settings";
/// The feature named when a Galaxy session is asked for a Nothing setting.
const FEATURE_NOTHING: &str = "Nothing settings";
/// The feature named when a Galaxy session is asked for a Soundcore setting.
const FEATURE_SOUNDCORE: &str = "Soundcore settings";
/// The feature named when a Galaxy session is asked for a Fast Pair setting.
const FEATURE_GFPS: &str = "Fast Pair settings";
/// The feature named when a Galaxy session is asked for an OPPO-family setting.
const FEATURE_OPPO: &str = "OPPO-family settings";
/// The feature named when a Galaxy session is asked for a Cambridge Audio setting.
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

/// Why a reading of the model that the firmware does not send cannot be written.
const NOT_REPORTED: &str =
    "this firmware does not report this setting, so a change could not be confirmed";
/// Why a setting this model's status does not carry cannot be written: only its own report could
/// confirm the change, and none comes.
const NOT_IN_LAYOUT_WRITE: &str =
    "this model's status does not report this setting, so a change could not be confirmed";
/// Reason for a feature turned off in this version, other than the equalizer.
const DISABLED: &str = "this change is turned off in this version while a safety fix is checked";
/// Why a setting whose wire form is not ported cannot be written.
const NOT_PORTED: &str = "this model's form of this setting is not supported yet";

/// Feature names in [`ApiError::StateUnknown`] (lower case, they sit inside a sentence).
const NOISE_CONTROL: &str = "noise control";
const AMBIENT_LEVEL: &str = "ambient level";
const ANC_LEVEL: &str = "noise-cancelling level";
const NOISE_CYCLE: &str = "noise cycle";
const DETECT_CONVERSATIONS: &str = "voice detection";
const CONVERSATION_TIMEOUT: &str = "conversation timeout";
const EQUALIZER: &str = "equalizer";
const STEREO_BALANCE: &str = "stereo balance";
const TOUCH_LOCK: &str = "touch lock";
const TOUCH_AND_HOLD: &str = "touch and hold";
const SIDETONE: &str = "sidetone";
const ONE_EARBUD: &str = "noise control with one earbud";
const OUTSIDE_DOUBLE_TAP: &str = "double tap for volume";
const AMBIENT_CUSTOM: &str = "custom ambient sound";
const LOW_LATENCY: &str = "low latency";
const CURVE: &str = "own equalizer curve";

/// The write in flight.
#[derive(Debug)]
pub(super) struct PendingWrite {
    /// The request that went out; its value is what a report must show.
    request: Request,
    /// The number of this write's own 0x61 among the owed ones: owed 0x61 with a lower number
    /// were sent before it, and the extended statuses that pay them off come before its answer
    /// and are not it.
    pub(super) start_seq: u64,
    /// An extended status was paid off during the write.
    pub(super) paid: bool,
    /// A status was quarantined for this write (a ghost was live, Amendment 3b): if it times
    /// out it leaves a short ghost of its own (Ruling 3b-d).
    pub(super) quarantined: bool,
    reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
}

impl PendingWrite {
    /// The request that went out.
    pub(super) fn request(&self) -> Request {
        self.request.clone()
    }
}

/// Puts back in `now` the reading that `request` writes, as it is in `before`: a report that
/// predates the write changes every other reading but not the one the write waits on.
pub(super) fn keep_slot(now: &mut GalaxyReadings, before: &GalaxyReadings, request: &Request) {
    match request {
        Request::SetNoiseControl(_) => now.noise_control = before.noise_control.clone(),
        Request::SetAmbientLevel(_) => now.ambient_level = before.ambient_level.clone(),
        Request::SetAncLevel(_) => now.anc_level = before.anc_level.clone(),
        Request::SetNoiseCycle(_) => now.noise_cycle = before.noise_cycle.clone(),
        Request::SetDetectConversations(_) => {
            now.detect_conversations = before.detect_conversations.clone();
        }
        Request::SetConversationTimeout(_) => {
            now.conversation_timeout = before.conversation_timeout.clone();
        }
        Request::SetEq(_) => now.eq = before.eq.clone(),
        Request::SetStereoBalance(_) => now.stereo_balance = before.stereo_balance.clone(),
        Request::SetTouchLock(_) => now.touch_lock = before.touch_lock.clone(),
        Request::SetTouch(_) => now.touch_and_hold = before.touch_and_hold.clone(),
        Request::SetSidetone(_) => now.sidetone = before.sidetone.clone(),
        Request::SetOneEarbud(_) => now.one_earbud = before.one_earbud.clone(),
        Request::SetOutsideDoubleTap(_) => {
            now.outside_double_tap = before.outside_double_tap.clone();
        }
        Request::SetAmbientCustom(_) => now.ambient_custom = before.ambient_custom.clone(),
        Request::SetLowLatency(_) => now.low_latency = before.low_latency.clone(),
        Request::SetCurve(_) => now.more.curve.clone_from(&before.more.curve),
        Request::SetBeside(change, _) => match change {
            Change::Switch(switch, _) => {
                if let (Some(now), Some(before)) = (
                    now.more.switches.get_mut(switch),
                    before.more.switches.get(switch),
                ) {
                    *now = before.clone();
                }
            }
            Change::TouchOn(_) => now.touch_lock = before.touch_lock.clone(),
            Change::AmbientCustom(_) => now.ambient_custom = before.ambient_custom.clone(),
            Change::Touch(_) => now.touch_and_hold = before.touch_and_hold.clone(),
        },
        Request::ExtendedStatus
        | Request::ManagerInfo
        | Request::AllData
        | Request::Curves
        | Request::Find(_) => {}
    }
}

/// Whether both requests write the same reading.
pub(super) fn same_reading(a: &Request, b: &Request) -> bool {
    use std::mem::discriminant;
    match (a, b) {
        (Request::SetBeside(a, _), Request::SetBeside(b, _)) => match (a, b) {
            (Change::Switch(a, _), Change::Switch(b, _)) => a == b,
            (a, b) => discriminant(a) == discriminant(b),
        },
        (a, b) => discriminant(a) == discriminant(b),
    }
}

/// Checks `setting` against the model and the readings and builds its request. Nothing is sent
/// and nothing is changed.
///
/// A side of a touch-and-hold setting left `None` keeps the action the device last reported for
/// it.
///
/// # Errors
/// - [`ApiError::FeatureNotOnModel`] when the model lacks the feature.
/// - [`ApiError::InvalidValue`] for a value outside the model's range, an all-off noise cycle, a
///   value we cannot name, or a touch action the model does not list.
/// - [`ApiError::NotSupported`] when the firmware does not report the setting (call 8) or its
///   wire form is not ported.
/// - [`ApiError::StateUnknown`] when the reading is stale or has no value, and a touch side is
///   to be kept or the write is to be built on it.
/// - [`ApiError::WritePending`] when a write to this setting waits for the device.
pub(crate) fn request_for(
    setting: &GalaxySetting,
    current: &GalaxyReadings,
    model: &GalaxyModel,
) -> Result<Request, ApiError> {
    let request = match *setting {
        GalaxySetting::NoiseControl(mode) => Request::SetNoiseControl(mode),
        GalaxySetting::AmbientLevel(level) => Request::SetAmbientLevel(level),
        GalaxySetting::AncLevel(level) => Request::SetAncLevel(level),
        GalaxySetting::NoiseCycle(cycle) => Request::SetNoiseCycle(cycle),
        GalaxySetting::DetectConversations(on) => Request::SetDetectConversations(on),
        GalaxySetting::ConversationTimeout(timeout) => Request::SetConversationTimeout(timeout),
        GalaxySetting::Eq(eq) => Request::SetEq(eq),
        GalaxySetting::StereoBalance(balance) => Request::SetStereoBalance(balance),
        GalaxySetting::TouchLock(on) => Request::SetTouchLock(on),
        GalaxySetting::TouchAndHold { left, right } => touch_request(left, right, current, model)?,
        GalaxySetting::Sidetone(on) => Request::SetSidetone(on),
        GalaxySetting::OneEarbud(on) => Request::SetOneEarbud(on),
        GalaxySetting::OutsideDoubleTap(on) => Request::SetOutsideDoubleTap(on),
        GalaxySetting::AmbientCustom(custom) => Request::SetAmbientCustom(custom),
        GalaxySetting::LowLatency(on) => Request::SetLowLatency(on),
        GalaxySetting::Switch(switch, on) => {
            Request::SetBeside(Change::Switch(switch, on), current.beside())
        }
        GalaxySetting::Curve(curve) => Request::SetCurve(curve),
        GalaxySetting::Find(action) => Request::Find(action == FindAction::Start),
    };
    let request = request.beside(model, current.beside());
    // The model's table and ranges are the protocol's to judge; the frame is not kept.
    request
        .frame(model)
        .map_err(|error| refusal(&error, model.name))?;
    ready(&request, current)?;
    Ok(request)
}

/// The touch-and-hold request: the raw value of each side, from the action asked for or, for a
/// side left `None`, from what the device last reported.
fn touch_request(
    left: Option<TouchAction>,
    right: Option<TouchAction>,
    current: &GalaxyReadings,
    model: &GalaxyModel,
) -> Result<Request, ApiError> {
    let kept = if left.is_none() || right.is_none() {
        Some(*usable(&current.touch_and_hold, TOUCH_AND_HOLD)?.shown())
    } else {
        None
    };
    let side = |asked: Option<TouchAction>, kept: Option<TouchAction>| match asked {
        Some(action) => model.touch.raw(action).ok_or(ApiError::InvalidValue {
            what: "touch and hold action",
        }),
        None => kept
            .and_then(|action| model.touch.raw(action).or_else(|| unlisted(action)))
            .ok_or(ApiError::StateUnknown {
                feature: TOUCH_AND_HOLD,
            }),
    };
    Ok(Request::SetTouch(TouchAndHold {
        left: side(left, kept.map(|k| k.left))?,
        right: side(right, kept.map(|k| k.right))?,
    }))
}

/// The raw value the device reported for an action our table has no name for.
fn unlisted(action: TouchAction) -> Option<u8> {
    if let TouchAction::Unknown(raw) = action {
        Some(raw)
    } else {
        None
    }
}

/// A write the protocol refuses to encode.
pub(super) fn refusal(error: &MessageError, model: &'static str) -> ApiError {
    match error {
        MessageError::NotOnModel { what } => ApiError::FeatureNotOnModel {
            feature: what,
            model,
        },
        MessageError::OutOfRange { what, .. } | MessageError::Unknown { what, .. } => {
            ApiError::InvalidValue { what }
        }
        MessageError::Unproven { reason, .. } => ApiError::NotSupported { reason },
        MessageError::NotPorted { .. } => ApiError::NotSupported { reason: NOT_PORTED },
        // The equalizer has its own wording; any other disabled feature gets the general one.
        MessageError::Disabled { what: "equalizer" } => ApiError::NotSupported {
            reason: GALAXY_EQ_OFF,
        },
        MessageError::NotRead { what } => ApiError::StateUnknown { feature: what },
        // `NotSent` is the wire guard refusing an id; a request this module builds never gets
        // there, and if one ever did it must read as turned off.
        MessageError::Disabled { .. } | MessageError::NotSent { .. } => {
            ApiError::NotSupported { reason: DISABLED }
        }
        // Decoding errors and encoding failures never come from a request this module builds;
        // each is still named for what it is.
        MessageError::TooShort { .. } => ApiError::InvalidValue {
            what: "setting (message too short)",
        },
        MessageError::NotAscii => ApiError::InvalidValue {
            what: "setting (text is not printable ASCII)",
        },
        MessageError::Frame(_) => ApiError::InvalidValue {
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
        // The reason says whose silence it is: the model's status layout, or the firmware's.
        Reading::Unsupported { reason } if reason == NOT_IN_LAYOUT => Err(ApiError::NotSupported {
            reason: NOT_IN_LAYOUT_WRITE,
        }),
        Reading::Unsupported { .. } => Err(ApiError::NotSupported {
            reason: NOT_REPORTED,
        }),
        Reading::Error(_) => Err(ApiError::StateUnknown { feature }),
    }
}

/// Whether the reading `request` writes can be written now.
fn ready(request: &Request, g: &GalaxyReadings) -> Result<(), ApiError> {
    match request {
        Request::SetNoiseControl(_) => usable(&g.noise_control, NOISE_CONTROL).map(drop),
        Request::SetAmbientLevel(_) => usable(&g.ambient_level, AMBIENT_LEVEL).map(drop),
        Request::SetAncLevel(_) => usable(&g.anc_level, ANC_LEVEL).map(drop),
        Request::SetNoiseCycle(_) => usable(&g.noise_cycle, NOISE_CYCLE).map(drop),
        Request::SetDetectConversations(_) => {
            usable(&g.detect_conversations, DETECT_CONVERSATIONS).map(drop)
        }
        Request::SetConversationTimeout(_) => {
            usable(&g.conversation_timeout, CONVERSATION_TIMEOUT).map(drop)
        }
        Request::SetEq(_) => usable(&g.eq, EQUALIZER).map(drop),
        Request::SetStereoBalance(_) => usable(&g.stereo_balance, STEREO_BALANCE).map(drop),
        Request::SetTouchLock(_) => usable(&g.touch_lock, TOUCH_LOCK).map(drop),
        Request::SetTouch(_) => usable(&g.touch_and_hold, TOUCH_AND_HOLD).map(drop),
        Request::SetSidetone(_) => usable(&g.sidetone, SIDETONE).map(drop),
        Request::SetOneEarbud(_) => usable(&g.one_earbud, ONE_EARBUD).map(drop),
        Request::SetOutsideDoubleTap(_) => {
            usable(&g.outside_double_tap, OUTSIDE_DOUBLE_TAP).map(drop)
        }
        Request::SetAmbientCustom(_) => usable(&g.ambient_custom, AMBIENT_CUSTOM).map(drop),
        Request::SetLowLatency(_) => usable(&g.low_latency, LOW_LATENCY).map(drop),
        Request::SetCurve(_) => match &g.more.curve {
            Some(curve) => usable(curve, CURVE).map(drop),
            None => Err(ApiError::StateUnknown { feature: CURVE }),
        },
        Request::SetBeside(change, _) => match change {
            Change::Switch(switch, _) => match g.more.switches.get(switch) {
                Some(reading) => usable(reading, switch.name()).map(drop),
                None => Err(ApiError::StateUnknown {
                    feature: switch.name(),
                }),
            },
            Change::TouchOn(_) => usable(&g.touch_lock, TOUCH_LOCK).map(drop),
            Change::AmbientCustom(_) => usable(&g.ambient_custom, AMBIENT_CUSTOM).map(drop),
            Change::Touch(_) => usable(&g.touch_and_hold, TOUCH_AND_HOLD).map(drop),
        },
        Request::Find(true) => not_worn(&g.wear),
        Request::Find(false) => Ok(()),
        // Not settings: never built by `request_for`.
        Request::ExtendedStatus | Request::ManagerInfo | Request::AllData | Request::Curves => {
            Err(ApiError::InvalidValue { what: "setting" })
        }
    }
}

/// The reading a request writes, with the value a report must show to confirm it.
trait Slot {
    /// Marks the write pending (`WriteState::request`).
    fn start(&mut self, now: Timestamp) -> Result<(), ApiError>;
    /// Whether the write still waits for the device.
    fn is_pending(&self) -> bool;
    /// Whether the device confirmed exactly the requested value.
    fn is_confirmed(&self) -> bool;
    /// No report came in time: a pending write becomes not confirmed.
    fn time_out(&mut self);
    /// The device acknowledged the requested value: it is the confirmed one now.
    fn acknowledge(&mut self, freshness: Freshness);
}

struct Target<'a, T> {
    reading: &'a mut Reading<WriteState<T>>,
    want: T,
    feature: &'static str,
}

impl<T: Clone + PartialEq> Slot for Target<'_, T> {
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

    fn is_pending(&self) -> bool {
        matches!(
            &*self.reading,
            Reading::Value {
                value: WriteState::Pending { .. },
                ..
            }
        )
    }

    fn is_confirmed(&self) -> bool {
        matches!(
            &*self.reading,
            Reading::Value { value: WriteState::Confirmed(reported), .. }
                if *reported == self.want
        )
    }

    fn time_out(&mut self) {
        update(self.reading, time_out);
    }

    fn acknowledge(&mut self, freshness: Freshness) {
        observe(self.reading, self.want.clone(), freshness);
    }
}

/// The reading `request` writes. `None` for a request that is not a setting.
fn slot<'a>(
    g: &'a mut GalaxyReadings,
    model: &GalaxyModel,
    request: &Request,
) -> Option<Box<dyn Slot + 'a>> {
    fn target<'a, T: Clone + PartialEq + 'a>(
        reading: &'a mut Reading<WriteState<T>>,
        want: T,
        feature: &'static str,
    ) -> Box<dyn Slot + 'a> {
        Box::new(Target {
            reading,
            want,
            feature,
        })
    }
    let slot = match *request {
        Request::SetNoiseControl(v) => target(&mut g.noise_control, v, NOISE_CONTROL),
        Request::SetAmbientLevel(v) => target(&mut g.ambient_level, v, AMBIENT_LEVEL),
        Request::SetAncLevel(v) => target(&mut g.anc_level, v, ANC_LEVEL),
        Request::SetNoiseCycle(v) => target(&mut g.noise_cycle, v, NOISE_CYCLE),
        Request::SetDetectConversations(v) => {
            target(&mut g.detect_conversations, v, DETECT_CONVERSATIONS)
        }
        Request::SetConversationTimeout(v) => {
            target(&mut g.conversation_timeout, v, CONVERSATION_TIMEOUT)
        }
        Request::SetEq(v) => target(&mut g.eq, v, EQUALIZER),
        Request::SetStereoBalance(v) => target(&mut g.stereo_balance, v, STEREO_BALANCE),
        Request::SetTouchLock(v) => target(&mut g.touch_lock, v, TOUCH_LOCK),
        Request::SetTouch(raw) => target(
            &mut g.touch_and_hold,
            touch_hold(model, raw),
            TOUCH_AND_HOLD,
        ),
        Request::SetSidetone(v) => target(&mut g.sidetone, v, SIDETONE),
        Request::SetOneEarbud(v) => target(&mut g.one_earbud, v, ONE_EARBUD),
        Request::SetOutsideDoubleTap(v) => target(&mut g.outside_double_tap, v, OUTSIDE_DOUBLE_TAP),
        Request::SetAmbientCustom(v) => target(&mut g.ambient_custom, v, AMBIENT_CUSTOM),
        Request::SetLowLatency(v) => target(&mut g.low_latency, v, LOW_LATENCY),
        Request::SetCurve(v) => target(g.more.curve.as_mut()?, v, CURVE),
        Request::SetBeside(change, _) => match change {
            Change::Switch(switch, on) => {
                target(g.more.switches.get_mut(&switch)?, on, switch.name())
            }
            Change::TouchOn(on) => target(&mut g.touch_lock, !on, TOUCH_LOCK),
            Change::AmbientCustom(v) => target(&mut g.ambient_custom, v, AMBIENT_CUSTOM),
            Change::Touch(raw) => target(
                &mut g.touch_and_hold,
                touch_hold(model, raw),
                TOUCH_AND_HOLD,
            ),
        },
        // Find my earbuds has no reading: `Session::find` sends it.
        Request::ExtendedStatus
        | Request::ManagerInfo
        | Request::AllData
        | Request::Curves
        | Request::Find(_) => {
            return None;
        }
    };
    Some(slot)
}

impl Session {
    /// One write: refuse it, or mark it pending, send the SET once and one 0x61, and answer when
    /// the device reports on it or 5 s have passed.
    pub(super) async fn set(
        &mut self,
        setting: Setting,
        reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
    ) -> Result<(), Stop> {
        // Drain: every frame already received is handled before the SET is built, so none is
        // read after the write is pending (rule A5). Owed replies never hold the write.
        if let Err(stop) = self.drain().await {
            // The write is not in flight yet, so `finish` cannot answer it: say why it will
            // never run (a lost link is not a shutdown).
            let _ = reply.send(Err(match stop {
                Stop::LinkLost => ApiError::NotConnected,
                Stop::Closed => ApiError::Shutdown,
            }));
            return Err(stop);
        }
        if let Setting::Galaxy(GalaxySetting::Find(action)) = setting {
            return self.find(action, reply).await;
        }
        let request = match self.begin(setting) {
            Ok(request) => request,
            Err(error) => {
                let _ = reply.send(Err(error));
                return Ok(());
            }
        };
        self.forget_expired_statuses();
        self.write = Some(PendingWrite {
            request: request.clone(),
            start_seq: self.status_seq,
            paid: false,
            quarantined: false,
            reply,
        });
        self.unacknowledged = Some(request.clone());
        self.send_change(&request).await?;
        let deadline = self.request_status().await?;
        let reported = self.pump_until(deadline, Self::settled).await?;
        self.conclude(reported);
        Ok(())
    }

    /// Sends the frame of a change. The own curve goes out with the choice of its preset, in the order the model's app has, and
    /// is asked for again: its acknowledgement may not name the gains.
    async fn send_change(&mut self, request: &Request) -> Result<(), Stop> {
        if !matches!(request, Request::SetCurve(_)) {
            return self.send(request).await;
        }
        let choose = Request::SetEq(GalaxyEq::Custom);
        let (first, then) = if curve_first(self.model.id) {
            (request, &choose)
        } else {
            (&choose, request)
        };
        self.send(first).await?;
        self.send(then).await?;
        self.send(&Request::Curves).await
    }

    /// Checks the setting and, if it can be written, marks it pending, in one step.
    fn begin(&self, setting: Setting) -> Result<Request, ApiError> {
        let feature = match setting {
            Setting::Galaxy(galaxy) => Ok(galaxy),
            // A Galaxy session has no Pixel settings.
            Setting::Pixel(_) => Err(FEATURE_PIXEL),
            // Fast Pair settings belong to a Fast Pair session.
            Setting::Gfps(_) => Err(FEATURE_GFPS),
            // Nor Soundcore, OPPO-family, Cambridge Audio or Xiaomi settings.
            Setting::Soundcore(_) => Err(FEATURE_SOUNDCORE),
            Setting::Oppo(_) => Err(FEATURE_OPPO),
            Setting::Cambridge(_) => Err(FEATURE_CAMBRIDGE),
            Setting::Xiaomi(_) => Err(FEATURE_XIAOMI),
            Setting::Sennheiser(_) => Err(FEATURE_SENNHEISER),
            Setting::Airpods(_) => Err(FEATURE_AIRPODS),
            Setting::Edifier(_) => Err(FEATURE_EDIFIER),
            Setting::Vivo(_) => Err(FEATURE_VIVO),
            Setting::Earbuds(_) => Err(FEATURE_EARBUDS),
            Setting::Jbl(_) => Err(FEATURE_JBL),
            Setting::Huawei(_) => Err(FEATURE_HUAWEI),
            Setting::Jabra(_) => Err(FEATURE_JABRA),
            // A Galaxy session has no Sony settings.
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
            | Setting::VoiceNotifications(_) => Err(FEATURE_SONY),
            // Nor Bose or Nothing settings.
            Setting::Bose(_) => Err("Bose settings"),
            Setting::Nothing(_) => Err(FEATURE_NOTHING),
        };
        let galaxy = feature.map_err(|feature| ApiError::FeatureNotOnModel {
            feature,
            model: self.model.name,
        })?;
        let now = self.clock.now();
        let model = self.model;
        let mut result = Err(ApiError::StateUnknown {
            feature: "settings",
        });
        self.state.send_if_modified(|s| {
            let Some(g) = s.galaxy.as_mut() else {
                return false;
            };
            result = request_for(&galaxy, g, model).and_then(|request| {
                let mut slot =
                    slot(g, model, &request).ok_or(ApiError::InvalidValue { what: "setting" })?;
                slot.start(now)?;
                Ok(request)
            });
            result.is_ok()
        });
        debug!(ok = result.is_ok(), "write requested");
        result
    }

    /// An acknowledgement (0x42) of `id` with `value`. When it names the last SET and its value the
    /// reading shows that value as confirmed, which settles the write in flight (or corrects the
    /// reading of one a resent status just ended). Returns whether it did.
    pub(super) fn acknowledge(&mut self, id: u8, value: &[u8], freshness: Freshness) -> bool {
        let model = self.model;
        let Some(request) = self
            .unacknowledged
            .take_if(|r| r.acknowledged_by(model, id, value))
        else {
            self.curve_chosen(id, value, freshness);
            return false;
        };
        self.state.send_modify(|s| {
            if let Some(mut slot) = s.galaxy.as_mut().and_then(|g| slot(g, model, &request)) {
                slot.acknowledge(freshness);
            }
        });
        self.note_newer(request);
        true
    }

    /// The earbuds took the preset of the own curve, which goes out beside a change of the curve.
    fn curve_chosen(&self, id: u8, value: &[u8], freshness: Freshness) {
        let chosen = Request::SetEq(GalaxyEq::Custom);
        if !has_curve(self.model.id) || !chosen.acknowledged_by(self.model, id, value) {
            return;
        }
        self.state.send_modify(|s| {
            if let Some(g) = s.galaxy.as_mut() {
                observe(&mut g.eq, GalaxyEq::Custom, freshness);
            }
        });
    }

    /// Whether the write in flight no longer waits: the device reported on its reading.
    fn settled(&self) -> bool {
        let Some(write) = &self.write else {
            return true;
        };
        let model = self.model;
        let mut settled = true;
        // Read-only: nothing is changed, so nobody is woken.
        self.state.send_if_modified(|s| {
            if let Some(slot) = s
                .galaxy
                .as_mut()
                .and_then(|g| slot(g, model, &write.request))
            {
                settled = !slot.is_pending();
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
        if !reported && write.quarantined {
            // Its reply was quarantined, so it owes no debt (3b-c); its own late reply must not
            // confirm the next write either, so a short ghost lives one reply timeout (3b-d).
            let until = Instant::now()
                .checked_add(super::REPLY_WAIT)
                .unwrap_or_else(Instant::now);
            self.short_ghosts.push(until);
        }
        if !reported && write.paid {
            // A status was paid off but none answered this write: the device dropped one of the
            // requests. This write's own 0x61 stays owed but is forgotten after 5 s, so that a
            // late (not dropped) reply to it pays that entry and does not settle the next
            // write, while a dropped one costs at most one more `NotConfirmed`. Its natural forget time is kept, so
            // the early forgetting leaves a ghost (Amendment 3b).
            let forget = Instant::now()
                .checked_add(super::REPLY_WAIT)
                .unwrap_or_else(Instant::now);
            for owed in &mut self.status_owed {
                if owed.seq == write.start_seq && owed.forget > forget {
                    owed.forget = forget;
                }
            }
        }
        let model = self.model;
        let mut confirmed = false;
        self.state.send_modify(|s| {
            if let Some(mut slot) = s
                .galaxy
                .as_mut()
                .and_then(|g| slot(g, model, &write.request))
            {
                if reported {
                    confirmed = slot.is_confirmed();
                } else {
                    slot.time_out();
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
