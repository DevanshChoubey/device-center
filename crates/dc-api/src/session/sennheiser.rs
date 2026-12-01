// Ported from BudsLink src/lib/devices/senhBuds/senhBudsSocket.js (c7d169b), GPL-3.0-or-later.
// Copyright (C) maniacx and BudsLink contributors.
// Upstream: the init order (`:520-598`) and the request pacing (`:77`).

//! The Sennheiser session: learn the model, register for notifications, read every setting the
//! model has, apply notifications, stale on drop.
//!
//! Behaviour ported from upstream:
//! - The model id is read first (`0x1206`); only its reply names the model and starts the init.
//! - The init registers the notification groups the model lists, then reads firmware, battery,
//!   in-ear state and the settings the model has, one request at a time. The next request goes
//!   out on the reply to the last (or its error reply) or after `PACE`, whichever is first.
//!
//! Our deviations (rule A5 and friends), not upstream:
//! - The model comes from the device after connect, never from the name (owner ruling 1). A model
//!   id no table entry names leaves every reading `Error(ModelNotRecognised)`, settings
//!   `NotSupported`, and no further request is sent.
//! - The serial number is never requested.
//! - A reply to our read is a `Snapshot`; a notification is `Live`.
//! - A reading still unanswered 5 s after the last request is `Error(NoReply)`; the session
//!   keeps listening and a late reply still applies, a late model id included.
//! - A frame that does not decode sets the matching reading to `Error(InvalidValue)`; an error
//!   reply to a read sets it `Unsupported`. Nothing from a payload reaches a log.
//! - A refresh re-reads (never the model id once known, never the registration) and does not
//!   wait: the replies are handled like any frame. A value of the last link that is not read
//!   again within 5 s becomes `Error(NoReply)`; one read on this link stays with the time it was
//!   read (rule A2).
//! - Writes are in `write`: one at a time, `Pending` until the device reports the value, one SET
//!   (sent at once, whatever replies are owed) and one read-back GET, never re-sent. Replies have
//!   no request id: each pays off the oldest owed read it can answer, and one that pays off a read
//!   sent before the SET never decides the write. Frames already received are handled before any request
//!   goes out.

use std::collections::VecDeque;
use std::convert::Infallible;
use std::time::Duration;

use dc_core::{Clock, Freshness, LinkState, ReadError};
use dc_protocol::sennheiser::frame::{Decoder, Frame};
use dc_protocol::sennheiser::message::{Kind, Message, decode};
use dc_protocol::sennheiser::model::{SennheiserModel, model_from_id};
use dc_protocol::sennheiser::request::Request;
use dc_transport::Link;
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, sleep_until};
use tracing::{Instrument as _, debug, info, info_span, trace};

mod values;
mod write;

use self::values::{
    Charge, NoReply, NotBusy, apply, read_of_request, rejected, undecodable, visit,
};
use self::write::{ActiveWrite, Owed};
use super::SessionCommand;
use super::sony_v1::SessionEnd;
use crate::sennheiser::{Has, class, parts, sennheiser_unreadable};
use crate::{ApiError, DeviceSnapshot, SettingsSupport};

/// How long to wait for a reply before the reading says nobody answered.
const REPLY_WAIT: Duration = Duration::from_secs(5);
/// The longest the next request waits for the reply to the last (`senhBudsSocket.js:77`).
const PACE: Duration = Duration::from_millis(250);

/// Drives one Sennheiser device over `link` until the link closes or [`SessionCommand::Close`]
/// arrives (or every command sender is dropped).
///
/// `state` must already hold the device's id, name and brand; the session publishes every change
/// to the readings, the model and the link state through it. On return every value is stale and
/// queued writes are refused with [`ApiError::NotConnected`].
pub(crate) async fn run_sennheiser(
    link: Link,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
) -> SessionEnd {
    let span = info_span!("session", device = %state.borrow().id.short());
    Session::new(link, clock, state, commands)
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

/// The request in flight.
#[derive(Debug, Clone, Copy)]
struct Flight {
    request: Request,
    sent_at: Instant,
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
    /// The model the device named on this link, once it did.
    model: Option<&'static SennheiserModel>,
    /// Requests waiting to be sent, in order.
    queue: VecDeque<Request>,
    /// The request in flight, until its reply, its error reply or `PACE`.
    flight: Option<Flight>,
    /// When the readings still not read stop waiting: 5 s after the last request.
    reply_due: Option<Instant>,
    /// What the device last said about charging.
    charge: Charge,
    /// The write in progress, if any.
    write: Option<ActiveWrite>,
    /// Reads sent and not answered yet, oldest first. Replies carry no request id, so each reply
    /// pays off the oldest read it can answer; a read stays owed after its 5 s wait.
    owed: Vec<Owed>,
    /// Until when each owed read forgotten before its natural time may still have a reply on its
    /// way (amendment 3b).
    ghosts: Vec<Instant>,
    /// Until when each write that ended `NotConfirmed` because a ghost quarantined it may still
    /// get its own reply (ruling 3b-d). These never make another write leave one (ruling 3b-e).
    short_ghosts: Vec<Instant>,
    /// The frame being handled paid off a read that was not the write's own read-back: it is
    /// the answer to an earlier question, never the effect of the write.
    paid_old: bool,
    /// The device named a model no table entry knows.
    unrecognised: bool,
    /// The model id was asked for again on this link because the first answer named no model
    /// while the last link's model was still on show.
    model_retried: bool,
}

impl Session {
    fn new(
        link: Link,
        clock: Clock,
        state: watch::Sender<DeviceSnapshot>,
        commands: mpsc::Receiver<SessionCommand>,
    ) -> Self {
        Self {
            rx: link.rx,
            tx: link.tx,
            decoder: Decoder::new(),
            inbox: VecDeque::new(),
            clock,
            state,
            commands,
            model: None,
            queue: VecDeque::new(),
            flight: None,
            reply_due: None,
            charge: Charge::default(),
            write: None,
            owed: Vec::new(),
            ghosts: Vec::new(),
            short_ghosts: Vec::new(),
            paid_old: false,
            unrecognised: false,
            model_retried: false,
        }
    }

    async fn run(mut self) -> SessionEnd {
        info!("session started");
        self.start();
        let Err(stop) = self.serve().await;
        self.finish(stop);
        info!(?stop, "session ended");
        SessionEnd {
            initialised: self.model.is_some(),
        }
    }

    /// Link up. Whatever the caller seeded is not current until the device reports it on this
    /// link (rule A2): values stay stale, and a reading that said the device is not connected or
    /// that another app holds the channel is now "not read yet".
    fn start(&mut self) {
        let now = self.clock.now();
        self.state.send_modify(|s| {
            s.link = LinkState::Connected { since: now };
            if s.sennheiser.is_none() {
                sennheiser_unreadable(s, &ReadError::NotReadYet);
            } else {
                visit(s, &mut NotBusy);
            }
        });
        self.queue.push_back(Request::ModelId);
    }

    /// Handles every frame the device has already sent. Runs before a request goes out and
    /// before a command is taken, so a write starts from readings that are current and no frame
    /// waiting in the channel is handled after the write is marked pending.
    fn drain(&mut self) -> Result<(), Stop> {
        loop {
            match self.rx.try_recv() {
                Ok(chunk) => self.receive(Some(chunk))?,
                Err(mpsc::error::TryRecvError::Empty) => break,
                Err(mpsc::error::TryRecvError::Disconnected) => return Err(Stop::LinkLost),
            }
        }
        while let Some(frame) = self.inbox.pop_front() {
            self.handle_frame(&frame);
        }
        Ok(())
    }

    async fn serve(&mut self) -> Result<Infallible, Stop> {
        loop {
            self.drain()?;
            self.pace();
            self.send_next().await?;
            if self.flight.is_none() && !self.queue.is_empty() {
                continue;
            }
            let wake = self.wake();
            tokio::select! {
                chunk = self.rx.recv() => self.receive(chunk)?,
                command = self.commands.recv() => match command {
                    Some(command) => {
                        self.drain()?;
                        self.command(command)?;
                    }
                    None => return Err(Stop::Closed),
                },
                () = sleep_opt(wake) => self.timer(),
            }
        }
    }

    /// The request in flight stops counting once `PACE` has passed.
    fn pace(&mut self) {
        let now = Instant::now();
        if self
            .flight
            .is_some_and(|f| f.sent_at.checked_add(PACE).is_none_or(|due| now >= due))
            && let Some(Flight {
                request: Request::Set(write),
                ..
            }) = self.flight.take()
        {
            self.paced(write);
        }
    }

    /// Sends the next queued request if none is in flight.
    async fn send_next(&mut self) -> Result<(), Stop> {
        if self.flight.is_some() {
            return Ok(());
        }
        let Some(request) = self.queue.pop_front() else {
            return Ok(());
        };
        let bytes = match request.encode() {
            Ok(bytes) => bytes,
            Err(error) => {
                debug!(%error, "request not sent");
                return Ok(());
            }
        };
        let sent_at = Instant::now();
        self.flight = Some(Flight { request, sent_at });
        self.sent(request, sent_at);
        self.reply_due = Some(sent_at.checked_add(REPLY_WAIT).unwrap_or(sent_at));
        self.tx.send(bytes).await.map_err(|_| Stop::LinkLost)
    }

    /// When the session next needs to wake without input.
    fn wake(&self) -> Option<Instant> {
        let pace = self.flight.and_then(|f| f.sent_at.checked_add(PACE));
        let deadline = self.write_wake();
        [pace, self.reply_due, deadline].into_iter().flatten().min()
    }

    fn timer(&mut self) {
        let now = Instant::now();
        if self.reply_due.is_some_and(|due| now >= due) && self.queue.is_empty() {
            self.reply_due = None;
            debug!("readings not answered within 5 s");
            self.state.send_modify(|s| visit(s, &mut NoReply));
        }
        self.write_timer();
    }

    fn command(&mut self, command: SessionCommand) -> Result<(), Stop> {
        match command {
            SessionCommand::Set(setting, reply) => self.set(setting, reply),
            SessionCommand::Refresh => self.refresh(),
            SessionCommand::Close => return Err(Stop::Closed),
        }
        Ok(())
    }

    /// Re-reads. With no model yet, asks for it again (unless that is already under way).
    fn refresh(&mut self) {
        let Some(model) = self.model else {
            let asking = self.queue.contains(&Request::ModelId)
                || self.flight.is_some_and(|f| f.request == Request::ModelId);
            if !asking {
                self.queue.push_back(Request::ModelId);
            }
            return;
        };
        if self.queue.is_empty() {
            self.queue.extend(reads_for(model));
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

    fn handle_frame(&mut self, frame: &Frame) {
        let now = self.clock.now();
        match decode(frame) {
            Ok((kind, message)) => {
                self.paid_old = self.release(frame.command)
                    || (kind == Kind::Reply && self.quarantined(frame.command));
                let freshness = match kind {
                    Kind::Reply => Freshness::Snapshot { read_at: now },
                    Kind::Notification => Freshness::Live { received_at: now },
                };
                self.message(&message, freshness);
            }
            Err(error) => {
                self.paid_old = self.release(frame.command) || self.quarantined(frame.command);
                debug!(command = frame.command, "message did not decode");
                if let (Some(model), Some(request)) = (self.model, Request::read_for(frame.command))
                {
                    self.state
                        .send_modify(|s| undecodable(s, model, request, error));
                    self.settle();
                } else if self.model.is_none() && frame.command == Request::ModelId.reply_command()
                {
                    self.model_unreadable();
                }
            }
        }
    }

    /// The reply to the request in flight arrived (or its error reply): the next one may go. The
    /// oldest owed read this frame can answer is paid off, and only that one. True when the frame
    /// answers a read and that was not the read-back of the write in progress (a read's reply that
    /// pays off nothing answers a forgotten read).
    fn release(&mut self, command: u16) -> bool {
        self.forget_old_replies();
        let answers = |o: &Owed| {
            o.request.reply_command() == command || (o.request.command() | 0x0180) == command
        };
        let paid = self.owed.iter().position(answers).map(|at| {
            let paid = self.owed.remove(at);
            // The clock of a debt does not roll forward: the entry now first in line for this
            // answer is forgotten no later than the one just paid off.
            if let Some(next) = self.owed.iter_mut().skip(at).find(|o| answers(o)) {
                next.forget_at = next.forget_at.min(paid.forget_at);
            }
            paid
        });
        if let Some(flight) = self.flight {
            let answered = command == flight.request.reply_command()
                || command == (flight.request.command() | 0x0180);
            if answered {
                self.flight = None;
            }
        }
        // A read's reply or error reply that pays off no owed read answers a forgotten read: it
        // is old too (amendment 3a), and never decides or refuses a write.
        let read_answer = answers_a_read(command);
        paid.map_or(read_answer, |o| !o.for_write)
    }

    /// The frame answers a read while a ghost is live: it is paid off like any other, but it can
    /// never decide a write (amendment 3b and ruling 3b-c).
    fn quarantined(&mut self, command: u16) -> bool {
        if !answers_a_read(command) {
            return false;
        }
        let (forgotten, short) = self.ghost_live();
        if forgotten && let Some(active) = self.write.as_mut() {
            active.mark_quarantined();
        }
        forgotten || short
    }

    fn message(&mut self, message: &Message, freshness: Freshness) {
        match message {
            Message::ModelId(id) => self.model_id(id),
            Message::ErrorReply { request, .. } => self.error_reply(*request),
            Message::SetAck { request } => {
                trace!(request, "acknowledgement");
                self.acked(*request);
            }
            Message::Unknown { vendor, command } => {
                debug!(vendor, command, "message not handled");
            }
            Message::Firmware(_)
            | Message::BatteryLevel(_)
            | Message::BatteryStatus(_)
            | Message::InEarState(_)
            | Message::Anc(_)
            | Message::AncMode { .. }
            | Message::NoiseLevel(_)
            | Message::AudioMode(_)
            | Message::EqBands(_)
            | Message::BassBoost(_)
            | Message::Crossfeed(_)
            | Message::Sidetone(_)
            | Message::ComfortCall(_)
            | Message::PauseOnTransparency(_)
            | Message::OnHeadDetection(_)
            | Message::SmartPause(_)
            | Message::AutoAnswer(_)
            | Message::AutoPowerOff(_)
            | Message::Codec(_) => {
                let Some(model) = self.model else {
                    debug!("a reading arrived before the model was known");
                    return;
                };
                let mut charge = self.charge;
                self.state
                    .send_modify(|s| apply(s, model, &mut charge, message, freshness));
                self.charge = charge;
                self.settle();
            }
        }
    }

    fn error_reply(&mut self, request: u16) {
        let Some(model) = self.model else {
            debug!(request, "the device rejected a request");
            if request == Request::ModelId.command() {
                self.model_unreadable();
            }
            return;
        };
        if let Some(read) = read_of_request(request) {
            self.state.send_modify(|s| rejected(s, model, read));
        } else {
            debug!(request, "the device rejected a request");
        }
        if !self.paid_old {
            self.refused(request);
        }
    }

    /// The device answered the model id request with an error or an empty reply: the model is
    /// not known and will not be named by this answer. The readings say so; a good reply that
    /// comes later still names the model and starts the init.
    ///
    /// On a later link, with the last link's model still shown (stale), the first such answer
    /// is not taken as the end of the matter: the model id is asked for once more and the
    /// readings stay stale meanwhile. If that answer fails too, the readings say so; if it is not
    /// answered, they say `NoReply` after their wait. They never stay stale for the link.
    fn model_unreadable(&mut self) {
        let remembered = self.state.borrow().model.is_some();
        if remembered && !self.model_retried {
            debug!("the model id request was answered without a model, asking once more");
            self.model_retried = true;
            self.queue.clear();
            self.queue.push_back(Request::ModelId);
            return;
        }
        debug!("the model id request was answered without a model");
        self.unrecognised = true;
        self.queue.clear();
        self.reply_due = None;
        self.state.send_modify(|s| adopt(s, None));
    }

    /// The model id reply: it names the model (first on this link) and starts the init.
    fn model_id(&mut self, id: &[u8]) {
        if self.model.is_some() {
            return;
        }
        if let Ok(Some(model)) = model_from_id(id) {
            self.model = Some(model);
            self.state.send_modify(|s| adopt(s, Some(model)));
            self.queue.clear();
            self.queue
                .extend(model.notifications.iter().map(|&g| Request::Register(g)));
            self.queue.extend(reads_for(model));
        } else {
            debug!("model id names no ported model");
            self.model_unreadable();
        }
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
        self.abandon_write();
        self.state.send_modify(|s| {
            s.link = link;
            s.make_stale(now);
        });
        self.commands.close();
        while let Ok(command) = self.commands.try_recv() {
            if let SessionCommand::Set(_, reply) = command {
                let _ = reply.send(Err(ApiError::NotConnected));
            }
        }
    }
}

/// Whether `command` is a read's reply or its error reply.
fn answers_a_read(command: u16) -> bool {
    Request::READS
        .iter()
        .any(|r| r.reply_command() == command || (r.command() | 0x0180) == command)
}

/// The reads of `model`, in the init order: firmware, battery, in-ear state, then what the model
/// has. The serial is never among them.
fn reads_for(model: &SennheiserModel) -> Vec<Request> {
    let has = Has::of(&model.caps);
    let mut reads = vec![
        Request::Firmware,
        Request::BatteryLevel,
        Request::BatteryStatus,
        Request::InEarState,
    ];
    let optional = [
        (has.anc, Request::AncStatus),
        (has.anti_wind || has.adaptive, Request::AncMode),
        (has.noise_level, Request::NoiseLevel),
        (has.audio_mode, Request::AudioMode),
        (has.eq, Request::EqBands),
        (has.bass_boost, Request::BassBoost),
        (has.crossfeed, Request::Crossfeed),
        (has.sidetone, Request::Sidetone),
        (has.comfort_call, Request::ComfortCall),
        (has.pause_on_transparency, Request::PauseOnTransparency),
        (has.on_head_detection, Request::OnHeadDetection),
        (has.smart_pause, Request::SmartPause),
        (has.auto_answer, Request::AutoAnswer),
        (has.auto_power_off, Request::AutoPowerOff),
        (has.codec, Request::Codec),
    ];
    reads.extend(
        optional
            .into_iter()
            .filter_map(|(wanted, request)| wanted.then_some(request)),
    );
    reads
}

/// The model id named `model` (or none): the snapshot takes its name, class and parts. A
/// device of the same model as on the last link keeps its readings, stale until read again.
fn adopt(s: &mut DeviceSnapshot, model: Option<&'static SennheiserModel>) {
    if let Some(model) = model {
        if s.model != Some(model.name) || s.sennheiser.is_none() {
            s.model = Some(model.name);
            s.class = Some(class(model));
            s.parts = parts(model);
            sennheiser_unreadable(s, &ReadError::NotReadYet);
        }
        s.settings = SettingsSupport::CliOnly;
    } else {
        s.model = None;
        s.class = None;
        s.parts = &[];
        s.settings = SettingsSupport::NotSupported;
        sennheiser_unreadable(s, &ReadError::ModelNotRecognised);
    }
}

async fn sleep_opt(until: Option<Instant>) {
    match until {
        Some(until) => sleep_until(until).await,
        None => std::future::pending().await,
    }
}
