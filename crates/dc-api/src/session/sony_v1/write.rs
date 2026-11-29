// Ported from BudsLink (https://github.com/maniacx/BudsLink), sonySocketV1.js, sonySocketBase.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Writes in the Sony v1 session: refuse, mark pending, send once, confirm by read-back.

use dc_core::{Freshness, Reading, Timestamp, WriteError, WriteState};
use dc_protocol::sony::frame::MessageType;
use dc_protocol::sony::v1::{ListeningMode, MessageError, NcAsmSetting, Request};
use tokio::sync::oneshot;
use tracing::debug;

use super::values::{Want, time_out, update};
use super::{FEATURE_EQUALIZER, FEATURE_LISTENING, FEATURE_NOISE_CANCELLING, Session, Stop};
use crate::{ApiError, EqPreset, Equalizer, Setting, WriteOutcome};

/// Feature names in [`ApiError::StateUnknown`] (lower case, they sit inside a sentence).
const STATE_LISTENING: &str = "noise control";
const STATE_EQUALIZER: &str = "equalizer";

/// What a write asked for, and so what a report must show to confirm it.
#[derive(Debug, Clone, Copy)]
pub(super) enum Target {
    /// This exact noise-control setting (normalised to what the SET carries).
    Listening(NcAsmSetting),
    /// This preset; the bands follow the preset and are not compared.
    EqPreset(EqPreset),
    /// This preset with these bands.
    EqBands(Equalizer),
}

/// The write in flight.
#[derive(Debug)]
pub(super) struct PendingWrite {
    pub(super) target: Target,
    pub(super) reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
}

impl Session {
    /// One write: refuse it, or mark it pending, send the SET once, read it back and answer.
    pub(super) async fn set(
        &mut self,
        setting: Setting,
        reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
    ) -> Result<(), Stop> {
        let (target, payload, want) = match self.prepare(setting) {
            Ok(prepared) => prepared,
            Err(error) => {
                let _ = reply.send(Err(error));
                return Ok(());
            }
        };
        if let Err(error) = self.mark_pending(target) {
            let _ = reply.send(Err(error));
            return Ok(());
        }
        self.write = Some(PendingWrite { target, reply });
        let before = self.replies.get(want);
        let mut deadline = self.send_payload(MessageType::Command1, payload).await?;
        if self.replies.get(want) == before {
            let read_back = match want {
                Want::Equalizer => Request::Equalizer,
                Want::Protocol
                | Want::Support
                | Want::Firmware
                | Want::Battery(_)
                | Want::Listening => self.nc_asm_read(),
                Want::SpeakToChat => Request::SpeakToChat,
                Want::SpeakToChatConfig => Request::SpeakToChatConfig,
                Want::Dsee => Request::Dsee,
                Want::PauseWhenTakenOff => Request::PauseWhenTakenOff,
                Want::AutoPowerOff => Request::AutoPowerOff,
                Want::VoiceNotifications => Request::VoiceNotifications,
                Want::PairedHosts => Request::PairedHosts,
            };
            deadline = self.send_request(&read_back).await?;
        }
        let reported = self
            .pump_until(deadline, |s| s.replies.get(want) != before)
            .await?;
        self.conclude(reported);
        Ok(())
    }

    /// Checks a write against the model and the protocol and builds its SET payload.
    pub(super) fn prepare(&self, setting: Setting) -> Result<(Target, Vec<u8>, Want), ApiError> {
        let caps = self.model.caps;
        let refuse = |error: MessageError| refusal(&error, self.model.name);
        match setting {
            Setting::Listening(requested) => {
                if !caps.ambient_sound_control {
                    return Err(self.not_on_model(FEATURE_LISTENING));
                }
                if caps.no_noise_cancelling && requested.mode == ListeningMode::NoiseCancelling {
                    return Err(self.not_on_model(FEATURE_NOISE_CANCELLING));
                }
                let payload = Request::SetNcAsm(requested)
                    .payload(&caps)
                    .map_err(refuse)?;
                Ok((
                    Target::Listening(as_sent(requested)),
                    payload,
                    Want::Listening,
                ))
            }
            Setting::EqPreset(preset) => {
                if !caps.equalizer_six_bands {
                    return Err(self.not_on_model(FEATURE_EQUALIZER));
                }
                let payload = Request::SetEqPreset(preset)
                    .payload(&caps)
                    .map_err(refuse)?;
                Ok((Target::EqPreset(preset), payload, Want::Equalizer))
            }
            Setting::EqBands(bands) => {
                if !caps.equalizer_six_bands {
                    return Err(self.not_on_model(FEATURE_EQUALIZER));
                }
                // derived-upstream: sonyDevice.js:_setEqualizerCustomBands stores the bands
                // under the current preset. A preset from the previous link is not current
                // (rule A2), so it is not used.
                let preset = match &self.state.borrow().equalizer {
                    Reading::Value {
                        value,
                        freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
                    } => value.shown().preset,
                    Reading::Value {
                        freshness: Freshness::Stale { .. },
                        ..
                    }
                    | Reading::Unsupported { .. }
                    | Reading::Error(_) => {
                        return Err(Self::current_unknown(STATE_EQUALIZER));
                    }
                };
                let payload = Request::SetEqBands { preset, bands }
                    .payload(&caps)
                    .map_err(refuse)?;
                Ok((
                    Target::EqBands(Equalizer { preset, bands }),
                    payload,
                    Want::Equalizer,
                ))
            }
        }
    }

    fn not_on_model(&self, feature: &'static str) -> ApiError {
        ApiError::FeatureNotOnModel {
            feature,
            model: self.model.name,
        }
    }

    fn current_unknown(feature: &'static str) -> ApiError {
        ApiError::StateUnknown { feature }
    }

    /// Marks the target setting pending (`WriteState::request`).
    fn mark_pending(&mut self, target: Target) -> Result<(), ApiError> {
        let now = self.clock.now();
        let mut result = Ok(());
        let (feature, unknown) = match target {
            Target::Listening(_) => (FEATURE_LISTENING, Self::current_unknown(STATE_LISTENING)),
            Target::EqPreset(_) | Target::EqBands(_) => {
                (FEATURE_EQUALIZER, Self::current_unknown(STATE_EQUALIZER))
            }
        };
        self.state.send_if_modified(|s| {
            result = match target {
                Target::Listening(requested) => request(&mut s.listening, |_| requested, now),
                Target::EqPreset(preset) => request(
                    &mut s.equalizer,
                    |current| Equalizer {
                        preset,
                        bands: current.bands,
                    },
                    now,
                ),
                Target::EqBands(requested) => request(&mut s.equalizer, |_| requested, now),
            }
            .map_err(|missing| match missing {
                Refused::Pending => ApiError::WritePending,
                Refused::NoValue => unknown.clone(),
            });
            result.is_ok()
        });
        debug!(feature, ok = result.is_ok(), "write requested");
        result
    }

    /// Answers the write in flight: `reported` says whether a report arrived in time.
    fn conclude(&mut self, reported: bool) {
        let Some(write) = self.write.take() else {
            return;
        };
        let outcome = if reported {
            let snapshot = self.state.borrow();
            let confirmed = match write.target {
                Target::Listening(requested) => {
                    confirmed_value(&snapshot.listening) == Some(&requested)
                }
                Target::EqPreset(preset) => {
                    confirmed_value(&snapshot.equalizer).map(|e| e.preset) == Some(preset)
                }
                Target::EqBands(requested) => {
                    confirmed_value(&snapshot.equalizer) == Some(&requested)
                }
            };
            if confirmed {
                WriteOutcome::Confirmed
            } else {
                WriteOutcome::NotConfirmed
            }
        } else {
            self.state.send_modify(|s| match write.target {
                Target::Listening(_) => update(&mut s.listening, time_out),
                Target::EqPreset(_) | Target::EqBands(_) => update(&mut s.equalizer, time_out),
            });
            WriteOutcome::NotConfirmed
        };
        debug!(?outcome, "write finished");
        let _ = write.reply.send(Ok(outcome));
    }
}

/// Why a write could not be marked pending.
enum Refused {
    Pending,
    NoValue,
}

/// Starts a write on a reading: `make` builds the requested value from the last confirmed one.
fn request<T: Clone>(
    reading: &mut Reading<WriteState<T>>,
    make: impl FnOnce(&T) -> T,
    now: Timestamp,
) -> Result<(), Refused> {
    match reading {
        Reading::Value { value, .. } => {
            let requested = make(value.shown());
            *value = value
                .clone()
                .request(requested, now)
                .map_err(|WriteError::AlreadyPending| Refused::Pending)?;
            Ok(())
        }
        Reading::Unsupported { .. } | Reading::Error(_) => Err(Refused::NoValue),
    }
}

fn confirmed_value<T>(reading: &Reading<WriteState<T>>) -> Option<&T> {
    match reading {
        Reading::Value {
            value: WriteState::Confirmed(value),
            ..
        } => Some(value),
        Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_) => None,
    }
}

/// The setting as the SET carries it (`sonySocketV1.js` `setAmbientSoundControl`): the level is
/// sent as at least 1 in Ambient and Off and as 0 otherwise, so that is what a report must show.
fn as_sent(setting: NcAsmSetting) -> NcAsmSetting {
    let ambient_level = match setting.mode {
        ListeningMode::Ambient | ListeningMode::Off => setting.ambient_level.max(1),
        ListeningMode::NoiseCancelling | ListeningMode::Wind => 0,
    };
    NcAsmSetting {
        ambient_level,
        ..setting
    }
}

/// A write the protocol refuses to encode.
fn refusal(error: &MessageError, model: &'static str) -> ApiError {
    match error {
        MessageError::NotOnModel { what } => ApiError::FeatureNotOnModel {
            feature: what,
            model,
        },
        MessageError::OutOfRange { what, .. } => ApiError::InvalidValue { what },
        MessageError::Empty
        | MessageError::TooShort { .. }
        | MessageError::UnknownMode { .. }
        | MessageError::BadUtf8 => ApiError::InvalidValue { what: "setting" },
    }
}
