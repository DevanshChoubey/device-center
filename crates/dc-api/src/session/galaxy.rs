// Ported from BudsLink (https://github.com/maniacx/BudsLink), galaxyBudsSocket.js (processData
// :142-218, postConnectInitialization :220-222, _sendManagerInfo :692-696), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Galaxy Buds session, for every model: init, reads, pushes, confirmed writes, stale on drop.
//!
//! Every layout is decoded (`dc_protocol::galaxy::messages::decode`), so the session is the same
//! for all 13 models; what differs is what the model's status carries (a field it does not carry
//! is `Unsupported`, see `values`) and which form of noise control it has (the mode byte, ambient
//! sound on/off, or noise cancelling on/off, see below). Not tested on hardware except the Buds Pro.
//!
//! Behaviour ported from upstream:
//! - The one request at connect is the extended status, 0x61 with an empty payload
//!   (`postConnectInitialization`). The first extended status that arrives, whenever it does,
//!   releases the manager info 0x88 `[01 01 22]` once (`processData`, `_sendManagerInfo`).
//! - Not upstream: right after the manager info we ask once for the debug data, 0x26 with an
//!   empty payload, whose reply carries the firmware version (`GalaxyBudsClient` and Budsy ask for
//!   it on connect; see `dc_protocol::galaxy::guard::OTHER_SENT_IDS`). Its reply is a snapshot.
//!   `Request::frame` refuses it for a model whose reply is not decoded (the first Buds and the
//!   Buds3 and later, which do not answer it); it is then not sent, the manager info still is, and
//!   the firmware stays "not reported" unless a 0x68 push brings it.
//! - Pushes: 0x60 (battery and wear), 0x68 (firmware), 0x77 (noise control), 0x84 (ambient
//!   level), 0x90 (touch lock), 0x92 (touch options), and a 0x61 nobody asked for.
//! - 0x81 and 0x9B are handled upstream only for models without the mode byte
//!   (`_processAmbientMode`, `_processNCOnOff`): ambient sound on/off on the Buds and Buds+,
//!   noise cancelling on/off on the Buds Live. There they set the mode reading (on is that mode, off
//!   is Off) like a 0x77 does on the other models; on every other model they change nothing. A 0x77
//!   on a model without the mode byte changes nothing either.
//!
//! Our deviations (rule A5 and friends), not upstream:
//! - No silence check, unlike the other sessions (see `watchdog`): the Buds Pro never answer a 0x61
//!   (observed 2026-12-05) and say nothing while nothing changes, so a quiet link says nothing about
//!   them. They are connected until the link drops.
//! - Upstream also asks for the debug serial (0x29) after the first extended status. We never
//!   do: it returns serial numbers (plan call 6).
//! - 0x60 updates the batteries and the wear states; upstream parses it but only applies the
//!   wear (plan call 5).
//! - The extended status we asked for is a `Snapshot`; every push, and an extended status
//!   outside the 5 s after our request, is `Live`.
//! - With no extended status within 5 s every reading is `Error(NoReply)`, except what a push
//!   already delivered; the session goes on listening, and a late first extended status is read
//!   as any other.
//! - A bud at 0, or a case at 0 or above 100, is `Error(NotReported)`; a bud above 100 is
//!   `Error(InvalidValue)` (upstream shows these as disconnected or passes them on).
//! - A field the firmware does not send is `Unsupported`; a byte outside its range is
//!   `Error(InvalidValue)`, never clamped (plan calls 4 and 8).
//! - A frame that does not decode is logged by id and changes nothing.
//! - A write sends its SET once and then one 0x61, and counts only when the device acknowledges
//!   (0x42) or reports the value (plan call 1; see `write`). The Buds Pro answer every SET with a
//!   0x42 that names the value and never answer the 0x61 (observed 2026-12-05), so the 0x42 is what
//!   confirms a write there; it names its setting, so no owed reply or ghost below applies to it.
//!   After a connect they also send the same 0x61 five times in 4 s: a copy inside `RESENT` of the
//!   first leaves alone every setting reported since ([`Self::newer`](Session::newer)).
//!   It is never re-sent, there is one at a time, and a setting
//!   asked for while the init still waits for the first status is held until it arrives.
//! - Write ordering (rule A5): a write handles every frame already received (the channel and the
//!   decoded frames), and only then builds the SET from the readings, marks it pending and sends
//!   it. Owed replies never hold or refuse a write. A 0x61 has no identity on the wire, so the
//!   write is decided only by a report that comes after every 0x61 owed before its own is paid
//!   off (each extended status pays one, oldest first). Until then the debt-paying statuses and
//!   the update pushes (0x77, 0x84, 0x90, 0x92) are applied to every reading except the one the
//!   write waits on (they are not discarded, and none of them settles the write). A write the
//!   device does not answer in time ends `NotConfirmed`, and its own 0x61, if an older one was
//!   paid, stays owed for 5 s more. An owed 0x61 is forgotten 30 s after its window closed; when
//!   one is paid, the entry behind it takes the earlier forget time (the debt clock does not roll
//!   forward under polling). An entry forgotten before its natural time (expiry + 30 s) leaves a
//!   ghost until then (Amendment 3b): while one is live no status confirms a write, which ends
//!   `NotConfirmed` (the reading still updates), as its late reply cannot be told from the
//!   write's own. Quarantined statuses still pay off their entries (Ruling 3b-c), and a push
//!   (0x77, 0x84, 0x90, 0x92 are never replies to a request of ours) may still decide a write
//!   inside a ghost under the push rule. Forgiving a write's own 0x61 early leaves a ghost too.
//!   Residual: a device that drops one reply costs spurious `NotConfirmed` for writes for up to
//!   about 80 s after the drop (the heal bound the code gives); owed counts start at 0 on every
//!   link. A write that ends unanswered after a status was quarantined for it leaves a short
//!   ghost until its window end + 5 s (Ruling 3b-d), so its own slightly late reply cannot
//!   confirm the next write. Short ghosts never chain: a write held only by another write's short
//!   ghost ends `NotConfirmed` and leaves none (Ruling 3b-e).
//!   Residual (Ruling 3b-d): a write's own reply arriving later than its short ghost, behind a late
//!   ghost reply (two late replies in a row), is not told apart; and a run where every reply is one
//!   write slot late is indistinguishable from the honest run: after a single late ghost reply,
//!   back-to-back writes whose replies each come one slot late are each decided by the previous
//!   write's reply.
//! - Find my earbuds (0xA0, 0xA1) is not a setting and has no reading; see `find`. A start is
//!   refused unless both earbuds are known not to be worn, and the session stops the beeping when
//!   an earbud goes into an ear and before it closes.
//! - A refresh sends one 0x61 (never while another is in flight) and does not wait: the reply is
//!   handled like any frame. An unanswered refresh leaves every value as it was, each with the
//!   time it was read (rule A2).

use std::collections::VecDeque;
use std::convert::Infallible;
use std::time::Duration;

use dc_core::{Clock, Freshness, LinkState, ReadError};
use dc_protocol::galaxy::frame::{Decoder, Frame, Framing, encode};
use dc_protocol::galaxy::messages::{ExtendedStatus, Message, NoiseControl, Request, decode};
use dc_protocol::galaxy::models::GalaxyModel;
use dc_transport::Link;
use tokio::sync::mpsc::error::TryRecvError;
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, sleep_until};
use tracing::{Instrument as _, debug, info, info_span, trace};

mod find;
mod values;
mod write;

pub(crate) use self::values::{Stale, StaleKeepingWrites, visit_galaxy};

use self::find::{Beeping, overdue};
use self::values::{
    NoReply, NotBusy, apply_ambient_level, apply_extended, apply_firmware, apply_noise_control,
    apply_status_update, apply_touch, apply_touch_lock, pushed_mode, revision_of, trusted_charging,
    visit,
};
use self::write::{PendingWrite, keep_slot};
use super::sony_v1::SessionEnd;
use super::{COMMAND_CAPACITY, SessionCommand};
use crate::galaxy_snapshot::galaxy_unreadable;
use crate::{ApiError, DeviceSnapshot, Silence};

/// How long after its window closed an owed 0x61 is forgotten (RFCOMM is ordered and reliable).
const OWED_FORGET: Duration = Duration::from_secs(30);
/// How long after an extended status the same one again is the earbuds resending it, not news
/// (observed 2026-12-05 on a Galaxy Buds Pro: five copies in 4.0 s).
const RESENT: Duration = Duration::from_secs(5);
/// How long to wait for the extended status after asking (the wait Sony's session uses).
const REPLY_WAIT: Duration = crate::REPLY_WAIT;

/// Drives one Galaxy Buds Pro over `link` until the link closes or [`SessionCommand::Close`]
/// arrives (or every command sender is dropped).
///
/// `state` must already hold the device's id, name, model and class; the session publishes every
/// change to the readings and the link state through it. On return every value is stale and
/// queued writes are refused with [`ApiError::NotConnected`].
pub(crate) async fn run_galaxy(
    link: Link,
    model: &'static GalaxyModel,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
) -> SessionEnd {
    let span = info_span!("session", device = %state.borrow().id.short());
    Session::new(link, model, clock, state, commands)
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

struct Session {
    rx: mpsc::Receiver<Vec<u8>>,
    tx: mpsc::Sender<Vec<u8>>,
    framing: Framing,
    decoder: Decoder,
    /// Frames decoded from received bytes and not handled yet, in arrival order.
    inbox: VecDeque<Frame>,
    model: &'static GalaxyModel,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
    /// When the reply to our last 0x61 stops counting as a reply; `None` once it arrived.
    status_due: Option<Instant>,
    /// How many 0x61 we sent that no extended status has paid off yet, however long ago. A 0x61
    /// has no identity on the wire, so a reply that comes after its 5 s cannot be told from the
    /// answer to a later one: each extended status pays off one, oldest first, and a write
    /// carries the count it found as its gate. An expired request stays owed until a status
    /// pays it (a 0x61 the device pushed unasked pays one too: the wire cannot tell).
    status_owed: Vec<OwedStatus>,
    /// The sequence number the next 0x61 gets in `status_owed`.
    status_seq: u64,
    /// Ghosts (Amendment 3b): until when each owed 0x61 forgotten before its natural time could
    /// still be answered. While one is live no status confirms a write, as its late reply and
    /// the write's own cannot be told apart.
    ghosts: Vec<Instant>,
    /// Short ghosts left by writes that ended unanswered after a quarantine (Ruling 3b-d). They
    /// hold a write undecided like a ghost but never make it leave one (Ruling 3b-e).
    short_ghosts: Vec<Instant>,
    /// How many extended statuses arrived on this link.
    status_count: u32,
    /// The manager info went out on this link.
    manager_info_sent: bool,
    /// The revision of the last 0x61 of this link, `None` until one carried it. The 0x60 push has
    /// no revision of its own, and its charging byte means something only from a revision.
    revision: Option<u8>,
    /// An extended status arrived on this link at least once.
    initialised: bool,
    /// The write in flight, if any.
    write: Option<PendingWrite>,
    /// The last SET sent that no 0x42 answered.
    unacknowledged: Option<Request>,
    /// The last extended status that was news, and when it arrived.
    last_status: Option<(ExtendedStatus, Instant)>,
    /// The settings acknowledged or pushed since `last_status`, one request of each kind: a resent
    /// copy of that status is older than they are.
    newer: Vec<Request>,
    /// Settings asked for while the session waited on the device, in order (bounded by
    /// [`COMMAND_CAPACITY`]). Refreshes are never held: a read is already under way.
    deferred: VecDeque<SessionCommand>,
    beeping: Beeping,
}

impl Session {
    fn new(
        link: Link,
        model: &'static GalaxyModel,
        clock: Clock,
        state: watch::Sender<DeviceSnapshot>,
        commands: mpsc::Receiver<SessionCommand>,
    ) -> Self {
        let framing = Framing::of(&model.caps);
        Self {
            rx: link.rx,
            tx: link.tx,
            framing,
            decoder: Decoder::new(framing),
            inbox: VecDeque::new(),
            model,
            clock,
            state,
            commands,
            status_due: None,
            status_owed: Vec::new(),
            status_seq: 0,
            ghosts: Vec::new(),
            short_ghosts: Vec::new(),
            status_count: 0,
            manager_info_sent: false,
            revision: None,
            initialised: false,
            write: None,
            unacknowledged: None,
            last_status: None,
            newer: Vec::new(),
            deferred: VecDeque::new(),
            beeping: Beeping::default(),
        }
    }

    async fn run(mut self) -> SessionEnd {
        info!(model = self.model.name, "session started");
        self.start();
        let Err(stop) = self.serve().await;
        if matches!(stop, Stop::Closed) {
            self.stop_ringing_before_close().await;
        }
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
    /// link (rule A2), and a reading that said the device is not connected or that another app
    /// holds the channel is no longer true: it is "not read yet".
    fn start(&mut self) {
        let now = self.clock.now();
        let model = self.model;
        self.take_over_beeping();
        self.state.send_modify(|s| {
            s.link = LinkState::Connected { since: now };
            s.silence = Silence::Answering;
            if s.galaxy.is_none() {
                galaxy_unreadable(s, model, &ReadError::NotReadYet);
            } else {
                visit(s, &mut Stale(now));
                visit(s, &mut NotBusy);
            }
        });
    }

    /// Asks for the extended status and waits up to 5 s for it. With no reply every reading
    /// says so; the session listens on either way.
    async fn init(&mut self) -> Result<(), Stop> {
        let before = self.status_count;
        let deadline = self.request_status().await?;
        if !self
            .pump_until(deadline, |s| s.status_count != before)
            .await?
        {
            debug!("no extended status within 5 s");
            self.state.send_modify(|s| visit(s, &mut NoReply));
        }
        Ok(())
    }

    /// Sends one 0x61; returns when a status stops counting as its reply.
    async fn request_status(&mut self) -> Result<Instant, Stop> {
        let sent_at = Instant::now();
        let due = sent_at.checked_add(REPLY_WAIT).unwrap_or(sent_at);
        self.status_due = Some(due);
        self.forget_expired_statuses();
        let forget = due.checked_add(OWED_FORGET).unwrap_or(due);
        self.status_owed.push(OwedStatus {
            seq: self.status_seq,
            forget,
            natural: forget,
        });
        self.status_seq = self.status_seq.wrapping_add(1);
        self.send(&Request::ExtendedStatus).await?;
        Ok(due)
    }

    /// Owed 0x61 older than their forget time are dropped (a reply that late is not realistic).
    pub(super) fn forget_expired_statuses(&mut self) {
        let now = Instant::now();
        for owed in &self.status_owed {
            if owed.forget <= now && owed.natural > now {
                self.ghosts.push(owed.natural);
            }
        }
        self.status_owed.retain(|owed| owed.forget > now);
        self.ghosts.retain(|until| *until > now);
        self.short_ghosts.retain(|until| *until > now);
    }

    /// Whether a ghost is live: a reply may be a forgotten read's, so no status confirms a write.
    fn quarantined(&self) -> bool {
        let now = Instant::now();
        self.ghosts
            .iter()
            .chain(&self.short_ghosts)
            .any(|until| *until > now)
    }

    /// Whether a forgotten read's ghost (not a write's short one) is live (Ruling 3b-e).
    fn read_ghost_live(&self) -> bool {
        let now = Instant::now();
        self.ghosts.iter().any(|until| *until > now)
    }

    /// Whether a 0x61 we sent may still be answered.
    fn status_in_flight(&self) -> bool {
        self.status_due.is_some_and(|due| Instant::now() < due)
    }

    /// Handles commands and incoming frames until the session ends.
    async fn idle(&mut self) -> Result<Infallible, Stop> {
        loop {
            if let Some(frame) = self.inbox.pop_front() {
                self.handle_frame(frame).await?;
                continue;
            }
            if let Some(command) = self.deferred.pop_front() {
                self.command(command).await?;
                continue;
            }
            let stop_due = self.stop_due();
            tokio::select! {
                chunk = self.rx.recv() => self.receive(chunk)?,
                command = self.commands.recv() => match command {
                    Some(command) => self.command(command).await?,
                    None => return Err(Stop::Closed),
                },
                () = overdue(stop_due) => self.stop_overdue(),
            }
        }
    }

    async fn command(&mut self, command: SessionCommand) -> Result<(), Stop> {
        match command {
            SessionCommand::Set(setting, reply) => self.set(setting, reply).await,
            // No status yet on this link: ask as the init does.
            SessionCommand::Refresh if !self.initialised => self.init().await,
            SessionCommand::Refresh if self.status_in_flight() => Ok(()),
            SessionCommand::Refresh => self.request_status().await.map(|_| ()),
            SessionCommand::Close => Err(Stop::Closed),
        }
    }

    /// Handles everything already received: every chunk waiting in the channel, then every
    /// decoded frame, in arrival order. Nothing is waited for. A write calls this right before it
    /// is built, so that no frame the device sent before our SET can be read after it.
    async fn drain(&mut self) -> Result<(), Stop> {
        loop {
            match self.rx.try_recv() {
                Ok(chunk) => self.receive(Some(chunk))?,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => self.receive(None)?,
            }
        }
        while let Some(frame) = self.inbox.pop_front() {
            self.handle_frame(frame).await?;
        }
        Ok(())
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
                self.handle_frame(frame).await?;
                continue;
            }
            let stop_due = self.stop_due();
            tokio::select! {
                chunk = self.rx.recv() => self.receive(chunk)?,
                command = self.commands.recv() => self.stop_or_hold(command).await?,
                () = overdue(stop_due) => self.stop_overdue(),
                () = sleep_until(deadline) => return Ok(false),
            }
        }
    }

    /// A command that arrived while waiting on the device. A setting is refused at once while a
    /// write waits (one at a time, never queued behind another write); otherwise it is held
    /// until the session is idle. A refresh is moot: a read is under way.
    fn hold(&mut self, command: Option<SessionCommand>) -> Result<(), Stop> {
        match command {
            None | Some(SessionCommand::Close) => Err(Stop::Closed),
            Some(SessionCommand::Set(_, reply)) if self.write.is_some() => {
                let _ = reply.send(Err(ApiError::WritePending));
                Ok(())
            }
            Some(SessionCommand::Set(_, reply)) if self.deferred.len() >= COMMAND_CAPACITY => {
                // The held-back queue is full (bounded, rule D2).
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

    /// Sends a request after checking it against the model. A request that cannot be built is
    /// logged and not sent.
    async fn send(&mut self, request: &Request) -> Result<(), Stop> {
        let frame = match request.frame(self.model) {
            Ok(frame) => frame,
            Err(error) => {
                debug!(%error, "request not sent");
                return Ok(());
            }
        };
        match encode(self.framing, &frame) {
            Ok(bytes) => self.tx.send(bytes).await.map_err(|_| Stop::LinkLost),
            Err(error) => {
                debug!(%error, "request not sent");
                Ok(())
            }
        }
    }

    async fn handle_frame(&mut self, frame: Frame) -> Result<(), Stop> {
        match decode(&frame, self.model) {
            Ok(Message::ExtendedStatus(status)) => self.apply_status(&status).await?,
            Ok(message) => self.apply(message),
            // Only the id: nothing from the payload goes to a log, and nothing is applied.
            Err(_) => debug!(id = frame.id, "message did not decode; nothing changed"),
        }
        self.stop_ringing_if_worn().await
    }

    /// An extended status: our reply (`Snapshot`) inside the 5 s after our request, else a push
    /// (`Live`). The first one on a link releases the manager info.
    async fn apply_status(&mut self, status: &ExtendedStatus) -> Result<(), Stop> {
        let now = self.clock.now();
        let freshness = if self.status_in_flight() {
            Freshness::Snapshot { read_at: now }
        } else {
            Freshness::Live { received_at: now }
        };
        self.forget_expired_statuses();
        // A status pays off the oldest owed 0x61. It is a debt of the write in flight when that
        // request was sent before the write's own 0x61: then it is not the write's answer.
        let debt = self.debt() > 0;
        // A status that pays off no owed 0x61 is old (Amendment 3a): its request was forgotten.
        // So is one that comes while a ghost is live: it may be a forgotten read's (Amendment 3b).
        let old =
            !debt && self.write.is_some() && (self.status_owed.is_empty() || self.quarantined());
        self.note_quarantine(old);
        if !self.status_owed.is_empty() {
            let paid = self.status_owed.remove(0);
            // The debt clock does not roll forward: the entry now at the front is forgotten no
            // later than the paid one would have been (Amendment 3).
            if let Some(next) = self.status_owed.first_mut() {
                next.forget = next.forget.min(paid.forget);
            }
        }
        // Whatever else is owed, a status that arrives answers the last request, unless it pays
        // a request older than the write in flight's own: that one is still to come.
        if !debt {
            self.status_due = None;
        }
        self.status_count = self.status_count.wrapping_add(1);
        self.initialised = true;
        self.revision = revision_of(status);
        let model = self.model;
        let keep = self.left_alone(status, debt, old);
        if debt {
            debug!("extended status pays an older 0x61: applied except the write's own reading");
            if let Some(write) = self.write.as_mut() {
                write.paid = true;
            }
        }
        self.modify(&keep, |s| {
            apply_extended(s, model, status, freshness);
        });
        if !self.manager_info_sent {
            self.manager_info_sent = true;
            self.send(&Request::ManagerInfo).await?;
            // Once per link, for the firmware version (GalaxyBudsClient and Budsy ask on connect).
            // Not sent to a model whose reply is not decoded (`Request::frame` refuses it). With
            // no reply the firmware stays "not reported".
            self.send(&Request::AllData).await?;
        }
        Ok(())
    }

    /// The settings an extended status does not change: the write in flight's when the status is
    /// not its answer, and every one reported since when the status is a resent copy.
    fn left_alone(&mut self, status: &ExtendedStatus, debt: bool, old: bool) -> Vec<Request> {
        if old {
            debug!("extended status pays no owed 0x61: applied except the write's own reading");
        }
        let mut keep: Vec<Request> = self
            .pending_request()
            .filter(|_| debt || old)
            .into_iter()
            .collect();
        if self.is_resent(status) {
            keep.extend(self.newer.iter().cloned());
        }
        keep
    }

    /// Whether `status` is a copy of the last one, resent by the earbuds. If it is news it becomes
    /// the last one, and nothing is newer than it.
    fn is_resent(&mut self, status: &ExtendedStatus) -> bool {
        let now = Instant::now();
        if let Some((last, at)) = &self.last_status
            && last == status
            && now.duration_since(*at) < RESENT
        {
            return true;
        }
        self.last_status = Some((*status, now));
        self.newer.clear();
        false
    }

    /// Notes that the device reported the setting `request` writes (only its kind matters).
    fn note_newer(&mut self, request: Request) {
        let kind = std::mem::discriminant(&request);
        self.newer.retain(|r| std::mem::discriminant(r) != kind);
        self.newer.push(request);
    }

    /// A status held back by a live ghost marks the write in flight (Ruling 3b-d).
    fn note_quarantine(&mut self, old: bool) {
        if old
            && self.read_ghost_live()
            && let Some(write) = self.write.as_mut()
        {
            write.quarantined = true;
        }
    }

    /// How many owed 0x61 were sent before the write in flight's own: the statuses that pay them
    /// off come before the answer to the write and are not it. 0 with no write in flight.
    fn debt(&self) -> usize {
        let Some(write) = &self.write else {
            return 0;
        };
        let now = Instant::now();
        self.status_owed
            .iter()
            .filter(|owed| owed.seq < write.start_seq && owed.forget > now)
            .count()
    }

    /// Whether the write in flight still waits for a status that pays off an older 0x61: until
    /// then no push decides it.
    fn holds_pushes(&self) -> bool {
        self.debt() > 0
    }

    /// The request of the write in flight.
    fn pending_request(&self) -> Option<Request> {
        self.write.as_ref().map(PendingWrite::request)
    }

    /// Changes the snapshot with `change`; the readings the requests in `keep` write are left as
    /// they were, so a report that predates them does not settle or undo one.
    fn modify(&self, keep: &[Request], change: impl FnOnce(&mut DeviceSnapshot)) {
        self.state.send_modify(|s| {
            let before = if keep.is_empty() {
                None
            } else {
                s.galaxy.clone()
            };
            change(s);
            if let (Some(before), Some(now)) = (before.as_ref(), s.galaxy.as_mut()) {
                for request in keep {
                    keep_slot(now, before, request);
                }
            }
        });
    }

    /// A push or reply other than the extended status.
    fn apply(&mut self, message: Message) {
        let keep = self
            .pending_request()
            .filter(|_| self.holds_pushes() && is_held_push(&message));
        if let Some(request) = pushed_setting(self.model, &message) {
            self.note_newer(request);
        }
        self.apply_message(message, keep.as_slice());
    }

    /// Applies a message to the readings; with `keep` the reading of that write is left alone.
    fn apply_message(&mut self, message: Message, keep: &[Request]) {
        let freshness = Freshness::Live {
            received_at: self.clock.now(),
        };
        let model = self.model;
        let pushed = pushed_mode(model, &message);
        match message {
            // Handled by `apply_status`.
            Message::ExtendedStatus(_) => {}
            Message::Status(update) => {
                let update = trusted_charging(model, self.revision, update);
                self.state
                    .send_modify(|s| apply_status_update(s, model, update, freshness));
            }
            Message::NoiseControl(mode) => self.apply_mode_push(mode, keep, freshness),
            Message::AmbientLevel(level) => self.modify(keep, |s| {
                apply_ambient_level(s, model, level, freshness);
            }),
            Message::TouchLock(locked) => self.modify(keep, |s| {
                apply_touch_lock(s, model, locked, freshness);
            }),
            Message::Touch(raw) => self.modify(keep, |s| apply_touch(s, model, raw, freshness)),
            Message::Firmware(version) => self
                .state
                .send_modify(|s| apply_firmware(s, version, freshness)),
            // The reply to our request: a snapshot, like the reply to our 0x61.
            Message::FirmwareRead(version) => {
                let read = Freshness::Snapshot {
                    read_at: self.clock.now(),
                };
                self.state.send_modify(|s| apply_firmware(s, version, read));
            }
            Message::AmbientOn(_) | Message::NoiseReduction(_) => {
                self.apply_on_off_push(pushed, keep, freshness);
            }
            Message::FindStopped => {
                debug!("the earbuds stopped beeping");
                self.beeping_stopped();
            }
            Message::Ack { id, value } => self.apply_ack(id, &value, freshness),
            Message::Unknown { id, len } => debug!(id, len, "message not handled"),
        }
    }

    /// An acknowledgement. Only the id is logged.
    fn apply_ack(&mut self, id: u8, value: &[u8], freshness: Freshness) {
        let taken = self.acknowledge(id, value, freshness);
        trace!(id, taken, "acknowledgement");
    }

    /// The mode byte exists on some models only: a 0x77 from another is not read.
    fn apply_mode_push(&mut self, mode: NoiseControl, keep: &[Request], freshness: Freshness) {
        let model = self.model;
        if model.caps.noise_control {
            self.modify(keep, |s| apply_noise_control(s, model, mode, freshness));
        } else {
            debug!("noise control push of a model without it ignored");
        }
    }

    /// The on/off push of ambient sound or noise cancelling: read as the mode byte only on a
    /// model that has no mode byte of its own.
    fn apply_on_off_push(
        &mut self,
        pushed: Option<NoiseControl>,
        keep: &[Request],
        freshness: Freshness,
    ) {
        let model = self.model;
        if let Some(mode) = pushed {
            self.modify(keep, |s| apply_noise_control(s, model, mode, freshness));
        } else {
            debug!("on/off push of a model with the mode byte ignored");
        }
    }

    /// The session ends: every value turns stale, a write in flight is not confirmed, queued
    /// writes are refused.
    fn finish(&mut self, stop: Stop) {
        self.leave_beeping();
        let now = self.clock.now();
        let link = match stop {
            Stop::LinkLost => LinkState::Lost { at: now },
            Stop::Closed => LinkState::NotConnected {
                last_seen: Some(now),
            },
        };
        self.state.send_modify(|s| {
            s.link = link;
            s.silence = Silence::Answering;
            visit(s, &mut Stale(now));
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

#[cfg(test)]
mod tests;

/// The pushes a write in flight holds while it waits for the answer to its own 0x61.
fn is_held_push(message: &Message) -> bool {
    matches!(
        message,
        Message::NoiseControl(_)
            | Message::AmbientOn(_)
            | Message::NoiseReduction(_)
            | Message::AmbientLevel(_)
            | Message::TouchLock(_)
            | Message::Touch(_)
    )
}

/// The setting a push reports, as the request that writes it. An on/off push (0x81, 0x9B) reports
/// the noise control mode only on a model whose noise control it is (see [`pushed_mode`]).
fn pushed_setting(model: &GalaxyModel, message: &Message) -> Option<Request> {
    match message {
        Message::NoiseControl(mode) if model.caps.noise_control => {
            Some(Request::SetNoiseControl(*mode))
        }
        Message::AmbientOn(_) | Message::NoiseReduction(_) => {
            pushed_mode(model, message).map(Request::SetNoiseControl)
        }
        Message::AmbientLevel(level) => Some(Request::SetAmbientLevel(*level)),
        Message::TouchLock(locked) => Some(Request::SetTouchLock(*locked)),
        Message::Touch(raw) => Some(Request::SetTouch(*raw)),
        Message::NoiseControl(_)
        | Message::ExtendedStatus(_)
        | Message::Status(_)
        | Message::Firmware(_)
        | Message::FirmwareRead(_)
        | Message::FindStopped
        | Message::Ack { .. }
        | Message::Unknown { .. } => None,
    }
}

/// An owed 0x61: its number in the order sent, and when it is forgotten.
#[derive(Debug)]
struct OwedStatus {
    seq: u64,
    forget: Instant,
    /// When it would be forgotten with no hand-over: its expiry plus [`OWED_FORGET`]. An entry
    /// forgotten before that leaves a ghost (Amendment 3b).
    natural: Instant,
}
