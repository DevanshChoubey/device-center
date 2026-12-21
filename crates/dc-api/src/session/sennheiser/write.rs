// What confirms each change is derived-doc: skurtz97/momentum-anc docs/protocol.md (read-back after
// the change on a real Momentum 4) and sandrolucy/Sennheiser-MOMENTUM-TW4-widget-gaia-protocol
// README.md (the acknowledgement says nothing; reports can be lost), read 2026-12-05. The code is
// ours.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Writes in the Sennheiser session: one at a time, sent once, with 5 s to be confirmed.
//!
//! A change is confirmed only by reading the value back: the acknowledgement is empty, and a report
//! the device sends on its own may be lost or about something else. The read-back is asked after
//! the acknowledgement; without one the change runs out (its 5 s end with the request's), and
//! nothing more is sent. An answer with another value asks again a second later. An error answer to the change ends it as not confirmed. A change that has not been
//! sent when its time runs out is dropped, never sent late.

use std::time::Duration;

use dc_core::{Freshness, ReadError, Reading, Timestamp, WriteState};
use dc_protocol::sennheiser::messages::{Raw, Request};
use tokio::sync::oneshot;
use tokio::time::Instant;
use tracing::debug;

use super::{Fit, Session};
use crate::sennheiser::{FAMILY_LABEL, SennheiserReadings, SennheiserSetting};
use crate::session::reading::{observe, time_out, update};
use crate::{ApiError, REPLY_WAIT, Setting, WriteOutcome};

/// How long after an answer with another value the value is asked for again.
const ASK_AGAIN: Duration = Duration::from_secs(1);

/// The write in flight.
#[derive(Debug)]
pub(super) struct Write {
    setting: SennheiserSetting,
    stage: Stage,
    due: Instant,
    /// The read-back answered with another value since the change was sent.
    reported: bool,
    reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// The change waits for the request in flight.
    Queued,
    /// The change is sent.
    Sent,
    /// The read-back is asked for, or waits to be.
    Asking,
    /// The read-back is asked for again at this time.
    AskAt(Instant),
}

impl Write {
    /// When it next needs attention.
    pub(super) fn next(&self) -> Instant {
        match self.stage {
            Stage::AskAt(at) => at.min(self.due),
            Stage::Queued | Stage::Sent | Stage::Asking => self.due,
        }
    }

    const fn change(&self) -> Request {
        match self.setting {
            SennheiserSetting::NoiseCancelling(on) => Request::SetNoiseCancelling(on),
            SennheiserSetting::Adaptive(on) => Request::SetAdaptive(on),
        }
    }

    const fn read_back(&self) -> Request {
        match self.setting {
            SennheiserSetting::NoiseCancelling(_) => Request::NoiseCancelling,
            SennheiserSetting::Adaptive(_) => Request::Modes,
        }
    }
}

/// The reading a setting changes.
fn field(h: &mut SennheiserReadings, setting: SennheiserSetting) -> &mut Reading<WriteState<bool>> {
    match setting {
        SennheiserSetting::NoiseCancelling(_) => &mut h.noise_cancelling,
        SennheiserSetting::Adaptive(_) => &mut h.adaptive,
    }
}

const fn wanted(setting: SennheiserSetting) -> bool {
    match setting {
        SennheiserSetting::NoiseCancelling(on) | SennheiserSetting::Adaptive(on) => on,
    }
}

/// The feature in [`ApiError::StateUnknown`].
const fn feature(setting: SennheiserSetting) -> &'static str {
    match setting {
        SennheiserSetting::NoiseCancelling(_) => "noise cancelling",
        SennheiserSetting::Adaptive(_) => "adaptive noise cancelling",
    }
}

impl Session {
    /// Refuses the change, or queues it and leaves it waiting.
    pub(super) fn set(
        &mut self,
        setting: Setting,
        reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
    ) {
        // What already arrived cannot be about this change.
        while let Ok(bytes) = self.rx.try_recv() {
            self.receive(&bytes);
        }
        match self.begin(setting) {
            Ok(setting) => {
                let now = Instant::now();
                // Time to wait for the request in flight, then the change's own time.
                let wait = REPLY_WAIT.saturating_mul(2);
                let write = Write {
                    setting,
                    stage: Stage::Queued,
                    due: now.checked_add(wait).unwrap_or(now),
                    reported: false,
                    reply,
                };
                self.queue.push_front(write.change());
                self.write = Some(write);
            }
            Err(error) => {
                let _ = reply.send(Err(error));
            }
        }
    }

    fn begin(&mut self, setting: Setting) -> Result<SennheiserSetting, ApiError> {
        let name = self.model.map_or(FAMILY_LABEL, |m| m.name);
        let setting = own(setting, name)?;
        if self.write.is_some() {
            return Err(ApiError::WritePending);
        }
        if !self.model.is_some_and(|m| m.noise_control) {
            return Err(ApiError::FeatureNotOnModel {
                feature: feature(setting),
                model: name,
            });
        }
        let now = self.clock.now();
        let mut begun = false;
        self.readings(|h| begun = start(field(h, setting), wanted(setting), now));
        if !begun {
            return Err(ApiError::StateUnknown {
                feature: feature(setting),
            });
        }
        Ok(setting)
    }

    /// `request` went out.
    pub(super) fn sent(&mut self, request: Request) {
        if let Some(write) = self.write.as_mut()
            && write.stage == Stage::Queued
            && request == write.change()
        {
            write.stage = Stage::Sent;
            let now = Instant::now();
            write.due = now.checked_add(REPLY_WAIT).unwrap_or(now);
        }
    }

    /// Asks for the read-back first.
    fn ask_back(&mut self) {
        if let Some(write) = self.write.as_mut() {
            write.stage = Stage::Asking;
            self.queue.push_front(write.read_back());
        }
    }

    /// The device took the change with `command` (which does not say that it made it).
    pub(super) fn acknowledged(&mut self, command: u16, fit: Fit) {
        let ours = self
            .write
            .as_ref()
            .is_some_and(|w| w.stage == Stage::Sent && w.change().command() == command);
        if ours && fit == Fit::Current {
            self.ask_back();
        }
    }

    /// The device refused the request with `command`.
    pub(super) fn failed(&mut self, command: u16, fit: Fit) {
        if let Some(write) = &self.write {
            if write.stage == Stage::Sent && write.change().command() == command {
                debug!(command, "change refused");
                self.not_confirmed();
                return;
            }
            if write.stage == Stage::Asking && write.read_back().command() == command {
                self.ask_again();
                return;
            }
        }
        if fit == Fit::Current {
            debug!(command, "request refused");
            match command {
                0x1206 => self.unrecognised("the device refused to say its model"),
                0x0603 => self.unanswered(Request::Battery),
                0x1A05 => self.unanswered(Request::NoiseCancelling),
                0x1A01 => self.unanswered(Request::Modes),
                _ => {}
            }
        }
    }

    fn ask_again(&mut self) {
        if let Some(write) = self.write.as_mut() {
            let now = Instant::now();
            write.stage = Stage::AskAt(now.checked_add(ASK_AGAIN).unwrap_or(write.due));
        }
    }

    /// `request` went unanswered. Returns whether the write took it.
    pub(super) fn request_during_write(&mut self, request: Request) -> bool {
        let Some(write) = &self.write else {
            return false;
        };
        if write.stage == Stage::Sent && request == write.change() {
            // No acknowledgement within the change's own time: `write_timer` ends it next.
            return true;
        }
        if write.stage == Stage::Asking && request == write.read_back() {
            self.ask_again();
            return true;
        }
        false
    }

    /// The device said whether noise cancelling is on. Returns whether the write took it.
    pub(super) fn noise_during_write(
        &mut self,
        on: Raw<bool>,
        fit: Fit,
        freshness: Freshness,
    ) -> bool {
        match self.write.as_ref().map(|w| w.setting) {
            Some(setting @ SennheiserSetting::NoiseCancelling(_)) => {
                self.value_during_write(setting, on, fit, freshness);
                true
            }
            Some(SennheiserSetting::Adaptive(_)) | None => false,
        }
    }

    /// The device said whether adaptive noise cancelling is on. Returns whether the write took it.
    pub(super) fn adaptive_during_write(
        &mut self,
        on: Raw<bool>,
        fit: Fit,
        freshness: Freshness,
    ) -> bool {
        match self.write.as_ref().map(|w| w.setting) {
            Some(setting @ SennheiserSetting::Adaptive(_)) => {
                self.value_during_write(setting, on, fit, freshness);
                true
            }
            Some(SennheiserSetting::NoiseCancelling(_)) | None => false,
        }
    }

    /// The device answered the modes without the adaptive pair. During an adaptive change an
    /// answer to the read-back asks again and anything else leaves the change waiting; otherwise
    /// adaptive is not reported.
    pub(super) fn adaptive_left_out(&mut self, fit: Fit) {
        match self.write.as_ref().map(|w| (w.setting, w.stage)) {
            Some((SennheiserSetting::Adaptive(_), stage)) => {
                if fit == Fit::Current && stage == Stage::Asking {
                    self.ask_again();
                }
            }
            Some((SennheiserSetting::NoiseCancelling(_), _)) | None => {
                self.readings(|h| h.adaptive = Reading::Error(ReadError::NotReported));
            }
        }
    }

    /// Only the answer to the read-back can confirm; any other value keeps the write waiting.
    fn value_during_write(
        &mut self,
        setting: SennheiserSetting,
        on: Raw<bool>,
        fit: Fit,
        freshness: Freshness,
    ) {
        let read_back = fit == Fit::Current
            && self
                .write
                .as_ref()
                .is_some_and(|w| w.stage == Stage::Asking);
        let want = wanted(setting);
        if read_back && on == Ok(want) {
            self.readings(|h| observe(field(h, setting), want, freshness));
            self.conclude(WriteOutcome::Confirmed);
            return;
        }
        if read_back {
            if let (Some(write), Ok(_)) = (self.write.as_mut(), on) {
                write.reported = true;
            }
            self.ask_again();
        }
        if let Ok(value) = on {
            self.readings(|h| keep_pending(field(h, setting), value, freshness));
        }
    }

    /// Asks again, or ends a write that had its time.
    pub(super) fn write_timer(&mut self, now: Instant) {
        let Some(write) = &self.write else {
            return;
        };
        if write.due <= now {
            self.not_confirmed();
            return;
        }
        if let Stage::AskAt(at) = write.stage
            && at <= now
        {
            self.ask_back();
        }
    }

    /// The write in flight, if any, was not confirmed. A change not sent yet never will be.
    pub(super) fn not_confirmed(&mut self) {
        let Some(write) = &self.write else {
            return;
        };
        let (setting, change, read_back) = (write.setting, write.change(), write.read_back());
        let reported = write.reported;
        if write.stage == Stage::Queued {
            self.queue.retain(|r| *r != change);
        }
        self.queue.retain(|r| *r != read_back);
        self.readings(|h| {
            update(field(h, setting), |old| match old {
                // The device answered that it kept the other value.
                Reading::Value { value, freshness } if reported => Reading::Value {
                    value: WriteState::Confirmed(*value.shown()),
                    freshness,
                },
                Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_) => {
                    time_out(old)
                }
            });
        });
        self.conclude(WriteOutcome::NotConfirmed);
    }

    fn conclude(&mut self, outcome: WriteOutcome) {
        if let Some(write) = self.write.take() {
            debug!(?outcome, "write finished");
            let _ = write.reply.send(Ok(outcome));
        }
    }
}

/// The setting, if it is one of ours.
fn own(setting: Setting, model: &'static str) -> Result<SennheiserSetting, ApiError> {
    let feature = match setting {
        Setting::Sennheiser(setting) => return Ok(setting),
        Setting::Listening(_)
        | Setting::EqPreset(_)
        | Setting::EqBands(_)
        | Setting::SpeakToChat(_)
        | Setting::SpeakToChatConfig(_)
        | Setting::TouchFunctions(_)
        | Setting::NcCycle(_)
        | Setting::Dsee(_)
        | Setting::PauseWhenTakenOff(_)
        | Setting::AutoPowerOff(_)
        | Setting::VoiceNotifications(_) => "Sony headphone settings",
        Setting::Galaxy(_) => "Galaxy Buds settings",
        Setting::Airpods(_) => "AirPods and Beats settings",
        Setting::Edifier(_) => "Edifier settings",
        Setting::Jabra(_) => "Jabra settings",
        Setting::Pixel(_)
        | Setting::Nothing(_)
        | Setting::Soundcore(_)
        | Setting::Bose(_)
        | Setting::Gfps(_)
        | Setting::Oppo(_)
        | Setting::Cambridge(_)
        | Setting::Xiaomi(_) => "settings of another brand",
    };
    Err(ApiError::FeatureNotOnModel { feature, model })
}

/// Marks the reading as waiting for `on`, if the device reported a value on this link.
fn start(reading: &mut Reading<WriteState<bool>>, on: bool, now: Timestamp) -> bool {
    match reading {
        Reading::Value {
            value,
            freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
        } => match value.clone().request(on, now) {
            Ok(pending) => {
                *value = pending;
                true
            }
            Err(_) => false,
        },
        Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        }
        | Reading::Unsupported { .. }
        | Reading::Error(_) => false,
    }
}

/// The device reported `reported`, and the write keeps waiting.
fn keep_pending(reading: &mut Reading<WriteState<bool>>, reported: bool, now: Freshness) {
    if let Reading::Value {
        value: WriteState::Pending { last_confirmed, .. },
        freshness,
    } = reading
    {
        *last_confirmed = reported;
        *freshness = now;
    }
}
