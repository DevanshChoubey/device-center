// Ported from BudsLink (https://github.com/maniacx/BudsLink), boseBuds/boseBudsSocket.js (the
// setters :635-1067) and boseBudsDevice.js (`_setCustomEq` :1137-1142), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Writes in the Bose session: refuse, mark pending, send once, confirm by what the device
//! reports (plan calls 6, 7 and 8).
//!
//! Every core write is a SETGET (a START for the audio mode), so the device answers with the
//! value it now holds. The write is `Confirmed` when the STATUS (or RESULT, for the audio mode)
//! of the same function reports exactly the requested value within 5 s. An ERROR frame, a report
//! of another value, or 5 s of silence end it as `NotConfirmed`. The SET is never re-sent and
//! there is one write at a time. Upstream sets its UI optimistically and confirms nothing.
//!
//! The equalizer goes band by band, as upstream: only the bands that differ, in band order, each
//! waiting for its STATUS; the first STATUS that differs stops the sequence.
//!
//! Every refusal happens before a byte is sent, on the readings the device last reported on this
//! link.

use std::collections::VecDeque;
use std::time::Duration;

use dc_core::{Freshness, Reading, Timestamp, WriteState};
use dc_protocol::bose::messages::{
    AnrMode, Cnc, EqBand, Language, Message, MessageError, Request, Sidetone, SpatialMode,
    VoicePrompts, encode_request, request_function,
};
use dc_protocol::bose::models::BoseModel;
use tokio::sync::mpsc::error::TryRecvError;
use tokio::sync::oneshot;
use tokio::time::Instant;
use tracing::debug;

use super::queue::{OWED_FORGET, Owed};
use super::values::function_of;
use super::{Session, Stop};
use crate::bose_snapshot::{AudioMode, BoseReadings, BoseSetting, Has, audio_mode};
use crate::session::reading::{time_out, update};
use crate::{ApiError, Setting, WriteOutcome};

/// How long the device has to report the value (the wait the Sony and Galaxy sessions use).
pub(super) const WRITE_WAIT: Duration = Duration::from_secs(5);

/// How long past its window a quarantined write's own reply is still expected: until then the
/// write leaves a ghost of its own, so that reply cannot decide the next write (ruling 3b-d). It
/// is two reply timeouts ([`WRITE_WAIT`]); a reply later than that, behind a late ghost reply, is
/// an accepted residual.
pub(super) const OWN_REPLY_TAIL: Duration = Duration::from_secs(10);

/// How long a write may wait behind queued requests before it is refused with
/// [`ApiError::TooManyRequests`] (amendment 2(b), (c): a bounded hold ending in a typed result).
pub(super) const HOLD_MAX: Duration = Duration::from_secs(5);

/// The feature named when a Bose session is asked for a Sony setting.
const FEATURE_SONY: &str = "Sony headphone settings";
/// The feature named when a Bose session is asked for a Galaxy setting.
const FEATURE_GALAXY: &str = "Galaxy Buds settings";
/// The feature named when a Bose session is asked for a setting of any other brand.
const FEATURE_OTHER: &str = "settings of another brand";

/// Why a setting the device has no reading for cannot be written.
const NOT_REPORTED: &str =
    "this device does not report this setting, so a change could not be confirmed";

/// Feature names in [`ApiError::StateUnknown`] and [`ApiError::FeatureNotOnModel`] (lower case,
/// they sit inside a sentence).
const ANR: &str = "noise reduction";
const NOISE_CANCELLING: &str = "noise cancelling";
const AUDIO_MODE: &str = "audio mode";
const EQUALIZER: &str = "equalizer";
const SPATIAL: &str = "spatial audio";
const MULTIPOINT: &str = "multipoint";
const SIDETONE: &str = "sidetone";
const AUTO_ANSWER: &str = "auto answer";
const AUTO_PAUSE: &str = "auto pause";
const AUTO_TRANSPARENCY: &str = "auto transparency";
const VOICE_PROMPTS: &str = "voice prompts";
const AUTO_POWER_OFF: &str = "auto power off";

/// What the device must report for a write to count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Target {
    Anr(AnrMode),
    Cnc(Cnc),
    Eq(Vec<EqBand>),
    AudioMode(AudioMode),
    Spatial(SpatialMode),
    Multipoint(bool),
    Sidetone(Sidetone),
    AutoAnswer(bool),
    AutoPause(bool),
    AutoTransparency(bool),
    VoicePrompts(VoicePrompts),
    AutoPowerOff(u8),
}

/// A write that can be sent: its requests in order, and what must be reported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Plan {
    /// The SET (or, for the equalizer, one SET per changed band, or one GET if none changed).
    pub(super) requests: Vec<Request>,
    /// The value the device must report.
    pub(super) target: Target,
}

/// The write in flight.
#[derive(Debug)]
pub(super) struct PendingWrite {
    target: Target,
    /// The request being sent or waiting for its report.
    current: Request,
    /// The requests after it (equalizer bands).
    rest: VecDeque<Request>,
    /// `current` has not gone out yet.
    awaiting: bool,
    /// Replies owed for the write's function when it was sent, oldest first. Bose replies carry no
    /// request id, so these frames are taken for the old requests' replies (applied as `Live`) and
    /// only a frame after them can decide the write; if the window closes first it is not
    /// confirmed (amendments of 2026-12-01).
    debts: Vec<Owed>,
    /// The earliest forget time of the debts a frame paid off. Only then (a frame may have been
    /// the write's own reply, taken for the debt's) does the write's own owed reply inherit it,
    /// whatever its own 30 s would give; if no debt was paid it is forgotten 30 s after the
    /// write's own window closed (audit M1, amendment 3).
    paid_forget: Option<Instant>,
    /// A frame of the write's function was received while a ghost lived and was not allowed to
    /// decide the write: the write's own reply has come, so it owes none (ruling 3b-c).
    quarantined: bool,
    /// The ghost that quarantined it was a forgotten read's (not another write's short ghost):
    /// only then does the write leave a short ghost of its own (ruling 3b-e).
    by_read_ghost: bool,
    /// When the report stops counting; set once `current` is out.
    due: Option<Instant>,
    reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
}

impl PendingWrite {
    /// When the report stops counting.
    pub(super) fn due(&self) -> Option<Instant> {
        self.due
    }

    /// `request` just went out: the wait starts if it is the write's.
    pub(super) fn sent(&mut self, request: Request, now: Instant) {
        if self.awaiting && self.current == request {
            self.awaiting = false;
            self.due = Some(now.checked_add(WRITE_WAIT).unwrap_or(now));
        }
    }
}

/// A write accepted while requests were queued, waiting to be built and sent.
#[derive(Debug)]
pub(super) struct QueuedWrite {
    /// When the hold ends: the write is refused if it has not gone out by then.
    pub(super) deadline: Instant,
    pub(super) setting: BoseSetting,
    pub(super) reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
}

/// How a report relates to the write in flight.
enum Report {
    /// Not about the write: only apply it.
    Other,
    /// An equalizer band is confirmed and more follow.
    Step,
    /// The last word: apply it, then judge it.
    Final,
}

/// A write the protocol refuses to encode.
fn refusal(error: &MessageError, model: &'static str) -> ApiError {
    match error {
        MessageError::NotOnModel { what } => ApiError::FeatureNotOnModel {
            feature: what,
            model,
        },
        MessageError::OutOfRange { what, .. } => ApiError::InvalidValue { what },
        // Decoding errors and encoding failures never come from a request this module builds;
        // each is still named for what it is.
        MessageError::TooShort { .. } | MessageError::BadLength { .. } => ApiError::InvalidValue {
            what: "setting (wrong length)",
        },
        MessageError::BadUtf8 { .. } => ApiError::InvalidValue {
            what: "setting (text is not valid UTF-8)",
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
        Reading::Unsupported { .. } => Err(ApiError::NotSupported {
            reason: NOT_REPORTED,
        }),
        Reading::Error(_) => Err(ApiError::StateUnknown { feature }),
    }
}

fn lacks(model: &BoseModel, has: bool, feature: &'static str) -> Result<(), ApiError> {
    if has {
        Ok(())
    } else {
        Err(ApiError::FeatureNotOnModel {
            feature,
            model: model.name,
        })
    }
}

/// Checks `setting` against the model and the readings and builds its requests. Nothing is sent
/// and nothing is changed.
///
/// A part of a setting left `None` keeps what the device last reported, taken from a `Live` or
/// `Snapshot` value only (plan call 8).
///
/// # Errors
/// - [`ApiError::FeatureNotOnModel`] when the model lacks the feature.
/// - [`ApiError::NotSupported`] when the device errored its GET for this setting.
/// - [`ApiError::StateUnknown`] when the reading is stale or has no value.
/// - [`ApiError::InvalidValue`] for a value outside its range, a language the device does not
///   list, or a battery announcement on a device that did not report support for it.
/// - [`ApiError::WritePending`] when a write to this setting waits for the device.
#[expect(clippy::too_many_lines, reason = "one arm per setting")]
pub(super) fn plan_write(
    setting: BoseSetting,
    current: &BoseReadings,
    model: &'static BoseModel,
) -> Result<Plan, ApiError> {
    let has = Has::of(model);
    let (requests, target) = match setting {
        BoseSetting::Anr(mode) => {
            lacks(model, has.anr, ANR)?;
            usable(&current.anr, ANR)?;
            (vec![Request::SetAnr(mode)], Target::Anr(mode))
        }
        BoseSetting::NoiseCancelling { level, enabled } => {
            lacks(model, has.noise_cancelling, NOISE_CANCELLING)?;
            let kept = *usable(&current.noise_cancelling, NOISE_CANCELLING)?.shown();
            if level.is_none() && enabled.is_none() {
                return Err(ApiError::InvalidValue {
                    what: "noise cancelling (nothing to change)",
                });
            }
            let next = Cnc {
                level: level.unwrap_or(kept.level),
                enabled: enabled.unwrap_or(kept.enabled),
            };
            (
                vec![Request::SetCnc {
                    level: next.level,
                    enabled: next.enabled,
                }],
                Target::Cnc(next),
            )
        }
        BoseSetting::AudioMode(index) => {
            lacks(model, has.audio_mode, AUDIO_MODE)?;
            usable(&current.audio_mode, AUDIO_MODE)?;
            (
                vec![Request::SelectAudioMode(index)],
                Target::AudioMode(audio_mode(model, index)),
            )
        }
        BoseSetting::Eq(gains) => {
            lacks(model, has.eq, EQUALIZER)?;
            let mut next = usable(&current.eq, EQUALIZER)?.shown().clone();
            let mut requests = Vec::new();
            for (band, (index, given)) in next.iter_mut().zip((0_u8..).zip(gains)) {
                let Some(gain) = given else { continue };
                if !(band.min..=band.max).contains(&gain) {
                    return Err(ApiError::InvalidValue {
                        what: "equalizer gain",
                    });
                }
                if band.gain != gain {
                    band.gain = gain;
                    requests.push(Request::SetEqBand { band: index, gain });
                }
            }
            if requests.is_empty() {
                // Nothing differs: ask for the value, and confirm from the reply (plan call 7).
                requests.push(Request::GetEq);
            }
            (requests, Target::Eq(next))
        }
        BoseSetting::Spatial(mode) => {
            lacks(model, has.spatial, SPATIAL)?;
            usable(&current.spatial, SPATIAL)?;
            (vec![Request::SetSpatial(mode)], Target::Spatial(mode))
        }
        BoseSetting::Multipoint(on) => {
            lacks(model, has.multipoint, MULTIPOINT)?;
            usable(&current.multipoint, MULTIPOINT)?;
            (vec![Request::SetMultipoint(on)], Target::Multipoint(on))
        }
        BoseSetting::Sidetone(value) => {
            lacks(model, has.sidetone, SIDETONE)?;
            usable(&current.sidetone, SIDETONE)?;
            (vec![Request::SetSidetone(value)], Target::Sidetone(value))
        }
        BoseSetting::AutoAnswer(on) => {
            lacks(model, has.auto_answer, AUTO_ANSWER)?;
            usable(&current.auto_answer, AUTO_ANSWER)?;
            (vec![Request::SetAutoAnswer(on)], Target::AutoAnswer(on))
        }
        BoseSetting::AutoPause(on) => {
            lacks(model, has.auto_pause, AUTO_PAUSE)?;
            usable(&current.auto_pause, AUTO_PAUSE)?;
            (vec![Request::SetAutoPause(on)], Target::AutoPause(on))
        }
        BoseSetting::AutoTransparency(on) => {
            lacks(model, has.auto_transparency, AUTO_TRANSPARENCY)?;
            usable(&current.auto_transparency, AUTO_TRANSPARENCY)?;
            (
                vec![Request::SetAutoTransparency(on)],
                Target::AutoTransparency(on),
            )
        }
        BoseSetting::VoicePrompts {
            enabled,
            language,
            battery_announce,
        } => {
            lacks(model, has.voice_prompts, VOICE_PROMPTS)?;
            let kept = *usable(&current.voice_prompts, VOICE_PROMPTS)?.shown();
            let language = language.unwrap_or(kept.language);
            if !language_listed(language, kept.supported) {
                return Err(ApiError::InvalidValue {
                    what: "voice prompt language",
                });
            }
            // An announcement can only be asked for on a device that reported support for it.
            let announce = match (battery_announce, kept.battery_announce) {
                (Some(_), None) => {
                    return Err(ApiError::InvalidValue {
                        what: "voice prompt battery announcement",
                    });
                }
                (Some(asked), Some(_)) => Some(asked),
                (None, kept) => kept,
            };
            let next = VoicePrompts {
                enabled: enabled.unwrap_or(kept.enabled),
                language,
                supported: kept.supported,
                battery_announce: announce,
            };
            (
                vec![Request::SetVoicePrompts {
                    enabled: next.enabled,
                    language: next.language,
                    battery_announce: next.battery_announce,
                }],
                Target::VoicePrompts(next),
            )
        }
        BoseSetting::AutoPowerOff(minutes) => {
            lacks(model, has.auto_power_off, AUTO_POWER_OFF)?;
            usable(&current.auto_power_off, AUTO_POWER_OFF)?;
            (
                vec![Request::SetAutoPowerOff(minutes)],
                Target::AutoPowerOff(minutes),
            )
        }
    };
    // The model's table and ranges are the protocol's to judge; the frames are not kept.
    for request in &requests {
        encode_request(request, &model.caps).map_err(|error| refusal(&error, model.name))?;
    }
    Ok(Plan { requests, target })
}

/// Whether the device's list of languages (bit n for language code n) has `language`.
fn language_listed(language: Language, supported: u32) -> bool {
    1_u32
        .checked_shl(u32::from(language.code()))
        .is_some_and(|bit| supported & bit != 0)
}

/// The reading a target writes, with the value a report must show to confirm it.
trait Slot {
    /// Marks the write pending (`WriteState::request`).
    fn start(&mut self, now: Timestamp) -> Result<(), ApiError>;
    /// Whether the device confirmed exactly the requested value.
    fn is_confirmed(&self) -> bool;
    /// No report came in time: a pending write becomes not confirmed.
    fn time_out(&mut self);
}

struct Slotted<'a, T> {
    reading: &'a mut Reading<WriteState<T>>,
    want: T,
    feature: &'static str,
}

impl<T: Clone + PartialEq> Slot for Slotted<'_, T> {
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
}

fn slotted<'a, T: Clone + PartialEq + 'a>(
    reading: &'a mut Reading<WriteState<T>>,
    want: T,
    feature: &'static str,
) -> Box<dyn Slot + 'a> {
    Box::new(Slotted {
        reading,
        want,
        feature,
    })
}

/// The reading a target writes.
fn slot<'a>(b: &'a mut BoseReadings, target: &Target) -> Box<dyn Slot + 'a> {
    match target {
        Target::Anr(v) => slotted(&mut b.anr, *v, ANR),
        Target::Cnc(v) => slotted(&mut b.noise_cancelling, *v, NOISE_CANCELLING),
        Target::Eq(v) => slotted(&mut b.eq, v.clone(), EQUALIZER),
        Target::AudioMode(v) => slotted(&mut b.audio_mode, *v, AUDIO_MODE),
        Target::Spatial(v) => slotted(&mut b.spatial, *v, SPATIAL),
        Target::Multipoint(v) => slotted(&mut b.multipoint, *v, MULTIPOINT),
        Target::Sidetone(v) => slotted(&mut b.sidetone, *v, SIDETONE),
        Target::AutoAnswer(v) => slotted(&mut b.auto_answer, *v, AUTO_ANSWER),
        Target::AutoPause(v) => slotted(&mut b.auto_pause, *v, AUTO_PAUSE),
        Target::AutoTransparency(v) => slotted(&mut b.auto_transparency, *v, AUTO_TRANSPARENCY),
        Target::VoicePrompts(v) => slotted(&mut b.voice_prompts, *v, VOICE_PROMPTS),
        Target::AutoPowerOff(v) => slotted(&mut b.auto_power_off, *v, AUTO_POWER_OFF),
    }
}

impl Session {
    /// One write: refuse it, or hold it until the queue is idle; only then is it built from the
    /// readings, marked pending and sent (see `start_queued`). The answer comes when the device
    /// reports on it or 5 s after the request went out.
    pub(super) fn set(
        &mut self,
        setting: Setting,
        reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
    ) {
        let bose = match setting {
            Setting::Bose(bose) => bose,
            // A Bose session has no Sony or Galaxy settings.
            Setting::Listening(_)
            | Setting::EqPreset(_)
            | Setting::EqBands(_)
            | Setting::SpeakToChat(_)
            | Setting::SpeakToChatConfig(_)
            | Setting::Dsee(_)
            | Setting::PauseWhenTakenOff(_)
            | Setting::AutoPowerOff(_)
            | Setting::VoiceNotifications(_) => {
                let _ = reply.send(Err(self.not_on_model(FEATURE_SONY)));
                return;
            }
            Setting::Galaxy(_) => {
                let _ = reply.send(Err(self.not_on_model(FEATURE_GALAXY)));
                return;
            }
            Setting::Nothing(_) | Setting::Soundcore(_) => {
                let _ = reply.send(Err(self.not_on_model(FEATURE_OTHER)));
                return;
            }
        };
        if self.write.is_some() || self.queued.is_some() {
            let _ = reply.send(Err(ApiError::WritePending));
            return;
        }
        // Refuse now what can already be refused; nothing is built to send and nothing is marked
        // pending. The write is built again from the readings of the moment it goes out.
        if let Err(error) = self.check_write(bose) {
            let _ = reply.send(Err(error));
            return;
        }
        self.queued = Some(QueuedWrite {
            deadline: Instant::now()
                .checked_add(self.hold_max)
                .unwrap_or_else(Instant::now),
            setting: bose,
            reply,
        });
    }

    /// Checks `setting` against the readings now: nothing is changed. Replies still owed never
    /// refuse a write; they only keep it from being decided (see `PendingWrite::debts`).
    fn check_write(&self, setting: BoseSetting) -> Result<Plan, ApiError> {
        let snapshot = self.state.borrow();
        let Some(b) = snapshot.bose.as_ref() else {
            return Err(ApiError::StateUnknown {
                feature: "settings",
            });
        };
        let plan = plan_write(setting, b, self.model)?;
        Ok(plan)
    }

    /// Reads every chunk already received and handles its frames. Err when the link is gone.
    fn drain_rx(&mut self) -> Result<(), Stop> {
        let mut lost = false;
        loop {
            match self.rx.try_recv() {
                Ok(bytes) => self.inbox.extend(self.decoder.push(&bytes)),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    lost = true;
                    break;
                }
            }
        }
        while let Some(frame) = self.inbox.pop_front() {
            self.handle_frame(&frame);
        }
        if lost { Err(Stop::LinkLost) } else { Ok(()) }
    }

    /// The queue is idle: take in everything the device already sent, then build the SET from the
    /// readings as they are, mark it pending and put it on the wire, with nothing handled in
    /// between (audit B1 and R).
    pub(super) async fn start_queued(&mut self) -> Result<(), Stop> {
        self.drain_rx()?;
        // A hold that ran out while this turn's frames were handled ends here, not on the wire.
        self.hold_expired(Instant::now());
        let Some(QueuedWrite { setting, reply, .. }) = self.queued.take() else {
            return Ok(());
        };
        let plan = match self.check_write(setting) {
            Ok(plan) => plan,
            Err(error) => {
                let _ = reply.send(Err(error));
                return Ok(());
            }
        };
        let now = self.clock.now();
        let mut result = Ok(());
        self.state.send_if_modified(|s| {
            let Some(b) = s.bose.as_mut() else {
                return false;
            };
            result = slot(b, &plan.target).start(now);
            result.is_ok()
        });
        debug!(ok = result.is_ok(), "write started");
        if let Err(error) = result {
            let _ = reply.send(Err(error));
            return Ok(());
        }
        let mut rest: VecDeque<Request> = plan.requests.into();
        let Some(current) = rest.pop_front() else {
            // `plan_write` always builds a request; if it ever did not, the pending mark is
            // undone by timing the write out.
            self.state.send_modify(|s| {
                if let Some(b) = s.bose.as_mut() {
                    slot(b, &plan.target).time_out();
                }
            });
            let _ = reply.send(Err(ApiError::InvalidValue { what: "setting" }));
            return Ok(());
        };
        // Replies still owed for this function are paid off before a reply can decide the write.
        let debts = self
            .queue
            .take_owed(request_function(&current), Instant::now());
        self.queue.push(current);
        self.write = Some(PendingWrite {
            debts,
            paid_forget: None,
            quarantined: false,
            by_read_ghost: false,
            target: plan.target,
            current,
            rest,
            awaiting: true,
            due: None,
            reply,
        });
        self.flush().await
    }

    fn not_on_model(&self, feature: &'static str) -> ApiError {
        ApiError::FeatureNotOnModel {
            feature,
            model: self.model.name,
        }
    }

    /// How `message` relates to the write in flight.
    fn report_of(&mut self, message: &Message) -> Report {
        let now = Instant::now();
        let ghost = self.queue.ghost_live(now);
        let read_ghost = self.queue.read_ghost_live(now);
        let Some(write) = self.write.as_mut().filter(|w| !w.awaiting) else {
            return Report::Other;
        };
        if function_of(message) != request_function(&write.current) {
            return Report::Other;
        }
        // A ghost is live: this frame may be the reply of a debt forgotten early, so it never
        // decides the write (it is applied as a reading; the write ends unconfirmed).
        // It still counted as a reply (it paid off what it could before getting here).
        if ghost {
            write.quarantined = true;
            write.by_read_ghost |= read_ghost;
            return Report::Other;
        }
        // Only an equalizer write has intermediate reports; every other request ends at the
        // first report of its function.
        if let Request::SetEqBand { band, gain } = &write.current
            && let Message::Eq(bands) = message
        {
            let confirmed = bands
                .get(usize::from(*band))
                .is_some_and(|b| b.gain == *gain);
            if confirmed && !write.rest.is_empty() {
                return Report::Step;
            }
        }
        Report::Final
    }

    /// Applies a report of a reading, and settles the write if it was about it.
    pub(super) fn apply_report(&mut self, message: &Message, freshness: Freshness, late: bool) {
        let report = if late {
            // A late reply to an earlier request: applied, never a report on the write.
            Report::Other
        } else {
            self.report_of(message)
        };
        match report {
            Report::Other => self.apply_reading(message, freshness),
            Report::Final => {
                self.apply_reading(message, freshness);
                self.conclude(true);
            }
            Report::Step => self.next_band(message, freshness),
        }
    }

    /// An equalizer band is confirmed: the write stays pending, shows what the device now holds,
    /// and the next band's request is queued.
    fn next_band(&mut self, message: &Message, freshness: Freshness) {
        let Message::Eq(bands) = message else {
            return;
        };
        self.state.send_modify(|s| {
            if let Some(b) = s.bose.as_mut()
                && let Reading::Value {
                    value: WriteState::Pending { last_confirmed, .. },
                    freshness: shown_at,
                } = &mut b.eq
            {
                last_confirmed.clone_from(bands);
                *shown_at = freshness;
            }
        });
        let Some(write) = self.write.as_mut() else {
            return;
        };
        if let Some(next) = write.rest.pop_front() {
            write.current = next;
            write.awaiting = true;
            write.due = None;
            self.queue.push(next);
        }
    }

    /// A frame of `function` arrived: if the write in flight was sent with replies still owed for
    /// it, this frame pays the oldest off and is not the write's report.
    pub(super) fn pays_write_debt(&mut self, function: u16, now: Instant) -> bool {
        let Some(write) = self
            .write
            .as_mut()
            .filter(|w| !w.awaiting && request_function(&w.current) == function)
        else {
            return false;
        };
        write.debts.retain(|d| d.forget_at > now);
        if write.debts.is_empty() {
            false
        } else {
            let paid = write.debts.remove(0);
            let mut ghost = None;
            if let Some(next) = write.debts.first_mut() {
                next.forget_at = next.forget_at.min(paid.forget_at);
                ghost = Some((next.forget_at, next.natural));
            }
            write.paid_forget = Some(
                write
                    .paid_forget
                    .map_or(paid.forget_at, |f| f.min(paid.forget_at)),
            );
            if let Some((forget_at, natural)) = ghost {
                self.queue.ghost_if_earlier(forget_at, natural);
            }
            true
        }
    }

    /// The device answered the write's function with an error: not confirmed.
    pub(super) fn write_error(&mut self, function: u16) {
        let waits = self
            .write
            .as_ref()
            .is_some_and(|w| !w.awaiting && request_function(&w.current) == function);
        if waits {
            self.conclude(false);
        }
    }

    /// The hold of a queued write ran out: it is refused with a typed error and nothing was sent.
    pub(super) fn hold_expired(&mut self, now: Instant) {
        if self.queued.as_ref().is_some_and(|q| q.deadline <= now)
            && let Some(queued) = self.queued.take()
        {
            debug!(
                hold_ms = u64::try_from(self.hold_max.as_millis()).unwrap_or(u64::MAX),
                "write refused: held behind queued requests past its limit"
            );
            let _ = queued.reply.send(Err(ApiError::TooManyRequests));
        }
    }

    /// The write ran out of time: not confirmed.
    pub(super) fn write_timed_out(&mut self, now: Instant) {
        if self
            .write
            .as_ref()
            .and_then(PendingWrite::due)
            .is_some_and(|due| due <= now)
        {
            debug!("write not confirmed within 5 s");
            // Its report may still come: it is owed, and pays off before it can settle a later
            // write (audit B2). It is forgotten 30 s on, or with the oldest debt it paid off.
            if let Some(write) = self.write.as_mut() {
                let function = request_function(&write.current);
                let own = now.checked_add(OWED_FORGET).unwrap_or(now);
                let forget_at = write.paid_forget.map_or(own, |paid| paid.min(own));
                for owed in write.debts.drain(..) {
                    self.queue.owe(owed);
                }
                // A reply that was received and quarantined is not owed any more (ruling 3b-c).
                if write.quarantined {
                    // Its own reply was received, but a slightly late one could still be taken
                    // for the next write's: a short ghost of its own (ruling 3b-d).
                    if write.by_read_ghost {
                        let tail = now.checked_add(OWN_REPLY_TAIL).unwrap_or(now);
                        self.queue.short_ghost(tail);
                    }
                } else {
                    self.queue.ghost_if_earlier(forget_at, own);
                    self.queue.owe(Owed {
                        function,
                        forget_at,
                        natural: own,
                    });
                }
            }
            self.conclude(false);
        }
    }

    /// Answers the write in flight: `reported` says whether the device reported on it.
    fn conclude(&mut self, reported: bool) {
        let Some(write) = self.write.take() else {
            return;
        };
        let mut confirmed = false;
        self.state.send_modify(|s| {
            if let Some(b) = s.bose.as_mut() {
                let mut slot = slot(b, &write.target);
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
