// Ported from BudsLink (https://github.com/maniacx/BudsLink), redmiBuds/redmiBudsSocket.js
// (`setEqPreset` :727-730, `setLowLatency` :866-869, `setGesture` :992-1009), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Expressions also found in Gadgetbridge (AGPL-3.0); see NOTICE.
// What confirms a change is derived-doc: creeperkafasi/redmi-buds-linux PROTOCOL.md:366-370 (an
// acknowledgement proves nothing; a read-back with the new value does) and thetriu/OpenXia
// docs/feature-capture-findings.md:83-98 (the official app's reads and changes), read 2026-12-05.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Writes, on the models and settings of `Caps::changes`: one at a time, sent once, with 5 s to be confirmed.
//!
//! - The acknowledgement only says the earbuds took the frame: they acknowledge a change to a
//!   setting they do not have too. Any other status is a refusal.
//! - After the acknowledgement the setting is read back. A read-back with the wanted value confirms
//!   the change; another value is asked for again a second later, until the time is up.
//! - A report of the setting with the wanted value, after the acknowledgement, confirms it too.
//!
//! Noise control is changed through the target info, and the earbuds mirror the new mode into the
//! config that is read back. Of that config this app writes the level alone, with the mode the earbuds reported right before: it asks
//! for the mode first, and sends nothing when the answer names another one or does not come.
//!
//! Replies carry the number of our request, so a late answer to an earlier question is never taken
//! for this one.

use std::time::Duration;

use dc_core::{Freshness, Reading, WriteState};
use dc_protocol::xiaomi::messages::{Config, ConfigSet, ConfigValue, GestureKind, Request};
use tokio::sync::oneshot;
use tokio::time::Instant;
use tracing::debug;

use super::{Parsed, Session, Stop, current, parse};
use crate::session::reading::{observe, time_out, update};
use crate::xiaomi::{
    EqPreset, Gesture, GestureAction, NoiseControl, NoiseLevel, STRENGTH_IS_AUTOMATIC,
    STRENGTH_NEEDS_CANCELLING, Side, XiaomiFeature, XiaomiModel, XiaomiReadings, XiaomiSetting,
    no_way_back, read_only_reason, strengths, transparency_types,
};
use crate::{ApiError, REPLY_WAIT, Setting, WriteOutcome};

/// How long after a read-back with another value the setting is asked for again.
const ASK_AGAIN: Duration = Duration::from_secs(1);

/// What the change should end in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wanted {
    NoiseControl(NoiseControl),
    Strength(NoiseLevel),
    EqPreset(EqPreset),
    LowLatency(bool),
    AutoNoise(bool),
    AutoAnswer(bool),
    Gesture {
        kind: GestureKind,
        side: Side,
        action: GestureAction,
    },
}

impl Wanted {
    fn config(self) -> Config {
        match self {
            Wanted::NoiseControl(_) | Wanted::Strength(_) => Config::NoiseControl,
            Wanted::EqPreset(_) => Config::EqPreset,
            Wanted::LowLatency(_) => Config::LowLatency,
            Wanted::AutoNoise(_) => Config::AutoNoise,
            Wanted::AutoAnswer(_) => Config::AutoAnswer,
            Wanted::Gesture { .. } => Config::Gestures,
        }
    }

    /// Whether the earbuds report the wanted value.
    fn met_by(self, parsed: &Parsed) -> bool {
        match (self, parsed) {
            (Wanted::NoiseControl(want), Parsed::NoiseControl(got, _)) => want == *got,
            // The level counts only with the mode it was sent for.
            (Wanted::Strength(want), Parsed::NoiseControl(mode, got)) => {
                *mode
                    == if matches!(
                        want,
                        NoiseLevel::Regular | NoiseLevel::Voices | NoiseLevel::Surroundings
                    ) {
                        NoiseControl::Transparency
                    } else {
                        NoiseControl::NoiseCancelling
                    }
                    && got.is_some()
                    && *got == want.wire()
            }
            (Wanted::EqPreset(want), Parsed::EqPreset(got)) => want == *got,
            (Wanted::LowLatency(want), Parsed::LowLatency(got))
            | (Wanted::AutoNoise(want), Parsed::AutoNoise(got))
            | (Wanted::AutoAnswer(want), Parsed::AutoAnswer(got)) => want == *got,
            (Wanted::Gesture { kind, side, action }, Parsed::Gestures(got)) => got
                .iter()
                .find(|g| g.kind == kind)
                .is_some_and(|g| g.on(side) == action),
            (
                Wanted::NoiseControl(_)
                | Wanted::Strength(_)
                | Wanted::EqPreset(_)
                | Wanted::LowLatency(_)
                | Wanted::AutoNoise(_)
                | Wanted::AutoAnswer(_)
                | Wanted::Gesture { .. },
                _,
            ) => false,
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Stage {
    /// The mode in use is asked for, numbered so; the change goes out once the answer allows it.
    Checking(u8, ConfigSet),
    /// The change is out, numbered so.
    Sent(u8),
    /// The read-back is out, numbered so.
    Asking(u8),
    /// The read-back is asked again then.
    AskAt(Instant),
}

/// The write in flight.
#[derive(Debug)]
pub(super) struct Write {
    wanted: Wanted,
    stage: Stage,
    due: Instant,
    reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
}

impl Write {
    /// When it next needs attention.
    pub(super) fn next(&self) -> Instant {
        match self.stage {
            Stage::AskAt(at) => at.min(self.due),
            Stage::Checking(..) | Stage::Sent(_) | Stage::Asking(_) => self.due,
        }
    }
}

impl Session {
    /// Refuses the change, or sends it and leaves it waiting.
    pub(super) async fn set(
        &mut self,
        setting: Setting,
        reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
    ) -> Result<(), Stop> {
        match self.begin(setting) {
            Ok((wanted, change)) => {
                let now = Instant::now();
                let stage = if matches!(wanted, Wanted::Strength(_)) {
                    // The change carries the mode, so what the earbuds use now is read first.
                    let mut asked = vec![Config::NoiseControl];
                    if matches!(change, ConfigSet::Strength(_))
                        && self.model.is_some_and(XiaomiModel::auto_noise)
                    {
                        asked.push(Config::AutoNoise);
                    }
                    Stage::Checking(self.send(Request::Get(asked)).await?, change)
                } else {
                    Stage::Sent(self.send(Request::Set(change)).await?)
                };
                self.write = Some(Write {
                    wanted,
                    stage,
                    due: now.checked_add(REPLY_WAIT).unwrap_or(now),
                    reply,
                });
                Ok(())
            }
            Err(error) => {
                let _ = reply.send(Err(error));
                Ok(())
            }
        }
    }

    /// Checks the change, and marks it pending.
    fn begin(&mut self, setting: Setting) -> Result<(Wanted, ConfigSet), ApiError> {
        let setting = own(setting, self.model.map(|m| m.name))?;
        if self.write.is_some() {
            return Err(ApiError::WritePending);
        }
        let Some(model) = self.model else {
            return Err(ApiError::StateUnknown {
                feature: "model of the earbuds",
            });
        };
        let asked = match setting {
            XiaomiSetting::NoiseControl(_) => XiaomiFeature::NoiseControl,
            XiaomiSetting::Strength(_) => XiaomiFeature::Strength,
            XiaomiSetting::EqPreset(_) => XiaomiFeature::EqPreset,
            XiaomiSetting::LowLatency(_) => XiaomiFeature::LowLatency,
            XiaomiSetting::AutoNoise(_) => XiaomiFeature::AutoNoise,
            XiaomiSetting::AutoAnswer(_) => XiaomiFeature::AutoAnswer,
            XiaomiSetting::Gesture { kind, .. } => XiaomiFeature::Gesture(kind),
        };
        if let Some(reason) = read_only_reason(model, asked) {
            return Err(ApiError::NotSupported { reason });
        }
        let transparency = matches!(
            setting,
            XiaomiSetting::Strength(
                NoiseLevel::Regular | NoiseLevel::Voices | NoiseLevel::Surroundings
            )
        );
        if !transparency {
            if let Some(reason) = self.held(model, asked, setting) {
                return Err(ApiError::Refused { reason });
            }
        }
        if matches!(setting, XiaomiSetting::Strength(_)) {
            self.level_allowed(setting)?;
        }
        let (wanted, change) = resolve(model, setting)?;
        // The guard decides before anything is marked pending.
        if let Err(error) = Request::Set(change).encode(0) {
            debug!(%error, "change refused by the guard");
            return Err(ApiError::NotSupported {
                reason: "device-center does not send this change",
            });
        }
        let now = self.clock.now();
        let mut begun = false;
        self.readings(|x| begun = mark_pending(x, wanted, now));
        if !begun {
            return Err(ApiError::StateUnknown {
                feature: feature(wanted.config()),
            });
        }
        Ok((wanted, change))
    }

    /// Whether the readings allow a change of the level: noise cancelling is on and the earbuds do not set it themselves.
    fn level_allowed(&self, setting: XiaomiSetting) -> Result<(), ApiError> {
        let state = self.state.borrow();
        let Some(x) = state.xiaomi.as_ref() else {
            return Ok(());
        };
        let mode = current(&x.noise_control).ok_or(ApiError::StateUnknown {
            feature: feature(Config::NoiseControl),
        })?;
        let transparency = matches!(
            setting,
            XiaomiSetting::Strength(
                NoiseLevel::Regular | NoiseLevel::Voices | NoiseLevel::Surroundings
            )
        );
        if transparency {
            return if *mode.shown() == NoiseControl::Transparency {
                Ok(())
            } else {
                Err(ApiError::NotSupported {
                    reason: "transparency must be on to change its type",
                })
            };
        }
        if *mode.shown() != NoiseControl::NoiseCancelling {
            return Err(ApiError::NotSupported {
                reason: STRENGTH_NEEDS_CANCELLING,
            });
        }
        if matches!(x.auto_noise, Reading::Unsupported { .. }) {
            return Ok(());
        }
        let auto = current(&x.auto_noise).ok_or(ApiError::StateUnknown {
            feature: feature(Config::AutoNoise),
        })?;
        if *auto.shown() {
            return Err(ApiError::NotSupported {
                reason: STRENGTH_IS_AUTOMATIC,
            });
        }
        Ok(())
    }

    /// The answer to the question before a change of the level: it goes out only when the readings, brought up to date by this
    /// answer, still allow it and name a level this app could set again. Otherwise nothing is sent.
    async fn checked(
        &mut self,
        status: u8,
        values: &[ConfigValue],
        change: ConfigSet,
    ) -> Result<(), Stop> {
        let freshness = Freshness::Snapshot {
            read_at: self.clock.now(),
        };
        let mut asked = vec![Config::NoiseControl];
        if matches!(change, ConfigSet::Strength(_))
            && self.model.is_some_and(XiaomiModel::auto_noise)
        {
            asked.push(Config::AutoNoise);
        }
        let all_there = asked
            .iter()
            .all(|config| values.iter().any(|v| v.id == config.id()));
        if status != 0 || !all_there {
            self.not_sent(ApiError::StateUnknown {
                feature: feature(Config::NoiseControl),
            });
            return Ok(());
        }
        // The level the change waits from goes with the mode reported now.
        self.readings(|x| revert(x, Config::NoiseControl));
        for value in values {
            self.apply(value, freshness);
        }
        let wanted = self.write.as_ref().map(|w| w.wanted);
        let now = self.clock.now();
        let transparency = matches!(change, ConfigSet::TransparencyType(_));
        let setting = match wanted {
            Some(Wanted::Strength(level)) => XiaomiSetting::Strength(level),
            _ => {
                self.not_sent(ApiError::StateUnknown {
                    feature: "noise level",
                });
                return Ok(());
            }
        };
        let allowed = self.level_allowed(setting).and_then(|()| {
            let state = self.state.borrow();
            if transparency {
                let allowed = self.model.zip(state.xiaomi.as_ref()).is_some_and(|(m, x)| {
                    current(&x.noise_level)
                        .is_some_and(|level| transparency_types(m).contains(level.shown()))
                });
                return if allowed {
                    Ok(())
                } else {
                    Err(ApiError::Refused {
                        reason: "the current transparency type cannot be restored",
                    })
                };
            }
            let held = self
                .model
                .zip(state.xiaomi.as_ref())
                .and_then(|(m, x)| no_way_back(m, XiaomiFeature::Strength, Side::Left, x));
            held.map_or(Ok(()), |reason| Err(ApiError::Refused { reason }))
        });
        if let Err(error) = allowed {
            self.not_sent(error);
            return Ok(());
        }
        let mut begun = false;
        if let Some(wanted) = wanted {
            self.readings(|x| begun = mark_pending(x, wanted, now));
        }
        if !begun {
            self.not_sent(ApiError::StateUnknown {
                feature: "noise cancelling level",
            });
            return Ok(());
        }
        let seq = self.send(Request::Set(change)).await?;
        if let Some(write) = self.write.as_mut() {
            write.stage = Stage::Sent(seq);
        }
        Ok(())
    }

    /// Ends a write of which nothing went out.
    fn not_sent(&mut self, error: ApiError) {
        self.readings(|x| revert(x, Config::NoiseControl));
        if let Some(write) = self.write.take() {
            let _ = write.reply.send(Err(error));
        }
    }

    /// Why the value the earbuds hold now is not replaced, if it is not.
    fn held(
        &self,
        model: &XiaomiModel,
        feature: XiaomiFeature,
        setting: XiaomiSetting,
    ) -> Option<&'static str> {
        let side = match setting {
            XiaomiSetting::Gesture { side, .. } => side,
            XiaomiSetting::NoiseControl(_)
            | XiaomiSetting::Strength(_)
            | XiaomiSetting::EqPreset(_)
            | XiaomiSetting::LowLatency(_)
            | XiaomiSetting::AutoNoise(_)
            | XiaomiSetting::AutoAnswer(_) => Side::Left,
        };
        let state = self.state.borrow();
        no_way_back(model, feature, side, state.xiaomi.as_ref()?)
    }

    /// The earbuds answered a change.
    pub(super) async fn set_ack(&mut self, seq: u8, status: u8) -> Result<(), Stop> {
        let Some(write) = self.write.as_ref() else {
            return Ok(());
        };
        if !matches!(write.stage, Stage::Sent(s) if s == seq) {
            return Ok(());
        }
        let config = write.wanted.config();
        if status != 0 {
            debug!(status, "change refused");
            self.readings(|x| revert(x, config));
            if let Some(write) = self.write.take() {
                let _ = write.reply.send(Err(ApiError::Refused {
                    reason: "the earbuds refused the change",
                }));
            }
            return Ok(());
        }
        self.ask_back(config).await
    }

    async fn ask_back(&mut self, config: Config) -> Result<(), Stop> {
        let seq = self.send(Request::Get(vec![config])).await?;
        if let Some(write) = self.write.as_mut() {
            write.stage = Stage::Asking(seq);
        }
        Ok(())
    }

    /// A settings reply that is not the reply to a read: perhaps the read-back.
    pub(super) async fn config_during_write(
        &mut self,
        seq: u8,
        status: u8,
        values: &[ConfigValue],
    ) -> Result<(), Stop> {
        match self.write.as_ref().map(|w| w.stage) {
            Some(Stage::Checking(s, change)) if s == seq => {
                return self.checked(status, values, change).await;
            }
            Some(Stage::Asking(s)) if s == seq => self.read_back(status, values),
            // A late answer to an earlier question.
            Some(Stage::Checking(..) | Stage::Asking(_) | Stage::Sent(_) | Stage::AskAt(_))
            | None => {}
        }
        Ok(())
    }

    fn read_back(&mut self, status: u8, values: &[ConfigValue]) {
        let Some(write) = self.write.as_mut() else {
            return;
        };
        let wanted = write.wanted;
        let config = wanted.config();
        write.stage = Stage::AskAt(Instant::now().checked_add(ASK_AGAIN).unwrap_or(write.due));
        let Some(value) = values.iter().find(|v| v.id == config.id()) else {
            return;
        };
        let parsed = match parse(config, &value.value) {
            Ok(parsed) if status == 0 => parsed,
            Ok(_) | Err(_) => return,
        };
        let freshness = Freshness::Snapshot {
            read_at: self.clock.now(),
        };
        self.reported(wanted, value, parsed, freshness, true);
    }

    /// A report the earbuds sent on their own; returns whether the write took it.
    pub(super) fn pushed_during_write(&mut self, value: &ConfigValue) -> bool {
        let Some(write) = self.write.as_ref() else {
            return false;
        };
        let wanted = write.wanted;
        let config = wanted.config();
        if value.id != config.id() {
            return false;
        }
        let acknowledged = !matches!(write.stage, Stage::Sent(_) | Stage::Checking(..));
        if let Ok(parsed) = parse(config, &value.value) {
            let freshness = self.live();
            self.reported(wanted, value, parsed, freshness, acknowledged);
        }
        true
    }

    /// An answer to a settings read sent before the change: a value of the setting being changed
    /// is what the write waits from, never its end. Returns whether the write took it.
    pub(super) fn read_during_write(&mut self, value: &ConfigValue, freshness: Freshness) -> bool {
        let Some(write) = self.write.as_ref() else {
            return false;
        };
        let config = write.wanted.config();
        if value.id != config.id() {
            return false;
        }
        if let Ok(parsed) = parse(config, &value.value) {
            let strength = matches!(write.wanted, Wanted::Strength(_));
            self.level(value, freshness, strength);
            self.readings(|x| store(x, parsed, freshness, strength));
        }
        true
    }

    /// The earbuds reported the setting being changed. Only after the acknowledgement may the
    /// wanted value end the write.
    fn reported(
        &mut self,
        wanted: Wanted,
        value: &ConfigValue,
        parsed: Parsed,
        freshness: Freshness,
        acknowledged: bool,
    ) {
        let met = acknowledged && wanted.met_by(&parsed);
        // The mode is not what a change of the level waits for.
        let strength = matches!(wanted, Wanted::Strength(_));
        self.level(value, freshness, strength && !met);
        self.readings(|x| store(x, parsed, freshness, met || strength));
        if met {
            self.conclude(WriteOutcome::Confirmed);
        }
    }

    /// Asks again, or ends a write that had its time.
    pub(super) async fn write_timer(&mut self, now: Instant) -> Result<(), Stop> {
        let Some(write) = self.write.as_ref() else {
            return Ok(());
        };
        if write.due <= now {
            if matches!(write.stage, Stage::Checking(..)) {
                self.not_sent(ApiError::StateUnknown {
                    feature: feature(Config::NoiseControl),
                });
                return Ok(());
            }
            self.not_confirmed();
            return Ok(());
        }
        match write.stage {
            Stage::AskAt(at) if at <= now => {
                let config = write.wanted.config();
                self.ask_back(config).await
            }
            Stage::AskAt(_) | Stage::Checking(..) | Stage::Sent(_) | Stage::Asking(_) => Ok(()),
        }
    }

    /// The write in flight, if any, was not confirmed.
    pub(super) fn not_confirmed(&mut self) {
        let Some(write) = &self.write else {
            return;
        };
        let config = write.wanted.config();
        self.readings(|x| match config {
            Config::EqPreset => update(&mut x.eq_preset, time_out),
            Config::LowLatency => update(&mut x.low_latency, time_out),
            Config::AutoNoise => update(&mut x.auto_noise, time_out),
            Config::AutoAnswer => update(&mut x.auto_answer, time_out),
            Config::Gestures => update(&mut x.gestures, time_out),
            Config::NoiseControl => {
                update(&mut x.noise_control, time_out);
                update(&mut x.noise_level, time_out);
            }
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

/// The change as this app writes it, if `model` takes that value.
fn resolve(model: &XiaomiModel, setting: XiaomiSetting) -> Result<(Wanted, ConfigSet), ApiError> {
    let changes = model.caps.changes;
    Ok(match setting {
        XiaomiSetting::Strength(level) => {
            let transparency = transparency_types(model).contains(&level);
            let wire = level
                .wire()
                .filter(|_| transparency || strengths(model).contains(&level))
                .ok_or(ApiError::InvalidValue {
                    what: "noise cancelling level",
                })?;
            (
                Wanted::Strength(level),
                if transparency {
                    ConfigSet::TransparencyType(wire)
                } else {
                    ConfigSet::Strength(wire)
                },
            )
        }
        XiaomiSetting::NoiseControl(mode) => {
            let wire = mode
                .wire()
                .filter(|w| changes.noise_modes.contains(w))
                .ok_or(ApiError::InvalidValue {
                    what: "noise control mode",
                })?;
            (Wanted::NoiseControl(mode), ConfigSet::NoiseControl(wire))
        }
        XiaomiSetting::EqPreset(preset) => {
            let wire = preset
                .wire()
                .filter(|w| changes.eq_presets.contains(w))
                .ok_or(ApiError::InvalidValue {
                    what: "equalizer preset",
                })?;
            (Wanted::EqPreset(preset), ConfigSet::EqPreset(wire))
        }
        XiaomiSetting::LowLatency(on) => (Wanted::LowLatency(on), ConfigSet::LowLatency(on)),
        XiaomiSetting::AutoNoise(on) => (Wanted::AutoNoise(on), ConfigSet::AutoNoise(on)),
        XiaomiSetting::AutoAnswer(on) => (Wanted::AutoAnswer(on), ConfigSet::AutoAnswer(on)),
        XiaomiSetting::Gesture { kind, side, action } => {
            let wire = action
                .wire()
                .filter(|w| changes.gestures.of(kind).contains(w))
                .ok_or(ApiError::InvalidValue {
                    what: "gesture action",
                })?;
            let (left, right) = match side {
                Side::Left => (wire, 0xFF),
                Side::Right => (0xFF, wire),
            };
            let wanted = Wanted::Gesture { kind, side, action };
            (wanted, ConfigSet::Gesture { kind, left, right })
        }
    })
}

/// The setting, if it is one of ours.
fn own(setting: Setting, model: Option<&'static str>) -> Result<XiaomiSetting, ApiError> {
    let feature = match setting {
        Setting::Xiaomi(setting) => return Ok(setting),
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
        Setting::Pixel(_)
        | Setting::Nothing(_)
        | Setting::Soundcore(_)
        | Setting::Bose(_)
        | Setting::Gfps(_)
        | Setting::Oppo(_)
        | Setting::Cambridge(_)
        | Setting::Sennheiser(_)
        | Setting::Airpods(_)
        | Setting::Edifier(_)
        | Setting::Vivo(_)
        | Setting::Earbuds(_)
        | Setting::Huawei(_)
        | Setting::Jbl(_)
        | Setting::Jabra(_) => "settings of another brand",
    };
    Err(ApiError::FeatureNotOnModel {
        feature,
        model: model.unwrap_or(crate::xiaomi::FAMILY_LABEL),
    })
}

/// The feature named in [`ApiError::StateUnknown`].
fn feature(config: Config) -> &'static str {
    match config {
        Config::EqPreset => "equalizer preset",
        Config::LowLatency => "low latency setting",
        Config::AutoNoise => "automatic noise cancelling",
        Config::AutoAnswer => "auto answer",
        Config::Gestures => "gestures",
        Config::NoiseControl => "noise control",
    }
}

/// Marks the reading as waiting for `wanted`, if the earbuds reported it on this link.
fn mark_pending(x: &mut XiaomiReadings, wanted: Wanted, now: dc_core::Timestamp) -> bool {
    match wanted {
        Wanted::NoiseControl(mode) => pend(&mut x.noise_control, |_| Some(mode), now),
        Wanted::Strength(level) => pend(&mut x.noise_level, |_| Some(level), now),
        Wanted::EqPreset(p) => pend(&mut x.eq_preset, |_| Some(p), now),
        Wanted::LowLatency(on) => pend(&mut x.low_latency, |_| Some(on), now),
        Wanted::AutoNoise(on) => pend(&mut x.auto_noise, |_| Some(on), now),
        Wanted::AutoAnswer(on) => pend(&mut x.auto_answer, |_| Some(on), now),
        Wanted::Gesture { kind, side, action } => pend(
            &mut x.gestures,
            |old: &Vec<Gesture>| {
                let mut new = old.clone();
                let slot = new.iter_mut().find(|g| g.kind == kind)?;
                match side {
                    Side::Left => slot.left = action,
                    Side::Right => slot.right = action,
                }
                Some(new)
            },
            now,
        ),
    }
}

fn pend<T: Clone>(
    reading: &mut Reading<WriteState<T>>,
    next: impl FnOnce(&T) -> Option<T>,
    now: dc_core::Timestamp,
) -> bool {
    let Some(state) = current(reading) else {
        return false;
    };
    let Some(value) = next(state.shown()) else {
        return false;
    };
    match (state.request(value, now), reading) {
        (Ok(pending), Reading::Value { value, .. }) => {
            *value = pending;
            true
        }
        (Ok(_) | Err(_), _) => false,
    }
}

/// A refused change: the value the earbuds last confirmed stands.
fn revert(x: &mut XiaomiReadings, config: Config) {
    fn back<T: Clone>(reading: &mut Reading<WriteState<T>>) {
        if let Reading::Value { value, .. } = reading {
            *value = WriteState::Confirmed(value.shown().clone());
        }
    }
    match config {
        Config::EqPreset => back(&mut x.eq_preset),
        Config::LowLatency => back(&mut x.low_latency),
        Config::AutoNoise => back(&mut x.auto_noise),
        Config::AutoAnswer => back(&mut x.auto_answer),
        Config::Gestures => back(&mut x.gestures),
        Config::NoiseControl => {
            back(&mut x.noise_control);
            back(&mut x.noise_level);
        }
    }
}

/// What the earbuds reported about the setting being changed: the end of the change when
/// `confirmed`, otherwise the value it keeps waiting from.
fn store(x: &mut XiaomiReadings, parsed: Parsed, freshness: Freshness, confirmed: bool) {
    fn keep<T>(reading: &mut Reading<WriteState<T>>, reported: T, now: Freshness) {
        match reading {
            Reading::Value {
                value: WriteState::Pending { last_confirmed, .. },
                freshness,
            } => {
                *last_confirmed = reported;
                *freshness = now;
            }
            Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_) => {}
        }
    }
    match (parsed, confirmed) {
        (Parsed::EqPreset(p), true) => observe(&mut x.eq_preset, p, freshness),
        (Parsed::LowLatency(on), true) => observe(&mut x.low_latency, on, freshness),
        (Parsed::AutoNoise(on), true) => observe(&mut x.auto_noise, on, freshness),
        (Parsed::AutoAnswer(on), true) => observe(&mut x.auto_answer, on, freshness),
        (Parsed::AutoNoise(on), false) => keep(&mut x.auto_noise, on, freshness),
        (Parsed::AutoAnswer(on), false) => keep(&mut x.auto_answer, on, freshness),
        (Parsed::Gestures(g), true) => observe(&mut x.gestures, g, freshness),
        (Parsed::EqPreset(p), false) => keep(&mut x.eq_preset, p, freshness),
        (Parsed::LowLatency(on), false) => keep(&mut x.low_latency, on, freshness),
        (Parsed::Gestures(g), false) => keep(&mut x.gestures, g, freshness),
        (Parsed::NoiseControl(mode, _), true) => observe(&mut x.noise_control, mode, freshness),
        (Parsed::NoiseControl(mode, _), false) => keep(&mut x.noise_control, mode, freshness),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xiaomi::XIAOMI_MODELS;

    // The owner opened the strength on 2026-12-29 for the models and levels of the maker's list, without the Redmi Buds 6 Lite. Every
    // model and every byte: what may go out is typed out here from that list (`data/xiaomi/products.json`, functions 1002 and 1003).
    #[test]
    fn a_strength_goes_out_only_where_the_makers_list_has_it() {
        let listed = |name: &str| -> Vec<u8> {
            match name {
                "Redmi Buds 4" | "Redmi Buds 4 Pro" | "Redmi Buds 5" | "Redmi Buds 5 Pro"
                | "Redmi Buds 6" | "Redmi Buds 8" | "Xiaomi Buds 3T Pro" => vec![0, 1, 2],
                "Xiaomi Buds 5" | "Xiaomi Buds 6" => vec![0, 2],
                "Xiaomi Buds 4 Pro" => (0..6).collect(),
                "Redmi Buds 6 Pro" | "Redmi Buds 8 Pro" => (0..20).collect(),
                _ => Vec::new(),
            }
        };
        for model in &XIAOMI_MODELS {
            let mut sent = Vec::new();
            let steps = strengths(model).len();
            let of = u8::try_from(steps).unwrap();
            let mut levels = vec![NoiseLevel::Light, NoiseLevel::Balanced, NoiseLevel::Deep];
            for raw in 0..=0xFFu8 {
                levels.push(NoiseLevel::Unknown(raw));
                levels.push(NoiseLevel::Step { step: raw, of });
                levels.push(NoiseLevel::Step {
                    step: raw,
                    of: 0xFF,
                });
            }
            for level in levels {
                if let Ok((_, change)) = resolve(model, XiaomiSetting::Strength(level)) {
                    assert!(Request::Set(change).encode(0).is_ok());
                    let ConfigSet::Strength(raw) = change else {
                        panic!("{change:?}");
                    };
                    sent.push(raw);
                }
            }
            sent.sort_unstable();
            assert_eq!(sent, listed(model.name), "{}", model.name);
        }
    }
    // The maker's 1.39.0 product list, functions 1004/1005; only the eleven approved models.
    #[test]
    fn transparency_values_are_limited_by_model() {
        for model in &XIAOMI_MODELS {
            let expected = match model.name {
                "Redmi Buds 4" | "Redmi Buds 4 Pro" | "Xiaomi Buds 3" | "Xiaomi Buds 3T Pro" => 2,
                "Redmi Buds 5" | "Redmi Buds 5 Pro" | "Redmi Buds 6" | "Redmi Buds 6 Pro"
                | "Redmi Buds 8" | "Redmi Buds 8 Pro" | "Xiaomi Buds 4 Pro" => 3,
                _ => 0,
            };
            for (i, level) in [
                NoiseLevel::Regular,
                NoiseLevel::Voices,
                NoiseLevel::Surroundings,
            ]
            .into_iter()
            .enumerate()
            {
                let result = resolve(model, XiaomiSetting::Strength(level));
                assert_eq!(result.is_ok(), i < expected, "{} {:?}", model.name, level);
                if let Ok((wanted, change)) = result {
                    assert!(Request::Set(change).encode(0).is_ok());
                    assert!(wanted.met_by(&Parsed::NoiseControl(
                        NoiseControl::Transparency,
                        level.wire()
                    )));
                    assert!(!wanted.met_by(&Parsed::NoiseControl(
                        NoiseControl::NoiseCancelling,
                        level.wire()
                    )));
                }
            }
        }
    }
}
