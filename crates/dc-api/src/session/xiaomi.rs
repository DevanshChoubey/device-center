// Ported from BudsLink (https://github.com/maniacx/BudsLink), redmiBuds/redmiBudsSocket.js
// (`postConnectInitialization` :57-61, `_handleAuthentication` :236-282, `_getInfo` :284-315,
// `_parseVidPID` :405-429, `_sendInitializationRequests` :323-364), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Expressions also found in Gadgetbridge (AGPL-3.0); see NOTICE.
// The order of the handshake is derived-doc: thetriu/OpenXia docs/auth-validation-results.md:57-117
// (the official app and a Redmi Buds 6 Play), read 2026-12-05.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Xiaomi and Redmi session. `docs/xiaomi-id-audit.md` names the evidence.
//!
//! - **Handshake**: our challenge, their answer (checked), our verdict; then the earbuds challenge
//!   us and give their verdict, which are answered whenever they come. A wrong answer ends the
//!   reading: nothing else is sent on that link.
//! - **Target info** after their verdict (or 5 s after ours, if they send none): the model, the
//!   firmware and the batteries. The earbuds also report their batteries on their own.
//! - **Settings** the model has are read in one request after the model is known, and on refresh.
//! - There is no silence check (rule H6): nothing shows that idle earbuds of every model answer.
//! - Nothing is sent in reply to the earbuds' reports: neither second source does, and the link
//!   stays up.

use std::convert::Infallible;
use std::future::pending;

use dc_core::{
    Battery, Clock, Freshness, LinkState, PartReading, Percent, ReadError, Reading, WriteState,
};
use dc_protocol::xiaomi::auth::challenge_response;
use dc_protocol::xiaomi::frame::Decoder;
use dc_protocol::xiaomi::messages::{
    Cell, Config, ConfigValue, GestureKind, Message, Request, TargetInfo, decode, firmware_text,
};
use dc_protocol::xiaomi::models::{XiaomiModel, model_for};
use dc_transport::Link;
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, sleep_until};
use tracing::{Instrument as _, debug, info, info_span};

mod write;

use self::write::Write;
use super::SessionCommand;
use super::reading::{observe, update};
use super::sony_v1::SessionEnd;
use crate::xiaomi::{
    EqPreset, Gesture, GestureAction, NoiseControl, XiaomiReadings, batteries, fill_sony_fields,
    parts, xiaomi_unreadable,
};
use crate::{ApiError, DeviceSnapshot, REPLY_WAIT};

/// Drives one pair of earbuds over `link` until the link closes or [`SessionCommand::Close`]
/// arrives (or every command sender is dropped). `challenge` is fixed only in replays; otherwise a
/// fresh one is drawn. On return every value is stale.
pub(crate) async fn run_xiaomi(
    link: Link,
    clock: Clock,
    challenge: Option<[u8; 16]>,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
) -> SessionEnd {
    let span = info_span!("session", device = %state.borrow().id.short());
    let session = Session {
        rx: link.rx,
        tx: link.tx,
        decoder: Decoder::new(),
        clock,
        state,
        commands,
        challenge,
        seq: 0,
        phase: Phase::Challenged([0; 16]),
        phase_due: None,
        info: None,
        read: None,
        model: None,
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

/// Where the handshake is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Our challenge is out.
    Challenged([u8; 16]),
    /// Our verdict is out.
    Verdict,
    /// Waiting for the earbuds' own challenge and verdict.
    TheirTurn,
    /// Done.
    Done,
    /// The earbuds failed it or did not answer: nothing more is sent.
    Failed,
}

/// A question in flight.
#[derive(Debug, Clone)]
struct Asked<T> {
    seq: u8,
    what: T,
    due: Instant,
}

struct Session {
    rx: mpsc::Receiver<Vec<u8>>,
    tx: mpsc::Sender<Vec<u8>>,
    decoder: Decoder,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
    challenge: Option<[u8; 16]>,
    /// The number of our next request.
    seq: u8,
    phase: Phase,
    /// When the wait of the current handshake step ends.
    phase_due: Option<Instant>,
    /// The target info request in flight.
    info: Option<Asked<()>>,
    /// The settings read in flight.
    read: Option<Asked<Vec<Config>>>,
    /// The model this link's earbuds named; `None` until they did, or when it is in no table.
    model: Option<&'static XiaomiModel>,
    /// The write in flight.
    write: Option<Write>,
    /// The earbuds sent their target info.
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
        let challenge = match self.challenge {
            Some(fixed) => fixed,
            None => fresh_challenge(),
        };
        self.step(Phase::Challenged(challenge));
        self.send(Request::Challenge(challenge)).await?;
        loop {
            let due = [
                self.phase_due,
                self.info.as_ref().map(|a| a.due),
                self.read.as_ref().map(|a| a.due),
                self.write.as_ref().map(Write::next),
            ];
            tokio::select! {
                chunk = self.rx.recv() => self.receive(&chunk.ok_or(Stop::LinkLost)?).await?,
                command = self.commands.recv() => match command {
                    Some(SessionCommand::Set(setting, reply)) => self.set(setting, reply).await?,
                    Some(SessionCommand::Refresh) => self.refresh().await?,
                    Some(SessionCommand::Close) | None => return Err(Stop::Closed),
                },
                () = wait_for(due.into_iter().flatten().min()) => self.timer().await?,
            }
        }
    }

    /// Link up: values of an earlier link are stale, and what failed then is not read yet.
    fn start(&mut self) {
        let now = self.clock.now();
        self.state.send_modify(|s| {
            s.link = LinkState::Connected { since: now };
            s.make_stale(now);
            if s.xiaomi.is_none() {
                xiaomi_unreadable(s, &ReadError::NotReadYet);
            }
            for part in &mut s.battery {
                not_read_yet(&mut part.reading);
            }
            not_read_yet(&mut s.firmware);
            if let Some(x) = s.xiaomi.as_mut() {
                not_read_yet(&mut x.noise_control);
                not_read_yet(&mut x.eq_preset);
                not_read_yet(&mut x.low_latency);
                not_read_yet(&mut x.gestures);
            }
        });
    }

    fn step(&mut self, phase: Phase) {
        self.phase = phase;
        self.phase_due = match phase {
            Phase::Challenged(_) | Phase::Verdict | Phase::TheirTurn => {
                Instant::now().checked_add(REPLY_WAIT)
            }
            Phase::Done | Phase::Failed => None,
        };
    }

    fn next_seq(&mut self) -> u8 {
        let seq = self.seq;
        self.seq = self.seq.wrapping_add(1);
        seq
    }

    /// Sends a request numbered with the next number; returns the number. An answer carries the
    /// earbuds' number and takes none of ours, as the official app does (the `OpenXia` capture: our
    /// target info request is number 2 after our challenge 0, our verdict 1 and two answers).
    async fn send(&mut self, request: Request) -> Result<u8, Stop> {
        let seq = match request {
            Request::Answer { seq, .. } | Request::VerdictAck { seq } => seq,
            Request::Challenge(_)
            | Request::Verdict
            | Request::TargetInfo
            | Request::Get(_)
            | Request::Set(_) => self.next_seq(),
        };
        match request.encode(seq) {
            Ok(bytes) => self.tx.send(bytes).await.map_err(|_| Stop::LinkLost)?,
            Err(error) => debug!(%error, "request not sent"),
        }
        Ok(seq)
    }

    async fn refresh(&mut self) -> Result<(), Stop> {
        if self.phase != Phase::Done || self.info.is_some() || self.read.is_some() {
            return Ok(());
        }
        self.ask_info().await
    }

    async fn ask_info(&mut self) -> Result<(), Stop> {
        let seq = self.send(Request::TargetInfo).await?;
        self.info = Instant::now()
            .checked_add(REPLY_WAIT)
            .map(|due| Asked { seq, what: (), due });
        Ok(())
    }

    /// Reads every setting the model has, unless a write is reading one.
    async fn ask_settings(&mut self) -> Result<(), Stop> {
        let Some(model) = self.model else {
            return Ok(());
        };
        if self.write.is_some() {
            return Ok(());
        }
        let caps = model.caps;
        let configs: Vec<Config> = [
            (caps.gestures, Config::Gestures),
            (!caps.eq_presets.is_empty(), Config::EqPreset),
            (caps.noise_control, Config::NoiseControl),
            (caps.low_latency, Config::LowLatency),
        ]
        .into_iter()
        .filter_map(|(has, config)| has.then_some(config))
        .collect();
        if configs.is_empty() {
            return Ok(());
        }
        let seq = self.send(Request::Get(configs.clone())).await?;
        self.read = Instant::now().checked_add(REPLY_WAIT).map(|due| Asked {
            seq,
            what: configs,
            due,
        });
        Ok(())
    }

    /// A wait ran out.
    async fn timer(&mut self) -> Result<(), Stop> {
        let now = Instant::now();
        if self.phase_due.is_some_and(|due| due <= now) {
            self.handshake_timer().await?;
        }
        if self.info.as_ref().is_some_and(|a| a.due <= now) {
            self.info = None;
            debug!("no target info");
            self.state.send_modify(|s| {
                for part in &mut s.battery {
                    no_reply(&mut part.reading);
                }
                no_reply(&mut s.firmware);
            });
        }
        if let Some(read) = self.read.take_if(|a| a.due <= now) {
            debug!("no settings reply");
            for config in read.what {
                self.unanswered(config);
            }
        }
        self.write_timer(now).await
    }

    /// A handshake step had no answer in time.
    async fn handshake_timer(&mut self) -> Result<(), Stop> {
        match self.phase {
            Phase::Challenged(_) | Phase::Verdict => {
                debug!(phase = ?self.phase, "no answer in the handshake");
                self.fail(&ReadError::NoReply);
            }
            // Some earbuds may not challenge us; ask anyway.
            Phase::TheirTurn => {
                self.step(Phase::Done);
                self.ask_info().await?;
            }
            Phase::Done | Phase::Failed => self.phase_due = None,
        }
        Ok(())
    }

    async fn receive(&mut self, bytes: &[u8]) -> Result<(), Stop> {
        for frame in self.decoder.push(bytes) {
            let frame = match frame {
                Ok(frame) => frame,
                Err(error) => {
                    debug!(%error, "frame dropped");
                    continue;
                }
            };
            let message = decode(&frame);
            if self.phase == Phase::Failed {
                debug!(opcode = frame.opcode, "ignored after a failed handshake");
                continue;
            }
            self.handle(message, frame.opcode).await?;
        }
        Ok(())
    }

    async fn handle(&mut self, message: Message, opcode: u8) -> Result<(), Stop> {
        match message {
            Message::ChallengeAnswer { status, response } => {
                self.challenge_answer(status, response).await?;
            }
            Message::VerdictAcked { status } => self.verdict_acked(status),
            Message::Challenge { seq, challenge } => {
                let response = challenge_response(&challenge);
                self.send(Request::Answer { seq, response }).await?;
            }
            Message::Verdict { seq, result } => self.their_verdict(seq, result).await?,
            Message::TargetInfo { seq, status, info } => {
                if self.info.as_ref().is_some_and(|a| a.seq == seq) {
                    self.info = None;
                    self.target_info(status, &info);
                    self.ask_settings().await?;
                }
            }
            Message::Battery(cells) => {
                let freshness = self.live();
                self.battery(&cells, freshness);
            }
            Message::Config {
                seq,
                status,
                values,
            } => {
                if self.read.as_ref().is_some_and(|a| a.seq == seq) {
                    self.settings_reply(status, &values);
                } else {
                    self.config_during_write(seq, status, &values);
                }
            }
            Message::Pushed(values) => {
                let freshness = self.live();
                for value in &values {
                    if !self.pushed_during_write(value) {
                        self.apply(value, freshness);
                    }
                }
            }
            Message::SetAck { seq, status } => self.set_ack(seq, status).await?,
            Message::Malformed { opcode } => debug!(opcode, "malformed message"),
            // Never the payload.
            Message::Other => debug!(opcode, "ignored"),
        }
        Ok(())
    }

    /// The earbuds answered our challenge.
    async fn challenge_answer(
        &mut self,
        status: u8,
        response: Option<[u8; 16]>,
    ) -> Result<(), Stop> {
        let Phase::Challenged(ours) = self.phase else {
            return Ok(());
        };
        if status == 0 && response == Some(challenge_response(&ours)) {
            self.step(Phase::Verdict);
            self.send(Request::Verdict).await?;
        } else {
            info!(status, "the earbuds answered the challenge wrongly");
            self.fail(&ReadError::InvalidValue {
                what: "answer to the challenge",
                raw: u32::from(status),
            });
        }
        Ok(())
    }

    /// The earbuds took our verdict.
    fn verdict_acked(&mut self, status: u8) {
        if self.phase != Phase::Verdict {
            return;
        }
        if status == 0 {
            self.step(Phase::TheirTurn);
        } else {
            self.fail(&ReadError::InvalidValue {
                what: "answer to the verdict",
                raw: u32::from(status),
            });
        }
    }

    /// The earbuds gave their verdict on our answer: acknowledged whatever it says, as the
    /// official app does; then the target info is asked for.
    async fn their_verdict(&mut self, seq: u8, result: u8) -> Result<(), Stop> {
        if result != 0 {
            info!(result, "the earbuds did not accept our answer");
        }
        self.send(Request::VerdictAck { seq }).await?;
        if self.phase == Phase::TheirTurn {
            self.step(Phase::Done);
            self.ask_info().await?;
        }
        Ok(())
    }

    /// The handshake failed: every reading says why, and nothing more is sent.
    fn fail(&mut self, why: &ReadError) {
        self.step(Phase::Failed);
        self.info = None;
        self.read = None;
        self.state.send_modify(|s| {
            for part in &mut s.battery {
                part.reading = Reading::Error(why.clone());
            }
            s.firmware = Reading::Error(why.clone());
            if let Some(x) = s.xiaomi.as_mut() {
                error_unless_unsupported(&mut x.noise_control, why);
                error_unless_unsupported(&mut x.eq_preset, why);
                error_unless_unsupported(&mut x.low_latency, why);
                error_unless_unsupported(&mut x.gestures, why);
            }
        });
    }

    fn target_info(&mut self, status: u8, info: &TargetInfo) {
        if status != 0 {
            let why = ReadError::InvalidValue {
                what: "target info status",
                raw: u32::from(status),
            };
            self.state.send_modify(|s| {
                for part in &mut s.battery {
                    part.reading = Reading::Error(why.clone());
                }
                s.firmware = Reading::Error(why.clone());
            });
            return;
        }
        self.initialised = true;
        let read_at = Freshness::Snapshot {
            read_at: self.clock.now(),
        };
        match info.ids {
            Some((vid, pid)) => match model_for(vid, pid) {
                Some(model) => self.identify(model),
                None => self.unrecognised(&format!(
                    "these earbuds (vendor {vid:#06x}, product {pid:#06x}) are not in the model table"
                )),
            },
            None => self.unrecognised("these earbuds did not say which model they are"),
        }
        self.state.send_modify(|s| {
            s.firmware = match info.firmware {
                Some(fw) => Reading::Value {
                    value: firmware_text(fw),
                    freshness: read_at,
                },
                None => Reading::Error(ReadError::NotReported),
            };
        });
        match &info.battery {
            Some(cells) => self.battery(cells, read_at),
            None => self.state.send_modify(|s| {
                s.battery = batteries(s.parts, &ReadError::NotReported);
            }),
        }
    }

    /// The earbuds named `model`: the snapshot takes its name and parts.
    fn identify(&mut self, model: &'static XiaomiModel) {
        let known = self.model.is_some_and(|m| std::ptr::eq(m, model));
        self.model = Some(model);
        if known {
            return;
        }
        self.state.send_modify(|s| {
            if crate::xiaomi::model_of(s).is_some_and(|m| std::ptr::eq(m, model)) {
                return;
            }
            s.model = Some(model.name);
            fill_sony_fields(s);
            s.parts = parts(Some(model));
            s.battery = batteries(s.parts, &ReadError::NotReadYet);
            s.xiaomi = Some(XiaomiReadings::for_model(
                Some(model),
                &ReadError::NotReadYet,
            ));
        });
    }

    /// The earbuds are in no table: their battery is read and nothing else.
    fn unrecognised(&mut self, reason: &str) {
        self.model = None;
        self.state.send_modify(|s| {
            s.model = Some(crate::xiaomi::FAMILY_LABEL);
            s.parts = parts(None);
            s.xiaomi = Some(XiaomiReadings::unrecognised(reason));
        });
    }

    fn live(&self) -> Freshness {
        Freshness::Live {
            received_at: self.clock.now(),
        }
    }

    fn battery(&self, cells: &[u8], freshness: Freshness) {
        self.state.send_modify(|s| {
            let battery = s.parts.iter().enumerate().map(|(i, part)| PartReading {
                part: *part,
                reading: match cells.get(i) {
                    Some(raw) => level(Cell::of(*raw), freshness),
                    None => Reading::Error(ReadError::NotReported),
                },
            });
            s.battery = battery.collect();
        });
    }

    fn settings_reply(&mut self, status: u8, values: &[ConfigValue]) {
        let Some(read) = self.read.take() else {
            return;
        };
        if status != 0 {
            let why = ReadError::InvalidValue {
                what: "settings read status",
                raw: u32::from(status),
            };
            self.readings(|x| {
                for config in &read.what {
                    set_error(x, *config, &why);
                }
            });
            return;
        }
        let read_at = Freshness::Snapshot {
            read_at: self.clock.now(),
        };
        for config in read.what {
            match values.iter().find(|v| v.id == config.id()) {
                Some(value) => self.apply(value, read_at),
                None => self.unanswered(config),
            }
        }
    }

    /// A setting asked for and not answered.
    fn unanswered(&self, config: Config) {
        self.readings(|x| match config {
            Config::Gestures => no_reply(&mut x.gestures),
            Config::EqPreset => no_reply(&mut x.eq_preset),
            Config::NoiseControl => no_reply(&mut x.noise_control),
            Config::LowLatency => no_reply(&mut x.low_latency),
        });
    }

    /// What the earbuds said about a setting the model reads; anything else is ignored.
    fn apply(&self, value: &ConfigValue, freshness: Freshness) {
        let Some(config) = Config::from_id(value.id) else {
            return;
        };
        if !self.reads(config) {
            return;
        }
        self.readings(|x| match parse(config, &value.value) {
            Ok(Parsed::EqPreset(p)) => observe(&mut x.eq_preset, p, freshness),
            Ok(Parsed::LowLatency(on)) => observe(&mut x.low_latency, on, freshness),
            Ok(Parsed::Gestures(g)) => observe(&mut x.gestures, g, freshness),
            Ok(Parsed::NoiseControl(mode)) => {
                x.noise_control = Reading::Value {
                    value: mode,
                    freshness,
                };
            }
            Err(why) => set_error(x, config, &why),
        });
    }

    /// Whether this link's model reads `config`.
    fn reads(&self, config: Config) -> bool {
        self.model.is_some_and(|m| match config {
            Config::Gestures => m.caps.gestures,
            Config::EqPreset => !m.caps.eq_presets.is_empty(),
            Config::NoiseControl => m.caps.noise_control,
            Config::LowLatency => m.caps.low_latency,
        })
    }

    /// Changes the readings.
    fn readings(&self, change: impl FnOnce(&mut XiaomiReadings)) {
        self.state.send_modify(|s| {
            if let Some(x) = s.xiaomi.as_mut() {
                change(x);
            }
        });
    }

    /// The session ends: every value turns stale and no write is left waiting.
    fn finish(&mut self, stop: Stop) {
        let now = self.clock.now();
        self.state.send_modify(|s| {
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

/// A setting's value, named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Parsed {
    EqPreset(EqPreset),
    LowLatency(bool),
    NoiseControl(NoiseControl),
    Gestures(Vec<Gesture>),
}

/// The meaning of a setting's value.
pub(super) fn parse(config: Config, value: &[u8]) -> Result<Parsed, ReadError> {
    let invalid = |what, raw: Option<&u8>| ReadError::InvalidValue {
        what,
        raw: u32::from(raw.copied().unwrap_or(0)),
    };
    match (config, value) {
        (Config::EqPreset, [p]) => Ok(Parsed::EqPreset(EqPreset::of(*p))),
        (Config::EqPreset, other) => Err(invalid("equalizer preset", other.first())),
        (Config::LowLatency, [on @ (0 | 1)]) => Ok(Parsed::LowLatency(*on == 1)),
        (Config::LowLatency, other) => Err(invalid("low latency setting", other.first())),
        (Config::NoiseControl, [mode, ..]) => Ok(Parsed::NoiseControl(NoiseControl::of(*mode))),
        (Config::NoiseControl, []) => Err(invalid("noise control mode", None)),
        (Config::Gestures, groups) if groups.len() % 3 == 0 => {
            let gestures = groups
                .as_chunks::<3>()
                .0
                .iter()
                .filter_map(|[kind, left, right]| {
                    // A slot of no known kind is skipped, as the vendor app does.
                    let kind = GestureKind::from_wire(*kind)?;
                    Some(Gesture {
                        kind,
                        left: GestureAction::of(kind, *left),
                        right: GestureAction::of(kind, *right),
                    })
                });
            Ok(Parsed::Gestures(gestures.collect()))
        }
        (Config::Gestures, other) => Err(ReadError::InvalidValue {
            what: "gesture list length",
            raw: u32::try_from(other.len()).unwrap_or(u32::MAX),
        }),
    }
}

fn set_error(x: &mut XiaomiReadings, config: Config, why: &ReadError) {
    match config {
        Config::Gestures => x.gestures = Reading::Error(why.clone()),
        Config::EqPreset => x.eq_preset = Reading::Error(why.clone()),
        Config::NoiseControl => x.noise_control = Reading::Error(why.clone()),
        Config::LowLatency => x.low_latency = Reading::Error(why.clone()),
    }
}

/// A fresh challenge. Without randomness the handshake would be the same on every link; if the
/// system has none, the time stands in (the challenge proves nothing secret either way).
fn fresh_challenge() -> [u8; 16] {
    let mut challenge = [0u8; 16];
    if getrandom::fill(&mut challenge).is_err() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        challenge = nanos.to_le_bytes();
    }
    challenge
}

fn not_read_yet<T>(reading: &mut Reading<T>) {
    if matches!(reading, Reading::Error(_)) {
        *reading = Reading::Error(ReadError::NotReadYet);
    }
}

/// A reading still waiting on this link has no reply; a value read on it stays.
fn no_reply<T>(reading: &mut Reading<T>) {
    update(reading, |old| match old {
        Reading::Error(_)
        | Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        } => Reading::Error(ReadError::NoReply),
        other @ (Reading::Value {
            freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
            ..
        }
        | Reading::Unsupported { .. }) => other,
    });
}

fn error_unless_unsupported<T>(reading: &mut Reading<T>, why: &ReadError) {
    update(reading, |old| match old {
        unsupported @ Reading::Unsupported { .. } => unsupported,
        Reading::Value { .. } | Reading::Error(_) => Reading::Error(why.clone()),
    });
}

fn level(cell: Cell, freshness: Freshness) -> Reading<Battery> {
    match cell {
        Cell::Level { percent, charging } => match Percent::new(percent) {
            Some(percent) => Reading::Value {
                value: Battery {
                    percent,
                    charging: Some(charging),
                },
                freshness,
            },
            None => Reading::Error(ReadError::InvalidValue {
                what: "battery level",
                raw: u32::from(percent),
            }),
        },
        Cell::NotReported => Reading::Error(ReadError::NotReported),
        Cell::Invalid(raw) => Reading::Error(ReadError::InvalidValue {
            what: "battery level",
            raw: u32::from(raw),
        }),
    }
}

/// Resolves at `due`, or never when there is none.
async fn wait_for(due: Option<Instant>) {
    match due {
        Some(due) => sleep_until(due).await,
        None => pending().await,
    }
}

/// The write state of a reading, if it holds a value read on this link.
pub(super) fn current<T: Clone>(reading: &Reading<WriteState<T>>) -> Option<WriteState<T>> {
    match reading {
        Reading::Value {
            value,
            freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
        } => Some(value.clone()),
        Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        }
        | Reading::Unsupported { .. }
        | Reading::Error(_) => None,
    }
}

#[cfg(test)]
mod tests;
