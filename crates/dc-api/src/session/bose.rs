// Ported from BudsLink (https://github.com/maniacx/BudsLink), boseBuds/boseBudsSocket.js
// (`postConnectInitialization` :48-53, `_processQueue` :60-87, `_completePendingRequest` :89-102,
// `_encodeBose` :104-114, `_handleMessage` :116-127, `_getConfiguration` :370-431,
// `_setNotificationByBlock` :433-455), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Bose session: init, reads, pushes, stale on drop.
//!
//! Behaviour ported from upstream:
//! - The init list: INIT on legacy models, the notification blocks, then one GET per reading the
//!   model lists. Requests go out one at a time through [`queue`]: the next waits for a frame
//!   with the same function id, or 250 ms.
//! - Every frame that arrives is handled, whether or not a request waits for it.
//!
//! Our deviations (plan calls 3, 4, 5), not upstream:
//! - A STATUS or RESULT for the function of the request in flight is a `Snapshot`; every other
//!   one (pushes, late replies) is `Live`.
//! - A GET with no reply within 250 ms leaves its reading `Error(NoReply)`; a late reply still
//!   applies.
//! - An ERROR frame for a GET in flight reads as `Unsupported`; the queue moves on at once.
//! - We never ask for the serial, audio-mode lists, buttons, routing or pairing mode, and we do
//!   not subscribe notification block 4.
//! - A frame that does not decode is logged by function id and changes nothing.
//! - A PROCESSING frame answers nothing, and a report that only repeats the one that settled the
//!   last write does not decide the next ([`echo`]).
//! - Silence check (our addition; see `watchdog`): 60 s with no frame while idle sends one battery
//!   request.
//! - A refresh re-sends the GET list (not INIT, not the notifications), and never while
//!   requests are still queued.

use std::collections::VecDeque;
use std::convert::Infallible;
use std::future::pending;
use std::time::Duration;

use dc_core::{Clock, Freshness, LinkState, ReadError};
use dc_protocol::bose::frame::{Decoder, Frame, Operator};
use dc_protocol::bose::guard::{read_off, write_off};
use dc_protocol::bose::messages::{
    Message, MessageError, Request, decode, encode_request, request_function,
};
use dc_protocol::bose::models::BoseModel;
use dc_protocol::bose::own::{FUNCTIONS, asked};
use dc_transport::Link;
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, sleep_until};
use tracing::{Instrument as _, debug, info, info_span, trace};

mod echo;
mod plan;
mod probe;
mod queue;
mod read_back;
pub(crate) mod values;
mod write;

use self::echo::Settled;
use self::queue::Queue;
use self::values::{
    Invalid, NoReply, NotBusy, NotRead, Stale, Unavailable, apply, battery_unnamed, field_of,
    visit, visit_field,
};
use self::write::{HOLD_MAX, PendingWrite, QueuedWrite};
use super::SessionCommand;
use super::reading::first_read_over;
use super::sony_v1::SessionEnd;
use super::watchdog::Watchdog;
use crate::bose_snapshot::{Has, bose_unreadable};
use crate::{ApiError, DeviceSnapshot, Silence};

/// Runs a Bose session over `link` until it ends.
///
/// `state` must already hold the device's id, name, model and class; the session publishes every
/// change to the readings and the link state through it. On return every value is stale and
/// queued writes are refused with [`ApiError::NotConnected`].
pub(crate) async fn run_bose(
    link: Link,
    model: &'static BoseModel,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
) -> SessionEnd {
    run_held(link, model, clock, state, commands, HOLD_MAX).await
}

/// [`run_bose`] with the hold limit of a queued write set by the caller (tests shorten it).
async fn run_held(
    link: Link,
    model: &'static BoseModel,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
    hold_max: Duration,
) -> SessionEnd {
    let span = info_span!("session", device = %state.borrow().id.short());
    Session::new(link, model, clock, state, commands, hold_max)
        .run()
        .instrument(span)
        .await
}

/// How a frame relates to the requests sent.
#[derive(Debug, Clone, Copy)]
struct Arrival {
    /// It answered the GET in flight.
    was_get: bool,
    /// It pays off a reply owed for an expired request: applied as `Live`, decides nothing.
    late: bool,
}

/// Why the session ends.
#[derive(Debug, Clone, Copy)]
enum Stop {
    /// The link closed.
    LinkLost,
    /// The owner asked to close, or dropped every command sender.
    Closed,
}

/// The GETs of the model, in upstream's order (`_getConfiguration`).
fn reads(model: &BoseModel) -> Vec<Request> {
    let has = Has::of(model);
    let mut out = vec![
        Request::GetFirmware,
        Request::GetBattery,
        Request::GetCharging,
    ];
    let optional = [
        (has.in_ear, Request::GetInEar),
        (has.eq, Request::GetEq),
        (has.anr, Request::GetAnr),
        (has.audio_mode, Request::GetAudioMode),
        (has.noise_cancelling, Request::GetCnc),
        (has.spatial, Request::GetSpatial),
        (has.multipoint, Request::GetMultipoint),
        (has.sidetone, Request::GetSidetone),
        (has.auto_answer, Request::GetAutoAnswer),
        (has.auto_pause, Request::GetAutoPause),
        (has.auto_transparency, Request::GetAutoTransparency),
        (has.voice_prompts, Request::GetVoicePrompts),
        (has.auto_power_off, Request::GetAutoPowerOff),
    ];
    out.extend(optional.into_iter().filter(|(on, _)| *on).map(|(_, r)| r));
    // What the wire guard turns off on this model is not asked for (its reading says why).
    out.retain(|r| read_off(model, request_function(r)).is_none());
    // What the device has if it answers.
    let own = FUNCTIONS.into_iter().map(Request::GetOwn);
    let by_answer = own.chain([Request::GetShortcut]);
    out.extend(by_answer.filter(|r| asked(model, request_function(r))));
    out
}

struct Session {
    rx: mpsc::Receiver<Vec<u8>>,
    tx: mpsc::Sender<Vec<u8>>,
    decoder: Decoder,
    /// Frames decoded and not handled yet, in arrival order.
    inbox: VecDeque<Frame>,
    model: &'static BoseModel,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
    queue: Queue,
    /// The last charging report, held until the level it belongs to arrives (plan call 9).
    charging: Option<bool>,
    /// The write in flight, if any.
    write: Option<PendingWrite>,
    /// A write accepted while requests were still queued: it is built from the readings, marked
    /// pending and sent together once the queue is idle.
    queued: Option<QueuedWrite>,
    /// How long a write may be held behind queued requests.
    hold_max: Duration,
    /// The report that settled the last write (see [`echo`]).
    settled: Option<Settled>,
    /// The silence timer: one battery request after 60 s with no frame (see [`probe`]).
    watchdog: Watchdog,
    /// The notification blocks the device accepted on this link (see [`read_back`]).
    subscribed: [u8; 4],
    /// A reading arrived on this link.
    initialised: bool,
}

impl Session {
    fn new(
        link: Link,
        model: &'static BoseModel,
        clock: Clock,
        state: watch::Sender<DeviceSnapshot>,
        commands: mpsc::Receiver<SessionCommand>,
        hold_max: Duration,
    ) -> Self {
        let watchdog = Watchdog::new(Instant::now(), clock.now());
        Self {
            rx: link.rx,
            tx: link.tx,
            decoder: Decoder::new(),
            inbox: VecDeque::new(),
            model,
            clock,
            state,
            commands,
            queue: Queue::default(),
            charging: None,
            write: None,
            queued: None,
            hold_max,
            settled: None,
            watchdog,
            subscribed: [0; 4],
            initialised: false,
        }
    }

    async fn run(mut self) -> SessionEnd {
        info!(model = self.model.name, "session started");
        self.start();
        let Err(stop) = self.serve().await;
        self.finish(stop);
        info!(?stop, "session ended");
        SessionEnd {
            initialised: self.initialised,
        }
    }

    /// Link up. Whatever the caller seeded is not current until the device reports it on this
    /// link (rule A2), and a reading that said the device is not connected or that another app
    /// holds the channel is no longer true: it is "not read yet".
    fn start(&mut self) {
        let now = self.clock.now();
        let model = self.model;
        self.state.send_modify(|s| {
            s.link = LinkState::Connected { since: now };
            s.awaiting_first_read = true;
            s.silence = Silence::Answering;
            if s.bose.is_none() {
                bose_unreadable(s, model, &ReadError::NotReadYet);
            } else {
                visit(s, &mut Stale(now));
                visit(s, &mut NotBusy);
            }
        });
    }

    /// Queues the init requests, then serves frames and commands until the session ends.
    async fn serve(&mut self) -> Result<Infallible, Stop> {
        if self.model.caps.legacy || self.model.caps.init {
            self.queue.push(Request::Init);
        }
        if write_off(self.model, request_function(&Request::Notifications)).is_none() {
            self.queue.push(Request::Notifications);
        }
        for request in reads(self.model) {
            self.queue.push(request);
        }
        loop {
            // Frames that arrived together are handled before anything is sent, so one that
            // came before a write's request cannot be taken for its report (review M1).
            while let Some(frame) = self.inbox.pop_front() {
                self.handle_frame(&frame);
            }
            if self.queue.is_idle() {
                first_read_over(&self.state);
            }
            if self.queued.is_some() && self.queue.is_idle() {
                self.start_queued().await?;
            }
            self.flush().await?;
            if !self.inbox.is_empty() {
                continue;
            }
            let deadline = [
                self.queue.deadline(),
                self.write.as_ref().and_then(PendingWrite::due),
                self.queued.as_ref().map(|q| q.deadline),
                self.silence_due(),
            ]
            .into_iter()
            .flatten()
            .min();
            tokio::select! {
                chunk = self.rx.recv() => self.receive(chunk)?,
                command = self.commands.recv() => match command {
                    Some(command) => self.command(command)?,
                    None => return Err(Stop::Closed),
                },
                () = async {
                    match deadline {
                        Some(at) => sleep_until(at).await,
                        None => pending().await,
                    }
                } => {
                    self.expire();
                    self.watchdog_due()?;
                }
            }
        }
    }

    /// Sends the next queued request if none is in flight. A request that cannot be built is
    /// logged and skipped.
    async fn flush(&mut self) -> Result<(), Stop> {
        while let Some(request) = self.queue.next() {
            match encode_request(&request, self.model) {
                Ok(bytes) => {
                    self.tx.send(bytes).await.map_err(|_| Stop::LinkLost)?;
                    let now = Instant::now();
                    self.queue.sent(request, now);
                    if let Some(write) = self.write.as_mut() {
                        // A GET now is the write's read-back: its answer decides the write.
                        self.queue.flight_is_the_writes();
                        write.sent(request, now);
                    }
                    return Ok(());
                }
                Err(error) => debug!(%error, "request not sent"),
            }
        }
        Ok(())
    }

    /// The request in flight ran out of time: a GET stays unanswered ("no reply"), though a late
    /// reply still applies.
    fn expire(&mut self) {
        let now = Instant::now();
        self.write_timed_out(now);
        self.hold_expired(now);
        let Some(flight) = self.queue.expire(now) else {
            return;
        };
        debug!(function = flight.function, "no reply within the queue time");
        if flight.is_get
            && let Some(field) = field_of(flight.function)
        {
            self.state
                .send_modify(|s| visit_field(s, field, &mut NoReply));
        }
    }

    fn command(&mut self, command: SessionCommand) -> Result<(), Stop> {
        match command {
            SessionCommand::Set(setting, reply) => self.set(setting, reply),
            // A read is already under way, or a write waits on the replies a read would race.
            SessionCommand::Refresh
                if !self.queue.is_idle() || self.write.is_some() || self.queued.is_some() => {}
            SessionCommand::Refresh => {
                for request in reads(self.model) {
                    self.queue.push(request);
                }
            }
            SessionCommand::Allow(_) => {}
            SessionCommand::Close => return Err(Stop::Closed),
        }
        Ok(())
    }

    fn receive(&mut self, chunk: Option<Vec<u8>>) -> Result<(), Stop> {
        let Some(bytes) = chunk else {
            return Err(Stop::LinkLost);
        };
        self.inbox.extend(self.decoder.push(&bytes));
        Ok(())
    }

    /// One frame: it releases the request in flight if it answers it, then it is applied
    /// whether or not anything waited for it.
    fn handle_frame(&mut self, frame: &Frame) {
        self.heard();
        // "Working on it": the answer is still to come (`captures/qc_headphones_1.0.6.txt`).
        if frame.operator == Operator::Processing {
            self.answer_is_coming(frame.function);
            return;
        }
        let decoded = decode(frame, self.model);
        if decoded.as_ref().is_ok_and(|m| self.is_repeat(m)) {
            return;
        }
        // A reply still owed for an expired request is paid off first, oldest first; such a frame
        // is applied as a `Live` reading and decides nothing (no request id to tell it apart).
        let at = Instant::now();
        let late = self.pays_write_debt(frame.function, at) || self.queue.pay(frame.function, at);
        let flight = if late {
            None
        } else {
            self.queue.release(frame.function)
        };
        let answered = matches!(frame.operator, Operator::Status | Operator::Result);
        let now = self.clock.now();
        let freshness = if flight.is_some() && answered {
            Freshness::Snapshot { read_at: now }
        } else {
            Freshness::Live { received_at: now }
        };
        let was_get = flight.is_some_and(|f| f.is_get);
        let message = match decoded {
            Ok(message) => message,
            Err(error) => {
                // Only the function: nothing from the payload goes to a log.
                debug!(
                    function = frame.function,
                    "message did not decode; nothing applied"
                );
                if was_get {
                    self.unreadable(frame.function, &error);
                }
                return;
            }
        };
        self.dispatch(
            frame.function,
            &message,
            freshness,
            Arrival { was_get, late },
        );
    }

    /// Acts on a decoded message: an error or a reading is applied, anything else is logged.
    fn dispatch(
        &mut self,
        function: u16,
        message: &Message,
        freshness: Freshness,
        arrival: Arrival,
    ) {
        let Arrival { was_get, late } = arrival;
        match message {
            Message::DeviceError { function, code } => {
                self.device_error(*function, *code, was_get, late);
            }
            Message::Notifications(blocks) => {
                debug!(?blocks, "notification blocks");
                self.subscribed = *blocks;
            }
            Message::Ignored {
                function,
                operator,
                len,
            }
            | Message::Unknown {
                function,
                operator,
                len,
            } => {
                debug!(function, ?operator, len, "message not handled");
                if was_get && let Some(field) = field_of(*function) {
                    self.state
                        .send_modify(|s| visit_field(s, field, &mut NotRead));
                }
            }
            Message::Firmware(_)
            | Message::Battery(_)
            | Message::Charging(_)
            | Message::InEar { .. }
            | Message::Eq(_)
            | Message::Anr(_)
            | Message::AudioMode(_)
            | Message::Cnc(_)
            | Message::Spatial(_)
            | Message::DualConnection(_)
            | Message::Sidetone(_)
            | Message::AutoAnswer(_)
            | Message::AutoPause(_)
            | Message::AutoTransparency(_)
            | Message::VoicePrompts(_)
            | Message::AutoPowerOff(_)
            | Message::Shortcut(_)
            | Message::Own(_) => {
                trace!(function, "reading applied");
                self.initialised = true;
                self.apply_report(message, freshness, late);
                self.battery_answered(message, freshness, was_get);
            }
        }
    }

    /// A battery reply that answered our GET: the parts it did not name are "not reported".
    fn battery_answered(&mut self, message: &Message, freshness: Freshness, was_get: bool) {
        if was_get
            && matches!(freshness, Freshness::Snapshot { .. })
            && let Message::Battery(records) = message
        {
            let model = self.model;
            self.state
                .send_modify(|s| battery_unnamed(s, model, records));
        }
    }

    /// A reply to a GET could not be decoded: its reading says so (never "not read yet").
    fn unreadable(&mut self, function: u16, error: &MessageError) {
        let (what, raw) = match *error {
            MessageError::TooShort { what, len } | MessageError::BadLength { what, len } => {
                (what, u32::try_from(len).unwrap_or(u32::MAX))
            }
            MessageError::OutOfRange { what, raw } => (what, raw.unsigned_abs()),
            MessageError::BadUtf8 { what } => (what, 0),
            MessageError::NotOnModel { .. } | MessageError::Frame(_) | MessageError::Refused(_) => {
                return;
            }
        };
        if let Some(field) = field_of(function) {
            self.state
                .send_modify(|s| visit_field(s, field, &mut Invalid { what, raw }));
        }
    }

    /// The device answered a function with an error: a pending write for it is not confirmed,
    /// and a GET it answered reads as unsupported.
    fn device_error(&mut self, function: u16, code: Option<u8>, was_get: bool, late: bool) {
        debug!(function, ?code, "the device reported an error");
        if !late {
            self.write_error(function);
        }
        if was_get && let Some(field) = field_of(function) {
            self.state
                .send_modify(|s| visit_field(s, field, &mut Unavailable));
        }
    }

    /// Applies a reading to the snapshot.
    fn apply_reading(&mut self, message: &Message, freshness: Freshness) {
        let model = self.model;
        let charging = &mut self.charging;
        self.state
            .send_modify(|s| apply(s, model, message, freshness, charging));
    }

    /// The session ends: every value turns stale and queued writes are refused.
    fn finish(&mut self, stop: Stop) {
        let now = self.clock.now();
        let link = match stop {
            Stop::LinkLost => LinkState::Lost { at: now },
            Stop::Closed => LinkState::NotConnected {
                last_seen: Some(now),
            },
        };
        self.state.send_modify(|s| {
            s.awaiting_first_read = false;
            s.link = link;
            s.silence = Silence::Answering;
            visit(s, &mut Stale(now));
        });
        self.abandon_write();
        if let Some(queued) = self.queued.take() {
            let _ = queued.reply.send(Err(ApiError::NotConnected));
        }
        self.commands.close();
        while let Ok(command) = self.commands.try_recv() {
            match command {
                SessionCommand::Set(_, reply) => {
                    let _ = reply.send(Err(ApiError::NotConnected));
                }
                SessionCommand::Refresh | SessionCommand::Allow(_) | SessionCommand::Close => {}
            }
        }
    }
}

#[cfg(test)]
mod tests;
