// Ported from BudsLink (https://github.com/maniacx/BudsLink), redmiBudsSocket.js (_handleMessage
// :191-234, _handleAuthentication :236-282, _getInfo :284-309, _sendInitializationRequests
// :323-364, _nextSeq :51-55), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Xiaomi and Redmi session: handshake, identification, reads and pushes.
//!
//! Behaviour ported from upstream:
//! - We send our challenge at sequence 0, validate the response, confirm, and answer the
//!   earbuds' own challenge and confirm request at any point. Our sequence number counts the
//!   requests we send, wrapping (`_nextSeq`).
//! - After the earbuds' confirm request the device info is asked for, up to five times, 300 ms
//!   apart (`_getInfo`). Its VID/PID selects the model (`_parseVidPID`).
//! - The init requests follow in upstream's order (`_sendInitializationRequests`), as GETs that
//!   are not waited for one by one; each reply is matched by opcode and config type.
//! - A `0E` report or `F4` notify is answered with an empty response once the init requests have
//!   all been sent (`_allowStatusNotifyConfigRsp`).
//!
//! Our deviations (rule A5 and friends), not upstream:
//! - A handshake response that is not the one our challenge calls for ends the session's reads
//!   with a typed error; nothing more is sent (plan call 3). Upstream logs it and waits.
//! - The model comes from the VID/PID the earbuds report, never from the OS (plan call 5).
//! - The serial number is never asked (privacy); adaptive NC is read with `GET 25` and noise
//!   control on every model that has it (plan call 8).
//! - A value outside what the model's table lists is `Unknown(raw)` or `InvalidValue`, never
//!   dropped (plan call 7).
//! - With no reply in time every reading that was never answered is `Error(NoReply)`; the
//!   session listens on, and a late reply is applied as any other.

use std::collections::{HashMap, VecDeque};
use std::convert::Infallible;
use std::time::Duration;

use dc_core::{Clock, DeviceClass, Freshness, LinkState, ReadError, Reading};
use dc_protocol::xiaomi::frame::{Decoder, Frame};
use dc_protocol::xiaomi::messages::{
    ConfigType, DeviceInfo, Message, Request, decode, firmware_text, is_response,
    undecodable_config,
};
use dc_protocol::xiaomi::models::{Immersive, NoiseMode, XiaomiModel, model_for};
use dc_transport::Link;
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, sleep_until};
use tracing::{Instrument as _, debug, info, info_span};

mod handshake;
mod values;
mod write;

use self::handshake::{Handshake, Step};
use self::values::{
    apply_battery, apply_config, apply_in_ear, apply_noise, apply_undecodable, visit,
};
use self::write::{PendingWrite, Strengths};
use super::SessionCommand;
use super::galaxy::{NoReply, NotBusy, Stale};
use super::sony_v1::SessionEnd;
use crate::xiaomi_snapshot::{XiaomiReadings, xiaomi_unreadable, xiaomi_unrecognised};
use crate::{ApiError, DeviceSnapshot};

/// How long to wait for the handshake and device info before the readings say no reply.
const HANDSHAKE_WAIT: Duration = Duration::from_secs(5);
/// The gap between device info requests (`_getInfo` :284-309).
const INFO_GAP: Duration = Duration::from_millis(300);
/// How many times the device info is asked for.
const INFO_ASKS: u8 = 5;
/// How long after the last init request an unanswered reading is "no reply".
const READ_WAIT: Duration = Duration::from_secs(1);
/// Most passes a drain makes before the write goes out; what is left is handled in the loop.
const DRAIN_PASSES: usize = 8;
/// The `REPORT_STATUS` opcode (`redmiBudsConfig.js:84`).
const OP_REPORT: u8 = 0x0E;
/// The `NOTIFY_CONFIG` opcode (`redmiBudsConfig.js:89`).
const OP_NOTIFY: u8 = 0xF4;
/// Why every reading but the firmware is missing for a model not in the table.
const NOT_IN_TABLE: &str = "this Xiaomi or Redmi model is not in device-center's model table";

/// Drives one pair of Xiaomi or Redmi earbuds over `link` until the link closes or
/// [`SessionCommand::Close`] arrives (or every command sender is dropped).
///
/// `state` must already hold the device's id, name and class; the session publishes every change
/// to the readings and the link state through it. `challenge` is the 16 bytes we send first.
/// On return every value is stale and queued writes are refused with
/// [`ApiError::NotConnected`].
pub(crate) async fn run_xiaomi(
    link: Link,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
    challenge: [u8; 16],
) -> SessionEnd {
    let span = info_span!("session", device = %state.borrow().id.short());
    Session::new(link, clock, state, commands, challenge)
        .run()
        .instrument(span)
        .await
}

/// Why the session ends.
#[derive(Debug, Clone, Copy)]
enum Stop {
    /// The link closed.
    LinkLost,
    /// The owner asked to close, or dropped every command sender.
    Closed,
}

/// What a timer firing means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Due {
    /// No handshake or device info within 5 s.
    Handshake,
    /// Time for the next device info request, or to give up on it.
    Info,
    /// The init requests had their second.
    Reads,
    /// Time for the read-back of the write in flight.
    WriteGet,
    /// The write in flight had its 3 s.
    WriteSettle,
}

/// What a request of ours waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Awaited {
    /// The reply to a GET of this config.
    Config(ConfigType),
    /// The reply to the run info request, which carries the noise control.
    RunInfo,
}

impl Awaited {
    /// The config whose reading the reply feeds.
    fn config(self) -> ConfigType {
        match self {
            Awaited::Config(config) => config,
            Awaited::RunInfo => ConfigType::Anc,
        }
    }
}

/// Why a request was sent, which decides what its reply may do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    /// An init or refresh read: the reply is an ordinary reading, and no write of the same
    /// setting starts until it came.
    Read,
    /// The read-back of the write in flight: its reply decides that write.
    ReadBack,
    /// The read-back of a write that is over (it ended before the reply): the reply is late and
    /// never settles a later write.
    Abandoned,
}

/// A request of ours whose reply has not come. Replies echo our sequence number, so the number
/// is the identity of the request.
#[derive(Debug, Clone, Copy)]
struct Outstanding {
    awaited: Awaited,
    role: Role,
}

/// What a reply is, against the requests we still wait for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Claim {
    /// The reply to the read-back of the write in flight.
    ReadBack,
    /// An ordinary reply, or a frame that answers nothing we sent.
    Plain,
    /// The reply to a request that was given up on: dropped while a write of that setting is in
    /// flight, so it cannot decide that write; otherwise it is as any reply.
    Late,
}

struct Session {
    rx: mpsc::Receiver<Vec<u8>>,
    tx: mpsc::Sender<Vec<u8>>,
    decoder: Decoder,
    /// Frames decoded from received bytes and not handled yet, in arrival order.
    inbox: VecDeque<Frame>,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
    challenge: [u8; 16],
    handshake: Handshake,
    /// Our next sequence number.
    seq: u8,
    /// The model the earbuds reported, once it is in the table.
    model: Option<&'static XiaomiModel>,
    /// The handshake failed: nothing more is sent or read.
    failed: bool,
    /// The device info with a VID/PID arrived on this link.
    identified: bool,
    /// The init requests went out on this link; status pushes are acknowledged from now on.
    init_sent: bool,
    /// Device info requests sent so far.
    info_asks: u8,
    info_due: Option<Instant>,
    handshake_due: Option<Instant>,
    reads_due: Option<Instant>,
    /// The write in flight, if any.
    write: Option<PendingWrite>,
    /// The strengths the earbuds last confirmed per mode.
    strengths: Strengths,
    /// The GET and run info requests not answered yet, by our sequence number.
    requests: HashMap<u8, Outstanding>,
}

impl Session {
    fn new(
        link: Link,
        clock: Clock,
        state: watch::Sender<DeviceSnapshot>,
        commands: mpsc::Receiver<SessionCommand>,
        challenge: [u8; 16],
    ) -> Self {
        Self {
            rx: link.rx,
            tx: link.tx,
            decoder: Decoder::new(),
            inbox: VecDeque::new(),
            clock,
            state,
            commands,
            challenge,
            handshake: Handshake::new(&challenge),
            seq: 0,
            model: None,
            failed: false,
            identified: false,
            init_sent: false,
            info_asks: 0,
            info_due: None,
            handshake_due: None,
            reads_due: None,
            write: None,
            strengths: Strengths::default(),
            requests: HashMap::new(),
        }
    }

    async fn run(mut self) -> SessionEnd {
        info!("session started");
        self.start();
        let Err(stop) = self.serve().await;
        self.finish(stop);
        info!(?stop, "session ended");
        SessionEnd {
            initialised: self.identified,
        }
    }

    /// Link up. Whatever the caller seeded is not current until the device reports it on this
    /// link (rule A2), and a reading that said the device is not connected or that another app
    /// holds the channel is no longer true: it is "not read yet".
    fn start(&mut self) {
        let now = self.clock.now();
        self.state.send_modify(|s| {
            s.link = LinkState::Connected { since: now };
            if s.xiaomi.is_none() {
                xiaomi_unreadable(s, None, &ReadError::NotReadYet);
            } else {
                visit(s, &mut Stale(now));
                visit(s, &mut NotBusy);
                // "Not reported" was said about an earlier link's device info.
                if s.firmware == Reading::Error(ReadError::NotReported) {
                    s.firmware = Reading::Error(ReadError::NotReadYet);
                }
            }
        });
    }

    async fn serve(&mut self) -> Result<Infallible, Stop> {
        self.handshake_due = Some(after(HANDSHAKE_WAIT));
        let challenge = self.challenge;
        self.send(&Request::AuthChallenge(challenge)).await?;
        loop {
            if let Some(frame) = self.inbox.pop_front() {
                self.handle_frame(frame).await?;
                continue;
            }
            // A deadline that has passed is dealt with before anything else is taken, so a flood
            // of commands or frames cannot hold a write's window open.
            self.fire_expired().await?;
            let due = self.next_due();
            // Commands first: a write drains what is waiting before it is built, so which of
            // the two is taken first cannot change its outcome, and the order is fixed.
            tokio::select! {
                biased;
                command = self.commands.recv() => match command {
                    // The select may have woken for the command and a deadline at once: the
                    // write the deadline belongs to is over before the command is looked at.
                    Some(command) => {
                        self.fire_expired().await?;
                        self.command(command).await?;
                    }
                    None => return Err(Stop::Closed),
                },
                chunk = self.rx.recv() => self.receive(chunk)?,
                () = wait_for(due.map(|(at, _)| at)) => {
                    if let Some((_, which)) = due {
                        self.fire(which).await?;
                    }
                }
            }
        }
    }

    /// Fires every timer whose deadline has passed, earliest first.
    async fn fire_expired(&mut self) -> Result<(), Stop> {
        while let Some((at, which)) = self.next_due() {
            if at > Instant::now() {
                break;
            }
            self.fire(which).await?;
        }
        Ok(())
    }

    /// The earliest timer that is set.
    fn next_due(&self) -> Option<(Instant, Due)> {
        [
            (self.handshake_due, Due::Handshake),
            (self.info_due, Due::Info),
            (self.reads_due, Due::Reads),
            (self.write.as_ref().and_then(|w| w.get_due), Due::WriteGet),
            (
                self.write.as_ref().and_then(|w| w.settle_due),
                Due::WriteSettle,
            ),
        ]
        .into_iter()
        .filter_map(|(at, which)| at.map(|at| (at, which)))
        .min_by_key(|(at, _)| *at)
    }

    async fn fire(&mut self, which: Due) -> Result<(), Stop> {
        match which {
            Due::Handshake => {
                self.handshake_due = None;
                if !self.identified && self.info_asks == 0 && !self.failed {
                    debug!("no handshake within 5 s");
                    self.state.send_modify(|s| visit(s, &mut NoReply));
                }
            }
            Due::Info if self.identified => self.info_due = None,
            Due::Info if self.info_asks >= INFO_ASKS => {
                debug!("no device info after {INFO_ASKS} requests");
                self.info_due = None;
                self.state.send_modify(|s| visit(s, &mut NoReply));
            }
            Due::Info => self.ask_info().await?,
            Due::Reads => {
                self.reads_due = None;
                self.state.send_modify(|s| visit(s, &mut NoReply));
            }
            Due::WriteGet => self.read_back().await?,
            Due::WriteSettle => {
                // What the earbuds already sent counts: a reply received at the deadline is
                // not late.
                self.drain().await?;
                self.conclude(false);
            }
        }
        Ok(())
    }

    async fn ask_info(&mut self) -> Result<(), Stop> {
        self.handshake_due = None;
        self.info_asks = self.info_asks.saturating_add(1);
        self.info_due = Some(after(INFO_GAP));
        self.send(&Request::DeviceInfo).await
    }

    async fn command(&mut self, command: SessionCommand) -> Result<(), Stop> {
        match command {
            SessionCommand::Set(setting, reply) => self.set(setting, reply).await,
            SessionCommand::Refresh => self.refresh().await,
            SessionCommand::Close => Err(Stop::Closed),
        }
    }

    /// Reads the device again: the device info and the init requests. Nothing before the
    /// earbuds were identified.
    async fn refresh(&mut self) -> Result<(), Stop> {
        let Some(model) = self.model else {
            return Ok(());
        };
        if self.failed {
            return Ok(());
        }
        self.send(&Request::DeviceInfo).await?;
        self.send_init(model).await
    }

    /// Reads everything the earbuds already sent, and handles it, before a write is built: the
    /// SET must start from what they said last, and nothing they said before it may count as an
    /// answer to it.
    pub(super) async fn drain(&mut self) -> Result<(), Stop> {
        // The write's own deadline, when it has not passed yet, ends the drain (Amendment 2(c)).
        let limit = self
            .write
            .as_ref()
            .and_then(|w| w.get_due.or(w.settle_due))
            .filter(|at| *at > Instant::now());
        // Handling a frame awaits the send of its acknowledgement, and more can arrive meanwhile:
        // go on until both the channel and the inbox are empty, but not for ever.
        for _ in 0..DRAIN_PASSES {
            let mut any = false;
            while let Ok(chunk) = self.rx.try_recv() {
                self.receive(Some(chunk))?;
                any = true;
            }
            while let Some(frame) = self.inbox.pop_front() {
                self.handle_frame(frame).await?;
                any = true;
                if limit.is_some_and(|at| at <= Instant::now()) {
                    return Ok(());
                }
            }
            if !any {
                break;
            }
        }
        Ok(())
    }

    /// Matches a reply to the request it answers (by the sequence number it echoes) and
    /// forgets that request.
    fn claim(&mut self, seq: u8, awaited: Option<Awaited>) -> Claim {
        let Some(awaited) = awaited else {
            return Claim::Plain;
        };
        match self.requests.get(&seq) {
            Some(o) if o.awaited == awaited => {
                let role = o.role;
                self.requests.remove(&seq);
                match role {
                    Role::Read => Claim::Plain,
                    Role::ReadBack => Claim::ReadBack,
                    Role::Abandoned => Claim::Late,
                }
            }
            Some(_) | None => Claim::Plain,
        }
    }

    /// Whether the reply is the read-back of the write in flight; `None` when it is a late
    /// reply that must not touch the write's reading.
    fn claim_reply(&mut self, frame: &Frame, message: &Message) -> Option<bool> {
        // Only a response echoes the sequence number of a request of ours; a frame the earbuds
        // start themselves carries their own.
        let awaited = if is_response(frame) {
            awaited_by_reply(message)
        } else {
            None
        };
        let claim = self.claim(frame.seq, awaited);
        if claim == Claim::Late && awaited.is_some_and(|a| self.is_writing(a.config())) {
            debug!(
                opcode = frame.opcode,
                "late reply to a request given up on; dropped"
            );
            return None;
        }
        Some(claim == Claim::ReadBack)
    }

    fn receive(&mut self, chunk: Option<Vec<u8>>) -> Result<(), Stop> {
        let Some(bytes) = chunk else {
            return Err(Stop::LinkLost);
        };
        for result in self.decoder.push(&bytes) {
            match result {
                Ok(frame) => self.inbox.push_back(frame),
                Err(error) => debug!(%error, "frame dropped"),
            }
        }
        Ok(())
    }

    /// Sends a request. A request that cannot be built is logged and not sent.
    async fn send(&mut self, request: &Request) -> Result<(), Stop> {
        let bytes = match request.encode(self.seq) {
            Ok(bytes) => bytes,
            Err(error) => {
                debug!(%error, "request not sent");
                return Ok(());
            }
        };
        self.tx.send(bytes).await.map_err(|_| Stop::LinkLost)?;
        if let Some(awaited) = awaited_by_request(request) {
            self.requests.insert(
                self.seq,
                Outstanding {
                    awaited,
                    role: Role::Read,
                },
            );
        }
        if uses_our_seq(request) {
            self.seq = self.seq.wrapping_add(1);
        }
        Ok(())
    }

    async fn handle_frame(&mut self, frame: Frame) -> Result<(), Stop> {
        if self.failed {
            return Ok(());
        }
        let Ok(message) = decode(&frame) else {
            // Only the opcode: nothing from the payload goes to a log.
            debug!(opcode = frame.opcode, "message did not decode");
            self.undecodable(&frame);
            return Ok(());
        };
        let Some(readback) = self.claim_reply(&frame, &message) else {
            return Ok(());
        };
        for step in self.handshake.on(&message) {
            match step {
                Step::Send(request) => self.send(&request).await?,
                Step::AskInfo => {
                    if self.info_asks == 0 {
                        self.ask_info().await?;
                    }
                }
                Step::Failed => {
                    self.fail();
                    return Ok(());
                }
            }
        }
        if !self.handshake.confirmed() && !is_handshake(&message) {
            // Our challenge was not answered (yet): nothing else is acted on (plan call 3).
            debug!("message before the handshake was confirmed; ignored");
            return Ok(());
        }
        // A push settles a write only when it carried the write's field: the noise control for
        // a noise control write. A battery or in-ear push says nothing about it.
        let push = matches!(
            message,
            Message::Report { noise: Some(_), .. } | Message::Notify { noise: Some(_), .. }
        ) && self.is_writing(ConfigType::Anc);
        self.apply(message).await?;
        self.remember_strengths();
        self.settle_write(readback, push);
        Ok(())
    }

    /// A GET reply that did not decode: the reading it was for says so (typed), and when it was
    /// the read-back of the write in flight, that write is over.
    fn undecodable(&mut self, frame: &Frame) {
        if !self.handshake.confirmed() {
            return;
        }
        let Some((config, raw)) = undecodable_config(frame) else {
            return;
        };
        let awaited = is_response(frame).then_some(Awaited::Config(config));
        let claim = self.claim(frame.seq, awaited);
        if claim == Claim::Late && self.is_writing(config) {
            debug!("late undecodable reply to a request given up on; dropped");
            return;
        }
        if self.model.is_none() {
            return;
        }
        self.state.send_modify(|s| {
            if let Some(x) = s.xiaomi.as_mut() {
                apply_undecodable(x, config, raw);
            }
        });
        self.settle_write(claim == Claim::ReadBack, false);
    }

    /// Remembers the strength the earbuds confirmed for the mode they are in, so a later switch
    /// back to that mode can keep it (plan call 6).
    fn remember_strengths(&mut self) {
        let shown = match &self.state.borrow().xiaomi {
            Some(XiaomiReadings {
                noise_control:
                    Reading::Value {
                        value,
                        freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
                    },
                ..
            }) => Some(*value.shown()),
            // A value kept from an earlier link is not one the device confirmed on this one.
            Some(_) | None => None,
        };
        let Some(noise) = shown else {
            return;
        };
        match noise.mode {
            NoiseMode::NoiseCancelling => self.strengths.nc = Some(noise.strength),
            NoiseMode::Transparency => self.strengths.transparency = Some(noise.strength),
            NoiseMode::Off | NoiseMode::Unknown(_) => {}
        }
    }

    /// The handshake response was wrong: every reading says so and nothing more is sent.
    fn fail(&mut self) {
        debug!("handshake response did not match");
        self.failed = true;
        self.handshake_due = None;
        self.info_due = None;
        let error = ReadError::InvalidValue {
            what: "handshake reply",
            raw: 0,
        };
        self.state
            .send_modify(|s| xiaomi_unreadable(s, None, &error));
    }

    async fn apply(&mut self, message: Message) -> Result<(), Stop> {
        let now = self.clock.now();
        let snapshot = Freshness::Snapshot { read_at: now };
        let live = Freshness::Live { received_at: now };
        match message {
            Message::DeviceInfo(info) => return self.apply_info(&info, snapshot).await,
            Message::RunInfo { noise } => {
                if let (Some(model), Some(pair)) = (self.model, noise) {
                    self.state.send_modify(|s| {
                        if let Some(x) = s.xiaomi.as_mut() {
                            apply_noise(x, model, pair, snapshot);
                        }
                    });
                }
            }
            Message::Report {
                seq,
                battery,
                noise,
            } => {
                self.apply_push(battery, noise, None, live);
                self.ack(OP_REPORT, seq).await?;
            }
            Message::Notify { seq, in_ear, noise } => {
                self.apply_push(None, noise, in_ear, live);
                self.ack(OP_NOTIFY, seq).await?;
            }
            Message::Config(reply) => {
                if let Some(model) = self.model {
                    self.state.send_modify(|s| {
                        if let Some(x) = s.xiaomi.as_mut() {
                            apply_config(x, model, &reply, snapshot);
                        }
                    });
                }
            }
            // The handshake state machine has seen these.
            Message::AuthResponse(_)
            | Message::AuthChallenge { .. }
            | Message::AuthConfirmed
            | Message::AuthConfirmRequest { .. } => {}
            Message::SetAck { .. } => debug!("set acknowledgement"),
            Message::Unknown { opcode, len } => debug!(opcode, len, "message not handled"),
        }
        Ok(())
    }

    /// A report or notify push: battery, noise control, in-ear state.
    fn apply_push(
        &mut self,
        battery: Option<[u8; 3]>,
        noise: Option<(u8, u8)>,
        in_ear: Option<u8>,
        freshness: Freshness,
    ) {
        let Some(model) = self.model else {
            return;
        };
        self.state.send_modify(|s| {
            if let Some(bytes) = battery {
                apply_battery(s, model, bytes, freshness);
            }
            if let Some(x) = s.xiaomi.as_mut() {
                if let Some(pair) = noise {
                    apply_noise(x, model, pair, freshness);
                }
                if let Some(byte) = in_ear {
                    apply_in_ear(x, model, byte, freshness);
                }
            }
        });
    }

    /// Answers a push, once the init requests have all gone out (plan call 11).
    async fn ack(&mut self, opcode: u8, seq: u8) -> Result<(), Stop> {
        if self.init_sent {
            self.send(&Request::StatusAck { opcode, seq }).await?;
        }
        Ok(())
    }

    /// The device info: the model (once), the firmware and the battery.
    async fn apply_info(&mut self, info: &DeviceInfo, freshness: Freshness) -> Result<(), Stop> {
        let mut start_init = None;
        if let Some((vid, pid)) = info.vid_pid {
            self.identified = true;
            self.info_due = None;
            self.handshake_due = None;
            if let Some(model) = model_for(vid, pid) {
                self.model = Some(model);
                self.state.send_modify(|s| identify(s, model));
                if !self.init_sent {
                    start_init = Some(model);
                }
            } else {
                debug!(vid, pid, "model not in the table");
                self.model = None;
                self.state.send_modify(|s| {
                    s.model = None;
                    xiaomi_unrecognised(s, NOT_IN_TABLE);
                });
            }
        }
        let model = self.model;
        self.state.send_modify(|s| {
            if let Some(fw) = info.firmware {
                s.firmware = Reading::Value {
                    value: firmware_text(fw),
                    freshness,
                };
            }
            if let (Some(model), Some(bytes)) = (model, info.battery) {
                apply_battery(s, model, bytes, freshness);
            }
            // The info came without a firmware entry: it is not coming, and the reading must
            // not wait for it for the whole link.
            if info.firmware.is_none()
                && matches!(
                    s.firmware,
                    Reading::Error(ReadError::NotReadYet | ReadError::NoReply)
                        | Reading::Value {
                            freshness: Freshness::Stale { .. },
                            ..
                        }
                )
            {
                s.firmware = Reading::Error(ReadError::NotReported);
            }
        });
        if let Some(model) = start_init {
            self.send_init(model).await?;
        }
        Ok(())
    }

    /// The init requests in upstream's order, with plan call 8's changes; then pushes are
    /// acknowledged and the unanswered readings get their second.
    async fn send_init(&mut self, model: &'static XiaomiModel) -> Result<(), Stop> {
        self.init_sent = true;
        for request in init_requests(model) {
            self.send(&request).await?;
        }
        self.reads_due = Some(after(READ_WAIT));
        Ok(())
    }

    /// The session ends: every value turns stale, queued writes are refused.
    fn finish(&mut self, stop: Stop) {
        // A write still waiting is not confirmed: the link is gone.
        self.conclude(false);
        let now = self.clock.now();
        let link = match stop {
            Stop::LinkLost => LinkState::Lost { at: now },
            Stop::Closed => LinkState::NotConnected {
                last_seen: Some(now),
            },
        };
        self.state.send_modify(|s| {
            s.link = link;
            visit(s, &mut Stale(now));
        });
        self.commands.close();
        while let Ok(command) = self.commands.try_recv() {
            match command {
                SessionCommand::Set(_, reply) => {
                    let _ = reply.send(Err(ApiError::NotConnected));
                }
                SessionCommand::Refresh | SessionCommand::Close => {}
            }
        }
    }
}

/// The snapshot of a device just identified as `model`. The model is identity, so it is kept
/// across links; the readings are reset only when the model is a different one.
fn identify(s: &mut DeviceSnapshot, model: &'static XiaomiModel) {
    let same = s.model == Some(model.name) && s.xiaomi.is_some();
    s.model = Some(model.name);
    s.class = Some(DeviceClass::Earbuds);
    s.parts = model.parts;
    if !same {
        xiaomi_unreadable(s, Some(model), &ReadError::NotReadYet);
    }
}

/// The requests of the init, in upstream's order (`_sendInitializationRequests` :323-364), asked
/// only for what the model has.
fn init_requests(model: &XiaomiModel) -> Vec<Request> {
    let caps = &model.caps;
    let mut out = vec![Request::RunInfo];
    let mut get = |present: bool, config: ConfigType| {
        if present {
            out.push(Request::Get(config));
        }
    };
    get(!caps.gestures.is_empty(), ConfigType::Gestures);
    get(caps.auto_answer, ConfigType::AutoAnswer);
    get(caps.dual_connection, ConfigType::DualConnection);
    get(!caps.eq.is_empty(), ConfigType::EqPreset);
    get(caps.noise_cycle, ConfigType::LongGestures);
    get(!caps.noise_modes.is_empty(), ConfigType::Anc);
    get(caps.adaptive_nc, ConfigType::AdaptiveAnc);
    get(caps.adaptive_sound, ConfigType::AdaptiveSound);
    get(caps.low_latency, ConfigType::LowLatency);
    match caps.immersive {
        Immersive::None => {}
        Immersive::Plain => get(true, ConfigType::SpatialAudio),
        Immersive::HeadTracking { scenes } => {
            get(true, ConfigType::SpatialState);
            get(scenes.is_some(), ConfigType::SpatialScene);
        }
    }
    get(caps.custom_eq(), ConfigType::EqCurve);
    out
}

/// Whether the message is part of the handshake.
fn is_handshake(message: &Message) -> bool {
    match message {
        Message::AuthChallenge { .. }
        | Message::AuthResponse(_)
        | Message::AuthConfirmed
        | Message::AuthConfirmRequest { .. } => true,
        Message::DeviceInfo(_)
        | Message::RunInfo { .. }
        | Message::Report { .. }
        | Message::Notify { .. }
        | Message::Config(_)
        | Message::SetAck { .. }
        | Message::Unknown { .. } => false,
    }
}

/// What the request waits for an answer to, when it is one we track.
fn awaited_by_request(request: &Request) -> Option<Awaited> {
    match request {
        Request::Get(config) => Some(Awaited::Config(*config)),
        Request::RunInfo => Some(Awaited::RunInfo),
        Request::AuthChallenge(_)
        | Request::AuthAnswer { .. }
        | Request::AuthConfirm
        | Request::AuthConfirmAck { .. }
        | Request::StatusAck { .. }
        | Request::DeviceInfo
        | Request::Set(_) => None,
    }
}

/// What request the message answers, when it is a reply we track.
fn awaited_by_reply(message: &Message) -> Option<Awaited> {
    match message {
        Message::Config(reply) => Some(Awaited::Config(reply.config())),
        Message::RunInfo { .. } => Some(Awaited::RunInfo),
        Message::DeviceInfo(_)
        | Message::Report { .. }
        | Message::Notify { .. }
        | Message::SetAck { .. }
        | Message::AuthChallenge { .. }
        | Message::AuthResponse(_)
        | Message::AuthConfirmed
        | Message::AuthConfirmRequest { .. }
        | Message::Unknown { .. } => None,
    }
}

/// Whether the request takes our own sequence number (the answers echo the earbuds').
fn uses_our_seq(request: &Request) -> bool {
    match request {
        Request::AuthChallenge(_)
        | Request::AuthConfirm
        | Request::DeviceInfo
        | Request::RunInfo
        | Request::Get(_)
        | Request::Set(_) => true,
        Request::AuthAnswer { .. } | Request::AuthConfirmAck { .. } | Request::StatusAck { .. } => {
            false
        }
    }
}

fn after(d: Duration) -> Instant {
    let now = Instant::now();
    now.checked_add(d).unwrap_or(now)
}

/// Sleeps until `at`, or for ever when there is no timer.
async fn wait_for(at: Option<Instant>) {
    match at {
        Some(at) => sleep_until(at).await,
        None => std::future::pending().await,
    }
}

#[cfg(test)]
mod tests;
