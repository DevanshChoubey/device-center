// Ported from BudsLink (https://github.com/maniacx/BudsLink), opoBuds/opoBudsSocket.js (the
// setters :761-985, bass :605-640, spatial audio :954-961) and opoBuds/opoBudsDevice.js (bass
// level needs dynamic bass :790-796), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Writes in the OPPO-family session: refuse, mark pending, send once, read back, confirm by what
//! the device reports.
//!
//! A write sends its SET once (spatial audio sends two, `0x0403` then `0x041E`), waits up to
//! 500 ms for each acknowledgement, then asks for the setting (the read-back GET), then listens
//! for up to 5 s until the setting reports what was asked for. The write is decided once, by
//! `conclude`, on the value the setting shows when that wait ends: `Confirmed` when the earbuds
//! last reported exactly the request (read-back reply or push), `NotConfirmed` when they last
//! reported another value (which is shown) or nothing came in 5 s. A value reported earlier, for
//! example a push of the old value while the SET waits for its acknowledgement, does not decide
//! it. A SET is never re-sent. The acknowledgement carries no value and settles nothing, and an
//! empty one still lets the read-back follow.
//!
//! Order matters: frames waiting on the link are handled BEFORE the write is marked pending, and
//! the first SET goes out with no `.await` between the two, so nothing that arrived earlier can
//! confirm, fail or feed the write. A reply to an earlier request whose wait has expired is
//! dropped by the session and cannot confirm a later write.
//!
//! Every refusal happens before a byte is sent, on the readings the device last reported on this
//! link. The noise mode is compared as the mode the device's own event bytes name, so on a model
//! whose set bytes differ from its event bytes (Buds 4) a read-back that reports the set bytes is
//! not a confirmation.

use std::time::Duration;

use dc_core::{Freshness, Reading, Timestamp, WriteState};
use dc_protocol::oppo::messages::Request;
use dc_protocol::oppo::models::{FAMILY_LABEL, Feature, OppoModel};
use tokio::sync::oneshot;
use tokio::time::Instant;
use tracing::debug;

use super::{Identity, Session, Stop};
use crate::oppo::{OppoReadings, OppoSetting};
use crate::session::reading::{time_out, update};
use crate::{ApiError, Setting, WriteOutcome};

/// How long the device has to report the new value (the window Galaxy uses; owner ruling 5).
pub(super) const CONFIRM_WINDOW: Duration = Duration::from_secs(5);

/// The feature named when an OPPO-family session is asked for a Sony setting.
const FEATURE_SONY: &str = "Sony headphone settings";
/// The feature named when an OPPO-family session is asked for a Galaxy Buds setting.
const FEATURE_GALAXY: &str = "Galaxy Buds settings";
/// The feature named when an OPPO-family session is asked for any other brand's setting.
const FEATURE_OTHER: &str = "settings of another brand";

/// Why a model that is not in the table cannot be written.
const NOT_IN_TABLE: &str = "this OPPO-family model is not in the model table";
/// Why the bass level is refused while dynamic bass is off.
const BASS_NEEDS_DYNAMIC: &str = "the bass level can only be changed while dynamic bass is on";

/// Feature names in [`ApiError::StateUnknown`] (lower case, they sit inside a sentence).
const NOISE_CONTROL: &str = "noise control";
const EQUALIZER: &str = "equalizer";
const BASS_LEVEL: &str = "bass level";
const DYNAMIC_BASS: &str = "dynamic bass";

/// The range the bass level is written in (`setBassLevel` always sends -5 and 5, :633-634).
const BASS_RANGE: std::ops::RangeInclusive<i8> = -5..=5;

/// The write in flight.
#[derive(Debug)]
pub(super) struct PendingWrite {
    /// What was asked; the reading it names must show this value.
    setting: OppoSetting,
    reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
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
            reason: "this model does not report this setting, so a change could not be confirmed",
        }),
        Reading::Error(_) => Err(ApiError::StateUnknown { feature }),
    }
}

/// Whether dynamic bass is confirmed on, as the device last reported it.
fn dynamic_bass_on(current: &OppoReadings) -> Result<(), ApiError> {
    match usable(&current.dynamic_bass, DYNAMIC_BASS)? {
        WriteState::Confirmed(true) => Ok(()),
        WriteState::Confirmed(false) => Err(ApiError::NotSupported {
            reason: BASS_NEEDS_DYNAMIC,
        }),
        // A write that did not get its confirmation says nothing about the value.
        WriteState::NotConfirmed { .. } | WriteState::Pending { .. } => {
            Err(ApiError::StateUnknown {
                feature: DYNAMIC_BASS,
            })
        }
    }
}

/// Checks `setting` against the model and the readings and builds the SET requests, in the order
/// they go out. Nothing is sent and nothing is changed.
///
/// # Errors
/// - [`ApiError::FeatureNotOnModel`] when the model lacks the feature.
/// - [`ApiError::InvalidValue`] for a noise mode or EQ preset the model's table does not list,
///   or a bass level outside -5 to 5.
/// - [`ApiError::NotSupported`] when the bass level is asked for while dynamic bass is off, or
///   the model does not report the setting.
/// - [`ApiError::StateUnknown`] when the reading (or dynamic bass, for the bass level) is stale
///   or has no value.
/// - [`ApiError::WritePending`] when a write to this setting waits for the device.
pub(crate) fn request_for(
    setting: OppoSetting,
    model: &'static OppoModel,
    current: &OppoReadings,
) -> Result<Vec<Request>, ApiError> {
    let not_on_model = |feature: &'static str| ApiError::FeatureNotOnModel {
        feature,
        model: model.name,
    };
    match setting {
        OppoSetting::NoiseControl(mode) => {
            if model.noise.is_empty() {
                return Err(not_on_model(NOISE_CONTROL));
            }
            let bytes = model.noise_of(mode).ok_or(ApiError::InvalidValue {
                what: "noise control mode",
            })?;
            usable(&current.noise_control, NOISE_CONTROL)?;
            Ok(vec![Request::SetNoiseControl(bytes.set)])
        }
        OppoSetting::EqPreset(preset) => {
            if model.eq_presets.is_empty() {
                return Err(not_on_model(EQUALIZER));
            }
            let id = model.preset_id(preset).ok_or(ApiError::InvalidValue {
                what: "equalizer preset",
            })?;
            usable(&current.eq_preset, EQUALIZER)?;
            Ok(vec![Request::SetEqPreset(id)])
        }
        OppoSetting::BassLevel(level) => {
            if !model.bass_level {
                return Err(not_on_model(BASS_LEVEL));
            }
            // A value the user typed: this is the one place a range is checked on input.
            if !BASS_RANGE.contains(&level) {
                return Err(ApiError::InvalidValue { what: BASS_LEVEL });
            }
            usable(&current.bass_level, BASS_LEVEL)?;
            dynamic_bass_on(current)?;
            Ok(vec![Request::SetBassLevel(level)])
        }
        OppoSetting::Switch(feature, on) => {
            if !model.has(feature) {
                return Err(not_on_model(feature.name()));
            }
            usable(current.switch(feature), feature.name())?;
            let mut requests = vec![Request::SetFeatureSwitch(feature, on)];
            if feature == Feature::SpatialAudio {
                // :954-961: the spatial audio type follows the switch.
                requests.push(Request::SetSpatial(on));
            }
            Ok(requests)
        }
    }
}

/// The GET that reads `setting` back.
fn read_back(setting: OppoSetting, model: &'static OppoModel) -> Request {
    match setting {
        OppoSetting::NoiseControl(_) => Request::NoiseControl,
        OppoSetting::EqPreset(_) => Request::EqPreset,
        OppoSetting::BassLevel(_) => Request::BassLevel,
        OppoSetting::Switch(..) => Request::FeatureSwitches(model.features),
    }
}

/// The reading a setting writes, with the value a report must show to confirm it.
trait Slot {
    /// Marks the write pending (`WriteState::request`).
    fn start(&mut self, now: Timestamp) -> Result<(), ApiError>;
    /// Whether the write still waits for the device.
    fn is_pending(&self) -> bool;
    /// Whether the device confirmed exactly the requested value.
    fn is_confirmed(&self) -> bool;
    /// No report came in time: a pending write becomes not confirmed.
    fn time_out(&mut self);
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
}

/// The reading `setting` writes.
fn slot(o: &mut OppoReadings, setting: OppoSetting) -> Box<dyn Slot + '_> {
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
    match setting {
        OppoSetting::NoiseControl(mode) => target(&mut o.noise_control, mode, NOISE_CONTROL),
        OppoSetting::EqPreset(preset) => target(&mut o.eq_preset, preset, EQUALIZER),
        OppoSetting::BassLevel(level) => target(&mut o.bass_level, level, BASS_LEVEL),
        OppoSetting::Switch(feature, on) => target(o.switch_mut(feature), on, feature.name()),
    }
}

impl Session {
    /// One write: refuse it, or mark it pending, send the SET once, read the setting back, and
    /// answer when the device reports on it or 5 s have passed.
    pub(super) async fn set(
        &mut self,
        setting: Setting,
        reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
    ) -> Result<(), Stop> {
        // Frames waiting on the link are handled first, so none of them is taken for a report
        // on this write.
        if let Err(stop) = self.drain() {
            let _ = reply.send(Err(match stop {
                Stop::LinkLost => ApiError::NotConnected,
                Stop::Closed => ApiError::Shutdown,
            }));
            return Err(stop);
        }
        let setting = match self.own(setting) {
            Ok(setting) => setting,
            Err(error) => {
                let _ = reply.send(Err(error));
                return Ok(());
            }
        };
        let (model, requests) = match self.begin(setting) {
            Ok(begun) => begun,
            Err(error) => {
                let _ = reply.send(Err(error));
                return Ok(());
            }
        };
        let due = Instant::now()
            .checked_add(CONFIRM_WINDOW)
            .unwrap_or_else(Instant::now);
        self.write = Some(PendingWrite { setting, reply });
        // No await since `begin`: the first SET is the next thing that happens.
        let mut first = true;
        for request in requests {
            if first {
                first = false;
                self.exchange(request).await?;
            } else {
                self.ask(request).await?;
            }
        }
        self.ask(read_back(setting, model)).await?;
        let reported = self.pump_until(due, Self::settled).await?;
        self.conclude(reported);
        Ok(())
    }

    /// The OPPO setting inside `setting`; another brand's is refused.
    fn own(&self, setting: Setting) -> Result<OppoSetting, ApiError> {
        let model = self.model.map_or(FAMILY_LABEL, |m| m.name);
        match setting {
            Setting::Oppo(oppo) => Ok(oppo),
            Setting::Galaxy(_) => Err(ApiError::FeatureNotOnModel {
                feature: FEATURE_GALAXY,
                model,
            }),
            Setting::Pixel(_)
            | Setting::Nothing(_)
            | Setting::Soundcore(_)
            | Setting::Bose(_)
            | Setting::Gfps(_) => Err(ApiError::FeatureNotOnModel {
                feature: FEATURE_OTHER,
                model,
            }),
            Setting::Listening(_)
            | Setting::EqPreset(_)
            | Setting::EqBands(_)
            | Setting::SpeakToChat(_)
            | Setting::SpeakToChatConfig(_)
            | Setting::Dsee(_)
            | Setting::PauseWhenTakenOff(_)
            | Setting::AutoPowerOff(_)
            | Setting::VoiceNotifications(_) => Err(ApiError::FeatureNotOnModel {
                feature: FEATURE_SONY,
                model,
            }),
        }
    }

    /// Checks the setting and, if it can be written, marks it pending, in one step.
    fn begin(&self, setting: OppoSetting) -> Result<(&'static OppoModel, Vec<Request>), ApiError> {
        let Some(model) = self.model else {
            return Err(match self.identity {
                Identity::NotInTable => ApiError::NotSupported {
                    reason: NOT_IN_TABLE,
                },
                Identity::Known | Identity::Unknown => ApiError::StateUnknown { feature: "model" },
            });
        };
        let now = self.clock.now();
        let mut result = Err(ApiError::StateUnknown {
            feature: "settings",
        });
        self.state.send_if_modified(|s| {
            let Some(o) = s.oppo.as_mut() else {
                return false;
            };
            result = request_for(setting, model, o).and_then(|requests| {
                slot(o, setting).start(now)?;
                Ok((model, requests))
            });
            result.is_ok()
        });
        debug!(ok = result.is_ok(), "write requested");
        result
    }

    /// Whether the write in flight no longer waits: the device reported on its reading.
    fn settled(&self) -> bool {
        let Some(write) = &self.write else {
            return true;
        };
        let mut settled = true;
        // Read-only: nothing is changed, so nobody is woken.
        self.state.send_if_modified(|s| {
            if let Some(o) = s.oppo.as_mut() {
                settled = !slot(o, write.setting).is_pending();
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
            if let Some(o) = s.oppo.as_mut() {
                let mut slot = slot(o, write.setting);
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
