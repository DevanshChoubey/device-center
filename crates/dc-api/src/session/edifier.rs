// The requests at connect (firmware version, device state, noise control) and the reading of
// their answers are facts from BudsLink (https://github.com/maniacx/BudsLink),
// edifierBuds/edifierBudsSocket.js (`postConnectInitialization` :41-54, `_handleFrame`
// :209-313), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. The code is ours; see
// `docs/edifier-id-audit.md` for the evidence.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Edifier session. `docs/edifier-id-audit.md` names the evidence.
//!
//! - At connect the firmware version, the device state (the batteries) and noise control are asked
//!   for, in that order, as in the X5 Pro log. What has no answer within 5 s is `NoReply`.
//! - The earbuds also send the device state and noise control on their own when they change (the
//!   X5 Pro log; marcwgls on a `NeoBuds` Pro 3), so both are `Live`. A refresh asks both again.
//! - Only noise control is changed, and only in group `17` (the X5 Pro's), after the earbuds
//!   reported a mode of that group on this link. The earbuds report the new mode on their own;
//!   that report, within 5 s, confirms the change. Their answer to the change itself (`C1`) does
//!   not: if the change is not confirmed by then, noise control is asked once more. A mode asked for that is
//!   already the reported one is confirmed without sending anything.
//! - Charging is not read: what BudsLink takes for it is the case's presence on a `NeoBuds` Pro 3.
//! - There is no silence check (rule H6): nobody showed that idle earbuds answer.

use std::convert::Infallible;
use std::future::pending;

use dc_core::{
    Battery, Clock, Freshness, LinkState, Part, Percent, ReadError, Reading, WriteState,
};
use dc_protocol::edifier::frame::{Decoder, Frame};
use dc_protocol::edifier::messages::{
    Batteries, GROUP_X5, Level, Message, Noise, NoiseMode, Request, decode,
};
use dc_transport::Link;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::{Instant, sleep_until};
use tracing::{Instrument as _, debug, info, info_span};

use super::SessionCommand;
use super::reading::{first_read_over, observe, time_out, update};
use super::sony_v1::SessionEnd;
use crate::edifier::{EdifierReadings, EdifierSetting, edifier_unreadable};
use crate::{ApiError, DeviceSnapshot, REPLY_WAIT, Setting, WriteOutcome};

/// What an invalid noise control mode is called.
const NOISE: &str = "noise control mode";
/// The answer of a group whose modes are not known.
const OTHER_GROUP: &str = "these earbuds use noise control modes device-center does not know";

/// Drives one Edifier device over `link` until the link closes or [`SessionCommand::Close`]
/// arrives (or every command sender is dropped). On return every value is stale.
pub(crate) async fn run_edifier(
    link: Link,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
) -> SessionEnd {
    let span = info_span!("session", device = %state.borrow().id.short());
    let session = Session {
        rx: link.rx,
        tx: link.tx,
        clock,
        state,
        commands,
        decoder: Decoder::new(),
        wait_until: None,
        write: None,
        initialised: false,
    };
    session.run().instrument(span).await
}

/// Why the session ends.
#[derive(Debug, Clone, Copy)]
enum Stop {
    /// The link closed.
    LinkLost,
    /// The owner asked to close, or dropped every command sender.
    Closed,
}

/// The change in flight.
#[derive(Debug)]
struct Write {
    /// The mode asked for.
    mode: NoiseMode,
    /// When it is given up.
    due: Instant,
    /// The device reported another mode since it was sent.
    reported: bool,
    /// Noise control was asked for again after the device's answer to the change.
    asked: bool,
    reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
}

struct Session {
    rx: mpsc::Receiver<Vec<u8>>,
    tx: mpsc::Sender<Vec<u8>>,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
    decoder: Decoder,
    /// What has not come by this time had no reply.
    wait_until: Option<Instant>,
    write: Option<Write>,
    /// The device sent something we read.
    initialised: bool,
}

impl Session {
    async fn run(mut self) -> SessionEnd {
        info!("session started");
        let Err(stop) = self.serve().await;
        self.finish(stop);
        info!(?stop, "session ended");
        SessionEnd {
            initialised: self.initialised,
        }
    }

    async fn serve(&mut self) -> Result<Infallible, Stop> {
        self.start();
        for request in [
            Request::Version,
            Request::DeviceState,
            Request::NoiseControl,
        ] {
            self.send(request).await?;
        }
        let now = Instant::now();
        self.wait_until = Some(now.checked_add(REPLY_WAIT).unwrap_or(now));
        loop {
            if self.wait_until.is_none() {
                first_read_over(&self.state);
            }
            let due = [self.wait_until, self.write.as_ref().map(|w| w.due)];
            tokio::select! {
                bytes = self.rx.recv() => self.receive(&bytes.ok_or(Stop::LinkLost)?).await?,
                command = self.commands.recv() => match command {
                    Some(SessionCommand::Set(setting, reply)) => self.set(setting, reply).await?,
                    Some(SessionCommand::Refresh) => {
                        self.send(Request::DeviceState).await?;
                        self.send(Request::NoiseControl).await?;
                    }
                    Some(SessionCommand::Close) | None => return Err(Stop::Closed),
                },
                () = wait_for(due.into_iter().flatten().min()) => self.timer(),
            }
        }
    }

    /// Link up: values of an earlier link are stale, and what failed then is not read yet.
    fn start(&mut self) {
        let now = self.clock.now();
        self.state.send_modify(|s| {
            s.link = LinkState::Connected { since: now };
            s.awaiting_first_read = true;
            s.make_stale(now);
            if s.edifier.is_none() {
                edifier_unreadable(s, &ReadError::NotReadYet);
            }
            for part in &mut s.battery {
                not_read_yet(&mut part.reading);
            }
            not_read_yet(&mut s.firmware);
            if let Some(e) = s.edifier.as_mut() {
                not_read_yet(&mut e.noise_control);
            }
        });
    }

    async fn send(&self, request: Request) -> Result<(), Stop> {
        match request.encode() {
            Ok(bytes) => self.tx.send(bytes).await.map_err(|_| Stop::LinkLost),
            Err(error) => {
                debug!(%error, "request not sent");
                Ok(())
            }
        }
    }

    fn timer(&mut self) {
        let now = Instant::now();
        if self.wait_until.is_some_and(|at| at <= now) {
            self.wait_until = None;
            self.state.send_modify(|s| {
                for part in &mut s.battery {
                    no_reply(&mut part.reading);
                }
                no_reply(&mut s.firmware);
                if let Some(e) = s.edifier.as_mut() {
                    no_reply(&mut e.noise_control);
                }
            });
        }
        if self.write.as_ref().is_some_and(|w| w.due <= now) {
            self.not_confirmed();
        }
    }

    async fn receive(&mut self, bytes: &[u8]) -> Result<(), Stop> {
        for frame in self.decoder.push(bytes) {
            self.frame(&frame).await?;
        }
        Ok(())
    }

    async fn frame(&mut self, frame: &Frame) -> Result<(), Stop> {
        // Only the command is logged: other frames carry the name, the address or a song title.
        debug!(command = frame.command, "frame");
        let freshness = Freshness::Live {
            received_at: self.clock.now(),
        };
        match decode(frame) {
            Message::Other(_) => {}
            Message::DeviceState(batteries) => {
                self.initialised = true;
                self.batteries(batteries, freshness);
            }
            Message::NoiseControl(noise) => {
                self.initialised = true;
                self.noise_control(noise, freshness);
            }
            Message::NoiseSet(_) => {
                self.initialised = true;
                // The device took the change; ask what it reports now, once, if it has not yet.
                if let Some(write) = self.write.as_mut()
                    && !write.asked
                {
                    write.asked = true;
                    self.send(Request::NoiseControl).await?;
                }
            }
            Message::Version(numbers) => {
                self.initialised = true;
                let text = numbers
                    .iter()
                    .map(u8::to_string)
                    .collect::<Vec<_>>()
                    .join(".");
                // The version only answers our request; it is never pushed.
                let freshness = Freshness::Snapshot {
                    read_at: self.clock.now(),
                };
                self.state.send_modify(|s| {
                    s.firmware = Reading::Value {
                        value: text,
                        freshness,
                    };
                });
            }
        }
        Ok(())
    }

    /// The device state: left, right and case together.
    fn batteries(&self, batteries: Result<Batteries, usize>, freshness: Freshness) {
        self.state.send_modify(|s| match batteries {
            Ok(b) => {
                for slot in &mut s.battery {
                    let level = match slot.part {
                        Part::Left => b.left,
                        Part::Right => b.right,
                        Part::Case => b.case,
                        Part::Single => continue,
                    };
                    slot.reading = reading(level, freshness);
                }
            }
            Err(len) => {
                for slot in &mut s.battery {
                    slot.reading = Reading::Error(ReadError::InvalidValue {
                        what: "device state length",
                        raw: u32::try_from(len).unwrap_or(u32::MAX),
                    });
                }
            }
        });
    }

    /// A noise control report: it confirms the change in flight, or keeps it waiting.
    fn noise_control(&mut self, noise: Result<Noise, usize>, freshness: Freshness) {
        let reading: Result<NoiseMode, Reading<WriteState<NoiseMode>>> = match noise {
            Ok(n) if n.group != GROUP_X5 => Err(Reading::Unsupported {
                reason: OTHER_GROUP.to_owned(),
            }),
            Ok(n) => n.known().ok_or(Reading::Error(ReadError::InvalidValue {
                what: NOISE,
                raw: u32::from(n.mode),
            })),
            Err(len) => Err(Reading::Error(ReadError::InvalidValue {
                what: "noise control length",
                raw: u32::try_from(len).unwrap_or(u32::MAX),
            })),
        };
        let mode = match reading {
            Ok(mode) => mode,
            // What we cannot read neither confirms a change nor ends it.
            Err(_) if self.write.is_some() => return,
            Err(shown) => {
                self.readings(|e| e.noise_control = shown);
                return;
            }
        };
        match self.write.as_mut() {
            Some(write) if write.mode == mode => {
                self.readings(|e| observe(&mut e.noise_control, mode, freshness));
                self.conclude(WriteOutcome::Confirmed);
            }
            Some(write) => {
                write.reported = true;
                self.readings(|e| keep_pending(&mut e.noise_control, mode, freshness));
            }
            None => self.readings(|e| observe(&mut e.noise_control, mode, freshness)),
        }
    }

    /// Refuses the change, confirms it at once, or sends it and leaves it waiting.
    async fn set(
        &mut self,
        setting: Setting,
        reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
    ) -> Result<(), Stop> {
        // What already arrived cannot be about this change.
        while let Ok(bytes) = self.rx.try_recv() {
            self.receive(&bytes).await?;
        }
        let mode = match self.begin(setting) {
            Ok(Begin::Send(mode)) => mode,
            Ok(Begin::AlreadySo) => {
                let _ = reply.send(Ok(WriteOutcome::Confirmed));
                return Ok(());
            }
            Err(error) => {
                let _ = reply.send(Err(error));
                return Ok(());
            }
        };
        let now = Instant::now();
        self.write = Some(Write {
            mode,
            due: now.checked_add(REPLY_WAIT).unwrap_or(now),
            reported: false,
            asked: false,
            reply,
        });
        self.send(Request::SetNoiseControl(mode)).await
    }

    fn begin(&mut self, setting: Setting) -> Result<Begin, ApiError> {
        let EdifierSetting::NoiseControl(mode) = own(setting)?;
        if self.write.is_some() {
            return Err(ApiError::WritePending);
        }
        let now = self.clock.now();
        let mut begun = Err(ApiError::StateUnknown {
            feature: "noise control",
        });
        self.readings(|e| begun = start(&mut e.noise_control, mode, now));
        begun
    }

    /// No report of the mode asked for came in time.
    fn not_confirmed(&mut self) {
        let Some(write) = &self.write else {
            return;
        };
        let reported = write.reported;
        self.readings(|e| {
            update(&mut e.noise_control, |old| match old {
                // The device reported that it is in another mode.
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

    /// Changes the readings.
    fn readings(&self, change: impl FnOnce(&mut EdifierReadings)) {
        self.state.send_modify(|s| {
            if let Some(e) = s.edifier.as_mut() {
                change(e);
            }
        });
    }

    /// The session ends: every value turns stale and no write is left waiting.
    fn finish(&mut self, stop: Stop) {
        let now = self.clock.now();
        self.state.send_modify(|s| {
            s.awaiting_first_read = false;
            s.link = match stop {
                Stop::LinkLost => LinkState::Lost { at: now },
                Stop::Closed => LinkState::NotConnected {
                    last_seen: Some(now),
                },
            };
            s.make_stale(now);
        });
        self.not_confirmed();
        self.commands.close();
        while let Ok(command) = self.commands.try_recv() {
            if let SessionCommand::Set(_, reply) = command {
                let _ = reply.send(Err(ApiError::NotConnected));
            }
        }
    }
}

/// What a change asks of the device.
enum Begin {
    /// Send it.
    Send(NoiseMode),
    /// The device reported this mode on this link already.
    AlreadySo,
}

/// The setting, if it is ours.
fn own(setting: Setting) -> Result<EdifierSetting, ApiError> {
    let feature = match setting {
        Setting::Edifier(setting) => return Ok(setting),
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
        | Setting::Cambridge(_)
        | Setting::Xiaomi(_)
        | Setting::Sennheiser(_)
        | Setting::Airpods(_)
        | Setting::Vivo(_)
        | Setting::Huawei(_)
        | Setting::Jbl(_) => "settings of another brand",
    };
    Err(ApiError::FeatureNotOnModel {
        feature,
        model: crate::edifier::FAMILY_LABEL,
    })
}

/// Marks the reading as waiting for `mode`, if the device reported a mode on this link; a mode it
/// reported already needs nothing sent.
fn start(
    reading: &mut Reading<WriteState<NoiseMode>>,
    mode: NoiseMode,
    now: dc_core::Timestamp,
) -> Result<Begin, ApiError> {
    match reading {
        Reading::Value {
            value,
            freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
        } => {
            if *value == WriteState::Confirmed(mode) {
                return Ok(Begin::AlreadySo);
            }
            match value.clone().request(mode, now) {
                Ok(pending) => {
                    *value = pending;
                    Ok(Begin::Send(mode))
                }
                Err(_) => Err(ApiError::WritePending),
            }
        }
        // Another group: its mode bytes mean something else, so nothing is sent.
        Reading::Unsupported { .. } => Err(ApiError::FeatureNotOnModel {
            feature: "noise control",
            model: crate::edifier::FAMILY_LABEL,
        }),
        Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        }
        | Reading::Error(_) => Err(ApiError::StateUnknown {
            feature: "noise control",
        }),
    }
}

/// The device reported `reported`, and the write keeps waiting.
fn keep_pending(reading: &mut Reading<WriteState<NoiseMode>>, reported: NoiseMode, now: Freshness) {
    if let Reading::Value {
        value: WriteState::Pending { last_confirmed, .. },
        freshness,
    } = reading
    {
        *last_confirmed = reported;
        *freshness = now;
    }
}

fn not_read_yet<T>(reading: &mut Reading<T>) {
    if matches!(reading, Reading::Error(_)) {
        *reading = Reading::Error(ReadError::NotReadYet);
    }
}

/// Nothing came: a value reported on this link stays, a reading still waiting is `NoReply`.
fn no_reply<T>(reading: &mut Reading<T>) {
    if matches!(reading, Reading::Error(ReadError::NotReadYet)) {
        *reading = Reading::Error(ReadError::NoReply);
    }
}

fn reading(level: Level, freshness: Freshness) -> Reading<Battery> {
    let invalid = |raw: u8| {
        Reading::Error(ReadError::InvalidValue {
            what: "battery level",
            raw: u32::from(raw),
        })
    };
    match level {
        Level::Percent(percent) => {
            Percent::new(percent).map_or(invalid(percent), |percent| Reading::Value {
                value: Battery {
                    percent,
                    charging: None,
                },
                freshness,
            })
        }
        Level::NotReported => Reading::Error(ReadError::NotReported),
        Level::Invalid(raw) => invalid(raw),
    }
}

/// Resolves at `due`, or never when there is none.
async fn wait_for(due: Option<Instant>) {
    match due {
        Some(due) => sleep_until(due).await,
        None => pending().await,
    }
}

#[cfg(test)]
mod tests;
