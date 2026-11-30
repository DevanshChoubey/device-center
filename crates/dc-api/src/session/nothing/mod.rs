// Ported from BudsLink (https://github.com/maniacx/BudsLink), nothingBuds/nothingBudsSocket.js
// (_onPostConnectInitialization :275-286, _onModelInitialized :288-333, _getModelByName :335-356),
// commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Nothing and CMF session: init, reads, pushes, confirmed writes, stale on drop.
//!
//! Behaviour ported from upstream:
//! - At connect: protocol get (`C001`), protocol set (`F001`), model id (`C01C`). The model is
//!   the id the device reports; with no reply in 2 s, the name's guess.
//! - Then, each only if the model has it: battery, equalizer, firmware, in-ear detection, low
//!   latency, personalised ANC, noise control, enhanced bass, spatial audio, multipoint.
//! - Pushes: battery (`E001`), noise control (`E003`), multipoint (`E006`), bass (`7051`) and
//!   latency (`7040`) states.
//!
//! Our deviations, not upstream:
//! - Never sent: serial number (`C006`), device clock (`F00A`, owner ruling 3), gestures
//!   (`C018`), noise control config (`C01D`), paired devices (`C028`).
//! - One request in flight; each waits up to 2 s for its reply type. A reply that comes later
//!   still applies; a request with no reply makes its reading `Error(NoReply)`. When the init
//!   ends nothing is "not read yet".
//! - The model id the device reports beats the name; an id not in the table falls back to the
//!   name, else every reading says the model is not recognised and the session only listens. A
//!   model reply later than the 2 s wait is ignored.
//! - A reply to our request is `Snapshot`; a push is `Live`; a link drop makes every value stale.
//! - Sequence numbers are not matched: a reply is recognised by its type, and a type we asked
//!   for and have not had answered is remembered (`unanswered`), so a late reply is never
//!   mistaken for the reply to something asked later.
//! - A frame that does not decode is logged by type and changes only a reading that has no value.

use std::collections::VecDeque;
use std::convert::Infallible;
use std::time::Duration;

use dc_core::{Clock, Freshness, LinkState, ReadError, Reading};
use dc_protocol::nothing::frame::{Decoder, Frame, encode, next_seq};
use dc_protocol::nothing::message::{Message, Request, decode, kind};
use dc_protocol::nothing::models::{NothingModel, model_by_id};
use dc_transport::Link;
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, sleep_until};
use tracing::{Instrument as _, debug, info, info_span};

mod read;
mod write;

use self::read::Feature;
use self::write::PendingWrite;
use super::sony_v1::SessionEnd;
use super::{COMMAND_CAPACITY, SessionCommand};
use crate::nothing::{apply as unreadable, link_up, set_identity};
use crate::{ApiError, DeviceSnapshot};

/// How long to wait for the reply to one request.
const REPLY_WAIT: Duration = Duration::from_secs(2);

/// Drives one Nothing or CMF device over `link` until the link closes or
/// [`SessionCommand::Close`] arrives (or every command sender is dropped).
///
/// `state` must already hold the device's id, name and the readings of a device nothing has read;
/// the session publishes every change through it. On return every value is stale and queued
/// writes are refused with [`ApiError::NotConnected`].
pub(crate) async fn run_nothing(
    link: Link,
    by_name: Option<&'static NothingModel>,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
) -> SessionEnd {
    let span = info_span!("session", device = %state.borrow().id.short());
    Session::new(link, by_name, clock, state, commands)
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

/// What a model reply said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reported {
    /// A model id.
    Id(u16),
    /// A reply that did not decode.
    Bad,
}

struct Session {
    rx: mpsc::Receiver<Vec<u8>>,
    tx: mpsc::Sender<Vec<u8>>,
    decoder: Decoder,
    /// Frames decoded from received bytes and not handled yet, in arrival order.
    inbox: VecDeque<Frame>,
    /// The next sequence number to send.
    seq: u8,
    /// The model the name points at.
    by_name: Option<&'static NothingModel>,
    /// The model of this device, once known.
    model: Option<&'static NothingModel>,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
    /// The protocol requests went out on this link.
    protocol_sent: bool,
    /// A frame from the device arrived on this link.
    initialised: bool,
    /// Reply types of requests we sent that have not been answered yet (bounded by the number of
    /// readings), whether or not their wait is over.
    unanswered: Vec<u16>,
    /// The model reply, while the init waits for it.
    reported: Option<Reported>,
    /// The write in flight, if any.
    write: Option<PendingWrite>,
    /// Settings asked for while the session waited on the device, in order (bounded by
    /// [`COMMAND_CAPACITY`]). Refreshes are never held: a read is already under way.
    deferred: VecDeque<SessionCommand>,
}

impl Session {
    fn new(
        link: Link,
        by_name: Option<&'static NothingModel>,
        clock: Clock,
        state: watch::Sender<DeviceSnapshot>,
        commands: mpsc::Receiver<SessionCommand>,
    ) -> Self {
        Self {
            rx: link.rx,
            tx: link.tx,
            decoder: Decoder::new(),
            inbox: VecDeque::new(),
            seq: 1,
            by_name,
            model: None,
            clock,
            state,
            commands,
            protocol_sent: false,
            initialised: false,
            unanswered: Vec::new(),
            reported: None,
            write: None,
            deferred: VecDeque::new(),
        }
    }

    async fn run(mut self) -> SessionEnd {
        info!("session started");
        self.start();
        let Err(stop) = self.serve().await;
        self.finish(stop);
        info!(?stop, "session ended");
        SessionEnd {
            initialised: self.initialised,
        }
    }

    async fn serve(&mut self) -> Result<Infallible, Stop> {
        self.init().await?;
        self.idle().await
    }

    /// Link up. Whatever the caller seeded is not current until the device reports it on this
    /// link (rule A2), and an error of an earlier link no longer holds.
    fn start(&mut self) {
        let now = self.clock.now();
        let by_name = self.by_name;
        self.state.send_modify(|s| {
            s.link = LinkState::Connected { since: now };
            link_up(s, by_name, now);
        });
    }

    /// Asks for the model and, once it is known, for every reading it has.
    async fn init(&mut self) -> Result<(), Stop> {
        if !self.protocol_sent {
            self.protocol_sent = true;
            self.send(&Request::Protocol).await?;
            self.send(&Request::ProtocolSet).await?;
        }
        self.identify().await?;
        self.read_all().await
    }

    /// Asks for the model id and waits up to 2 s; then settles on a model (or none).
    async fn identify(&mut self) -> Result<(), Stop> {
        self.reported = None;
        self.send(&Request::Model).await?;
        let deadline = Self::deadline();
        self.pump_until(deadline, |s| s.reported.is_some()).await?;
        let reported = self.reported.take();
        let by_id = match reported {
            Some(Reported::Id(id)) => model_by_id(id),
            Some(Reported::Bad) | None => None,
        };
        self.model = by_id.or(self.by_name);
        let model = self.model;
        let now = self.clock.now();
        self.state.send_modify(|s| {
            let model_id = match reported {
                Some(Reported::Id(id)) => Reading::Value {
                    value: format!("{id:04X}"),
                    freshness: Freshness::Snapshot { read_at: now },
                },
                Some(Reported::Bad) => Reading::Error(ReadError::InvalidValue {
                    what: "model id",
                    raw: 0,
                }),
                None => Reading::Error(ReadError::NoReply),
            };
            if let Some(model) = model {
                set_identity(s, model);
            } else {
                // A reply naming a model we do not have is a model we do not know; no reply at
                // all is a missing reply.
                let why = if matches!(reported, Some(Reported::Id(_))) {
                    ReadError::ModelNotRecognised
                } else {
                    ReadError::NoReply
                };
                unreadable(s, None, &why);
            }
            if let Some(n) = s.nothing.as_mut() {
                n.model_id = model_id;
            }
        });
        debug!(known = model.is_some(), "model settled");
        Ok(())
    }

    /// One request per reading the model has, one at a time, each waiting up to 2 s. A request
    /// with no reply makes its reading say so; a late reply still applies.
    async fn read_all(&mut self) -> Result<(), Stop> {
        let Some(model) = self.model else {
            return Ok(());
        };
        for feature in Feature::IN_ORDER {
            let Some(request) = feature.request(model) else {
                continue;
            };
            let reply = request.reply_kind();
            self.send(&request).await?;
            let deadline = Self::deadline();
            if !self
                .pump_until(deadline, |s| !s.is_unanswered(reply))
                .await?
            {
                debug!(reply, "no reply within 2 s");
                self.state.send_modify(|s| read::no_reply(s, feature));
            }
        }
        self.state.send_modify(read::settle);
        Ok(())
    }

    fn deadline() -> Instant {
        let now = Instant::now();
        now.checked_add(REPLY_WAIT).unwrap_or(now)
    }

    fn is_unanswered(&self, reply: u16) -> bool {
        self.unanswered.contains(&reply)
    }

    /// Handles commands and incoming frames until the session ends.
    async fn idle(&mut self) -> Result<Infallible, Stop> {
        loop {
            if let Some(frame) = self.inbox.pop_front() {
                self.handle_frame(&frame);
                continue;
            }
            if let Some(command) = self.deferred.pop_front() {
                self.command(command).await?;
                continue;
            }
            tokio::select! {
                chunk = self.rx.recv() => self.receive(chunk)?,
                command = self.commands.recv() => match command {
                    Some(command) => self.command(command).await?,
                    None => return Err(Stop::Closed),
                },
            }
        }
    }

    async fn command(&mut self, command: SessionCommand) -> Result<(), Stop> {
        match command {
            SessionCommand::Set(setting, reply) => self.set(setting, reply).await,
            SessionCommand::Refresh if self.model.is_none() => self.init().await,
            SessionCommand::Refresh => self.read_all().await,
            SessionCommand::Close => Err(Stop::Closed),
        }
    }

    /// Handles incoming frames until `done` or `deadline`. Returns whether `done` became true.
    /// A command that arrives meanwhile is held or answered at once, see [`Self::hold`].
    async fn pump_until(
        &mut self,
        deadline: Instant,
        done: impl Fn(&Self) -> bool,
    ) -> Result<bool, Stop> {
        loop {
            if done(self) {
                return Ok(true);
            }
            if let Some(frame) = self.inbox.pop_front() {
                self.handle_frame(&frame);
                continue;
            }
            tokio::select! {
                chunk = self.rx.recv() => self.receive(chunk)?,
                command = self.commands.recv() => self.hold(command)?,
                () = sleep_until(deadline) => return Ok(false),
            }
        }
    }

    /// A command that arrived while waiting on the device. A setting is refused at once while a
    /// write waits (one at a time, never queued behind another write); otherwise it is held until
    /// the session is idle (the queue is bounded, rule D2). A refresh is moot: a read is under way.
    fn hold(&mut self, command: Option<SessionCommand>) -> Result<(), Stop> {
        match command {
            None | Some(SessionCommand::Close) => Err(Stop::Closed),
            Some(SessionCommand::Set(_, reply)) if self.write.is_some() => {
                let _ = reply.send(Err(ApiError::WritePending));
                Ok(())
            }
            Some(SessionCommand::Set(_, reply)) if self.deferred.len() >= COMMAND_CAPACITY => {
                let _ = reply.send(Err(ApiError::TooManyRequests));
                Ok(())
            }
            Some(command @ SessionCommand::Set(..)) => {
                self.deferred.push_back(command);
                Ok(())
            }
            Some(SessionCommand::Refresh) => Ok(()),
        }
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

    /// Sends a request. A request that cannot be built is logged and not sent. A request that
    /// asks for a reading is remembered until its reply arrives.
    async fn send(&mut self, request: &Request) -> Result<(), Stop> {
        let seq = self.seq;
        let bytes = match encode(request.kind(), seq, &request.payload()) {
            Ok(bytes) => bytes,
            Err(error) => {
                debug!(%error, "request not sent");
                return Ok(());
            }
        };
        self.seq = next_seq(seq);
        if let Some(reply) = Self::reply_expected(*request)
            && !self.unanswered.contains(&reply)
        {
            self.unanswered.push(reply);
        }
        self.tx.send(bytes).await.map_err(|_| Stop::LinkLost)
    }

    /// The reply type a request is waiting for; `None` for a request whose reply is not read.
    fn reply_expected(request: Request) -> Option<u16> {
        match request {
            Request::Model
            | Request::Battery
            | Request::Firmware
            | Request::Anc
            | Request::PersonalizedAnc
            | Request::Eq { .. }
            | Request::Bass
            | Request::Latency
            | Request::InEar
            | Request::Spatial
            | Request::Dual => Some(request.reply_kind()),
            Request::Protocol
            | Request::ProtocolSet
            | Request::SetAnc(_)
            | Request::SetPersonalizedAnc(_)
            | Request::SetEq { .. }
            | Request::SetBass { .. }
            | Request::SetLatency(_)
            | Request::SetInEar(_)
            | Request::SetSpatial(_)
            | Request::SetDual(_) => None,
        }
    }

    fn handle_frame(&mut self, frame: &Frame) {
        self.initialised = true;
        self.unanswered.retain(|reply| *reply != frame.kind);
        let now = self.clock.now();
        let freshness = if frame.kind & 0xF000 == 0x4000 {
            // A reply to one of our requests (late or not): read now.
            Freshness::Snapshot { read_at: now }
        } else {
            Freshness::Live { received_at: now }
        };
        match decode(frame) {
            Ok(Message::Model(id)) => self.model_reply(Reported::Id(id)),
            Ok(message) => self.apply(message, freshness),
            Err(error) => {
                // Only the type and the kind of fault: nothing from the payload goes to a log.
                debug!(kind = frame.kind, %error, "message did not decode");
                if frame.kind == kind::MODEL_RET {
                    self.model_reply(Reported::Bad);
                } else {
                    let (kind_, payload) = (frame.kind, frame.payload.as_slice());
                    self.state
                        .send_modify(|s| read::bad_reply(s, kind_, payload, error));
                }
            }
        }
    }

    /// The model reply, which only counts while the init waits for it.
    fn model_reply(&mut self, reported: Reported) {
        if self.model.is_none() && self.reported.is_none() {
            self.reported = Some(reported);
        } else {
            debug!("model reply ignored");
        }
    }

    /// A message that carries a reading.
    fn apply(&mut self, message: Message, freshness: Freshness) {
        let Some(model) = self.model else {
            debug!("message before the model is known ignored");
            return;
        };
        self.state
            .send_modify(|s| read::apply(s, model, message, freshness));
    }

    /// The session ends: every value turns stale, queued writes are refused.
    fn finish(&mut self, stop: Stop) {
        let now = self.clock.now();
        let link = match stop {
            Stop::LinkLost => LinkState::Lost { at: now },
            Stop::Closed => LinkState::NotConnected {
                last_seen: Some(now),
            },
        };
        self.state.send_modify(|s| {
            s.link = link;
            s.make_stale(now);
        });
        self.abandon_write();
        self.commands.close();
        let mut left: Vec<SessionCommand> = self.deferred.drain(..).collect();
        while let Ok(command) = self.commands.try_recv() {
            left.push(command);
        }
        for command in left {
            match command {
                SessionCommand::Set(_, reply) => {
                    let _ = reply.send(Err(ApiError::NotConnected));
                }
                SessionCommand::Refresh | SessionCommand::Close => {}
            }
        }
    }
}
