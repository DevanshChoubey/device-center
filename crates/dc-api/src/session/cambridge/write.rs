// Ported from BudsLink (https://github.com/maniacx/BudsLink), cambridgeBuds/cambridgeBudsSocket.js
// (`setNoiseControl` and `setToggle` :272-287), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. What
// confirms each change is derived-doc: Sa1-t/a100-anc-widget, read 2026-12-05.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Writes in the Melomania A100 session: one at a time, sent once, with 5 s to be confirmed.
//!
//! - **Noise control** is confirmed by the acknowledgement that repeats the mode. The mode is not
//!   kept as a reading: a touch on an earbud can change it and the earbuds do not say so.
//! - **Mono** is confirmed by reading it back. The acknowledgement does not count. After an answer
//!   with the old value it is asked for again a second later.
//!
//! Answers carry no number. A late answer to a question from before the change confirms nothing, and
//! neither does an acknowledgement that may belong to an earlier change to the same mode.

use std::time::Duration;

use dc_core::{Freshness, Reading, Timestamp, WriteState};
use dc_protocol::cambridge::messages::{NoiseControl, Request};
use tokio::sync::oneshot;
use tokio::time::Instant;
use tracing::debug;

use super::{FORGET, Session, Stop};
use crate::cambridge::{CambridgeReadings, CambridgeSetting, MODEL};
use crate::session::reading::{observe, time_out, update};
use crate::{ApiError, REPLY_WAIT, Setting, WriteOutcome};

/// How long after an answer with another value mono is asked for again.
const ASK_AGAIN: Duration = Duration::from_secs(1);
/// The feature in [`ApiError::StateUnknown`].
const MONO: &str = "mono setting";

/// A noise control change without an acknowledgement.
#[derive(Debug, Clone, Copy)]
pub(super) struct Unanswered {
    mode: NoiseControl,
    sent: Instant,
}

/// The write in flight.
#[derive(Debug)]
pub(super) struct Write {
    change: Change,
    due: Instant,
    reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
}

#[derive(Debug, Clone, Copy)]
enum Change {
    NoiseControl(NoiseControl),
    Mono {
        on: bool,
        /// How many answers are still to come to questions from before the change.
        earlier: usize,
        /// The earbuds reported another value since the change.
        reported: bool,
        ask_at: Option<Instant>,
    },
}

impl Write {
    /// When it next needs attention.
    pub(super) fn next(&self) -> Instant {
        match self.change {
            Change::Mono {
                ask_at: Some(at), ..
            } => at.min(self.due),
            Change::Mono { ask_at: None, .. } | Change::NoiseControl(_) => self.due,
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
        // What already arrived cannot be about this change.
        while let Ok(bytes) = self.rx.try_recv() {
            self.receive(&bytes);
        }
        match self.begin(setting) {
            Ok((change, request)) => {
                let now = Instant::now();
                self.write = Some(Write {
                    change,
                    due: now.checked_add(REPLY_WAIT).unwrap_or(now),
                    reply,
                });
                self.send(request).await?;
                match change {
                    Change::Mono { .. } => self.ask_mono().await,
                    Change::NoiseControl(_) => Ok(()),
                }
            }
            Err(error) => {
                let _ = reply.send(Err(error));
                Ok(())
            }
        }
    }

    fn begin(&mut self, setting: Setting) -> Result<(Change, Request), ApiError> {
        let setting = own(setting)?;
        if self.write.is_some() {
            return Err(ApiError::WritePending);
        }
        match setting {
            CambridgeSetting::NoiseControl(mode) => {
                Ok((Change::NoiseControl(mode), Request::SetNoiseControl(mode)))
            }
            CambridgeSetting::Mono(on) => {
                let now = self.clock.now();
                let mut begun = false;
                self.readings(|c| begun = start(c, on, now));
                if !begun {
                    return Err(ApiError::StateUnknown { feature: MONO });
                }
                self.forget_old_questions();
                let change = Change::Mono {
                    on,
                    earlier: self.mono_asked.len(),
                    reported: false,
                    ask_at: None,
                };
                Ok((change, Request::SetMono(on)))
            }
        }
    }

    /// The earbuds acknowledged a noise control change.
    pub(super) fn noise_control_set(&mut self, mode: NoiseControl) {
        let waiting = match &self.write {
            Some(Write {
                change: Change::NoiseControl(wanted),
                ..
            }) => *wanted == mode,
            Some(Write {
                change: Change::Mono { .. },
                ..
            })
            | None => false,
        };
        self.unanswered.retain(|u| u.sent.elapsed() < FORGET);
        // It may be the late answer to an earlier change to this mode. That matters only if another
        // mode was asked for in between.
        let same = self.unanswered.iter().position(|u| u.mode == mode);
        let ambiguous = same.is_some_and(|i| {
            let mut later = self.unanswered.iter().skip(i);
            later.any(|u| u.mode != mode)
        });
        if let Some(i) = same {
            self.unanswered.remove(i);
        }
        if waiting && !ambiguous {
            self.unanswered.clear();
            self.conclude(WriteOutcome::Confirmed);
        }
    }

    /// The earbuds said something about mono. Returns whether a write took it.
    pub(super) fn mono_during_write(
        &mut self,
        value: Result<bool, u8>,
        freshness: Freshness,
    ) -> bool {
        let Some(Write {
            change:
                Change::Mono {
                    on,
                    earlier,
                    reported,
                    ask_at,
                },
            ..
        }) = self.write.as_mut()
        else {
            return false;
        };
        let late = *earlier > 0;
        *earlier = earlier.saturating_sub(1);
        if !late && value == Ok(*on) {
            let on = *on;
            self.readings(|c| observe(&mut c.mono, on, freshness));
            self.conclude(WriteOutcome::Confirmed);
            return true;
        }
        *ask_at = Instant::now().checked_add(ASK_AGAIN);
        if let Ok(value) = value {
            *reported |= !late;
            self.readings(|c| keep_pending(c, value, freshness));
        }
        true
    }

    /// Asks again, or ends a write that had its time.
    pub(super) async fn write_timer(&mut self, now: Instant) -> Result<(), Stop> {
        let Some(write) = self.write.as_mut() else {
            return Ok(());
        };
        if write.due <= now {
            self.not_confirmed();
            return Ok(());
        }
        match &mut write.change {
            Change::Mono { ask_at, .. } if ask_at.is_some_and(|at| at <= now) => {
                *ask_at = None;
                self.ask_mono().await
            }
            Change::Mono { .. } | Change::NoiseControl(_) => Ok(()),
        }
    }

    /// The write in flight, if any, was not confirmed.
    pub(super) fn not_confirmed(&mut self) {
        let Some(write) = &self.write else {
            return;
        };
        match write.change {
            Change::NoiseControl(mode) => self.unanswered.push(Unanswered {
                mode,
                sent: Instant::now(),
            }),
            Change::Mono { reported, .. } => self.readings(|c| {
                update(&mut c.mono, |old| match old {
                    // The earbuds said that they kept the other value.
                    Reading::Value { value, freshness } if reported => Reading::Value {
                        value: WriteState::Confirmed(*value.shown()),
                        freshness,
                    },
                    Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_) => {
                        time_out(old)
                    }
                });
            }),
        }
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
fn own(setting: Setting) -> Result<CambridgeSetting, ApiError> {
    let feature = match setting {
        Setting::Cambridge(setting) => return Ok(setting),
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
        Setting::Galaxy(_) => "Galaxy Buds settings",
        Setting::Pixel(_)
        | Setting::Nothing(_)
        | Setting::Soundcore(_)
        | Setting::Bose(_)
        | Setting::Gfps(_)
        | Setting::Oppo(_)
        | Setting::Xiaomi(_)
        | Setting::Sennheiser(_)
        | Setting::Airpods(_)
        | Setting::Edifier(_)
        | Setting::Vivo(_)
        | Setting::Huawei(_)
        | Setting::Jbl(_)
        | Setting::Jabra(_) => "settings of another brand",
    };
    Err(ApiError::FeatureNotOnModel {
        feature,
        model: MODEL,
    })
}

/// Marks mono as waiting for `on`, if the earbuds reported a value on this link.
fn start(c: &mut CambridgeReadings, on: bool, now: Timestamp) -> bool {
    match &mut c.mono {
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

/// The earbuds reported `reported`, and the write keeps waiting.
fn keep_pending(c: &mut CambridgeReadings, reported: bool, now: Freshness) {
    if let Reading::Value {
        value: WriteState::Pending { last_confirmed, .. },
        freshness,
    } = &mut c.mono
    {
        *last_confirmed = reported;
        *freshness = now;
    }
}
