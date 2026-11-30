// Ported from BudsLink (https://github.com/maniacx/BudsLink), soundcoreSocket.js (connect and first requests, _handleFrame :120-131, _handleState :133-171, _handleDualDevices :173-181), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Soundcore session: init, reads, pushes, confirmed writes, stale on drop.
//!
//! Behaviour ported from upstream:
//! - After the connect delay the session asks for the state (`01 01`). Once it arrives it asks
//!   for the LDAC setting (`01 7f`, models that have it) and then for the host list (`0b 01`,
//!   models with dual connection), 100 ms after the LDAC reply or 1500 ms after the state when
//!   the model has no LDAC. Requests are at least one TX gap (250 ms) apart.
//! - Pushes: the sound modes (`06 01`), and a state or LDAC reply nobody asked for.
//! - Host list pages count from 1; the list is published when its last page arrives.
//!
//! Our deviations (rule A5 and friends), not upstream:
//! - A reply we asked for is a `Snapshot`; every push, and a reply outside the wait after our
//!   request, is `Live`.
//! - With no state within the reply wait every reading is `Error(NoReply)`, except what a push
//!   already delivered; the session goes on listening, and a late state is read as any other.
//! - A frame that does not decode sets a typed `InvalidValue` on what it carried; a state of
//!   another length is `Unsupported` with the length. Nothing from a payload reaches a log.
//! - A refresh runs the init requests again, without the connect delay.
//! - A page of the host list that is not the next one expected discards the partial list.
//! - A write is sent once; 250 ms later the state is requested once, and the write is confirmed only
//!   when the state (or a sound-modes push) shows the value. No reply is `NotConfirmed`, never a retry.
//!   One write at a time; others wait in a short queue or are refused with `WritePending`.

use std::collections::VecDeque;
use std::convert::Infallible;
use std::time::Duration;

use dc_core::{Clock, Freshness, LinkState, ReadError};
use dc_protocol::soundcore::eq::EqBlock;
use dc_protocol::soundcore::frame::{Decoder, Direction, Frame, encode};
use dc_protocol::soundcore::messages::{Message, Request, SoundcoreHost, decode};
use dc_protocol::soundcore::models::SoundcoreModel;
use dc_transport::Link;
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, sleep_until};
use tracing::{Instrument as _, debug, info, info_span};

mod values;
mod write;

use self::values::{
    NoReply, NotBusy, apply_hosts, apply_layout_not_ported, apply_ldac, apply_sound_modes,
    apply_state, apply_undecodable, visit,
};
use self::write::PendingWrite;
use super::sony_v1::SessionEnd;
use super::{COMMAND_CAPACITY, SessionCommand};
use crate::soundcore::soundcore_unreadable;
use crate::{ApiError, DeviceSnapshot};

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

/// Why the session ends.
#[derive(Debug, Clone, Copy)]
enum Stop {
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
    /// How many states arrived on this link.
    state_count: u32,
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
    /// The equalizer block of the last state that decoded, which an equalizer write is built on.
    equalizer: Option<EqBlock>,
    /// The write in flight, if any.
    write: Option<PendingWrite>,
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
            state_count: 0,
            ldac_due: None,
            ldac_count: 0,
            hosts_due: None,
            partial_hosts: None,
            next_send_at: Instant::now(),
            initialised: false,
            equalizer: None,
            write: None,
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
        self.init().await?;
        self.idle().await
    }

    /// Link up. Whatever the caller seeded is not current until the device reports it on this
    /// link (rule A2), and a reading that said the device is not connected or that another app
    /// holds the channel is no longer true: it is "not read yet".
    fn start(&mut self) {
        let now = self.clock.now();
        let model = self.model;
        self.state.send_modify(|s| {
            s.link = LinkState::Connected { since: now };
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

    /// Asks for the state, then (once it came) for the LDAC setting and the host list, in the
    /// order and at the times upstream does. With no state within the reply wait every reading
    /// says so; the session listens on either way.
    async fn init(&mut self) -> Result<(), Stop> {
        let before = self.state_count;
        let due = self.request(&Request::GetState).await?;
        self.state_due = Some(due);
        if !self.pump_until(due, |s| s.state_count != before).await? {
            debug!("no state within the reply wait");
            self.state.send_modify(|s| visit(s, &mut NoReply));
            return Ok(());
        }
        let state_at = Instant::now();
        let timing = self.model.timing;
        if self.model.ldac {
            let before = self.ldac_count;
            let due = self.request(&Request::GetLdac).await?;
            self.ldac_due = Some(due);
            if self.pump_until(due, |s| s.ldac_count != before).await? {
                self.wait(Duration::from_millis(timing.devices_after_ldac_ms))
                    .await?;
            }
        } else {
            let at = state_at
                .checked_add(Duration::from_millis(timing.devices_without_ldac_ms))
                .unwrap_or(state_at);
            self.pump_until(at, |_| false).await?;
        }
        if self.model.dual_connection {
            let due = self.request(&Request::GetHosts).await?;
            self.hosts_due = Some(due);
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
            SessionCommand::Refresh => self.init().await,
            SessionCommand::Close => Err(Stop::Closed),
        }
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

    /// Sends one request, no sooner than the TX gap after the last one, with every frame that
    /// is waiting handled first. Returns when a reply stops counting as the reply to it.
    async fn request(&mut self, request: &Request) -> Result<Instant, Stop> {
        let gap_ends = self.next_send_at;
        self.pump_until(gap_ends, |_| false).await?;
        self.drain()?;
        while let Some(frame) = self.inbox.pop_front() {
            self.handle_frame(&frame);
        }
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
            Ok(bytes) => self
                .tx
                .send(bytes)
                .await
                .map(|()| due)
                .map_err(|_| Stop::LinkLost),
            Err(error) => {
                debug!(%error, "request not sent");
                Ok(sent_at)
            }
        }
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

    fn handle_frame(&mut self, frame: &Frame) {
        let model = self.model;
        match decode(frame, model) {
            Ok(Message::State(state)) => {
                let freshness = self.freshness(self.state_due);
                self.state_due = None;
                self.state_count = self.state_count.wrapping_add(1);
                self.initialised = true;
                self.state
                    .send_modify(|s| apply_state(s, model, &state, freshness));
                // an equalizer that does not decode is not a base for a write
                self.equalizer = state.equalizer.state().ok().map(|_| state.equalizer);
            }
            Ok(Message::StateLayoutNotPorted { len }) => {
                self.state_due = None;
                self.state_count = self.state_count.wrapping_add(1);
                self.initialised = true;
                self.equalizer = None;
                self.state
                    .send_modify(|s| apply_layout_not_ported(s, model, len));
            }
            Ok(Message::Ldac(raw)) => {
                let freshness = self.freshness(self.ldac_due);
                self.ldac_due = None;
                self.ldac_count = self.ldac_count.wrapping_add(1);
                self.state.send_modify(|s| apply_ldac(s, raw, freshness));
            }
            Ok(Message::SoundModes(pushed)) => {
                let freshness = Freshness::Live {
                    received_at: self.clock.now(),
                };
                self.state
                    .send_modify(|s| apply_sound_modes(s, &pushed, freshness));
            }
            Ok(Message::HostsPage {
                total,
                index,
                hosts,
            }) => {
                if let Some(list) = self.hosts_page(total, index, hosts) {
                    let freshness = self.freshness(self.hosts_due);
                    self.hosts_due = None;
                    self.state.send_modify(|s| apply_hosts(s, list, freshness));
                }
            }
            // Only the command: nothing from the payload goes to a log.
            Ok(Message::Unknown { command, len }) => debug!(command, len, "message not handled"),
            Err(_) => {
                debug!(command = frame.command, "message did not decode");
                self.state
                    .send_modify(|s| apply_undecodable(s, frame.command));
            }
        }
    }

    /// Adds a page to the list being assembled; the whole list once its last page is in. A page
    /// that is not the next one expected discards what was assembled.
    fn hosts_page(
        &mut self,
        total: u8,
        index: u8,
        hosts: Vec<SoundcoreHost>,
    ) -> Option<Vec<SoundcoreHost>> {
        let mut partial = if index == 1 {
            PartialHosts {
                total,
                next: 1,
                hosts: Vec::new(),
            }
        } else {
            self.partial_hosts.take()?
        };
        if partial.total != total || partial.next != index {
            debug!(total, index, "host page out of order; list discarded");
            return None;
        }
        partial.hosts.extend(hosts);
        partial.next = partial.next.saturating_add(1);
        if index == total {
            return Some(partial.hosts);
        }
        self.partial_hosts = Some(partial);
        None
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

#[cfg(test)]
mod tests;
