// Ported from BudsLink (https://github.com/maniacx/BudsLink), googleBuds/googleBudsSocket.js
// (the packet loop :55-211, the subscriptions :222-244, the read chain :90-196, the client error
// :498-508), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Pixel Buds session: channel, init chain, reads, pushes, stale on drop.
//!
//! Behaviour ported from upstream:
//! - We send nothing at connect. The buds volunteer a software-info response whose channel id
//!   (one of the six candidates) is the Maestro channel; it also carries the firmware versions
//!   (`googleBudsSocket.js:55-70`, `:214-220`).
//! - On that channel we subscribe runtime info (call id 1) and settings changes
//!   (`:222-244`). The first runtime-info push starts the reads, one at a time, each after the
//!   previous reply: gesture loop (call id 3), ANC state (2), volume EQ (5), current EQ (6) and
//!   last saved EQ (7) (`:90-93`, `:106-187`).
//!
//! Our deviations (rule A5 and friends), not upstream:
//! - A server stream we did not open is left alone. Upstream answers it with a `CLIENT_ERROR`
//!   (`:210-211`), which ends the subscription of another program.
//! - The settings changes are subscribed with call id 0, see [`SETTINGS_CALL_ID`].
//! - Silence check: after 60 s without a frame, one battery request (see `probe`).
//! - With no software info within 5 s every reading is `Error(NoReply)`. The session goes on
//!   listening, and a late software info starts the chain as any other (plan call 2).
//! - Each read waits at most 3 s. With no reply that reading is `Error(NoReply)` and the chain
//!   goes on. Upstream has no read timeout and would stall (plan call 3).
//! - With no battery in a runtime push within 3 s of the subscriptions the battery is
//!   `Error(NoReply)`. Each push replaces all three parts (plan call 8).
//! - A reply is accepted only while its call id is the one awaited; an answer to anything else
//!   is dropped, and so is one that arrives after its wait ran out: the next read of that setting
//!   has a new call id.
//! - A refresh runs the five reads again. The battery is push-only and is not asked again.
//! - A setting asked for while the init or a refresh is reading is held until it ends.
//! - A frame or message that does not decode is logged by kind and changes nothing.

use std::collections::VecDeque;
use std::convert::Infallible;
use std::time::Duration;

use dc_core::{Clock, Freshness, LinkState, ReadError, Reading};
use dc_protocol::pixel::hdlc::{Channel, Decoder};
use dc_protocol::pixel::messages::{
    GestureLoop, Inbound, Request, SettingId, classify, decode_firmware, decode_runtime_info,
    decode_setting, decode_settings_change,
};
use dc_protocol::pixel::models::PixelModel;
use dc_protocol::pixel::rpc::{self, PacketType, RpcPacket, Status};
use dc_transport::Link;
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, sleep_until};
use tracing::{Instrument as _, debug, error, info, info_span, trace};

mod probe;
mod values;
mod write;

pub(crate) use self::write::request_for;
use self::write::{FIRST_WRITE_CALL_ID, PendingWrite};

use self::values::{
    AskedAgain, NewLink, NoReply, apply_battery, apply_change, apply_firmware, apply_gap,
    apply_no_reply, apply_runtime_refused, apply_value, not_reported, refused, setting_name,
    status_number, undecodable, visit,
};
use super::reading::first_read_over;
use super::sony_v1::SessionEnd;
use super::watchdog::Watchdog;
use super::{COMMAND_CAPACITY, SessionCommand};
use crate::pixel_snapshot::{Stale, Visit as _, pixel_unreadable};
use crate::{ApiError, DeviceSnapshot, Silence};

/// How long to wait for the buds' software info before every reading says there was no reply.
const CHANNEL_WAIT: Duration = Duration::from_secs(5);
/// How long to wait for one read reply, and for the first runtime info (upstream's refresh
/// timeout, `googleBudsSocket.js:27`).
const READ_WAIT: Duration = Duration::from_secs(3);
/// The call id of the runtime-info subscription (`googleBudsSocket.js:18`).
const RUNTIME_CALL_ID: u32 = 1;
/// The call id of the settings-change subscription. Upstream's is 4 (`googleBudsSocket.js:21`), and a
/// Pixel Buds Pro 2 reports no change to it (`dc-protocol`, `pixel/captures/pro2_budslink.txt`).
/// Subscriptions with call id 0 are the ones that bring reports in every capture.
const SETTINGS_CALL_ID: u32 = 0;
/// The init chain: each setting with its first call id (`googleBudsSocket.js:19-24`).
const READS: [(SettingId, u32); 5] = [
    (SettingId::AncGestureLoop, 3),
    (SettingId::CurrentAncState, 2),
    (SettingId::VolumeEqEnable, 5),
    (SettingId::CurrentUserEq, 6),
    (SettingId::LastSavedUserEq, 7),
];

/// Drives one Pixel Buds device over `link` until the link closes or [`SessionCommand::Close`]
/// arrives (or every command sender is dropped).
///
/// `state` must already hold the device's id, name, model and class; the session publishes every
/// change to the readings and the link state through it. On return every value is stale and
/// queued writes are refused with [`ApiError::NotConnected`].
pub(crate) async fn run_pixel(
    link: Link,
    model: &'static PixelModel,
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

/// Which kind of reply the session waits for: a reply is taken only when its call id and its
/// method both match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Awaited {
    /// The reply to a `ReadSetting`.
    Read,
    /// The reply to a `WriteSetting`.
    Write,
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
    decoder: Decoder,
    /// Packets decoded from received bytes and not handled yet, in arrival order.
    inbox: VecDeque<RpcPacket>,
    model: &'static PixelModel,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
    /// The Maestro channel the buds named; `None` until their software info arrives.
    channel: Option<Channel>,
    /// The software info arrived on this link.
    initialised: bool,
    /// The gesture loop, which the noise modes are derived from.
    gesture: Reading<GestureLoop>,
    /// The buds answered the runtime-info subscription on this link, with a push or a refusal.
    runtime_seen: bool,
    /// When the battery stops waiting for a push; `None` once one carried it.
    battery_due: Option<Instant>,
    /// The read chain has to run.
    chain_due: bool,
    /// The call id of each read. One that got no reply is asked with a new id next time, so its
    /// late answer is not taken for the new one.
    reads: [(SettingId, u32); 5],
    /// The silence timer: one request after 60 s with no frame (see [`probe`]).
    watchdog: Watchdog,
    probed: probe::Probed,
    /// The call id and method of the reply the session waits for.
    awaiting: Option<(u32, Awaited)>,
    /// The reply to [`Self::awaiting`], once it arrived.
    reply: Option<RpcPacket>,
    /// The write in flight, if any.
    write: Option<PendingWrite>,
    /// The next call id not used on this link. A write takes two: its own and its read-back's.
    next_id: u32,
    /// Settings asked for while the session waited on the device, in order (bounded by
    /// [`COMMAND_CAPACITY`]). A refresh is held only behind a write.
    deferred: VecDeque<SessionCommand>,
}

impl Session {
    fn new(
        link: Link,
        model: &'static PixelModel,
        clock: Clock,
        state: watch::Sender<DeviceSnapshot>,
        commands: mpsc::Receiver<SessionCommand>,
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
            channel: None,
            initialised: false,
            gesture: Reading::Error(ReadError::NotReadYet),
            runtime_seen: false,
            battery_due: None,
            chain_due: false,
            reads: READS,
            watchdog,
            probed: probe::Probed::default(),
            awaiting: None,
            reply: None,
            write: None,
            next_id: FIRST_WRITE_CALL_ID,
            deferred: VecDeque::new(),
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

    async fn serve(&mut self) -> Result<Infallible, Stop> {
        self.await_channel().await?;
        self.idle().await
    }

    /// Link up. Whatever the caller seeded is not current until the device reports it on this
    /// link (rule A2). What an earlier link ended with, an error as much as a value (not
    /// connected, busy, no reply, not reported, invalid, refused), is not true of this one: it is
    /// "not read yet", so an old answer never drives a write refusal or a derived preset.
    fn start(&mut self) {
        let now = self.clock.now();
        let model = self.model;
        self.state.send_modify(|s| {
            s.link = LinkState::Connected { since: now };
            s.awaiting_first_read = true;
            s.silence = Silence::Answering;
            if s.pixel.is_none() {
                pixel_unreadable(s, model, &ReadError::NotReadYet);
            } else {
                visit(s, &mut Stale(now));
                visit(s, &mut NewLink);
            }
            if let Some(p) = s.pixel.as_mut() {
                p.mark_not_read(model);
            }
        });
    }

    /// Waits up to 5 s for the buds' software info; we never send first. With none, every
    /// reading says so. The session listens on either way.
    async fn await_channel(&mut self) -> Result<(), Stop> {
        let deadline = Instant::now()
            .checked_add(CHANNEL_WAIT)
            .unwrap_or_else(Instant::now);
        if !self.pump_until(deadline, |s| s.channel.is_some()).await? {
            debug!("no software info within 5 s");
            self.no_reply_everywhere();
        }
        Ok(())
    }

    fn no_reply_everywhere(&mut self) {
        NoReply.reading(&mut self.gesture);
        let gesture = self.gesture.clone();
        self.state.send_modify(|s| {
            visit(s, &mut NoReply);
            if let Some(p) = s.pixel.as_mut() {
                values::derive(p, &gesture);
            }
        });
    }

    /// Handles commands and incoming packets until the session ends.
    async fn idle(&mut self) -> Result<Infallible, Stop> {
        loop {
            if self.chain_due {
                self.chain_due = false;
                self.read_chain().await?;
                continue;
            }
            if let Some(packet) = self.inbox.pop_front() {
                self.handle_packet(&packet).await?;
                continue;
            }
            if let Some(command) = self.deferred.pop_front() {
                self.command(command).await?;
                continue;
            }
            if self.battery_due.is_none() {
                first_read_over(&self.state);
            }
            let wake = self.battery_due;
            let silence = self.silence_due();
            tokio::select! {
                chunk = self.rx.recv() => self.receive(chunk)?,
                command = self.commands.recv() => match command {
                    Some(command) => self.command(command).await?,
                    None => return Err(Stop::Closed),
                },
                () = async { if let Some(due) = wake { sleep_until(due).await } }, if wake.is_some() => {
                    self.expire_battery();
                }
                () = async { if let Some(due) = silence { sleep_until(due).await } }, if silence.is_some() => {
                    self.watchdog_due().await?;
                }
            }
        }
    }

    async fn command(&mut self, command: SessionCommand) -> Result<(), Stop> {
        match command {
            SessionCommand::Set(setting, reply) => self.set(setting, reply).await,
            SessionCommand::Refresh => self.refresh().await,
            SessionCommand::Allow(_) => Ok(()),
            SessionCommand::Close => Err(Stop::Closed),
        }
    }

    /// Reads the settings again. Before the software info there is nothing to ask: we never
    /// send first, and the software info starts the chain when it comes.
    async fn refresh(&mut self) -> Result<(), Stop> {
        if self.channel.is_some() {
            self.read_chain().await?;
        }
        Ok(())
    }

    /// Handles incoming packets until `done` or `deadline`. Returns whether `done` became true.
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
            if let Some(packet) = self.inbox.pop_front() {
                self.handle_packet(&packet).await?;
                continue;
            }
            // The battery's own wait may end before this one does.
            let wake = self
                .battery_due
                .filter(|due| *due < deadline)
                .unwrap_or(deadline);
            tokio::select! {
                chunk = self.rx.recv() => self.receive(chunk)?,
                command = self.commands.recv() => self.hold(command)?,
                () = sleep_until(wake) => {
                    self.expire_battery();
                    if wake == deadline {
                        return Ok(false);
                    }
                }
            }
        }
    }

    /// A command that arrived while waiting on the device. A setting is refused at once while a
    /// write waits (one at a time, never queued behind another write), and when the held queue is
    /// full; otherwise it is held until the session is idle. A refresh is held only behind a
    /// write, and at most one (two would run the same five reads twice); during the init or a
    /// refresh it is moot, a read is under way.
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
            // A refresh asked while a write is in flight is held, once: a second one would
            // only repeat the first.
            Some(command @ SessionCommand::Refresh)
                if self.write.is_some()
                    && self.deferred.len() < COMMAND_CAPACITY
                    && !self
                        .deferred
                        .iter()
                        .any(|held| matches!(held, SessionCommand::Refresh)) =>
            {
                self.deferred.push_back(command);
                Ok(())
            }
            Some(SessionCommand::Refresh | SessionCommand::Allow(_)) => Ok(()),
        }
    }

    /// The battery stopped waiting for a push that carries it: it says there was no reply.
    fn expire_battery(&mut self) {
        if self.battery_due.is_some_and(|due| Instant::now() >= due) {
            self.battery_due = None;
            self.state.send_modify(|s| {
                for part in &mut s.battery {
                    NoReply.reading(&mut part.reading);
                }
            });
        }
    }

    fn receive(&mut self, chunk: Option<Vec<u8>>) -> Result<(), Stop> {
        let Some(bytes) = chunk else {
            return Err(Stop::LinkLost);
        };
        for result in self.decoder.push(&bytes) {
            match result {
                Ok(frame) => {
                    self.heard();
                    match rpc::decode(&frame.data) {
                        Ok(packet) => self.inbox.push_back(packet),
                        Err(error) => debug!(%error, "packet dropped"),
                    }
                }
                Err(error) => debug!(%error, "frame dropped"),
            }
        }
        Ok(())
    }

    /// Handles every packet already received, and every chunk already waiting, so the next
    /// request is not sent over an answer we have not looked at.
    async fn drain(&mut self) -> Result<(), Stop> {
        loop {
            match self.rx.try_recv() {
                Ok(chunk) => self.receive(Some(chunk))?,
                Err(mpsc::error::TryRecvError::Empty) => break,
                Err(mpsc::error::TryRecvError::Disconnected) => return Err(Stop::LinkLost),
            }
        }
        while let Some(packet) = self.inbox.pop_front() {
            self.handle_packet(&packet).await?;
        }
        Ok(())
    }

    /// Sends one request on the Maestro channel. Nothing is sent before the channel is known.
    async fn send(&mut self, request: Request, call_id: u32) -> Result<(), Stop> {
        let Some(channel) = self.channel else {
            return Ok(());
        };
        match request.frame(channel, call_id) {
            Ok(bytes) => self.tx.send(bytes).await.map_err(|_| Stop::LinkLost),
            // No request of this session is refused (tested in `dc-protocol`, `pixel/guard`). If one
            // were, it gets no reply and says so.
            Err(refusal) => {
                error!(%refusal, "a request was not sent");
                Ok(())
            }
        }
    }

    /// Whether `packet` is on the channel the buds named.
    fn on_channel(&self, packet: &RpcPacket) -> bool {
        self.channel.is_some_and(|c| c.id() == packet.channel)
    }

    async fn handle_packet(&mut self, packet: &RpcPacket) -> Result<(), Stop> {
        match classify(packet) {
            Inbound::SoftwareInfo => self.software_info(packet).await?,
            // The buds also send these to subscriptions an earlier link or another program opened.
            // Whatever the call id, it is what the buds report now.
            Inbound::RuntimeInfo if self.on_channel(packet) => self.runtime_info(packet),
            Inbound::SettingsChange if self.on_channel(packet) => self.settings_change(packet),
            Inbound::RuntimeRefused
                if self.on_channel(packet) && packet.call_id == RUNTIME_CALL_ID =>
            {
                self.runtime_refused(packet);
            }
            Inbound::ReadReply
                if self.on_channel(packet)
                    && self.awaiting == Some((packet.call_id, Awaited::Read))
                    && self.reply.is_none() =>
            {
                self.reply = Some(packet.clone());
            }
            Inbound::WriteReply { .. }
                if self.on_channel(packet)
                    && self.awaiting == Some((packet.call_id, Awaited::Write))
                    && self.reply.is_none() =>
            {
                self.reply = Some(packet.clone());
            }
            // Not for us: another channel, an answer nobody waits for, or a stale call id.
            Inbound::RuntimeInfo
            | Inbound::RuntimeRefused
            | Inbound::SettingsChange
            | Inbound::ReadReply
            | Inbound::WriteReply { .. }
            | Inbound::Other => trace!("packet not for this session"),
        }
        Ok(())
    }

    /// The buds' software info names the channel (the first one wins), carries the firmware, and
    /// is answered with the two subscriptions. The read chain starts from the idle loop.
    async fn software_info(&mut self, packet: &RpcPacket) -> Result<(), Stop> {
        if self.channel.is_some() {
            return Ok(());
        }
        let Some(channel) = Channel::new(packet.channel) else {
            return Ok(());
        };
        self.channel = Some(channel);
        self.initialised = true;
        let now = self.clock.now();
        let versions = decode_firmware(&packet.payload);
        let len = packet.payload.len();
        AskedAgain.reading(&mut self.gesture);
        let gesture = &self.gesture;
        self.state.send_modify(|s| {
            // Software info that came late still starts the reads.
            if !s.awaiting_first_read {
                s.awaiting_first_read = true;
                visit(s, &mut AskedAgain);
                if let Some(p) = s.pixel.as_mut() {
                    values::derive(p, gesture);
                }
            }
            apply_firmware(s, &versions, len, Freshness::Snapshot { read_at: now });
        });
        self.battery_due = Instant::now().checked_add(READ_WAIT);
        self.send(Request::SubscribeRuntimeInfo, RUNTIME_CALL_ID)
            .await?;
        self.send(Request::SubscribeSettingsChanges, SETTINGS_CALL_ID)
            .await?;
        self.chain_due = true;
        Ok(())
    }

    /// A runtime-info push: the batteries, `Live`. One without a battery changes nothing.
    fn runtime_info(&mut self, packet: &RpcPacket) {
        self.runtime_seen = true;
        self.probe_answered();
        match decode_runtime_info(&packet.payload) {
            Ok(Some(battery)) => {
                self.battery_due = None;
                let freshness = Freshness::Live {
                    received_at: self.clock.now(),
                };
                let model = self.model;
                self.state
                    .send_modify(|s| apply_battery(s, model, &battery, freshness));
            }
            Ok(None) => trace!("runtime info without a battery"),
            Err(error) => debug!(%error, "runtime info did not decode; nothing changed"),
        }
    }

    /// The buds refused the runtime-info subscription: the battery says so at once, and the reads
    /// need not wait for a push that will not come.
    fn runtime_refused(&mut self, packet: &RpcPacket) {
        self.runtime_seen = true;
        self.battery_due = None;
        debug!(
            status = status_number(packet.status),
            "battery updates refused"
        );
        self.state.send_modify(apply_runtime_refused);
    }

    /// A settings-change push: the settings it carries, `Live`.
    fn settings_change(&mut self, packet: &RpcPacket) {
        match decode_settings_change(&packet.payload) {
            Ok(change) => {
                let freshness = Freshness::Live {
                    received_at: self.clock.now(),
                };
                let gesture = &mut self.gesture;
                self.state.send_modify(|s| {
                    if let Some(p) = s.pixel.as_mut() {
                        apply_change(p, gesture, &change, freshness);
                    }
                });
            }
            Err(error) => debug!(%error, "settings change did not decode; nothing changed"),
        }
    }

    /// The reads of the init chain, one at a time. The first run waits for the first runtime
    /// info (at most 3 s, as upstream's chain does), so the battery comes first.
    async fn read_chain(&mut self) -> Result<(), Stop> {
        if !self.runtime_seen
            && let Some(due) = self.battery_due
        {
            self.pump_until(due, |s| s.runtime_seen).await?;
        }
        for at in 0..READS.len() {
            let Some(&(id, call_id)) = self.reads.get(at) else {
                break;
            };
            if !self.read_one(id, call_id).await? {
                let fresh = self.fresh_ids();
                if let Some(read) = self.reads.get_mut(at) {
                    read.1 = fresh;
                }
            }
        }
        self.read_more().await
    }

    /// The settings beyond upstream's five that this model is asked for, each with a call id of its
    /// own. After one that gets no reply the rest are not asked: each would wait as long.
    async fn read_more(&mut self) -> Result<(), Stop> {
        let mut answering = true;
        for &id in self.model.more_reads {
            if answering {
                let call_id = self.fresh_ids();
                answering = self.read_one(id, call_id).await?;
            } else {
                self.no_reply_to(id);
            }
        }
        Ok(())
    }

    /// A read got no reply, or was not sent because the buds had stopped answering.
    fn no_reply_to(&mut self, id: SettingId) {
        let gesture = &mut self.gesture;
        self.state.send_modify(|s| {
            if let Some(p) = s.pixel.as_mut() {
                apply_no_reply(p, gesture, id);
            }
        });
    }

    /// Two call ids that were not used on this link: the one returned and the next.
    fn fresh_ids(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id = id.wrapping_add(2);
        id
    }

    /// Reads one setting and waits up to 3 s for the reply to this call id. Returns whether it came.
    async fn read_one(&mut self, id: SettingId, call_id: u32) -> Result<bool, Stop> {
        self.drain().await?;
        self.reply = None;
        self.awaiting = Some((call_id, Awaited::Read));
        self.send(Request::Read(id), call_id).await?;
        let deadline = Instant::now()
            .checked_add(READ_WAIT)
            .unwrap_or_else(Instant::now);
        let answered = self.pump_until(deadline, |s| s.reply.is_some()).await?;
        self.awaiting = None;
        if let Some(packet) = self.reply.take() {
            self.apply_read(id, &packet);
        } else {
            debug!(setting = values::setting_name(id), "no reply to a read");
            self.no_reply_to(id);
        }
        Ok(answered)
    }

    /// A reply to a read: `Snapshot` when it carries the value, else the reading says why not.
    fn apply_read(&mut self, id: SettingId, packet: &RpcPacket) {
        let freshness = Freshness::Snapshot {
            read_at: self.clock.now(),
        };
        let gap = if packet.status == Status::Ok && packet.kind != PacketType::ServerError {
            match decode_setting(&packet.payload, id) {
                Ok(Some(value)) => {
                    let gesture = &mut self.gesture;
                    self.state.send_modify(|s| {
                        if let Some(p) = s.pixel.as_mut() {
                            apply_value(p, gesture, value, freshness);
                        }
                    });
                    return;
                }
                Ok(None) => not_reported(),
                Err(error) => undecodable(id, &error, packet.payload.len()),
            }
        } else {
            debug!(
                setting = setting_name(id),
                status = status_number(packet.status),
                "read refused"
            );
            refused(id)
        };
        let gesture = &mut self.gesture;
        self.state.send_modify(|s| {
            if let Some(p) = s.pixel.as_mut() {
                apply_gap(p, gesture, id, &gap);
            }
        });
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
            s.awaiting_first_read = false;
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
                SessionCommand::Refresh | SessionCommand::Allow(_) | SessionCommand::Close => {}
            }
        }
    }
}

#[cfg(test)]
mod tests;
