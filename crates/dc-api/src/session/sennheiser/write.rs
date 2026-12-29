// What confirms each change is derived-doc: skurtz97/momentum-anc docs/protocol.md (read-back after
// the change on a real Momentum 4) and sandrolucy/Sennheiser-MOMENTUM-TW4-widget-gaia-protocol
// README.md (the acknowledgement says nothing; reports can be lost), read 2026-12-05; for the other
// settings, the captures named in docs/sennheiser-id-audit.md, read 2026-12-21. The code is ours.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Writes in the Sennheiser session: one at a time, sent once, with 5 s to be confirmed.
//!
//! A change is confirmed only by reading the value back: the acknowledgement is empty, and a report
//! the device sends on its own may be lost or about something else. The read-back is asked after
//! the acknowledgement; without one the change runs out (its 5 s end with the request's), and
//! nothing more is sent. The one exception is the equalizer of a model whose curve only its reports tell
//! (`SennheiserModel::eq_by_report`): there the report with the whole wanted curve confirms, and a lost
//! one ends the change as not confirmed. An answer with another value asks again a second later. An error answer to the change ends it as not confirmed. A change that has not been
//! sent when its time runs out is dropped, never sent late.

use std::time::Duration;

use dc_core::{Freshness, ReadError, Reading, Timestamp, WriteState};
use dc_protocol::sennheiser::messages::{AntiWind, Dial, EQ_LIMIT, Gains, Request, Switch};
use dc_protocol::sennheiser::models::{Feature, SennheiserModel};
use tokio::sync::oneshot;
use tokio::time::Instant;
use tracing::debug;

use super::{Fit, Session};
use crate::sennheiser::{
    FAMILY_LABEL, LEVEL_STEPS, SennheiserReadings, SennheiserSetting, can_change, feature,
    noise_cancelling_covered, pick_kept, sound_mode_kept, tap_kept,
};
use crate::session::reading::{observe, time_out, update};
use crate::{ApiError, REPLY_WAIT, Setting, WriteOutcome};

/// How long after an answer with another value the value is asked for again.
const ASK_AGAIN: Duration = Duration::from_secs(1);

/// The write in flight.
#[derive(Debug)]
pub(super) struct Write {
    setting: SennheiserSetting,
    feature: Feature,
    change: Request,
    read_back: Request,
    stage: Stage,
    due: Instant,
    reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// The change waits for the request in flight.
    Queued,
    /// The change is sent.
    Sent,
    /// The change is acknowledged, and only a report tells the value.
    Reported,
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
            Stage::Queued | Stage::Sent | Stage::Reported | Stage::Asking => self.due,
        }
    }
}

/// The request that makes the change.
const fn change(setting: SennheiserSetting, feature: Feature) -> Request {
    match setting {
        SennheiserSetting::NoiseCancelling(on) => Request::SetNoiseCancelling(on),
        SennheiserSetting::Adaptive(on) => Request::SetAdaptive(on),
        SennheiserSetting::AntiWind(wind) => Request::SetAntiWind(wind),
        SennheiserSetting::Switch(switch, on) => Request::SetSwitch(switch, on),
        SennheiserSetting::TransparencyLevel(level) => {
            let dial = match feature {
                Feature::TransparencyLevel(dial) => dial,
                Feature::NoiseCancelling
                | Feature::Adaptive
                | Feature::AntiWind
                | Feature::Switch(_)
                | Feature::PowerOff
                | Feature::Sidetone
                | Feature::SoundMode
                | Feature::Equalizer
                | Feature::PairedDevices
                | Feature::Prompts
                | Feature::TapSensitivity
                | Feature::Codec
                | Feature::Pick(_)
                | Feature::Press(_) => Dial::NoiseControl,
            };
            Request::SetDial(dial, level)
        }
        SennheiserSetting::AutoPowerOff(after) => Request::SetPowerOff(after),
        SennheiserSetting::Sidetone(level) => Request::SetSidetone(level),
        SennheiserSetting::SoundMode(mode) => Request::SetSoundMode(mode),
        SennheiserSetting::Prompts(prompts) => Request::SetPrompts(prompts),
        SennheiserSetting::TapSensitivity(tap) => Request::SetTapSensitivity(tap),
        SennheiserSetting::Tap(press, action) => Request::SetPress(press, action),
        SennheiserSetting::Pick(pick, place) => Request::SetPick(pick, place),
        SennheiserSetting::EqualizerBand { band, gain } => Request::SetBand { band, gain },
    }
}

/// The question that says whether a change of `feature` was made.
const fn read_back(feature: Feature) -> Request {
    match feature {
        Feature::NoiseCancelling => Request::NoiseCancelling,
        Feature::Adaptive | Feature::AntiWind => Request::Modes,
        Feature::Switch(switch) => Request::Switch(switch),
        Feature::TransparencyLevel(dial) => Request::Dial(dial),
        Feature::PowerOff => Request::PowerOff,
        Feature::Sidetone => Request::Sidetone,
        Feature::SoundMode => Request::SoundMode,
        Feature::Equalizer => Request::Equalizer,
        Feature::PairedDevices => Request::PairedCount,
        Feature::Prompts => Request::Prompts,
        Feature::TapSensitivity => Request::TapSensitivity,
        Feature::Codec => Request::Codec,
        Feature::Press(press) => Request::Press(press),
        Feature::Pick(pick) => Request::Pick(pick),
    }
}

/// What else a change moves without a report of it, to be read again once it is confirmed.
fn moved(model: &SennheiserModel, setting: SennheiserSetting) -> Vec<Request> {
    let transparency = Feature::Switch(Switch::Transparency);
    let two_switches = model.transparency_wins();
    let features = match setting {
        SennheiserSetting::NoiseCancelling(_) if two_switches => vec![transparency],
        SennheiserSetting::Switch(Switch::Transparency, _) if two_switches => {
            vec![Feature::NoiseCancelling]
        }
        // On the headphones the dial and the switch are two views of the same thing.
        SennheiserSetting::TransparencyLevel(_) if !two_switches => vec![transparency],
        SennheiserSetting::Switch(Switch::Transparency, _) => model
            .dial()
            .map(Feature::TransparencyLevel)
            .into_iter()
            .collect(),
        // Seen on a Momentum 4: a change of the modes turned the dial to 0 and transparency off.
        SennheiserSetting::AntiWind(_) if !two_switches => model
            .dial()
            .map(Feature::TransparencyLevel)
            .into_iter()
            .chain([transparency])
            .collect(),
        SennheiserSetting::Switch(Switch::OnHead, _) => vec![
            Feature::Switch(Switch::SmartPause),
            Feature::Switch(Switch::AutoAnswer),
            Feature::PowerOff,
        ],
        // Adaptive and noise cancelling on the headphones: the device reports what they move.
        SennheiserSetting::NoiseCancelling(_)
        | SennheiserSetting::Adaptive(_)
        | SennheiserSetting::AntiWind(_)
        | SennheiserSetting::Switch(..)
        | SennheiserSetting::TransparencyLevel(_)
        | SennheiserSetting::AutoPowerOff(_)
        | SennheiserSetting::Sidetone(_)
        | SennheiserSetting::SoundMode(_)
        | SennheiserSetting::Prompts(_)
        | SennheiserSetting::TapSensitivity(_)
        | SennheiserSetting::Tap(..)
        | SennheiserSetting::Pick(..)
        | SennheiserSetting::EqualizerBand { .. } => Vec::new(),
    };
    features
        .into_iter()
        .filter(|f| model.reads(*f))
        .map(read_back)
        .collect()
}

/// Marks the reading of `setting` as waiting for its value, if the device reported one on this
/// link.
fn mark(h: &mut SennheiserReadings, setting: SennheiserSetting, now: Timestamp) -> bool {
    match setting {
        SennheiserSetting::NoiseCancelling(on) => start(&mut h.noise_cancelling, on, now),
        SennheiserSetting::Adaptive(on) => start(&mut h.adaptive, on, now),
        SennheiserSetting::AntiWind(wind) => start(&mut h.anti_wind, wind, now),
        SennheiserSetting::Switch(switch, on) => start(h.switch_mut(switch), on, now),
        SennheiserSetting::TransparencyLevel(level) => start(&mut h.transparency_level, level, now),
        SennheiserSetting::AutoPowerOff(after) => start(&mut h.auto_power_off, after, now),
        SennheiserSetting::Sidetone(level) => start(&mut h.sidetone, level, now),
        SennheiserSetting::SoundMode(mode) => start(&mut h.sound_mode, mode, now),
        SennheiserSetting::Prompts(prompts) => start(&mut h.voice_prompts, prompts, now),
        SennheiserSetting::TapSensitivity(tap) => start(&mut h.tap_sensitivity, tap, now),
        SennheiserSetting::Tap(press, action) => start(h.tap_mut(press), action, now),
        SennheiserSetting::Pick(pick, place) => start(h.pick_mut(pick), place, now),
        SennheiserSetting::EqualizerBand { band, gain } => {
            let gains = current(&h.equalizer).map(|w| w.shown().clone());
            gains
                .and_then(|gains| with_band(gains, band, gain))
                .is_some_and(|gains| start(&mut h.equalizer, gains, now))
        }
    }
}

fn with_band(mut gains: Gains, band: u8, gain: i8) -> Option<Gains> {
    *gains.get_mut(usize::from(band))? = gain;
    Some(gains)
}

/// The change of `feature` was not confirmed. The reading shows what the device last reported.
fn end(h: &mut SennheiserReadings, feature: Feature) {
    match feature {
        Feature::NoiseCancelling => update(&mut h.noise_cancelling, time_out),
        Feature::Adaptive => update(&mut h.adaptive, time_out),
        Feature::Switch(switch) => update(h.switch_mut(switch), time_out),
        Feature::TransparencyLevel(_) => update(&mut h.transparency_level, time_out),
        Feature::PowerOff => update(&mut h.auto_power_off, time_out),
        Feature::Sidetone => update(&mut h.sidetone, time_out),
        Feature::SoundMode => update(&mut h.sound_mode, time_out),
        Feature::Equalizer => update(&mut h.equalizer, time_out),
        Feature::AntiWind => update(&mut h.anti_wind, time_out),
        Feature::Prompts => update(&mut h.voice_prompts, time_out),
        Feature::TapSensitivity => update(&mut h.tap_sensitivity, time_out),
        Feature::Press(press) => update(h.tap_mut(press), time_out),
        Feature::Pick(pick) => update(h.pick_mut(pick), time_out),
        // They are only read.
        Feature::PairedDevices | Feature::Codec => {}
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
            Ok((setting, feature)) => {
                let now = Instant::now();
                // Time to wait for the request in flight, then the change's own time.
                let wait = REPLY_WAIT.saturating_mul(2);
                let write = Write {
                    setting,
                    feature,
                    change: change(setting, feature),
                    read_back: read_back(feature),
                    stage: Stage::Queued,
                    due: now.checked_add(wait).unwrap_or(now),
                    reply,
                };
                self.queue.push_front(write.change);
                self.write = Some(write);
            }
            Err(error) => {
                let _ = reply.send(Err(error));
            }
        }
    }

    fn begin(&mut self, setting: Setting) -> Result<(SennheiserSetting, Feature), ApiError> {
        let name = self.model.map_or(FAMILY_LABEL, |m| m.name);
        let setting = own(setting, name)?;
        if self.write.is_some() {
            return Err(ApiError::WritePending);
        }
        let feature = self
            .model
            .filter(|m| can_change(m, setting))
            .and_then(|m| feature(m, setting))
            .ok_or(ApiError::FeatureNotOnModel {
                feature: called(setting),
                model: name,
            })?;
        in_range(setting, self.model)?;
        self.heard(setting)?;
        let now = self.clock.now();
        let mut begun = false;
        self.readings(|h| begun = mark(h, setting, now));
        if !begun {
            return Err(ApiError::StateUnknown {
                feature: called(setting),
            });
        }
        Ok((setting, feature))
    }

    /// Refuses to turn noise cancelling on under transparency: the Accentum would say that it is
    /// on, and it would not be heard. And a change of a sound mode this app could not put back.
    fn heard(&self, setting: SennheiserSetting) -> Result<(), ApiError> {
        let covered = setting == SennheiserSetting::NoiseCancelling(true)
            && self.model.is_some_and(|m| {
                let state = self.state.borrow();
                let h = state.sennheiser.as_ref();
                h.is_some_and(|h| noise_cancelling_covered(m, h))
            });
        if covered {
            return Err(ApiError::Refused {
                reason: "transparency is on and wins over noise cancelling; turn transparency off",
            });
        }
        // The value before a change can always be put back.
        let kept = matches!(setting, SennheiserSetting::SoundMode(_))
            .then(|| {
                self.state
                    .borrow()
                    .sennheiser
                    .as_deref()
                    .and_then(sound_mode_kept)
            })
            .flatten();
        let tap = if let (SennheiserSetting::Tap(press, _), Some(model)) = (setting, self.model) {
            let state = self.state.borrow();
            let h = state.sennheiser.as_ref();
            h.and_then(|h| tap_kept(model, h, press))
        } else {
            None
        };
        let pick = if let SennheiserSetting::Pick(pick, _) = setting {
            let state = self.state.borrow();
            let h = state.sennheiser.as_ref();
            h.and_then(|h| pick_kept(h, pick))
        } else {
            None
        };
        kept.or(tap)
            .or(pick)
            .map_or(Ok(()), |reason| Err(ApiError::Refused { reason }))
    }

    /// `request` went out.
    pub(super) fn sent(&mut self, request: Request) {
        if let Some(write) = self.write.as_mut()
            && write.stage == Stage::Queued
            && request == write.change
        {
            write.stage = Stage::Sent;
            let now = Instant::now();
            write.due = now.checked_add(REPLY_WAIT).unwrap_or(now);
        }
    }

    /// The question for `request` once more, before anything else.
    pub(super) fn ask_once_more(&mut self, request: Request) {
        self.queue.retain(|r| *r != request);
        self.queue.push_front(request);
    }

    /// Asks for the read-back first.
    fn ask_back(&mut self) {
        if let Some(write) = self.write.as_mut() {
            write.stage = Stage::Asking;
            self.queue.push_front(write.read_back);
        }
    }

    /// The device took the change with `command` (which does not say that it made it).
    pub(super) fn acknowledged(&mut self, command: u16, fit: Fit) {
        let ours = self
            .write
            .as_ref()
            .is_some_and(|w| w.stage == Stage::Sent && w.change.command() == command);
        if ours && fit == Fit::Current {
            if self.report_only() {
                if let Some(write) = self.write.as_mut() {
                    write.stage = Stage::Reported;
                }
            } else {
                self.doubt_the_next(self.write.as_ref().map(|w| w.change));
                self.ask_back();
            }
        }
    }

    /// Whether the change in flight is one that only a report confirms.
    fn report_only(&self) -> bool {
        self.model.is_some_and(|m| m.eq_by_report)
            && self
                .write
                .as_ref()
                .is_some_and(|w| w.feature == Feature::Equalizer)
    }

    /// Whether a report may confirm the change in flight: it is such a change, and it was sent.
    fn report_confirms(&self, fit: Fit) -> bool {
        fit == Fit::Report
            && self.report_only()
            && self
                .write
                .as_ref()
                .is_some_and(|w| matches!(w.stage, Stage::Sent | Stage::Reported))
    }

    /// The device refused the request with `command`.
    pub(super) fn failed(&mut self, command: u16, fit: Fit) {
        if let Some(write) = &self.write {
            if write.stage == Stage::Sent && write.change.command() == command {
                debug!(command, "change refused");
                self.not_confirmed();
                return;
            }
            if write.stage == Stage::Asking && write.read_back.command() == command {
                self.ask_again();
                return;
            }
        }
        if fit == Fit::Current {
            debug!(command, "request refused");
            match command {
                0x1206 => self.unrecognised("the device refused to say its model"),
                0x1401 => self.unanswered(Request::Paired(0)),
                0x1000 => self.older_equalizer(),
                // The refusal does not say which tap: the question in flight does.
                0x1601 => {
                    if let Some(request) = self.answered {
                        self.unanswered(request);
                    }
                }
                _ => {
                    let request = self.model.and_then(|m| {
                        Self::reads(m)
                            .into_iter()
                            .chain(Self::more_reads(m))
                            .find(|r| r.command() == command)
                    });
                    if let Some(request) = request {
                        self.unanswered(request);
                    }
                }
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
        if write.stage == Stage::Sent && request == write.change {
            // No acknowledgement within the change's own time: `write_timer` ends it next.
            return true;
        }
        if write.stage == Stage::Asking && request == write.read_back {
            self.ask_again();
            return true;
        }
        false
    }

    /// The value the device sent for `feature`, or why it is none. During a change of it, only the
    /// answer to the read-back can confirm (see [`Self::report_confirms`] for the one exception); any
    /// other value keeps the change waiting.
    pub(super) fn value<T: Clone + PartialEq>(
        &mut self,
        feature: Feature,
        field: impl Fn(&mut SennheiserReadings) -> &mut Reading<WriteState<T>>,
        got: Result<T, ReadError>,
        fit: Fit,
        freshness: Freshness,
    ) {
        if !self.reads_feature(feature) {
            return;
        }
        if self.write.as_ref().is_none_or(|w| w.feature != feature) {
            self.readings(|h| match got {
                Ok(value) => observe(field(h), value, freshness),
                Err(why) => *field(h) = Reading::Error(why),
            });
            return;
        }
        let read_back = self.is_read_back(fit);
        let decides = read_back || self.report_confirms(fit);
        let mut confirmed = false;
        if let Ok(value) = got {
            self.readings(|h| {
                let reading = field(h);
                if decides && wants(reading, &value) {
                    observe(reading, value, freshness);
                    confirmed = true;
                } else {
                    keep_pending(reading, value, freshness);
                }
            });
        }
        if confirmed {
            self.confirmed();
        } else if read_back {
            self.ask_again();
        }
    }

    /// The device answered the modes without `feature`. Returns whether a change of it is waiting:
    /// an answer to its read-back asks again, and anything else leaves it waiting.
    pub(super) fn left_out(&mut self, feature: Feature, fit: Fit) -> bool {
        if self.write.as_ref().is_none_or(|w| w.feature != feature) {
            return false;
        }
        if self.is_read_back(fit) {
            self.ask_again();
        }
        true
    }

    /// Whether an answer that fits like this is the one to the read-back.
    fn is_read_back(&self, fit: Fit) -> bool {
        fit == Fit::Current
            && self
                .write
                .as_ref()
                .is_some_and(|w| w.stage == Stage::Asking)
    }

    /// The read-back has the wanted value. What the change moved is read again.
    fn confirmed(&mut self) {
        let setting = self.write.as_ref().map(|w| w.setting);
        self.conclude(WriteOutcome::Confirmed);
        if let (Some(model), Some(setting)) = (self.model, setting) {
            for request in moved(model, setting) {
                self.ask(request);
            }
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
        let (feature, change, read_back) = (write.feature, write.change, write.read_back);
        if write.stage == Stage::Queued {
            self.queue.retain(|r| *r != change);
        }
        self.queue.retain(|r| *r != read_back);
        self.readings(|h| end(h, feature));
        self.conclude(WriteOutcome::NotConfirmed);
    }

    fn conclude(&mut self, outcome: WriteOutcome) {
        if let Some(write) = self.write.take() {
            debug!(?outcome, "write finished");
            let _ = write.reply.send(Ok(outcome));
        }
    }
}

/// What a setting is called in an error.
const fn called(setting: SennheiserSetting) -> &'static str {
    match setting {
        SennheiserSetting::NoiseCancelling(_) => "noise cancelling",
        SennheiserSetting::Adaptive(_) => "adaptive noise cancelling",
        SennheiserSetting::AntiWind(AntiWind::Auto) => "automatic anti-wind",
        SennheiserSetting::AntiWind(AntiWind::Off | AntiWind::Max) => "anti-wind",
        SennheiserSetting::Switch(switch, _) => switch.name(),
        SennheiserSetting::TransparencyLevel(_) => "transparency level",
        SennheiserSetting::AutoPowerOff(_) => "auto power off",
        SennheiserSetting::Sidetone(_) => "sidetone",
        SennheiserSetting::SoundMode(_) => "sound mode",
        SennheiserSetting::Prompts(_) => "voice prompts",
        SennheiserSetting::TapSensitivity(_) => "tap sensitivity",
        SennheiserSetting::Tap(..) => "this tap",
        SennheiserSetting::Pick(pick, _) => pick.name(),
        SennheiserSetting::EqualizerBand { .. } => "equalizer",
    }
}

/// Refuses a value no device accepts.
fn in_range(setting: SennheiserSetting, model: Option<&SennheiserModel>) -> Result<(), ApiError> {
    let bands = model.map_or(0, |m| m.eq_bands);
    match setting {
        SennheiserSetting::Sidetone(level) if level > model.map_or(0, |m| m.sidetone_max) => {
            Err(ApiError::InvalidValue {
                what: "sidetone level",
            })
        }
        SennheiserSetting::TransparencyLevel(level)
            if level > 100
                || model.is_some_and(|m| m.level_steps() && !LEVEL_STEPS.contains(&level)) =>
        {
            Err(ApiError::InvalidValue {
                what: "transparency level",
            })
        }
        SennheiserSetting::EqualizerBand { band, gain }
            if usize::from(band) >= bands || gain.unsigned_abs() > EQ_LIMIT.unsigned_abs() =>
        {
            Err(ApiError::InvalidValue {
                what: "equalizer band or gain",
            })
        }
        SennheiserSetting::NoiseCancelling(_)
        | SennheiserSetting::Adaptive(_)
        | SennheiserSetting::AntiWind(_)
        | SennheiserSetting::Switch(..)
        | SennheiserSetting::TransparencyLevel(_)
        | SennheiserSetting::AutoPowerOff(_)
        | SennheiserSetting::Sidetone(_)
        | SennheiserSetting::SoundMode(_)
        | SennheiserSetting::Prompts(_)
        | SennheiserSetting::TapSensitivity(_)
        | SennheiserSetting::Tap(..)
        | SennheiserSetting::Pick(..)
        | SennheiserSetting::EqualizerBand { .. } => Ok(()),
    }
}

/// The setting, if it is one of ours.
fn own(setting: Setting, model: &'static str) -> Result<SennheiserSetting, ApiError> {
    let feature = match setting {
        Setting::Sennheiser(setting) => return Ok(setting),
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
        | Setting::VoiceNotifications(_) => "Sony headphone settings",
        Setting::Galaxy(_) => "Galaxy Buds settings",
        Setting::Airpods(_) => "AirPods and Beats settings",
        Setting::Edifier(_) => "Edifier settings",
        Setting::Jbl(_) => "JBL settings",
        Setting::Huawei(_) => "Huawei and Honor settings",
        Setting::Jabra(_) => "Jabra settings",
        Setting::Pixel(_)
        | Setting::Nothing(_)
        | Setting::Soundcore(_)
        | Setting::Bose(_)
        | Setting::Gfps(_)
        | Setting::Oppo(_)
        | Setting::Cambridge(_)
        | Setting::Xiaomi(_)
        | Setting::Earbuds(_)
        | Setting::Vivo(_) => "settings of another brand",
    };
    Err(ApiError::FeatureNotOnModel { feature, model })
}

/// The value the device reported on this link.
const fn current<T>(reading: &Reading<T>) -> Option<&T> {
    match reading {
        Reading::Value {
            value,
            freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
        } => Some(value),
        Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        }
        | Reading::Unsupported { .. }
        | Reading::Error(_) => None,
    }
}

/// Whether the reading waits for `value`.
fn wants<T: PartialEq>(reading: &Reading<WriteState<T>>, value: &T) -> bool {
    matches!(
        reading,
        Reading::Value { value: WriteState::Pending { requested, .. }, .. } if requested == value
    )
}

/// Marks the reading as waiting for `value`, if the device reported one on this link.
fn start<T: Clone>(reading: &mut Reading<WriteState<T>>, wanted: T, now: Timestamp) -> bool {
    match reading {
        Reading::Value {
            value,
            freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
        } => match value.clone().request(wanted, now) {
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
fn keep_pending<T>(reading: &mut Reading<WriteState<T>>, reported: T, now: Freshness) {
    if let Reading::Value {
        value: WriteState::Pending { last_confirmed, .. },
        freshness,
    } = reading
    {
        *last_confirmed = reported;
        *freshness = now;
    }
}
