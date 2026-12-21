// What confirms each change is a fact from the projects named in `docs/vivo-id-audit.md` (a change is
// read back; an acknowledgement alone can mean nothing). The code is ours.

//! Writes in the vivo session: one at a time, sent once, with 5 s to be confirmed.
//!
//! A change is confirmed only by reading the value back: a command of this protocol is known to be
//! acknowledged without doing anything. The read-back is asked after the acknowledgement; without one
//! the change runs out, and nothing more is sent. An answer with another value asks again a second
//! later. An error answer to the change ends it as not confirmed. A change that has not been sent when
//! its time runs out is dropped, never sent late.

use std::time::Duration;

use dc_core::{Freshness, ReadError, Reading, Timestamp, WriteState};
use dc_protocol::vivo::messages::{
    EqPreset, Levels, NoiseLevel, NoiseMode, Raw, Request, TransparencyKind,
};
use tokio::sync::oneshot;
use tokio::time::Instant;
use tracing::debug;

use super::{Fit, Session, observed};
use crate::session::reading::{observe, time_out, update};
use crate::vivo::{
    VivoReadings, VivoSetting, noise_control_refused, noise_level_refused, transparency_refused,
};
use crate::{ApiError, REPLY_WAIT, Setting, WriteOutcome};

/// How long after an answer with another value the value is asked for again.
const ASK_AGAIN: Duration = Duration::from_secs(1);

/// The write in flight.
#[derive(Debug)]
pub(super) struct Write {
    setting: VivoSetting,
    change: Request,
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

    const fn read_back(&self) -> Request {
        match self.setting {
            VivoSetting::NoiseControl(_)
            | VivoSetting::NoiseLevel(_)
            | VivoSetting::Transparency(_) => Request::Noise,
            VivoSetting::Equalizer(_) => Request::Equalizer,
            VivoSetting::GameMode(_) => Request::GameMode,
            VivoSetting::WearDetection(_) => Request::WearDetection,
        }
    }
}

/// The feature in an [`ApiError`].
const fn feature(setting: VivoSetting) -> &'static str {
    match setting {
        VivoSetting::NoiseControl(_) => "noise control",
        VivoSetting::NoiseLevel(_) => "noise cancelling level",
        VivoSetting::Transparency(_) => "kind of transparency",
        VivoSetting::Equalizer(_) => "equalizer",
        VivoSetting::GameMode(_) => "game mode",
        VivoSetting::WearDetection(_) => "wear detection",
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
            Ok((setting, change)) => {
                let now = Instant::now();
                // Time to wait for the request in flight, then the change's own time.
                let wait = REPLY_WAIT.saturating_mul(2);
                self.queue.push_front(change);
                self.write = Some(Write {
                    setting,
                    change,
                    stage: Stage::Queued,
                    due: now.checked_add(wait).unwrap_or(now),
                    reported: false,
                    reply,
                });
            }
            Err(error) => {
                let _ = reply.send(Err(error));
            }
        }
    }

    fn begin(&mut self, setting: Setting) -> Result<(VivoSetting, Request), ApiError> {
        let setting = own(setting, self.model.name)?;
        if self.write.is_some() {
            return Err(ApiError::WritePending);
        }
        let has = match setting {
            VivoSetting::NoiseControl(_) => true,
            VivoSetting::NoiseLevel(_) | VivoSetting::Transparency(_) => self.tested.levels,
            VivoSetting::Equalizer(_) => !self.tested.presets.is_empty(),
            VivoSetting::GameMode(_) => self.tested.game_mode,
            VivoSetting::WearDetection(_) => self.tested.wear,
        };
        if !has {
            return Err(ApiError::FeatureNotOnModel {
                feature: feature(setting),
                model: self.model.name,
            });
        }
        let change = self.change(setting)?;
        // What the guard would refuse never becomes a pending write.
        if change.encode(self.model).is_err() {
            return Err(ApiError::InvalidValue {
                what: feature(setting),
            });
        }
        let now = self.clock.now();
        let mut begun = false;
        self.readings(|v| {
            begun = match setting {
                VivoSetting::NoiseControl(x) => start(&mut v.noise_control, x, now),
                VivoSetting::NoiseLevel(x) => start(&mut v.noise_level, x, now),
                VivoSetting::Transparency(x) => start(&mut v.transparency, x, now),
                VivoSetting::Equalizer(x) => start(&mut v.equalizer, x, now),
                VivoSetting::GameMode(x) => start(&mut v.game_mode, x, now),
                VivoSetting::WearDetection(x) => start(&mut v.wear_detection, x, now),
            };
        });
        if !begun {
            return Err(ApiError::StateUnknown {
                feature: feature(setting),
            });
        }
        Ok((setting, change))
    }

    /// The request of a change. A noise control change carries back what the earbuds reported on this
    /// link, so it changes one thing only.
    fn change(&self, setting: VivoSetting) -> Result<Request, ApiError> {
        let unknown = || ApiError::StateUnknown {
            feature: feature(setting),
        };
        match setting {
            VivoSetting::Equalizer(EqPreset::Unknown(_))
            | VivoSetting::NoiseLevel(NoiseLevel::Unknown(_))
            | VivoSetting::Transparency(TransparencyKind::Unknown(_)) => {
                Err(ApiError::InvalidValue {
                    what: feature(setting),
                })
            }
            VivoSetting::Equalizer(preset) => Ok(Request::SetEqualizer(preset)),
            VivoSetting::GameMode(on) => Ok(Request::SetGameMode(on)),
            VivoSetting::WearDetection(on) => Ok(Request::SetWearDetection(on)),
            VivoSetting::NoiseControl(mode) => {
                if self.tested.generation.fixed_noise_tail().is_some() {
                    return Ok(Request::SetNoise(mode, None));
                }
                let levels = self.noise.and_then(|n| n.levels).ok_or_else(unknown)?;
                refuse(noise_control_refused(levels.level, levels.transparency))?;
                Ok(Request::SetNoise(mode, Some(levels)))
            }
            VivoSetting::NoiseLevel(level) => {
                let (mode, levels) = self.noise_now().ok_or_else(unknown)?;
                refuse(noise_level_refused(mode))?;
                Ok(Request::SetNoise(mode, Some(Levels { level, ..levels })))
            }
            VivoSetting::Transparency(transparency) => {
                let (mode, levels) = self.noise_now().ok_or_else(unknown)?;
                refuse(transparency_refused(mode))?;
                let levels = Levels {
                    transparency,
                    ..levels
                };
                Ok(Request::SetNoise(mode, Some(levels)))
            }
        }
    }

    /// The mode and the levels last reported on this link.
    fn noise_now(&self) -> Option<(NoiseMode, Levels)> {
        let noise = self.noise?;
        Some((noise.mode.ok()?, noise.levels?))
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

    /// Asks for the read-back first.
    fn ask_back(&mut self) {
        if let Some(write) = self.write.as_mut() {
            write.stage = Stage::Asking;
            let read_back = write.read_back();
            // One waiting from a refresh would answer first and be taken for it.
            self.queue.retain(|r| *r != read_back);
            self.queue.push_front(read_back);
        }
    }

    /// The earbuds took the change with `command` (which does not say that they made it).
    pub(super) fn acknowledged(&mut self, command: u16, fit: Fit) {
        let ours = self
            .write
            .as_ref()
            .is_some_and(|w| w.stage == Stage::Sent && w.change.command() == command);
        if ours && fit == Fit::Current {
            self.ask_back();
        }
    }

    /// An error answer to `command`. Returns whether it was to the change in flight.
    pub(super) fn change_refused(&mut self, command: u16, fit: Fit) -> bool {
        let ours = self
            .write
            .as_ref()
            .is_some_and(|w| w.stage == Stage::Sent && w.change.command() == command);
        if ours && fit == Fit::Current {
            self.not_confirmed();
        }
        ours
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
        if write.stage == Stage::Asking && request == write.read_back() {
            self.ask_again();
            return true;
        }
        false
    }

    /// The earbuds reported `value`. Where a write waits for this reading, only the answer to its
    /// read-back can confirm it; any other value keeps it waiting.
    pub(super) fn value<T: Copy + PartialEq>(
        &mut self,
        field: fn(&mut VivoReadings) -> &mut Reading<WriteState<T>>,
        value: Raw<T>,
        what: &'static str,
        fit: Fit,
        freshness: Freshness,
    ) {
        let mut requested = None;
        self.readings(|v| {
            let reading = field(v);
            match reading {
                Reading::Value {
                    value:
                        WriteState::Pending {
                            requested: want,
                            last_confirmed,
                            ..
                        },
                    freshness: at,
                } => {
                    requested = Some(*want);
                    if let Ok(value) = value {
                        *last_confirmed = value;
                        *at = freshness;
                    }
                }
                Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_) => {
                    observed(reading, value, what, freshness);
                }
            }
        });
        let Some(want) = requested else {
            return;
        };
        let read_back = fit == Fit::Current
            && self
                .write
                .as_ref()
                .is_some_and(|w| w.stage == Stage::Asking);
        if !read_back {
            return;
        }
        if value == Ok(want) {
            self.readings(|v| observe(field(v), want, freshness));
            self.conclude(WriteOutcome::Confirmed);
            return;
        }
        if let (Some(write), Ok(_)) = (self.write.as_mut(), value) {
            write.reported = true;
        }
        self.ask_again();
    }

    /// A noise control message came without the levels of a model that has them. During a change of
    /// one of them the read-back is asked again; otherwise they are not reported.
    pub(super) fn levels_left_out(&mut self) {
        let waiting = self.write.as_ref().is_some_and(|w| {
            matches!(
                w.setting,
                VivoSetting::NoiseLevel(_) | VivoSetting::Transparency(_)
            )
        });
        if waiting {
            let asking = self
                .write
                .as_ref()
                .is_some_and(|w| w.stage == Stage::Asking && self.asked.is_none());
            if asking {
                self.ask_again();
            }
            return;
        }
        self.readings(|v| {
            v.noise_level = Reading::Error(ReadError::NotReported);
            v.transparency = Reading::Error(ReadError::NotReported);
        });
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
        let (setting, change, read_back) = (write.setting, write.change, write.read_back());
        let reported = write.reported;
        self.queue.retain(|r| *r != change && *r != read_back);
        self.readings(|v| match setting {
            VivoSetting::NoiseControl(_) => end(&mut v.noise_control, reported),
            VivoSetting::NoiseLevel(_) => end(&mut v.noise_level, reported),
            VivoSetting::Transparency(_) => end(&mut v.transparency, reported),
            VivoSetting::Equalizer(_) => end(&mut v.equalizer, reported),
            VivoSetting::GameMode(_) => end(&mut v.game_mode, reported),
            VivoSetting::WearDetection(_) => end(&mut v.wear_detection, reported),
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

fn refuse(reason: Option<&'static str>) -> Result<(), ApiError> {
    reason.map_or(Ok(()), |reason| Err(ApiError::Refused { reason }))
}

/// The setting, if it is one of ours.
fn own(setting: Setting, model: &'static str) -> Result<VivoSetting, ApiError> {
    let feature = match setting {
        Setting::Vivo(setting) => return Ok(setting),
        Setting::Listening(_)
        | Setting::EqPreset(_)
        | Setting::EqBands(_)
        | Setting::TenBandEqBands(_)
        | Setting::SpeakToChat(_)
        | Setting::SpeakToChatConfig(_)
        | Setting::TouchFunctions(_)
        | Setting::NcCycle(_)
        | Setting::Dsee(_)
        | Setting::PauseWhenTakenOff(_)
        | Setting::AutoPowerOff(_)
        | Setting::VoiceNotifications(_) => "Sony headphone settings",
        Setting::Galaxy(_)
        | Setting::Airpods(_)
        | Setting::Huawei(_)
        | Setting::Edifier(_)
        | Setting::Jbl(_)
        | Setting::Jabra(_)
        | Setting::Pixel(_)
        | Setting::Nothing(_)
        | Setting::Soundcore(_)
        | Setting::Bose(_)
        | Setting::Gfps(_)
        | Setting::Oppo(_)
        | Setting::Cambridge(_)
        | Setting::Xiaomi(_)
        | Setting::Sennheiser(_) => "settings of another brand",
    };
    Err(ApiError::FeatureNotOnModel { feature, model })
}

/// Marks the reading as waiting for `want`, if the earbuds reported a value on this link.
fn start<T: Clone>(reading: &mut Reading<WriteState<T>>, want: T, now: Timestamp) -> bool {
    match reading {
        Reading::Value {
            value,
            freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
        } => match value.clone().request(want, now) {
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

/// The write on this reading ends unconfirmed; `reported` when the earbuds answered that they kept
/// another value.
fn end<T: Clone>(reading: &mut Reading<WriteState<T>>, reported: bool) {
    update(reading, |old| match old {
        Reading::Value { value, freshness } if reported => Reading::Value {
            value: WriteState::Confirmed(value.shown().clone()),
            freshness,
        },
        Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_) => time_out(old),
    });
}
