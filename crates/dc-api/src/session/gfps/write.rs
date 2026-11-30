// Ported from BudsLink (https://github.com/maniacx/BudsLink), gfpsSocket.js (sendAncState :167-188,
// the notification that confirms it, _parseData :129-149), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Writes in the Fast Pair session: refuse, mark pending, send once, confirm by what the device
//! reports (plan call 4).
//!
//! The one setting is the noise control state. The SET (`08 12`) is built from the last `08 13`
//! of this link, which supplies the protocol version, the UI toggles and the settable modes it
//! echoes; with no `08 13` on this link nothing is sent (`StateUnknown`). A write is `Confirmed`
//! by an `08 13` within 5 s that reports the requested state. Another state is `NotConfirmed`
//! and the reported one is shown; so is silence. The SET is never re-sent.
//!
//! Every refusal happens before a byte is sent.

use dc_core::{Freshness, Reading, WriteState};
use dc_protocol::gfps::frame::Frame;
use dc_protocol::gfps::messages::{AncState, MessageError, Request, request_frame};
use dc_protocol::gfps::recognise::MODEL_LABEL;
use tokio::sync::oneshot;
use tokio::time::Instant;
use tracing::debug;

use super::{REPLY_TIMEOUT, Session, Stop};
use crate::gfps_snapshot::GfpsReadings;
use crate::session::reading::time_out;
use crate::{ApiError, GfpsSetting, Setting, WriteOutcome};

/// The feature named when a Fast Pair session is asked for a Sony setting.
const FEATURE_SONY: &str = "Sony headphone settings";
/// The feature named when a Fast Pair session is asked for a Galaxy Buds setting.
const FEATURE_GALAXY: &str = "Galaxy Buds settings";
/// The feature in [`ApiError::StateUnknown`] (it sits inside a sentence).
const NOISE_CONTROL: &str = "noise control";

/// The write in flight.
#[derive(Debug)]
pub(super) struct PendingWrite {
    /// The state asked for; the device must report it.
    requested: AncState,
    /// When a report stops counting.
    due: Instant,
    reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
}

impl PendingWrite {
    /// When the wait for the report ends.
    pub(super) fn due(&self) -> Instant {
        self.due
    }

    /// The state asked for.
    pub(super) fn requested(&self) -> AncState {
        self.requested
    }
}

/// What `target` is called when the device does not list it.
fn feature_of(target: AncState) -> &'static str {
    match target {
        AncState::Off => "noise control off",
        AncState::Transparency => "transparency mode",
        AncState::Adaptive => "adaptive noise control",
        AncState::NoiseCancelling => "noise cancelling",
        AncState::Unknown(_) => "this noise control state",
    }
}

impl Session {
    /// Answers a request to change a setting: refused at once, or sent and left pending.
    pub(super) async fn set(
        &mut self,
        setting: Setting,
        reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
    ) -> Result<(), Stop> {
        let (target, frame) = match self.check(setting) {
            Ok(checked) => checked,
            Err(error) => {
                let _ = reply.send(Err(error));
                return Ok(());
            }
        };
        let now = self.clock.now();
        let mut marked = false;
        self.state.send_modify(|s| {
            if let Some(g) = s.gfps.as_mut() {
                marked = mark_pending(g, target, now);
            }
        });
        if !marked {
            // No confirmed value to fall back on: the reading is not one this link reported.
            let _ = reply.send(Err(ApiError::StateUnknown {
                feature: NOISE_CONTROL,
            }));
            return Ok(());
        }
        let due = Instant::now()
            .checked_add(REPLY_TIMEOUT)
            .unwrap_or_else(Instant::now);
        self.write = Some(PendingWrite {
            requested: target,
            due,
            reply,
        });
        match dc_protocol::gfps::frame::encode(&frame) {
            Ok(bytes) => self.tx.send(bytes).await.map_err(|_| Stop::LinkLost),
            Err(error) => {
                // A frame we built is never too long; if it ever is, the write cannot be
                // confirmed and ends as not confirmed at once.
                debug!(%error, "request not sent");
                self.conclude_write(false);
                Ok(())
            }
        }
    }

    /// Checks `setting` against the model and this link's last notification and builds the
    /// frame. Nothing is sent and nothing is changed.
    fn check(&self, setting: Setting) -> Result<(AncState, Frame), ApiError> {
        let target = match setting {
            Setting::Gfps(GfpsSetting::NoiseControl(target)) => target,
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
                    feature: FEATURE_SONY,
                    model: MODEL_LABEL,
                });
            }
            Setting::Galaxy(_) => {
                return Err(ApiError::FeatureNotOnModel {
                    feature: FEATURE_GALAXY,
                    model: MODEL_LABEL,
                });
            }
        };
        let last = self.last_anc.ok_or(ApiError::StateUnknown {
            feature: NOISE_CONTROL,
        })?;
        let frame = request_frame(&Request::SetAnc { last, target }).map_err(|e| match e {
            MessageError::NotSettable(state) => ApiError::FeatureNotOnModel {
                feature: feature_of(state),
                model: MODEL_LABEL,
            },
            MessageError::UnknownTarget(_)
            | MessageError::BadLength { .. }
            | MessageError::NotUtf8 => ApiError::InvalidValue {
                what: "noise control state",
            },
        })?;
        if self.write.is_some() {
            return Err(ApiError::WritePending);
        }
        Ok((target, frame))
    }

    /// An `08 13` arrived: it settles the write in flight, if any. The readings were already
    /// updated by the caller with `requested` (see [`unconfirmed`]).
    pub(super) fn conclude_write(&mut self, confirmed: bool) {
        if let Some(write) = self.write.take() {
            let outcome = if confirmed {
                WriteOutcome::Confirmed
            } else {
                WriteOutcome::NotConfirmed
            };
            debug!(?outcome, "write finished");
            let _ = write.reply.send(Ok(outcome));
        }
    }

    /// The wait for the report ran out: the write is not confirmed and nothing is re-sent.
    pub(super) fn write_timed_out(&mut self) {
        if self.write.is_none() {
            return;
        }
        self.state.send_modify(|s| {
            if let Some(g) = s.gfps.as_mut() {
                let old = std::mem::replace(
                    &mut g.noise_control,
                    Reading::Error(dc_core::ReadError::LinkDropped),
                );
                g.noise_control = time_out(old);
            }
        });
        self.conclude_write(false);
    }

    /// The link ended: a write in flight is not confirmed.
    pub(super) fn abandon_write(&mut self) {
        self.conclude_write(false);
    }
}

/// The noise control reading becomes pending on `target`. `false` when it has no value to show
/// in the meantime.
fn mark_pending(g: &mut GfpsReadings, target: AncState, now: dc_core::Timestamp) -> bool {
    match &mut g.noise_control {
        Reading::Value { value, .. } => {
            if let Ok(pending) = value.clone().request(target, now) {
                *value = pending;
                true
            } else {
                false
            }
        }
        Reading::Unsupported { .. } | Reading::Error(_) => false,
    }
}

/// The device reported `reported` while `requested` was pending and they differ: the reading is
/// not confirmed, and shows what the device holds.
pub(super) fn unconfirmed(
    g: &mut GfpsReadings,
    requested: AncState,
    reported: AncState,
    freshness: Freshness,
) {
    if matches!(reported, AncState::Unknown(_)) || reported == requested {
        return;
    }
    g.noise_control = Reading::Value {
        value: WriteState::NotConfirmed {
            requested,
            last_confirmed: reported,
        },
        freshness,
    };
}
