// The order at connect (handshake, then the request for reports a quarter second later) is a fact
// from BudsLink (https://github.com/maniacx/BudsLink), airpods/airpodsSocket.js
// (postConnectInitialization, :54-73), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. The code is
// ours; see `docs/airpods-id-audit.md` for the evidence.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The AirPods and Beats session. `docs/airpods-id-audit.md` names the evidence.
//!
//! - The model is known from the modalias before the link opens.
//! - After connecting, the handshake goes out, then, once the device answered it and 250 ms have
//!   passed, the request for every report. A device that has only just connected can take over a
//!   second to answer, and drops what it is sent before that. With no answer for 3 s the request
//!   goes out anyway, once, and again if the answer comes after all: not every model was seen
//!   answering. The device asks nothing: every value is a report, so every value is `Live`. A
//!   value with no report within 5 s of the last request is `NoReply`: 8 s after the handshake
//!   when nothing comes.
//! - Only noise control is changed. The device answers a change with a report of the mode it
//!   took (librepods and `MagicPodsCore`), so that report is what confirms it. Another mode keeps
//!   the change waiting, until 5 s pass: then it is not confirmed, and the reported mode is shown
//!   as confirmed, unless it is the mode the change replaces: AirPods 4 with ANC report that after
//!   a change they made. A change to the mode the device last reported on this link is confirmed
//!   without sending anything.
//! - Ear detection is reported when an earbud moves. No source shows a report right after the
//!   request, so none is owed: without one the reading stays `NotReadYet`.
//! - There is no silence check (rule H6): an idle device sends nothing.

use std::convert::Infallible;
use std::future::pending;
use std::time::Duration;

use dc_core::Part;
use dc_core::{Battery, Clock, Freshness, LinkState, Percent, ReadError, Reading, WriteState};
use dc_protocol::airpods::messages::{
    Cell, Charging, Component, Level, Message, NoiseMode, Placement, Raw, Request, decode,
};
use dc_protocol::airpods::models::AirpodsModel;
use dc_transport::Link;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::{Instant, sleep_until};
use tracing::{Instrument as _, debug, info, info_span};

use super::SessionCommand;
use super::reading::{asked_again, first_read_over, observe, time_out, update};
use super::sony_v1::SessionEnd;
use crate::airpods::{
    AirpodsReadings, AirpodsSetting, airpods_unreadable, batteries, settable_modes,
};
use crate::{ApiError, DeviceSnapshot, REPLY_WAIT, Setting, WriteOutcome};

/// How long after the handshake the request for reports goes out at the earliest.
const AFTER_HANDSHAKE: Duration = Duration::from_millis(250);
/// How long the handshake may go unanswered before the request for reports goes out anyway: real
/// devices took up to 2 s (`docs/airpods-id-audit.md`).
const UNANSWERED: Duration = Duration::from_secs(3);
/// What an invalid noise control mode is called.
const NOISE: &str = "noise control mode";
/// What an invalid ear detection byte is called.
const EAR_DETECTION: &str = "ear detection";

/// Drives one AirPods or Beats device of `model` over `link` until the link closes or
/// [`SessionCommand::Close`] arrives (or every command sender is dropped). On return every value
/// is stale.
pub(crate) async fn run_airpods(
    link: Link,
    clock: Clock,
    model: &'static AirpodsModel,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
) -> SessionEnd {
    let span = info_span!("session", device = %state.borrow().id.short());
    let session = Session {
        rx: link.rx,
        tx: link.tx,
        clock,
        model,
        state,
        commands,
        stage: Stage::Handshake,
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

/// Where the start of the link is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// The handshake is to be sent.
    Handshake,
    /// The handshake is not answered yet.
    Unanswered {
        /// Once it is answered, the request for reports goes out no earlier than this.
        ask: Instant,
        /// Without an answer, the request goes out anyway at this time.
        anyway: Instant,
    },
    /// The reports were asked for though the handshake is not answered.
    AskedAnyway {
        /// What has not come by this time had no reply; `None` once that is said.
        due: Option<Instant>,
    },
    /// The request for reports goes out at this time.
    AskAt(Instant),
    /// The reports were asked for; what has not come by this time had no reply.
    WaitUntil(Instant),
    /// Everything is under way.
    Running,
}

/// The change in flight.
#[derive(Debug)]
struct Write {
    /// The mode asked for.
    mode: NoiseMode,
    /// When it is given up.
    due: Instant,
    /// The mode the device was in before.
    before: NoiseMode,
    /// The device last reported a third mode since it was sent.
    reported: bool,
    reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
}

struct Session {
    rx: mpsc::Receiver<Vec<u8>>,
    tx: mpsc::Sender<Vec<u8>>,
    clock: Clock,
    model: &'static AirpodsModel,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
    stage: Stage,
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
        loop {
            self.step().await?;
            if matches!(
                self.stage,
                Stage::AskedAnyway { due: None } | Stage::Running
            ) {
                first_read_over(&self.state);
            }
            let due = [
                match self.stage {
                    Stage::AskAt(at) | Stage::WaitUntil(at) => Some(at),
                    Stage::Unanswered { anyway, .. } => Some(anyway),
                    Stage::AskedAnyway { due } => due,
                    Stage::Handshake | Stage::Running => None,
                },
                self.write.as_ref().map(|w| w.due),
            ];
            tokio::select! {
                packet = self.rx.recv() => self.receive(&packet.ok_or(Stop::LinkLost)?),
                command = self.commands.recv() => match command {
                    Some(SessionCommand::Set(setting, reply)) => self.set(setting, reply).await?,
                    // Every value is a report: there is nothing to ask again.
                    Some(SessionCommand::Refresh) => {}
                    Some(SessionCommand::Close) | None => return Err(Stop::Closed),
                },
                () = wait_for(due.into_iter().flatten().min()) => self.timer(),
            }
        }
    }

    /// Link up: values of an earlier link are stale, and what failed then is not read yet.
    fn start(&mut self) {
        let now = self.clock.now();
        let model = self.model;
        self.state.send_modify(|s| {
            s.link = LinkState::Connected { since: now };
            s.awaiting_first_read = true;
            s.make_stale(now);
            if s.airpods.is_none() {
                airpods_unreadable(s, model, &ReadError::NotReadYet);
            }
            for part in &mut s.battery {
                not_read_yet(&mut part.reading);
            }
            if let Some(a) = s.airpods.as_mut() {
                not_read_yet(&mut a.noise_control);
                not_read_yet(&mut a.ear_detection);
            }
        });
    }

    /// Sends the next packet of the start, when its time has come.
    async fn step(&mut self) -> Result<(), Stop> {
        let now = Instant::now();
        match self.stage {
            Stage::Handshake => {
                self.send(Request::Handshake).await?;
                self.stage = Stage::Unanswered {
                    ask: now.checked_add(AFTER_HANDSHAKE).unwrap_or(now),
                    anyway: now.checked_add(UNANSWERED).unwrap_or(now),
                };
            }
            Stage::Unanswered { anyway, .. } if anyway <= now => {
                debug!("handshake not answered; asking for reports anyway");
                self.send(Request::Notifications).await?;
                self.stage = Stage::AskedAnyway {
                    due: Some(now.checked_add(REPLY_WAIT).unwrap_or(now)),
                };
            }
            Stage::AskAt(at) if at <= now => {
                self.send(Request::Notifications).await?;
                self.stage = Stage::WaitUntil(now.checked_add(REPLY_WAIT).unwrap_or(now));
            }
            Stage::Unanswered { .. }
            | Stage::AskedAnyway { .. }
            | Stage::AskAt(_)
            | Stage::WaitUntil(_)
            | Stage::Running => {}
        }
        Ok(())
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
        let silent = match self.stage {
            Stage::WaitUntil(at) if at <= now => Some(Stage::Running),
            // An answer that comes later is still followed by the request.
            Stage::AskedAnyway { due: Some(at) } if at <= now => {
                Some(Stage::AskedAnyway { due: None })
            }
            Stage::Handshake
            | Stage::Unanswered { .. }
            | Stage::AskedAnyway { .. }
            | Stage::AskAt(_)
            | Stage::WaitUntil(_)
            | Stage::Running => None,
        };
        if let Some(next) = silent {
            self.stage = next;
            self.state.send_modify(|s| {
                for part in &mut s.battery {
                    no_reply(&mut part.reading);
                }
                if let Some(a) = s.airpods.as_mut() {
                    no_reply(&mut a.noise_control);
                }
            });
        }
        if self.write.as_ref().is_some_and(|w| w.due <= now) {
            self.not_confirmed();
        }
    }

    fn receive(&mut self, packet: &[u8]) {
        let message = decode(packet);
        // Only the opcode is logged: some packets carry the name and serial numbers.
        debug!(opcode = packet.get(4).copied(), "packet");
        let freshness = Freshness::Live {
            received_at: self.clock.now(),
        };
        match message {
            Message::HandshakeAck => match self.stage {
                Stage::Unanswered { ask, .. } => self.stage = Stage::AskAt(ask),
                // What was asked before the answer may have been dropped.
                Stage::AskedAnyway { .. } => {
                    self.stage = Stage::AskAt(Instant::now());
                    self.state.send_modify(|s| {
                        s.awaiting_first_read = true;
                        for part in &mut s.battery {
                            asked_again(&mut part.reading);
                        }
                        if let Some(a) = s.airpods.as_mut() {
                            asked_again(&mut a.noise_control);
                        }
                    });
                }
                Stage::Handshake | Stage::AskAt(_) | Stage::WaitUntil(_) | Stage::Running => {}
            },
            Message::Other => {}
            Message::Battery(cells) => {
                self.initialised = true;
                self.battery(cells, freshness);
            }
            Message::NoiseControl(mode) => {
                self.initialised = true;
                if self.model.noise_control.is_some() {
                    self.noise_control(mode, freshness);
                }
            }
            Message::EarDetection(placements) => {
                self.initialised = true;
                if self.model.ear_detection {
                    self.readings(|a| a.ear_detection = worn(placements, freshness));
                }
            }
            // Reported once, when reports are asked for, and never on a change (librepods
            // `docs/AAP Definitions.md` L138), so it is not shown: the reading stays `Unsupported`.
            Message::ConversationalAwareness(_) => self.initialised = true,
        }
    }

    /// A battery report. A part it leaves out keeps its value and time; a cell for a part the
    /// model does not have is ignored.
    fn battery(&self, cells: Result<Vec<Cell>, usize>, freshness: Freshness) {
        let cells = match cells {
            Ok(cells) => cells,
            Err(len) => {
                self.state.send_modify(|s| {
                    s.battery = batteries(
                        s.parts,
                        &ReadError::InvalidValue {
                            what: "battery report length",
                            raw: u32::try_from(len).unwrap_or(u32::MAX),
                        },
                    );
                });
                return;
            }
        };
        self.state.send_modify(|s| {
            for cell in cells {
                let Ok(component) = cell.component else {
                    debug!("battery of an unknown part");
                    continue;
                };
                let part = match component {
                    Component::Single => Part::Single,
                    Component::Left => Part::Left,
                    Component::Right => Part::Right,
                    Component::Case => Part::Case,
                };
                if let Some(slot) = s.battery.iter_mut().find(|b| b.part == part) {
                    slot.reading = reading(cell.level, cell.charging, freshness);
                } else {
                    debug!(?part, "battery of a part the model does not have");
                }
            }
        });
    }

    /// A noise control report: it confirms the change in flight, or keeps it waiting.
    fn noise_control(&mut self, mode: Raw<NoiseMode>, freshness: Freshness) {
        let mode = match mode {
            Ok(mode) => mode,
            // A mode we do not know neither confirms a change nor ends it.
            Err(_) if self.write.is_some() => return,
            Err(raw) => {
                self.readings(|a| {
                    a.noise_control = Reading::Error(ReadError::InvalidValue {
                        what: NOISE,
                        raw: u32::from(raw),
                    });
                });
                return;
            }
        };
        match self.write.as_mut() {
            Some(write) if write.mode == mode => {
                self.readings(|a| observe(&mut a.noise_control, mode, freshness));
                self.conclude(WriteOutcome::Confirmed);
            }
            Some(write) => {
                write.reported = mode != write.before;
                self.readings(|a| keep_pending(&mut a.noise_control, mode, freshness));
            }
            None => self.readings(|a| observe(&mut a.noise_control, mode, freshness)),
        }
    }

    /// Refuses the change, confirms it at once, or sends it and leaves it waiting.
    async fn set(
        &mut self,
        setting: Setting,
        reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
    ) -> Result<(), Stop> {
        // What already arrived cannot be about this change.
        while let Ok(packet) = self.rx.try_recv() {
            self.receive(&packet);
        }
        let (mode, before) = match self.begin(setting) {
            Ok(Begin::Send { mode, before }) => (mode, before),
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
            before,
            reported: false,
            reply,
        });
        self.send(Request::SetNoiseControl(mode)).await
    }

    fn begin(&mut self, setting: Setting) -> Result<Begin, ApiError> {
        let model = self.model;
        let AirpodsSetting::NoiseControl(mode) = own(setting, model.name)?;
        if self.write.is_some() {
            return Err(ApiError::WritePending);
        }
        if model.noise_control.is_none() {
            return Err(ApiError::FeatureNotOnModel {
                feature: "noise control",
                model: model.name,
            });
        }
        if !settable_modes(model).contains(&mode) {
            return Err(ApiError::FeatureNotOnModel {
                feature: match mode {
                    NoiseMode::Off => "noise control off",
                    NoiseMode::Adaptive => "adaptive noise control",
                    NoiseMode::NoiseCancelling | NoiseMode::Transparency => "noise control",
                },
                model: model.name,
            });
        }
        let now = self.clock.now();
        let mut begun = Err(ApiError::StateUnknown {
            feature: "noise control",
        });
        self.readings(|a| begun = start(&mut a.noise_control, mode, now));
        begun
    }

    /// No report of the mode asked for came in time.
    fn not_confirmed(&mut self) {
        let Some(write) = &self.write else {
            return;
        };
        let reported = write.reported;
        self.readings(|a| {
            update(&mut a.noise_control, |old| match old {
                // The device reported that it is in a third mode. A report of the mode before can
                // be old news, so it does not say the change was refused.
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
    fn readings(&self, change: impl FnOnce(&mut AirpodsReadings)) {
        self.state.send_modify(|s| {
            if let Some(a) = s.airpods.as_mut() {
                change(a);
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
    /// Send it; the device was in mode `before`.
    Send { mode: NoiseMode, before: NoiseMode },
    /// The device reported this mode on this link already.
    AlreadySo,
}

/// The setting, if it is ours.
fn own(setting: Setting, model: &'static str) -> Result<AirpodsSetting, ApiError> {
    let feature = match setting {
        Setting::Airpods(setting) => return Ok(setting),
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
        | Setting::Edifier(_)
        | Setting::Vivo(_)
        | Setting::Huawei(_)
        | Setting::Jbl(_)
        | Setting::Jabra(_) => "settings of another brand",
    };
    Err(ApiError::FeatureNotOnModel { feature, model })
}

/// Marks the reading as waiting for `mode`, if the device reported a mode on this link; a mode it
/// reported already needs nothing sent.
fn start(
    reading: &mut Reading<WriteState<NoiseMode>>,
    mode: NoiseMode,
    now: dc_core::Timestamp,
) -> Result<Begin, ApiError> {
    let unknown = ApiError::StateUnknown {
        feature: "noise control",
    };
    match reading {
        Reading::Value {
            value,
            freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
        } => {
            if *value == WriteState::Confirmed(mode) {
                return Ok(Begin::AlreadySo);
            }
            let before = *value.shown();
            match value.clone().request(mode, now) {
                Ok(pending) => {
                    *value = pending;
                    Ok(Begin::Send { mode, before })
                }
                Err(_) => Err(ApiError::WritePending),
            }
        }
        Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        }
        | Reading::Unsupported { .. }
        | Reading::Error(_) => Err(unknown),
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

/// The placements of the two earbuds, the most worn first: the order on the wire is that of a role
/// that moves between them, so it means nothing to a person.
fn worn(placements: [Raw<Placement>; 2], freshness: Freshness) -> Reading<[Placement; 2]> {
    match placements {
        [Ok(a), Ok(b)] => Reading::Value {
            value: if a <= b { [a, b] } else { [b, a] },
            freshness,
        },
        [Err(raw), _] | [_, Err(raw)] => Reading::Error(ReadError::InvalidValue {
            what: EAR_DETECTION,
            raw: u32::from(raw),
        }),
    }
}

fn reading(level: Level, charging: Charging, freshness: Freshness) -> Reading<Battery> {
    let invalid = |raw: u8| {
        Reading::Error(ReadError::InvalidValue {
            what: "battery level",
            raw: u32::from(raw),
        })
    };
    let charging = match charging {
        Charging::Yes => Some(true),
        Charging::No => Some(false),
        Charging::Unknown | Charging::Invalid(_) => None,
    };
    match level {
        Level::Percent(percent) => {
            Percent::new(percent).map_or(invalid(percent), |percent| Reading::Value {
                value: Battery { percent, charging },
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
