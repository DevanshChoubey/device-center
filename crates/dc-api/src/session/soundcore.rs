// Ported from BudsLink (https://github.com/maniacx/BudsLink), soundcoreSocket.js (connect and first requests, _handleFrame :120-131, _handleState :133-171, _handleDualDevices :173-181), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Soundcore session: init, reads, pushes, confirmed writes, stale on drop.
//!
//! Behaviour ported from upstream:
//! - After the connect delay the session asks for the state (`01 01`). Once it arrives it asks
//!   for the LDAC setting (`01 7f`, models that have it) and then for the host list (`0b 01`,
//!   models with dual connection): 100 ms after the LDAC reply, or 1500 ms after the state when
//!   LDAC has not answered by then (`_scheduleInitialDualRequest`, `soundcoreSocket.js:162-166`
//!   and `:125`), at once for a model that has no LDAC or reports it in the state. A model the
//!   wire guard does not list for the host list is not asked for it. Requests are at least one
//!   TX gap (250 ms) apart.
//! - Pushes: the sound modes (`06 01`), and a state or LDAC reply nobody asked for.
//! - Host list pages count from 1; the list is published when its last page arrives.
//!
//! Our deviations (rule A5 and friends), not upstream:
//! - A reply we asked for is a `Snapshot`; every push, and a reply outside the wait after our
//!   request, is `Live`.
//! - With no state within the reply wait every reading is `Error(NoReply)`, except what a push
//!   already delivered; the session goes on listening, and a late state is read as any other.
//!   An LDAC or host list request that is not answered within the reply wait sets that reading to
//!   `Error(NoReply)`; a host list that is discarded sets a typed `InvalidValue`. No reading
//!   stays "not read yet" for the whole link.
//! - A frame that does not decode sets a typed `InvalidValue` on what it carried; a state of
//!   another length is `Unsupported` with the length. Nothing from a payload reaches a log.
//! - A refresh runs the init requests again, without the connect delay.
//! - A page of the host list that is not the next one expected discards the partial list.
//! - A write is sent once; 250 ms later the state is requested, and the write is confirmed only
//!   when the state (or a sound-modes push) shows the value. A state that still has the old value is
//!   asked for again after 0.5, 1 and 2 s, within one reply wait: only the read is repeated. No reply is
//!   `NotConfirmed`, never a retry.
//!   One write at a time; others wait in a short queue or are refused with `WritePending`.
//! - A write waits out the TX gap and takes in every frame that is waiting before it is built,
//!   marked pending and sent, with no await between the three. Each state pays off one owed
//!   state request, oldest first (the one behind it takes the earlier forget time of the two,
//!   so a dropped reply is forgotten about 35 s after the drop, but writes heal only when the
//!   ghosts lapse: up to about 80 s after a drop). A write is decided only by the
//!   state that pays off its own read-back request, or by a sound-modes push that settles it;
//!   a state that pays off nothing updates the readings and decides nothing, and while a ghost
//!   (an entry the hand-over forgot early, until its natural forget time) is live no state
//!   confirms a write (brief amendment 3b). It ends
//!   `NotConfirmed` when its window closes first. Owed replies never hold or refuse a write.
//! - Silence check (our addition; see `watchdog`): 60 s with no frame while idle sends one host
//!   list request, on a model known to answer it at any time (`SoundcoreModel::silence_check`).
//! - Once the device reports a state layout that is not ported, a sound modes push does not make
//!   its readings writable again.

use std::collections::VecDeque;
use std::convert::Infallible;
use std::time::Duration;

use dc_core::{Clock, Freshness, LinkState, ReadError, Reading};
use dc_protocol::soundcore::eq::{EqBlock, Equalizer, HearingBytes};
use dc_protocol::soundcore::frame::{Decoder, Direction, Frame, encode};
use dc_protocol::soundcore::messages::{
    Message, Request, SoundModes, SoundcoreHost, State, decode,
};
use dc_protocol::soundcore::models::{SoundcoreModel, row, rows_a_state_may_name};
use dc_transport::Link;
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, sleep_until};
use tracing::{Instrument as _, debug, info, info_span};

mod mode_gap;
pub(crate) mod offer;
mod probe;
mod values;
mod write;

pub use self::mode_gap::noise_option_off;
#[cfg(feature = "testing")]
pub(crate) use self::values::apply_state as state_applied;

use self::values::{
    NoReply, NotBusy, apply_another_model, apply_hosts, apply_hosts_discarded,
    apply_hosts_no_reply, apply_layout_not_ported, apply_ldac, apply_ldac_no_reply,
    apply_sound_modes, apply_undecodable, modes_off, visit,
};
use self::write::PendingWrite;
use super::reading::first_read_over;
use super::sony_v1::SessionEnd;
use super::watchdog::{Watchdog, until};
use super::{COMMAND_CAPACITY, SessionCommand};
use crate::soundcore::{hosts_off, soundcore_identified, soundcore_unreadable};
use crate::{ApiError, DeviceSnapshot, Silence};

/// Drives one Soundcore device over `link` until the link closes or [`SessionCommand::Close`]
/// arrives (or every command sender is dropped).
///
/// `state` must already hold the device's id, name, model and class; the session publishes every
/// change to the readings and the link state through it. On return every value is stale and
/// queued writes are refused with [`ApiError::NotConnected`].
pub(crate) async fn run_soundcore(
    link: Link,
    model: &'static SoundcoreModel,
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

/// [`run_soundcore`] for a device that only its name points at `model`. Until a state names the model (its
/// `soundcore` readings are absent until then) the session sends one state request and nothing else, shows nothing of the
/// model, and ends when the answer is another one or does not come.
pub(crate) async fn run_maybe_soundcore(
    link: Link,
    model: &'static SoundcoreModel,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
) -> SessionEnd {
    let span = info_span!("session", device = %state.borrow().id.short());
    let unchecked = state.borrow().soundcore.is_none();
    let mut session = Session::new(link, model, clock, state, commands);
    session.unchecked = unchecked;
    session.run().instrument(span).await
}

/// Why a state named none of the rows a device tried as `model` may be.
fn not_named(model: &SoundcoreModel, body: &[u8]) -> String {
    let (len, expected) = (body.len(), model.layout.body_len);
    if model.layout.covers(body) {
        "its status names another model than its Bluetooth name does, so nothing of it is read or changed"
            .to_owned()
    } else {
        format!(
            "its status has a layout this app does not know ({len} bytes, expected {expected}), so nothing of it is read \
             or changed; a report made with dcx --trace-frames shows the layout"
        )
    }
}

/// How long a first state request waits before it is sent again (`OpenSCQ30` sends it up to three
/// times, 0.5 and 1 s apart, `packet_io_controller.rs:120-134`, b9d2bab; the wait here is longer).
const STATE_REPEAT: Duration = Duration::from_millis(1500);

/// How often the first state request of a link is repeated at most. It is a read; a write is never repeated (rule A5).
const STATE_REPEATS: u8 = 2;

/// Why the session ends.
#[derive(Debug, Clone, Copy)]
enum Stop {
    /// The device was tried by its name, and no state named the model.
    NotThisModel,
    /// The link closed.
    LinkLost,
    /// The owner asked to close, or dropped every command sender.
    Closed,
}

/// The host list being assembled from its pages.
#[derive(Debug)]
struct PartialHosts {
    total: u8,
    next: u8,
    hosts: Vec<SoundcoreHost>,
}

/// How long after its reply wait a state request stays owed, unless a reply paid off the request
/// before it: that one's earlier forget time is handed to the request behind it (brief
/// amendment 3), so a dropped reply is forgotten about 35 s after the drop however often the app
/// polls. RFCOMM is ordered and reliable, so a reply later than this is not a realistic event
/// (accepted residual risk, brief amendment 2).
const OWED_FORGOTTEN: Duration = Duration::from_secs(30);

/// A state request no state has paid off yet.
#[derive(Debug, Clone, Copy)]
struct Owed {
    /// Its place in the order the requests were sent, from 0 on this link.
    id: u64,
    /// When it stops being owed: [`OWED_FORGOTTEN`] after its reply wait, or the earlier time of
    /// the request before it when that one was paid off. `None` when that time cannot be
    /// represented: the request is then never forgotten.
    forgotten_at: Option<Instant>,
    /// [`OWED_FORGOTTEN`] after its own reply wait: when it would be forgotten with no
    /// hand-over. `None` as for `forgotten_at`.
    natural: Option<Instant>,
}

/// What a host list page makes of the list being assembled.
enum Page {
    /// The list goes on.
    Partial,
    /// The last page is in.
    Complete(Vec<SoundcoreHost>),
    /// The list is dropped.
    Discarded,
}

struct Session {
    rx: mpsc::Receiver<Vec<u8>>,
    tx: mpsc::Sender<Vec<u8>>,
    decoder: Decoder,
    /// Frames decoded from received bytes and not handled yet, in arrival order.
    inbox: VecDeque<Frame>,
    model: &'static SoundcoreModel,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
    /// When the reply to our last state request stops counting as a reply; `None` once it came.
    state_due: Option<Instant>,
    /// State requests sent on this link that no state has paid off yet, oldest first, each with
    /// the time it is forgotten. An expired one stays owed (its reply may still come) until
    /// [`OWED_FORGOTTEN`] after that: without request ids a dropped reply cannot be told from a
    /// late one, so counting alone would never recover.
    owed_states: VecDeque<Owed>,
    /// The id the next state request gets.
    next_owed_id: u64,
    /// The ids below this are paid off or forgotten before a later one was paid off.
    paid_upto: u64,
    /// Until when a ghost is live (brief amendment 3b): an entry whose forget time the hand-over
    /// shortened may still have its reply on the way, and that reply cannot be told from the
    /// reply to a write's own read-back. While a ghost is live no state confirms a write.
    ghost_until: Option<Instant>,
    /// Until when the reply of a quarantined write may still come (brief ruling 3b-d): that
    /// write owes no debt, but its own slightly late reply must not decide the next write.
    echo_until: Option<Instant>,
    /// How many sound-modes pushes settled a write that was pending (brief amendment 3a).
    push_settled: u32,
    /// How many states arrived on this link.
    state_count: u32,
    /// How often the state request may still be repeated: only before the first answer.
    state_repeats: u8,
    /// Whether only the device's name points at the model, and no state has named it yet.
    unchecked: bool,
    /// The same for the LDAC reply.
    ldac_due: Option<Instant>,
    ldac_count: u32,
    /// The same for the host list.
    hosts_due: Option<Instant>,
    partial_hosts: Option<PartialHosts>,
    /// The earliest the next request may go out (the TX gap).
    next_send_at: Instant,
    /// A state arrived on this link at least once.
    initialised: bool,
    /// The last state had a layout that is not ported, or named another model: a push does not make it readable.
    layout_not_ported: bool,
    /// The sound modes of the last state or push that decoded, which a noise control write is built on.
    sound_modes: Option<SoundModes>,
    /// The equalizer block of the last state that decoded, which an equalizer write is built on.
    equalizer: Option<EqBlock>,
    /// The same for a model whose write carries the hearing test alone, with why no write is built on that state.
    hearing: Option<(HearingBytes, Option<&'static str>)>,
    /// The noise control cycle byte of that state, for the half a write keeps as reported.
    cycle: Option<u8>,
    /// The write in flight, if any.
    write: Option<PendingWrite>,
    /// The silence timer: one host list request after 60 s with no frame (see [`probe`]).
    watchdog: Watchdog,
    /// Settings asked for while the session waited on the device, in order (bounded by
    /// [`COMMAND_CAPACITY`]). Refreshes are never held: a read is already under way.
    deferred: VecDeque<SessionCommand>,
}

impl Session {
    fn new(
        link: Link,
        model: &'static SoundcoreModel,
        clock: Clock,
        state: watch::Sender<DeviceSnapshot>,
        commands: mpsc::Receiver<SessionCommand>,
    ) -> Self {
        let now = clock.now();
        Self {
            rx: link.rx,
            tx: link.tx,
            decoder: Decoder::new(Direction::DeviceToHost),
            inbox: VecDeque::new(),
            model,
            clock,
            state,
            commands,
            state_due: None,
            owed_states: VecDeque::new(),
            ghost_until: None,
            echo_until: None,
            next_owed_id: 0,
            paid_upto: 0,
            push_settled: 0,
            state_count: 0,
            state_repeats: STATE_REPEATS,
            unchecked: false,
            ldac_due: None,
            ldac_count: 0,
            hosts_due: None,
            partial_hosts: None,
            next_send_at: Instant::now(),
            initialised: false,
            layout_not_ported: false,
            sound_modes: None,
            equalizer: None,
            hearing: None,
            cycle: None,
            write: None,
            watchdog: Watchdog::new(Instant::now(), now),
            deferred: VecDeque::new(),
        }
    }

    fn reply_wait(&self) -> Duration {
        Duration::from_millis(self.model.timing.reply_wait_ms)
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

    async fn serve(&mut self) -> Result<Infallible, Stop> {
        let delay = Duration::from_millis(self.model.timing.connect_delay_ms);
        self.wait(delay).await?;
        if self.unchecked {
            self.check().await?;
        } else {
            self.init().await?;
        }
        first_read_over(&self.state);
        self.idle().await
    }

    /// Link up. Whatever the caller seeded is not current until the device reports it on this
    /// link (rule A2), and a reading that said the device is not connected or that another app
    /// holds the channel is no longer true: it is "not read yet".
    fn start(&mut self) {
        let now = self.clock.now();
        let model = self.model;
        if self.unchecked {
            return;
        }
        self.state.send_modify(|s| {
            s.link = LinkState::Connected { since: now };
            s.awaiting_first_read = true;
            s.silence = Silence::Answering;
            if s.soundcore.is_none() {
                soundcore_unreadable(s, model, &ReadError::NotReadYet);
            } else {
                s.make_stale(now);
                visit(s, &mut NotBusy);
            }
        });
    }

    /// Waits `time`, handling frames and holding commands meanwhile.
    async fn wait(&mut self, time: Duration) -> Result<(), Stop> {
        let now = Instant::now();
        let deadline = now.checked_add(time).unwrap_or(now);
        self.pump_until(deadline, |_| false).await.map(|_| ())
    }

    /// Asks a device that only its name points at the model for the state, once.
    async fn check(&mut self) -> Result<(), Stop> {
        let due = self.request(&Request::GetState).await?;
        self.state_due = Some(due);
        self.pump_until(due, |s| s.state_count != 0).await?;
        if self.unchecked {
            info!(
                answered = self.state_count != 0,
                "the device did not name the model that its name points at"
            );
            return Err(Stop::NotThisModel);
        }
        self.after_state().await
    }

    /// A frame of a device that no state has named yet: only a state counts, whose serial number names one of the rows the
    /// device may be. A state of a length the row does not have is not read, and is said to be so.
    fn check_frame(&mut self, frame: &Frame) {
        if frame.command != 0x0101 {
            return;
        }
        for row in rows_a_state_may_name(self.model) {
            match decode(frame, row) {
                Ok(Message::State(state)) => {
                    self.identified_as(row);
                    self.state_read(*state);
                    return;
                }
                Ok(Message::StateLayoutNotPorted { len })
                    if row.is_named_by_serial(&frame.body) =>
                {
                    self.identified_as(row);
                    self.state_not_readable();
                    self.state
                        .send_modify(|s| apply_layout_not_ported(s, row, len));
                    return;
                }
                Ok(_) | Err(_) => {}
            }
        }
        self.state_count = self.state_count.wrapping_add(1);
        let reason = not_named(self.model, &frame.body);
        self.state
            .send_modify(|s| s.firmware = Reading::Unsupported { reason });
    }

    /// The state named `model`: the session is that model's from here.
    fn identified_as(&mut self, model: &'static SoundcoreModel) {
        self.unchecked = false;
        self.model = model;
        let now = self.clock.now();
        self.state.send_modify(|s| {
            soundcore_identified(s, model);
            s.link = LinkState::Connected { since: now };
        });
    }

    /// Waits for the state asked for until `due`. The first request of a link is repeated while nothing answers it: some
    /// earbuds do not take it right after the connection. Returns whether a state came.
    async fn await_state(&mut self, before: u32, due: Instant) -> Result<bool, Stop> {
        while self.state_count == 0 && self.state_repeats > 0 {
            let now = Instant::now();
            let repeat_at = now.checked_add(STATE_REPEAT).unwrap_or(now);
            if repeat_at >= due {
                break;
            }
            if self
                .pump_until(repeat_at, |s| s.state_count != before)
                .await?
            {
                return Ok(true);
            }
            self.ready().await?;
            if self.state_count != before {
                return Ok(true);
            }
            debug!("no state yet: asking again");
            self.state_repeats = self.state_repeats.saturating_sub(1);
            self.state_due = Some(self.send_now(&Request::GetState).await?);
        }
        self.pump_until(due, |s| s.state_count != before).await
    }

    /// Asks for the state, then (once it came) for the LDAC setting and the host list, in the
    /// order and at the times upstream does. With no state within the reply wait every reading
    /// says so; the session listens on either way. An LDAC or host list request that is not
    /// answered in its reply wait ends as `NoReply`.
    async fn init(&mut self) -> Result<(), Stop> {
        self.ldac_due = None;
        self.hosts_due = None;
        self.partial_hosts = None;
        let before = self.state_count;
        let due = self.request(&Request::GetState).await?;
        self.state_due = Some(due);
        if !self.await_state(before, due).await? {
            debug!("no state within the reply wait");
            self.state.send_modify(|s| visit(s, &mut NoReply));
            return Ok(());
        }
        self.after_state().await
    }

    /// The state came: asks for the LDAC setting and the host list of a model that has them.
    async fn after_state(&mut self) -> Result<(), Stop> {
        let state_at = Instant::now();
        let timing = self.model.timing;
        // a model that reports LDAC in its state is not asked again
        if self.model.ldac && self.model.layout.ldac.is_none() {
            let before = self.ldac_count;
            let due = self.request(&Request::GetLdac).await?;
            self.ldac_due = Some(due);
            // upstream asks for the host list 1500 ms after the state, and 100 ms after the LDAC
            // reply when that comes first
            let fallback = state_at
                .checked_add(Duration::from_millis(timing.devices_without_ldac_ms))
                .unwrap_or(state_at);
            if self
                .pump_until(due.min(fallback), |s| s.ldac_count != before)
                .await?
            {
                self.wait(Duration::from_millis(timing.devices_after_ldac_ms))
                    .await?;
            }
        }
        if self.model.dual_connection && hosts_off(self.model).is_none() {
            let due = self.request(&Request::GetHosts).await?;
            self.hosts_due = Some(due);
        }
        self.await_replies().await
    }

    /// Waits for the LDAC reply and the host list asked for, each up to its reply wait, and says
    /// `NoReply` on what did not come.
    async fn await_replies(&mut self) -> Result<(), Stop> {
        if let Some(deadline) = self.ldac_due.into_iter().chain(self.hosts_due).max() {
            self.pump_until(deadline, |s| s.ldac_due.is_none() && s.hosts_due.is_none())
                .await?;
        }
        let ldac = self.ldac_due.is_some();
        let hosts = self.hosts_due.is_some();
        if ldac || hosts {
            debug!(ldac, hosts, "no reply within the reply wait");
            self.state.send_modify(|s| {
                if ldac {
                    apply_ldac_no_reply(s);
                }
                if hosts {
                    apply_hosts_no_reply(s);
                }
            });
        }
        Ok(())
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
            // rule H6: only a model known to answer the probe at any time is asked
            let silence_due = self
                .watchdog
                .deadline()
                .filter(|_| self.model.silence_check);
            tokio::select! {
                chunk = self.rx.recv() => self.receive(chunk)?,
                command = self.commands.recv() => match command {
                    Some(command) => self.command(command).await?,
                    None => return Err(Stop::Closed),
                },
                () = until(silence_due) => self.watchdog_due().await?,
            }
        }
    }

    async fn command(&mut self, command: SessionCommand) -> Result<(), Stop> {
        match command {
            SessionCommand::Set(setting, reply) => self.set(setting, reply).await,
            SessionCommand::Refresh => self.init().await,
            SessionCommand::Allow(tried) => self.allow(tried).await,
            SessionCommand::Close => Err(Stop::Closed),
        }
    }

    /// Uses the other row of the model, if it has one.
    async fn allow(&mut self, tried: bool) -> Result<(), Stop> {
        if let Some(model) = row(self.model.id, tried) {
            self.model = model;
            self.init().await?;
        }
        Ok(())
    }

    /// Handles incoming frames until `done` or `deadline`. Returns whether `done` became true.
    /// A command that arrives meanwhile is answered or dropped at once, see [`Self::hold`].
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

    /// A command that arrived while waiting on the device. A setting is refused at once
    /// (`WritePending`) while a write is in flight, that is from its SET until it is answered;
    /// otherwise it is held, up to the queue bound, and runs after what the session is doing
    /// (a write still waiting out its gap included). A refresh is moot: a read is under way.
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
            Some(command @ (SessionCommand::Set(..) | SessionCommand::Allow(_))) => {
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

    /// A state arrived: it pays off the oldest request still owed. Requests forgotten by now
    /// are dropped first, so a reply never pays off one that no longer counts.
    ///
    /// The device answers in order, so a reply that arrives while an older request is still
    /// owed may belong to either. Whichever it is, the request behind cannot stay owed longer
    /// than the one paid off (brief amendment 3), or a dropped reply would stay owed as long
    /// as requests keep coming. A state that pays off nothing (every request it could answer
    /// is forgotten) is not an answer to anything sent: it updates the readings but never
    /// decides a write (brief amendment 3a, see `write.rs`).
    fn pay_off(&mut self) {
        self.owed();
        let Some(paid) = self.owed_states.pop_front() else {
            return;
        };
        self.paid_upto = paid.id.saturating_add(1);
        if let Some(next) = self.owed_states.front_mut() {
            let shortened = match (next.forgotten_at, paid.forgotten_at) {
                (Some(own), Some(handed)) if handed < own => Some(handed),
                (None, Some(handed)) => Some(handed),
                (Some(_) | None, _) => None,
            };
            if let Some(handed) = shortened {
                // Forgotten early: its reply may still come, and then it is a ghost until
                // the time it would have been forgotten (brief amendment 3b).
                next.forgotten_at = Some(handed);
                self.ghost_until = match (self.ghost_until, next.natural) {
                    (_, None) => Some(far_future()),
                    (Some(until), Some(natural)) => Some(until.max(natural)),
                    (None, Some(natural)) => Some(natural),
                };
            }
        }
    }

    /// Whether a ghost is live: no state confirms a write now (brief amendment 3b).
    fn ghost_live(&self) -> bool {
        self.ghost_until.is_some_and(|until| until > Instant::now())
    }

    /// Whether the short ghost of a quarantined write is live (brief ruling 3b-d).
    fn echo_live(&self) -> bool {
        self.echo_until.is_some_and(|until| until > Instant::now())
    }

    /// How many state replies are still owed: requests whose forget time has passed are
    /// dropped (an entry without one stays).
    fn owed(&mut self) -> usize {
        let now = Instant::now();
        self.owed_states
            .retain(|owed| owed.forgotten_at.is_none_or(|at| at > now));
        self.owed_states.len()
    }

    /// Takes in whatever has already arrived without waiting.
    fn drain(&mut self) -> Result<(), Stop> {
        loop {
            match self.rx.try_recv() {
                Ok(bytes) => self.receive(Some(bytes))?,
                Err(mpsc::error::TryRecvError::Empty) => return Ok(()),
                Err(mpsc::error::TryRecvError::Disconnected) => return Err(Stop::LinkLost),
            }
        }
    }

    /// Waits out the TX gap and takes in every frame that is waiting, so what comes next is built
    /// on the newest readings.
    async fn ready(&mut self) -> Result<(), Stop> {
        let gap_ends = self.next_send_at;
        self.pump_until(gap_ends, |_| false).await?;
        self.drain()?;
        while let Some(frame) = self.inbox.pop_front() {
            self.handle_frame(&frame);
        }
        Ok(())
    }

    /// Sends one request now: [`Self::ready`] has just run. Returns when a reply stops counting
    /// as the reply to it.
    async fn send_now(&mut self, request: &Request) -> Result<Instant, Stop> {
        let sent_at = Instant::now();
        let gap = Duration::from_millis(self.model.timing.tx_gap_ms);
        self.next_send_at = sent_at.checked_add(gap).unwrap_or(sent_at);
        let due = sent_at.checked_add(self.reply_wait()).unwrap_or(sent_at);
        let frame = match request.frame(self.model) {
            Ok(frame) => frame,
            Err(error) => {
                debug!(%error, "request not sent");
                return Ok(sent_at);
            }
        };
        match encode(Direction::HostToDevice, &frame) {
            Ok(bytes) => {
                if matches!(request, Request::GetState) {
                    // The queue holds only what can still be owed: a device that stops answering
                    // while the link stays up cannot make it grow without bound.
                    self.owed();
                    // An instant too far ahead to add to is never forgotten: the entry stays.
                    let forgotten_at = due.checked_add(OWED_FORGOTTEN);
                    let id = self.next_owed_id;
                    self.next_owed_id = id.saturating_add(1);
                    self.owed_states.push_back(Owed {
                        id,
                        forgotten_at,
                        natural: forgotten_at,
                    });
                }
                self.tx
                    .send(bytes)
                    .await
                    .map(|()| due)
                    .map_err(|_| Stop::LinkLost)
            }
            Err(error) => {
                debug!(%error, "request not sent");
                Ok(sent_at)
            }
        }
    }

    /// Sends one request, no sooner than the TX gap after the last one, with every frame that
    /// is waiting handled first. Returns when a reply stops counting as the reply to it.
    async fn request(&mut self, request: &Request) -> Result<Instant, Stop> {
        self.ready().await?;
        self.send_now(request).await
    }

    /// Whether a reply due at `due` still counts as the reply to our request.
    fn in_flight(due: Option<Instant>) -> bool {
        due.is_some_and(|due| Instant::now() < due)
    }

    fn freshness(&self, due: Option<Instant>) -> Freshness {
        let now = self.clock.now();
        if Self::in_flight(due) {
            Freshness::Snapshot { read_at: now }
        } else {
            Freshness::Live { received_at: now }
        }
    }

    /// A state came that this app reads: it is shown, and is the base of the next write.
    fn state_read(&mut self, state: State) {
        let freshness = self.freshness(self.state_due);
        self.state_due = None;
        self.state_count = self.state_count.wrapping_add(1);
        self.pay_off();
        self.initialised = true;
        self.layout_not_ported = false;
        self.show_state(&state, freshness);
        // an equalizer that does not decode is not a base for a write
        self.cycle = state.cycle;
        self.sound_modes = state.sound_modes;
        let off = write::hearing_off(&state);
        let hearing = state.equalizer.as_ref().and_then(Equalizer::hearing);
        self.hearing = hearing.map(|bytes| (bytes, off));
        self.equalizer = state
            .equalizer
            .and_then(Equalizer::into_block)
            .filter(|block| block.state().is_ok());
    }

    /// A state came that this app does not read: nothing it holds is a base for a write, nor is a later push.
    fn state_not_readable(&mut self) {
        self.state_due = None;
        self.state_count = self.state_count.wrapping_add(1);
        self.pay_off();
        self.initialised = true;
        self.layout_not_ported = true;
        self.sound_modes = None;
        self.equalizer = None;
        self.hearing = None;
        self.cycle = None;
    }

    fn handle_frame(&mut self, frame: &Frame) {
        self.heard();
        if self.unchecked {
            self.check_frame(frame);
            return;
        }
        let model = self.model;
        match decode(frame, model) {
            Ok(Message::State(state)) => self.state_read(*state),
            Ok(Message::StateLayoutNotPorted { len }) => {
                self.state_not_readable();
                self.state
                    .send_modify(|s| apply_layout_not_ported(s, model, len));
            }
            Ok(Message::StateOfAnotherModel) => {
                // never what it names: the serial number is the device's
                debug!("the state names another model than the service: not read");
                self.state_not_readable();
                self.state.send_modify(|s| apply_another_model(s, model));
            }
            Ok(Message::Ldac(raw)) => {
                let freshness = self.freshness(self.ldac_due);
                self.ldac_due = None;
                self.ldac_count = self.ldac_count.wrapping_add(1);
                self.state.send_modify(|s| apply_ldac(s, raw, freshness));
            }
            Ok(Message::SoundModes(pushed)) => self.apply_push(&pushed),
            Ok(Message::HostsPage {
                total,
                index,
                hosts,
            }) => match self.hosts_page(total, index, hosts) {
                Page::Partial => {}
                Page::Complete(list) => {
                    let freshness = self.freshness(self.hosts_due);
                    self.hosts_due = None;
                    self.state.send_modify(|s| apply_hosts(s, list, freshness));
                }
                Page::Discarded => {
                    self.hosts_due = None;
                    self.state.send_modify(|s| apply_hosts_discarded(s, index));
                }
            },
            // Only the command: nothing from the payload goes to a log.
            Ok(Message::Unknown { command, len }) => debug!(command, len, "message not handled"),
            Err(_) => {
                debug!(command = frame.command, "message did not decode");
                self.undecodable(frame.command);
            }
        }
    }

    /// A sound-modes push: it updates the readings and, when it settles the write in flight,
    /// counts as that write's confirmation (or refusal). Without a state that was read it does neither: the
    /// readings were never decoded, or no state has named the model yet, so it is no base for a write.
    fn apply_push(&mut self, pushed: &SoundModes) {
        let unnamed = self.model.layout.code_in_serial && !self.initialised;
        if self.layout_not_ported || unnamed {
            debug!(unnamed, "sound modes push ignored: no state was read");
            return;
        }
        let freshness = Freshness::Live {
            received_at: self.clock.now(),
        };
        let waiting = !self.settled();
        self.sound_modes = Some(*pushed);
        let model = self.model;
        self.state.send_modify(|s| {
            apply_sound_modes(s, pushed, freshness);
            if let Some(r) = s.soundcore.as_mut() {
                r.reported_off.noise_control = modes_off(model, pushed);
            }
        });
        if waiting && self.settled() {
            self.push_settled = self.push_settled.wrapping_add(1);
        }
    }

    /// A frame that did not decode: what it carried says so.
    fn undecodable(&mut self, command: u16) {
        match command {
            // an equalizer block that did not decode is not a base for a write either
            0x0101 => {
                // an answer to a state request all the same
                self.state_count = self.state_count.wrapping_add(1);
                self.pay_off();
                self.sound_modes = None;
                self.equalizer = None;
                self.hearing = None;
                self.cycle = None;
            }
            0x017F => self.ldac_due = None,
            0x0B01 => {
                self.hosts_due = None;
                self.partial_hosts = None;
            }
            _ => {}
        }
        let model = self.model;
        self.state
            .send_modify(|s| apply_undecodable(s, model, command));
    }

    /// Adds a page to the list being assembled: the whole list once its last page is in, a
    /// discard when the page is not the next one expected, or when the list has no pages.
    fn hosts_page(&mut self, total: u8, index: u8, hosts: Vec<SoundcoreHost>) -> Page {
        let partial = if index == 1 {
            Some(PartialHosts {
                total,
                next: 1,
                hosts: Vec::new(),
            })
        } else {
            self.partial_hosts.take()
        };
        let Some(mut partial) =
            partial.filter(|p| total != 0 && p.total == total && p.next == index)
        else {
            debug!(total, index, "host page out of order; list discarded");
            self.partial_hosts = None;
            return Page::Discarded;
        };
        partial.hosts.extend(hosts);
        partial.next = partial.next.saturating_add(1);
        if index == total {
            return Page::Complete(partial.hosts);
        }
        self.partial_hosts = Some(partial);
        Page::Partial
    }

    /// The session ends: every value turns stale, queued writes are refused.
    fn finish(&mut self, stop: Stop) {
        let now = self.clock.now();
        let link = match stop {
            Stop::NotThisModel => self.state.borrow().link,
            Stop::LinkLost => LinkState::Lost { at: now },
            Stop::Closed => LinkState::NotConnected {
                last_seen: Some(now),
            },
        };
        self.state.send_modify(|s| {
            s.awaiting_first_read = false;
            s.link = link;
            s.silence = Silence::Answering;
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
                SessionCommand::Refresh | SessionCommand::Allow(_) | SessionCommand::Close => {}
            }
        }
    }
}

#[cfg(test)]
mod tests;

/// An instant no ghost outlives.
fn far_future() -> Instant {
    Instant::now()
        .checked_add(Duration::from_hours(24 * 365))
        .unwrap_or_else(Instant::now)
}
