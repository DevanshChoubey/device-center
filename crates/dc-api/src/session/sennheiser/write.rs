// Ported from BudsLink src/lib/devices/senhBuds/senhBudsSocket.js (c7d169b), GPL-3.0-or-later.
// Copyright (C) maniacx and BudsLink contributors.
// Upstream: the setters (`:724-1233`, `setNoiseControl` to `setAutoPowerOff`) and the reply handling (`:86-111`).
// Deviation: upstream shows the value it just sent. We do not: a write is `Pending` until the
// device reports the value (rule A3).
// Deviation: upstream never reads a setting back after setting it. We send one GET after the SET.

//! Writes in the Sennheiser session: refuse, mark pending, send the SET once, read the setting
//! back once, confirm by what the device reports.
//!
//! The flow, one write at a time:
//! 1. Refused before any byte: another write is waiting (`WritePending`), the model is unknown
//!    (`NotSupported` or `StateUnknown`), it lacks the feature (`FeatureNotOnModel`), the value is
//!    not one it accepts (`InvalidValue`), or the setting was not reported on this link
//!    (`StateUnknown`).
//! 2. The reading becomes `Pending` and the SET goes out at once, whatever replies are owed.
//!    Replies carry no request id, so each reply pays off the oldest read it can answer; a reply
//!    that pays off a read sent before the SET is an old answer and never decides the write. A
//!    reply owed for more than 35 s is forgotten (taken as dropped). When a reply pays off an
//!    entry, the next entry that asks the same request takes the earlier forget time of the two,
//!    so one dropped reply is forgotten 35 s after its request however often the setting is read.
//!    An entry forgotten before its own 35 s leaves a ghost until then; while a ghost is live no
//!    reply to a read confirms a write (amendment 3b). Replies are still paid off as usual. A write
//!    that ends `NotConfirmed` because a reply was quarantined leaves a ghost of its own until its
//!    window end plus 5 s (ruling 3b-d), but only when a forgotten read's
//!    ghost quarantined it, so these short ghosts never chain (ruling 3b-e).
//! 3. The SET goes out once. After its reply, its error reply, or `PACE`, one GET reads the
//!    setting back. It is never sent again.
//! 4. The first report of the setting (a reply to the GET, or a notification) ends the write:
//!    `Confirmed` when it equals the request, `NotConfirmed` when it differs (the reading shows
//!    the device's value). An error reply to the SET or the GET, or 5 s after the SET, ends it as
//!    `NotConfirmed`.
//!
//! Crossfeed's SET reply (`0x2f00`) is not handled upstream; the read-back confirms it.

use dc_core::{Freshness, Reading, Timestamp, WriteState};
use dc_protocol::sennheiser::message::MessageError;
use dc_protocol::sennheiser::request::{Request, Write};
use std::time::Duration;
use tokio::sync::oneshot;
use tokio::time::Instant;
use tracing::debug;

use super::{REPLY_WAIT, Session};

/// An owed reply is forgotten this long after its request went out: 5 s of waiting plus 30 s.
/// Without request ids a dropped reply cannot be told from a late one; RFCOMM is ordered and
/// reliable, so a reply 30 s after its wait is not a realistic event (accepted residual risk).
const FORGET_AFTER: Duration = Duration::from_secs(35);

/// Most reads kept owed at once; the oldest is forgotten beyond it.
const MAX_OWED: usize = 64;

/// A read sent and not answered. The device's reply carries no request id, so replies are matched
/// to reads in the order they were sent.
pub(super) struct Owed {
    pub(super) request: Request,
    /// When this entry is forgotten: 35 s after it was sent, or earlier when an entry paid off
    /// before it was due sooner (amendment 3: the debt's clock never rolls forward).
    pub(super) forget_at: Instant,
    /// When this entry would be forgotten with nothing shortening its clock: 35 s after it was
    /// sent. An entry forgotten before this leaves a ghost until it.
    pub(super) natural: Instant,
    /// This is the read-back of the write in progress: its reply is the write's report.
    pub(super) for_write: bool,
}

use crate::sennheiser::{Has, SennheiserReadings, SennheiserSetting};
use crate::session::reading::{time_out, update};
use crate::{ApiError, Setting, WriteOutcome};

/// Why a setting of a model the device has not named cannot be written.
const NOT_RECOGNISED: &str = "this device's model is not recognised";
/// Why a setting the device refused to report cannot be written.
const NOT_REPORTED: &str =
    "this device does not report this setting, so a change could not be confirmed";

/// Where a write is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// The SET is in the queue or on its way out.
    Queued,
    /// The SET is out; its reply, error reply or `PACE` is awaited.
    Sent,
    /// The read-back is queued or out; a report is awaited.
    ReadBack,
}

/// The write in progress.
pub(super) struct ActiveWrite {
    write: Write,
    reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
    stage: Stage,
    /// 5 s after the SET went out.
    deadline: Option<Instant>,
    /// The read-back is in the queue and not sent yet.
    read_back_queued: bool,
    /// A reply was quarantined while this write waited (ruling 3b-d).
    quarantined: bool,
}

impl ActiveWrite {
    /// A reply was quarantined while this write waited.
    pub(super) fn mark_quarantined(&mut self) {
        self.quarantined = true;
    }
}

/// The reading a write changes, with what a report must show to confirm it.
trait Slot {
    /// Marks the write pending, if the reading was reported on this link and holds no write.
    fn start(&mut self, now: Timestamp) -> Result<(), ApiError>;
    /// Whether the write still waits for the device.
    fn is_pending(&self) -> bool;
    /// Whether the device holds exactly the requested value.
    fn is_confirmed(&self) -> bool;
    /// No report came in time: a pending write becomes not confirmed.
    fn time_out(&mut self);
}

fn begin<T: Clone>(
    reading: &mut Reading<WriteState<T>>,
    feature: &'static str,
    now: Timestamp,
    want: impl FnOnce(&T) -> T,
) -> Result<(), ApiError> {
    match reading {
        Reading::Value { value, freshness } => match freshness {
            Freshness::Stale { .. } => Err(ApiError::StateUnknown { feature }),
            Freshness::Live { .. } | Freshness::Snapshot { .. } => {
                let wanted = want(value.shown());
                *value = value
                    .clone()
                    .request(wanted, now)
                    .map_err(|_| ApiError::WritePending)?;
                Ok(())
            }
        },
        Reading::Unsupported { .. } => Err(ApiError::NotSupported {
            reason: NOT_REPORTED,
        }),
        Reading::Error(_) => Err(ApiError::StateUnknown { feature }),
    }
}

fn pending<T>(reading: &Reading<WriteState<T>>) -> bool {
    matches!(
        reading,
        Reading::Value {
            value: WriteState::Pending { .. },
            ..
        }
    )
}

/// A whole-value setting.
struct Target<'a, T> {
    reading: &'a mut Reading<WriteState<T>>,
    want: T,
    feature: &'static str,
}

impl<T: Clone + PartialEq> Slot for Target<'_, T> {
    fn start(&mut self, now: Timestamp) -> Result<(), ApiError> {
        let want = self.want.clone();
        begin(self.reading, self.feature, now, |_| want)
    }

    fn is_pending(&self) -> bool {
        pending(self.reading)
    }

    fn is_confirmed(&self) -> bool {
        matches!(
            &*self.reading,
            Reading::Value { value: WriteState::Confirmed(reported), .. } if *reported == self.want
        )
    }

    fn time_out(&mut self) {
        update(self.reading, time_out);
    }
}

/// One band of the equaliser: the other four keep the gains the device last reported.
struct Band<'a> {
    reading: &'a mut Reading<WriteState<[i8; 5]>>,
    index: usize,
    gain: i8,
}

impl Slot for Band<'_> {
    fn start(&mut self, now: Timestamp) -> Result<(), ApiError> {
        let (index, gain) = (self.index, self.gain);
        begin(self.reading, "equalizer", now, |shown| {
            let mut bands = *shown;
            if let Some(band) = bands.get_mut(index) {
                *band = gain;
            }
            bands
        })
    }

    fn is_pending(&self) -> bool {
        pending(self.reading)
    }

    fn is_confirmed(&self) -> bool {
        matches!(
            &*self.reading,
            Reading::Value { value: WriteState::Confirmed(bands), .. }
                if bands.get(self.index) == Some(&self.gain)
        )
    }

    fn time_out(&mut self) {
        update(self.reading, time_out);
    }
}

fn slot(r: &mut SennheiserReadings, write: Write) -> Box<dyn Slot + '_> {
    fn target<'a, T: Clone + PartialEq + 'a>(
        reading: &'a mut Reading<WriteState<T>>,
        want: T,
        write: Write,
    ) -> Box<dyn Slot + 'a> {
        Box::new(Target {
            reading,
            want,
            feature: feature(write),
        })
    }
    match write {
        Write::Anc(v) => target(&mut r.anc, v, write),
        Write::Adaptive(v) => target(&mut r.adaptive, v, write),
        Write::AntiWind(v) => target(&mut r.anti_wind, v, write),
        Write::NoiseLevel(v) => target(&mut r.noise_level, v, write),
        Write::AudioMode(v) => target(&mut r.audio_mode, v, write),
        Write::EqBand { index, gain_tenths } => Box::new(Band {
            reading: &mut r.eq,
            index: usize::from(index),
            gain: gain_tenths,
        }),
        Write::BassBoost(v) => target(&mut r.bass_boost, v, write),
        Write::Crossfeed(v) => target(&mut r.crossfeed, v, write),
        Write::Sidetone(v) => target(&mut r.sidetone, v, write),
        Write::ComfortCall(v) => target(&mut r.comfort_call, v, write),
        Write::PauseOnTransparency(v) => target(&mut r.pause_on_transparency, v, write),
        Write::OnHeadDetection(v) => target(&mut r.on_head_detection, v, write),
        Write::SmartPause(v) => target(&mut r.smart_pause, v, write),
        Write::AutoAnswer(v) => target(&mut r.auto_answer, v, write),
        Write::AutoPowerOff(v) => target(&mut r.auto_power_off, v, write),
    }
}

/// The name of the feature a write changes, as an error names it.
fn feature(write: Write) -> &'static str {
    match write {
        Write::Anc(_) => "noise cancelling",
        Write::Adaptive(_) => "adaptive noise cancelling",
        Write::AntiWind(_) => "anti-wind",
        Write::NoiseLevel(_) => "noise level",
        Write::AudioMode(_) => "audio mode",
        Write::EqBand { .. } => "equalizer",
        Write::BassBoost(_) => "bass boost",
        Write::Crossfeed(_) => "crossfeed",
        Write::Sidetone(_) => "sidetone",
        Write::ComfortCall(_) => "comfort calls",
        Write::PauseOnTransparency(_) => "pause on transparency",
        Write::OnHeadDetection(_) => "on-head detection",
        Write::SmartPause(_) => "smart pause",
        Write::AutoAnswer(_) => "auto answer",
        Write::AutoPowerOff(_) => "auto power off",
    }
}

/// The protocol write a setting asks for.
fn write_of(setting: SennheiserSetting) -> Write {
    match setting {
        SennheiserSetting::Anc(v) => Write::Anc(v),
        SennheiserSetting::Adaptive(v) => Write::Adaptive(v),
        SennheiserSetting::AntiWind(v) => Write::AntiWind(v),
        SennheiserSetting::NoiseLevel(v) => Write::NoiseLevel(v),
        SennheiserSetting::AudioMode(v) => Write::AudioMode(v),
        SennheiserSetting::EqBand { index, gain_tenths } => Write::EqBand { index, gain_tenths },
        SennheiserSetting::BassBoost(v) => Write::BassBoost(v),
        SennheiserSetting::Crossfeed(v) => Write::Crossfeed(v),
        SennheiserSetting::Sidetone(v) => Write::Sidetone(v),
        SennheiserSetting::ComfortCall(v) => Write::ComfortCall(v),
        SennheiserSetting::PauseOnTransparency(v) => Write::PauseOnTransparency(v),
        SennheiserSetting::OnHeadDetection(v) => Write::OnHeadDetection(v),
        SennheiserSetting::SmartPause(v) => Write::SmartPause(v),
        SennheiserSetting::AutoAnswer(v) => Write::AutoAnswer(v),
        SennheiserSetting::AutoPowerOff(v) => Write::AutoPowerOff(v),
    }
}

/// Whether the model has the feature a write changes.
fn model_has(has: Has, write: Write) -> bool {
    match write {
        Write::Anc(_) => has.anc,
        Write::Adaptive(_) => has.adaptive,
        Write::AntiWind(_) => has.anti_wind,
        Write::NoiseLevel(_) => has.noise_level,
        Write::AudioMode(_) => has.audio_mode,
        Write::EqBand { .. } => has.eq,
        Write::BassBoost(_) => has.bass_boost,
        Write::Crossfeed(_) => has.crossfeed,
        Write::Sidetone(_) => has.sidetone,
        Write::ComfortCall(_) => has.comfort_call,
        Write::PauseOnTransparency(_) => has.pause_on_transparency,
        Write::OnHeadDetection(_) => has.on_head_detection,
        Write::SmartPause(_) => has.smart_pause,
        Write::AutoAnswer(_) => has.auto_answer,
        Write::AutoPowerOff(_) => has.auto_power_off,
    }
}

/// Whether the model offers this value (the wire form is checked by `encode`).
fn offered(
    model: &dc_protocol::sennheiser::model::SennheiserModel,
    write: Write,
) -> Result<(), ApiError> {
    let caps = &model.caps;
    let ok = match write {
        Write::AudioMode(mode) => caps.audio_modes.contains(&mode),
        Write::Sidetone(level) => level < caps.sidetone_levels,
        Write::AutoPowerOff(delay) => caps.auto_power_off.contains(&delay),
        Write::EqBand { gain_tenths, .. } => caps
            .eq
            .is_none_or(|eq| i16::from(gain_tenths).abs() <= i16::from(eq.range_tenths)),
        Write::Anc(_)
        | Write::Adaptive(_)
        | Write::AntiWind(_)
        | Write::NoiseLevel(_)
        | Write::BassBoost(_)
        | Write::Crossfeed(_)
        | Write::ComfortCall(_)
        | Write::PauseOnTransparency(_)
        | Write::OnHeadDetection(_)
        | Write::SmartPause(_)
        | Write::AutoAnswer(_) => true,
    };
    if ok {
        return Ok(());
    }
    Err(ApiError::InvalidValue {
        what: match write {
            Write::AudioMode(_) => "audio mode",
            Write::Sidetone(_) => "sidetone level",
            Write::AutoPowerOff(_) => "auto power off",
            Write::EqBand { .. } => "eq gain",
            Write::Anc(_)
            | Write::Adaptive(_)
            | Write::AntiWind(_)
            | Write::NoiseLevel(_)
            | Write::BassBoost(_)
            | Write::Crossfeed(_)
            | Write::ComfortCall(_)
            | Write::PauseOnTransparency(_)
            | Write::OnHeadDetection(_)
            | Write::SmartPause(_)
            | Write::AutoAnswer(_) => "setting",
        },
    })
}

/// A write the protocol refuses to encode.
fn refusal(error: &MessageError) -> ApiError {
    match error {
        MessageError::InvalidValue { what, .. } => ApiError::InvalidValue { what },
        MessageError::WrongLength { .. } | MessageError::TooLong => {
            ApiError::InvalidValue { what: "setting" }
        }
    }
}

impl Session {
    /// One write: refuse it, or mark it pending and queue it.
    pub(super) fn set(
        &mut self,
        setting: Setting,
        reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
    ) {
        match self.begin(setting) {
            Ok(write) => {
                self.write = Some(ActiveWrite {
                    write,
                    reply,
                    stage: Stage::Queued,
                    deadline: None,
                    read_back_queued: false,
                    quarantined: false,
                });
                self.queue.push_front(Request::Set(write));
            }
            Err(error) => {
                let _ = reply.send(Err(error));
            }
        }
    }

    /// Checks the setting and, if it can be written, marks it pending, in one step.
    fn begin(&self, setting: Setting) -> Result<Write, ApiError> {
        if self.write.is_some() {
            return Err(ApiError::WritePending);
        }
        let Some(model) = self.model else {
            return Err(if self.unrecognised {
                ApiError::NotSupported {
                    reason: NOT_RECOGNISED,
                }
            } else {
                ApiError::StateUnknown {
                    feature: "settings",
                }
            });
        };
        let setting = match setting {
            Setting::Sennheiser(setting) => setting,
            Setting::Galaxy(_) => {
                return Err(ApiError::FeatureNotOnModel {
                    feature: "Galaxy Buds settings",
                    model: model.name,
                });
            }
            Setting::Listening(_)
            | Setting::EqPreset(_)
            | Setting::EqBands(_)
            | Setting::SpeakToChat(_)
            | Setting::SpeakToChatConfig(_)
            | Setting::Dsee(_)
            | Setting::PauseWhenTakenOff(_)
            | Setting::AutoPowerOff(_)
            | Setting::VoiceNotifications(_) => {
                return Err(ApiError::FeatureNotOnModel {
                    feature: "Sony headphone settings",
                    model: model.name,
                });
            }
        };
        let write = write_of(setting);
        if !model_has(Has::of(&model.caps), write) {
            return Err(ApiError::FeatureNotOnModel {
                feature: feature(write),
                model: model.name,
            });
        }
        offered(model, write)?;
        Request::Set(write).encode().map_err(|e| refusal(&e))?;
        let now = self.clock.now();
        let mut result = Err(ApiError::StateUnknown {
            feature: feature(write),
        });
        self.state.send_if_modified(|s| {
            let Some(r) = s.sennheiser.as_mut() else {
                return false;
            };
            result = slot(r, write).start(now);
            result.is_ok()
        });
        debug!(ok = result.is_ok(), "write requested");
        result.map(|()| write)
    }

    /// Forgets the replies owed for more than 35 s: they are taken as dropped.
    pub(super) fn forget_old_replies(&mut self) {
        let now = Instant::now();
        let ghosts = &mut self.ghosts;
        self.owed.retain(|o| {
            let keep = now < o.forget_at;
            if !keep && now < o.natural {
                ghosts.push(o.natural);
            }
            keep
        });
        ghosts.retain(|until| now < *until);
        self.short_ghosts.retain(|until| now < *until);
    }

    /// Whether an owed read was forgotten before its natural time and that time has not come
    /// yet (a ghost): its late reply may still be on its way and pay off a later request's
    /// entry, so no reply to a read can confirm a write (amendment 3b).
    ///
    /// Returns whether a forgotten read's ghost is live, and whether a short ghost of a write is.
    pub(super) fn ghost_live(&mut self) -> (bool, bool) {
        self.forget_old_replies();
        (!self.ghosts.is_empty(), !self.short_ghosts.is_empty())
    }

    /// `request` was just sent: the SET starts the 5 s a report may take.
    pub(super) fn sent(&mut self, request: Request, at: Instant) {
        self.forget_old_replies();
        if Request::READS.contains(&request) {
            let for_write = self
                .write
                .as_ref()
                .is_some_and(|a| a.stage == Stage::ReadBack && request == a.write.read_back());
            if self.owed.len() >= MAX_OWED {
                let dropped = self.owed.remove(0);
                if at < dropped.natural {
                    self.ghosts.push(dropped.natural);
                }
            }
            let natural = at.checked_add(FORGET_AFTER).unwrap_or(at);
            self.owed.push(Owed {
                request,
                forget_at: natural,
                natural,
                for_write,
            });
        }
        let Some(active) = self.write.as_mut() else {
            return;
        };
        if let Request::Set(write) = request {
            if write == active.write && active.stage == Stage::Queued {
                active.stage = Stage::Sent;
                active.deadline = at.checked_add(REPLY_WAIT);
            }
        } else if active.stage == Stage::ReadBack && request == active.write.read_back() {
            active.read_back_queued = false;
        }
    }

    /// The SET's reply, error reply or `PACE` passed: ask the device what it holds, once.
    fn read_back(&mut self) {
        let Some(active) = self.write.as_mut() else {
            return;
        };
        if active.stage != Stage::Sent {
            return;
        }
        active.stage = Stage::ReadBack;
        active.read_back_queued = true;
        let read = active.write.read_back();
        self.queue.push_front(read);
    }

    /// The device acknowledged the SET `request`.
    pub(super) fn acked(&mut self, request: u16) {
        if self
            .write
            .as_ref()
            .is_some_and(|a| a.write.command() == request)
        {
            self.read_back();
        }
    }

    /// The SET `write` was in flight for `PACE` with no reply.
    pub(super) fn paced(&mut self, write: Write) {
        if self.write.as_ref().is_some_and(|a| a.write == write) {
            self.read_back();
        }
    }

    /// An error reply to the request `request` (a command): ends the write when it refused the
    /// SET or the read-back.
    pub(super) fn refused(&mut self, request: u16) {
        let Some(active) = &self.write else {
            return;
        };
        let hit = match active.stage {
            Stage::Queued => false,
            Stage::Sent => request == active.write.command(),
            Stage::ReadBack => {
                request == active.write.command() || request == active.write.read_back().command()
            }
        };
        if hit {
            self.end_write(false);
        }
    }

    /// A report was applied: when it settled the write's reading, answer the write.
    pub(super) fn settle(&mut self) {
        let Some(active) = &self.write else {
            return;
        };
        // A reply to an earlier read is handled like a report that came before the SET.
        let stage = if self.paid_old {
            Stage::Queued
        } else {
            active.stage
        };
        let write = active.write;
        let now = self.clock.now();
        let mut still_pending = true;
        let mut confirmed = false;
        let mut restored = false;
        self.state.send_if_modified(|s| {
            let Some(r) = s.sennheiser.as_mut() else {
                return false;
            };
            let mut slot = slot(r, write);
            still_pending = slot.is_pending();
            if still_pending {
                return false;
            }
            match stage {
                // A report arrived before the SET went out: it cannot be its effect, and the
                // write is still wanted, if the reading still holds a value.
                Stage::Queued => {
                    restored = slot.start(now).is_ok();
                    restored
                }
                Stage::Sent | Stage::ReadBack => {
                    confirmed = slot.is_confirmed();
                    false
                }
            }
        });
        if still_pending || restored {
            return;
        }
        self.end_write(confirmed);
    }

    /// Answers the write in progress. `confirmed` is whether the device holds the request; when
    /// it is not, a write still pending becomes not confirmed.
    fn end_write(&mut self, confirmed: bool) {
        let Some(active) = self.write.take() else {
            return;
        };
        // A write whose reply was quarantined owes no debt (ruling 3b-c) but leaves a short
        // ghost of its own: its own reply may still come, slightly late (ruling 3b-d).
        if !confirmed && active.quarantined {
            let until = Instant::now().checked_add(REPLY_WAIT);
            self.short_ghosts.extend(until);
        }
        // A read-back still owed is an old question from now on.
        for owed in &mut self.owed {
            owed.for_write = false;
        }
        if !confirmed {
            self.state.send_modify(|s| {
                if let Some(r) = s.sennheiser.as_mut() {
                    slot(r, active.write).time_out();
                }
            });
        }
        if active.stage == Stage::Queued {
            let set = Request::Set(active.write);
            self.queue.retain(|r| *r != set);
        }
        if active.read_back_queued {
            let read = active.write.read_back();
            if let Some(at) = self.queue.iter().position(|r| *r == read) {
                self.queue.remove(at);
            }
        }
        let outcome = if confirmed {
            WriteOutcome::Confirmed
        } else {
            WriteOutcome::NotConfirmed
        };
        debug!(?outcome, "write finished");
        let _ = active.reply.send(Ok(outcome));
    }

    /// The write ended without a report: the link closed.
    pub(super) fn abandon_write(&mut self) {
        self.end_write(false);
    }

    /// The instant the write needs the session awake for: the end of its 5 s.
    pub(super) fn write_wake(&self) -> Option<Instant> {
        self.write.as_ref().and_then(|a| a.deadline)
    }

    /// Time passed: a write unreported for 5 s after its SET is not confirmed.
    pub(super) fn write_timer(&mut self) {
        let now = Instant::now();
        if self
            .write
            .as_ref()
            .and_then(|a| a.deadline)
            .is_some_and(|due| now >= due)
        {
            self.end_write(false);
        }
    }
}
