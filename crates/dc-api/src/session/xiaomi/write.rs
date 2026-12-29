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
//! config that is read back. This app never writes that config, so a new value there is their doing.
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
    EqPreset, Gesture, GestureAction, NoiseControl, Side, XiaomiFeature, XiaomiModel,
    XiaomiReadings, XiaomiSetting, no_way_back, read_only_reason,
};
use crate::{ApiError, REPLY_WAIT, Setting, WriteOutcome};

/// How long after a read-back with another value the setting is asked for again.
const ASK_AGAIN: Duration = Duration::from_secs(1);

/// What the change should end in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wanted {
    NoiseControl(NoiseControl),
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
            Wanted::NoiseControl(_) => Config::NoiseControl,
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
            (Wanted::NoiseControl(want), Parsed::NoiseControl(got)) => want == *got,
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
            Stage::Sent(_) | Stage::Asking(_) => self.due,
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
                let seq = self.send(Request::Set(change)).await?;
                self.write = Some(Write {
                    wanted,
                    stage: Stage::Sent(seq),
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
        let changes = model.caps.changes;
        let asked = match setting {
            XiaomiSetting::NoiseControl(_) => XiaomiFeature::NoiseControl,
            XiaomiSetting::EqPreset(_) => XiaomiFeature::EqPreset,
            XiaomiSetting::LowLatency(_) => XiaomiFeature::LowLatency,
            XiaomiSetting::AutoNoise(_) => XiaomiFeature::AutoNoise,
            XiaomiSetting::AutoAnswer(_) => XiaomiFeature::AutoAnswer,
            XiaomiSetting::Gesture { kind, .. } => XiaomiFeature::Gesture(kind),
        };
        if let Some(reason) = read_only_reason(model, asked) {
            return Err(ApiError::NotSupported { reason });
        }
        if let Some(reason) = self.held(model, asked, setting) {
            return Err(ApiError::Refused { reason });
        }
        let (wanted, change) = match setting {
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
        };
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
    pub(super) fn config_during_write(&mut self, seq: u8, status: u8, values: &[ConfigValue]) {
        let Some(write) = self.write.as_mut() else {
            return;
        };
        if !matches!(write.stage, Stage::Asking(s) if s == seq) {
            // A late answer to an earlier question.
            return;
        }
        let wanted = write.wanted;
        let config = wanted.config();
        write.stage = Stage::AskAt(Instant::now().checked_add(ASK_AGAIN).unwrap_or(write.due));
        let value = values.iter().find(|v| v.id == config.id());
        let parsed = match value.map(|v| parse(config, &v.value)) {
            Some(Ok(parsed)) if status == 0 => parsed,
            Some(Ok(_) | Err(_)) | None => return,
        };
        let freshness = Freshness::Snapshot {
            read_at: self.clock.now(),
        };
        if let Some(value) = value {
            self.level(value, freshness);
        }
        self.reported(wanted, parsed, freshness, true);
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
        let acknowledged = !matches!(write.stage, Stage::Sent(_));
        if let Ok(parsed) = parse(config, &value.value) {
            let freshness = self.live();
            self.level(value, freshness);
            self.reported(wanted, parsed, freshness, acknowledged);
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
            self.level(value, freshness);
            self.readings(|x| store(x, parsed, freshness, false));
        }
        true
    }

    /// The earbuds reported the setting being changed. Only after the acknowledgement may the
    /// wanted value end the write.
    fn reported(
        &mut self,
        wanted: Wanted,
        parsed: Parsed,
        freshness: Freshness,
        acknowledged: bool,
    ) {
        if acknowledged && wanted.met_by(&parsed) {
            self.readings(|x| store(x, parsed, freshness, true));
            self.conclude(WriteOutcome::Confirmed);
        } else {
            self.readings(|x| store(x, parsed, freshness, false));
        }
    }

    /// Asks again, or ends a write that had its time.
    pub(super) async fn write_timer(&mut self, now: Instant) -> Result<(), Stop> {
        let Some(write) = self.write.as_ref() else {
            return Ok(());
        };
        if write.due <= now {
            self.not_confirmed();
            return Ok(());
        }
        match write.stage {
            Stage::AskAt(at) if at <= now => {
                let config = write.wanted.config();
                self.ask_back(config).await
            }
            Stage::AskAt(_) | Stage::Sent(_) | Stage::Asking(_) => Ok(()),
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
            Config::NoiseControl => update(&mut x.noise_control, time_out),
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
        Config::NoiseControl => back(&mut x.noise_control),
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
        (Parsed::NoiseControl(mode), true) => observe(&mut x.noise_control, mode, freshness),
        (Parsed::NoiseControl(mode), false) => keep(&mut x.noise_control, mode, freshness),
    }
}
