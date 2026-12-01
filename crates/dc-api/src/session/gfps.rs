// Ported from BudsLink (https://github.com/maniacx/BudsLink), gfpsSocket.js (processData :48-78,
// _parseData :84-150, _initialize :161-165) and gfpsDevice.js (updateInitDevice :59-85), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Google Fast Pair session: init, reads, pushes, stale on drop.
//!
//! Behaviour ported from upstream:
//! - Nothing is sent on open. The device pushes its battery (`03 03`), and upstream asks for the
//!   noise control state (`08 11`) once it has the battery (`_initialize`).
//! - Pushes: battery (`03 03`), firmware text (`03 09`), model ID (`03 01`), noise control
//!   (`08 13`). The BLE address (`03 02`) and ephemeral ID (`03 0B`) updates are recognised and
//!   their bytes dropped.
//!
//! Our deviations (rule A5 and friends), not upstream:
//! - The parts and the device class are learned from the first battery message: one byte is a
//!   single battery on headphones, three bytes are left, right and case on earbuds (plan call
//!   2). A later message with the other count turns every part into `Error(InvalidValue)`; the
//!   parts are not changed again on this link.
//! - A battery byte of `0x7F` is `Error(NotReported)`, a level above 100 is
//!   `Error(InvalidValue)`, and every battery message is `Live` (plan call 3).
//! - The one GET (`08 11 00 00`) goes out when the first battery arrives, never before. Its
//!   answer inside 5 s is a `Snapshot`; every other `08 13` is `Live` (plan call 5).
//! - With no battery within 5 s of the open, the noise control readings that nothing has filled
//!   are `Error(NoReply)`; with no `08 13` within 5 s of the GET the same holds. The session
//!   listens on either way, and a late message is read as any other.
//! - Firmware and model ID are `Live` when pushed, `Error(NotReadYet)` before, and `Error(NotReported)` once init settles (the first GET answered or expired, or no battery in 5 s) without a push; a later push replaces that (plan call 8, rule 3).
//!   A noise control state we do not name is `Error(InvalidValue)`.
//! - Acknowledgements and anything else we do not decode are logged by group, code and length
//!   and change nothing. A message that does not decode changes nothing either.
//! - A refresh sends one GET (never while one is in flight, never before the first battery).
//! - Settings are handled in `write`: one noise control write at a time, confirmed only by an
//!   `08 13` that reports the requested state (plan call 4). A write first waits for any GET in
//!   flight, then drains what was already received, then builds the SET from the latest
//!   notification and sends it with nothing in between. The answer to a GET, or a late answer
//!   to a request whose wait ran out, never settles a write (`owed`).

use std::convert::Infallible;
use std::future::pending;
use std::time::Duration;

use dc_core::{
    Battery as CoreBattery, Clock, DeviceClass, Freshness, LinkState, Part, PartReading, Percent,
    ReadError, Reading, WriteState,
};
use dc_protocol::gfps::frame::{Decoder, Frame, encode};
use dc_protocol::gfps::messages::{
    AncStatus, Battery, Level, Message, Request, decode, request_frame,
};
use dc_transport::Link;
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, sleep_until};
use tracing::{Instrument as _, debug, info, info_span};

mod write;

use self::write::{HeldWrite, PendingWrite, Seen};
use super::SessionCommand;
use super::sony_v1::SessionEnd;
use crate::gfps_snapshot::{GfpsReadings, gfps_unreadable};
use crate::session::reading::observe;
use crate::{ApiError, DeviceSnapshot};

/// How long to wait for the first battery after the open, and for the noise control state after
/// our GET.
pub(crate) const REPLY_TIMEOUT: Duration = Duration::from_secs(5);

/// The most owed replies recorded: a memory bound only, never reached with the 5 s waits and the
/// 30 s forgetting.
const MAX_OWED: usize = 32;
/// How long a reply stays owed after its request's wait ran out.
const OWED_FORGET: Duration = Duration::from_secs(30);

/// The parts of a device whose battery message has one byte.
const PARTS_SINGLE: &[Part] = &[Part::Single];
/// The parts of a device whose battery message has three bytes.
const PARTS_BUDS: &[Part] = &[Part::Left, Part::Right, Part::Case];

/// Drives one Fast Pair device over `link` until the link closes or [`SessionCommand::Close`]
/// arrives (or every command sender is dropped).
///
/// `state` must already hold the device's id and name; the session publishes every change to
/// the readings, the parts, the class and the link state through it. On return every value is
/// stale and queued writes are refused with [`ApiError::NotConnected`].
pub(crate) async fn run_gfps(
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

struct Session {
    rx: mpsc::Receiver<Vec<u8>>,
    tx: mpsc::Sender<Vec<u8>>,
    decoder: Decoder,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
    /// When the wait for the first battery ends; `None` once it arrived or timed out.
    battery_due: Option<Instant>,
    /// The parts the first battery message set on this link; `None` before it.
    parts: Option<&'static [Part]>,
    /// When our last GET stops counting as answered by an `08 13`; `None` once answered or
    /// when none was sent on this link.
    get_due: Option<Instant>,
    /// The wait for the answer to our GET ran out (the late answer is `Live`).
    get_expired: bool,
    /// Something decoded arrived on this link.
    initialised: bool,
    /// The last noise control notification of this link: the SET is built from it.
    last_anc: Option<AncStatus>,
    /// The write in flight, if any.
    write: Option<PendingWrite>,
    /// A write asked for while a GET is outstanding: it waits for the GET's answer (or its
    /// expiry) so that answer cannot settle it. One at a time.
    held: Option<HeldWrite>,
    /// Requests (GET or SET) whose wait ran out and whose reply may still come. The device
    /// answers in order and a reply names no request, so the next `08 13` of this link is
    /// taken as the oldest owed reply: it updates the readings and settles no write. A push the
    /// device sends on its own (a button press) carries no request identity either and can be
    /// taken as an owed reply; the cost is one spurious `NotConfirmed`, never a `Confirmed`.
    owed: Vec<Instant>,
    /// Until when a debt that could not be recorded (list full) may still be answered.
    blind_until: Option<Instant>,
    /// Ghosts (Amendment 3b): for each owed entry forgotten earlier than its natural forget time
    /// (the hand-over's inherited deadline, a timed-out write that added no debt), the time its
    /// reply may still arrive until. While one is live no frame confirms a write.
    ghosts: Vec<Ghost>,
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
            clock,
            state,
            commands,
            battery_due: None,
            parts: None,
            get_due: None,
            get_expired: false,
            initialised: false,
            last_anc: None,
            write: None,
            held: None,
            owed: Vec::new(),
            blind_until: None,
            ghosts: Vec::new(),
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

    /// Link up. Whatever the caller seeded is not current until the device reports it on this
    /// link (rule A2), and a reading that said the device is not connected or that another app
    /// holds the channel is no longer true: it is "not read yet".
    fn start(&mut self) {
        let now = self.clock.now();
        self.battery_due = Instant::now().checked_add(REPLY_TIMEOUT);
        self.state.send_modify(|s| {
            s.link = LinkState::Connected { since: now };
            s.make_stale(now);
            not_read_yet(s);
            push_only_not_read_yet(s);
        });
    }

    /// Handles the link, commands and the two waits until the session ends.
    async fn serve(&mut self) -> Result<Infallible, Stop> {
        loop {
            let due = self.next_due();
            tokio::select! {
                chunk = self.rx.recv() => self.receive(chunk).await?,
                command = self.commands.recv() => match command {
                    Some(command) => self.command(command).await?,
                    None => return Err(Stop::Closed),
                },
                () = wait_for(due) => self.timer(),
            }
            self.release_held().await?;
        }
    }

    /// The earliest wait still running.
    fn next_due(&self) -> Option<Instant> {
        let get = self.get_due.filter(|_| !self.get_expired);
        let write = self.write.as_ref().map(PendingWrite::due);
        [self.battery_due, get, write].into_iter().flatten().min()
    }

    /// A wait ran out: the readings nothing has filled say the device did not reply.
    fn timer(&mut self) {
        let now = Instant::now();
        if self.battery_due.is_some_and(|due| due <= now) {
            self.battery_due = None;
            debug!("no battery within 5 s");
            self.state.send_modify(|s| {
                no_reply(s);
                not_reported_push_only(s);
            });
        }
        if self.write.as_ref().is_some_and(|w| w.due() <= now) {
            self.write_timed_out();
        }
        if self.get_due.is_some_and(|due| due <= now) && !self.get_expired {
            self.get_expired = true;
            self.add_owed();
            debug!("no noise control state within 5 s of the request");
            self.state.send_modify(|s| {
                no_reply(s);
                not_reported_push_only(s);
            });
        }
    }

    async fn command(&mut self, command: SessionCommand) -> Result<(), Stop> {
        match command {
            SessionCommand::Set(setting, reply) => self.set(setting, reply).await,
            SessionCommand::Refresh => self.refresh().await,
            SessionCommand::Close => Err(Stop::Closed),
        }
    }

    /// One GET: never before the first battery, never while one is in flight.
    async fn refresh(&mut self) -> Result<(), Stop> {
        if self.parts.is_none() {
            debug!("refresh before the first battery ignored");
            return Ok(());
        }
        if self.get_in_flight() || self.write.is_some() || self.held.is_some() {
            // A GET before the SET would have its answer read as the write's (Minor 4).
            return Ok(());
        }
        self.send_get().await
    }

    /// Whether a GET we sent may still be answered.
    fn get_in_flight(&self) -> bool {
        self.get_due.is_some_and(|due| Instant::now() < due)
    }

    /// One more reply is owed, forgotten [`OWED_FORGET`] after now. Nothing is dropped to make
    /// room: at [`MAX_OWED`] (not reachable with the 5 s waits and the 30 s forgetting) the debt
    /// is not recorded and writes sent until it would be forgotten are never confirmed.
    fn add_owed(&mut self) {
        self.prune_owed();
        let now = Instant::now();
        let deadline = now.checked_add(OWED_FORGET).unwrap_or(now);
        if self.owed.len() >= MAX_OWED {
            self.blind_until = Some(self.blind_until.map_or(deadline, |b| b.max(deadline)));
        } else {
            self.owed.push(deadline);
        }
    }

    /// Whether a write sent now could be settled by a reply that is not its own: the list is
    /// full, or a debt could not be recorded and has not been forgotten yet.
    fn owed_untracked(&self) -> bool {
        self.owed.len() >= MAX_OWED || self.blind_until.is_some_and(|b| b > Instant::now())
    }

    /// A reply owed past its deadline is not coming: without request ids a dropped reply cannot
    /// be told from a late one, so it is forgotten (accepted residual risk). Runs before every
    /// pay-off and before a write is decided.
    fn prune_owed(&mut self) {
        let now = Instant::now();
        self.owed.retain(|deadline| *deadline > now);
    }

    /// A reply pays off the oldest owed entry (FIFO). The entry now at the front takes the
    /// earlier of its own deadline and the paid one's, so polling or writing never extends how
    /// long a dropped reply stays owed (Amendment 3).
    fn pay_off_owed(&mut self) {
        if self.owed.is_empty() {
            return;
        }
        let paid = self.owed.remove(0);
        if let Some(front) = self.owed.first_mut()
            && *front > paid
        {
            // forgotten earlier than its own natural time: its reply may still come
            self.ghosts.push(Ghost {
                until: *front,
                short: false,
            });
            *front = paid;
        }
    }

    /// Whether a reply may still arrive for an entry that was forgotten early (Amendment 3b),
    /// and whether a ghost of a forgotten read (not only a write's short ghost) is live.
    fn ghost_state(&mut self) -> (bool, bool) {
        let now = Instant::now();
        self.ghosts.retain(|g| g.until > now);
        (
            !self.ghosts.is_empty(),
            self.ghosts.iter().any(|g| !g.short),
        )
    }

    /// Whether a GET we sent has not been answered and its wait has not run out.
    fn get_open(&self) -> bool {
        self.get_due.is_some() && !self.get_expired
    }

    async fn send_get(&mut self) -> Result<(), Stop> {
        let sent_at = Instant::now();
        self.get_due = sent_at.checked_add(REPLY_TIMEOUT);
        self.get_expired = false;
        self.send(&Request::GetAnc).await
    }

    /// Sends a request. A request that cannot be built is logged and not sent.
    async fn send(&mut self, request: &Request) -> Result<(), Stop> {
        let frame = match request_frame(request) {
            Ok(frame) => frame,
            Err(error) => {
                debug!(%error, "request not sent");
                return Ok(());
            }
        };
        match encode(&frame) {
            Ok(bytes) => self.tx.send(bytes).await.map_err(|_| Stop::LinkLost),
            Err(error) => {
                debug!(%error, "request not sent");
                Ok(())
            }
        }
    }

    async fn receive(&mut self, chunk: Option<Vec<u8>>) -> Result<(), Stop> {
        let Some(bytes) = chunk else {
            return Err(Stop::LinkLost);
        };
        for result in self.decoder.push(&bytes) {
            match result {
                Ok(frame) => self.handle_frame(&frame).await?,
                Err(error) => debug!(%error, "frame dropped"),
            }
        }
        Ok(())
    }

    async fn handle_frame(&mut self, frame: &Frame) -> Result<(), Stop> {
        match decode(frame) {
            Ok(Message::Battery(battery)) => self.apply_battery(battery).await?,
            Ok(Message::Anc(status)) => self.apply_anc(status),
            Ok(Message::Firmware(text)) => self.apply_firmware(text),
            Ok(Message::ModelId(id)) => self.apply_model_id(id),
            Ok(other) => log_ignored(&other),
            // Only group, code and length: nothing from the payload goes to a log.
            Err(_) => log_undecoded(frame),
        }
        Ok(())
    }

    /// The firmware text, pushed by the device.
    fn apply_firmware(&mut self, text: String) {
        let freshness = self.live();
        self.initialised = true;
        self.state.send_modify(|s| {
            s.firmware = Reading::Value {
                value: text,
                freshness,
            };
        });
    }

    /// The model ID, pushed by the device.
    fn apply_model_id(&mut self, id: u32) {
        let freshness = self.live();
        self.initialised = true;
        self.state.send_modify(|s| {
            if let Some(g) = s.gfps.as_mut() {
                g.model_id = Reading::Value {
                    value: id,
                    freshness,
                };
            }
        });
    }

    fn live(&self) -> Freshness {
        Freshness::Live {
            received_at: self.clock.now(),
        }
    }

    /// A battery message: the first one fixes the parts and the class and releases the one GET.
    async fn apply_battery(&mut self, battery: Battery) -> Result<(), Stop> {
        let freshness = self.live();
        self.initialised = true;
        let (parts, class, levels) = match battery {
            Battery::Single(level) => (PARTS_SINGLE, DeviceClass::Headphones, vec![level]),
            Battery::Buds { left, right, case } => {
                (PARTS_BUDS, DeviceClass::Earbuds, vec![left, right, case])
            }
        };
        match self.parts {
            None => {
                self.parts = Some(parts);
                self.battery_due = None;
                self.state.send_modify(|s| {
                    s.parts = parts;
                    s.class = Some(class);
                    s.battery = readings_of(parts, &levels, freshness);
                });
                self.send_get().await?;
            }
            Some(known) if known.len() == parts.len() => {
                self.state
                    .send_modify(|s| s.battery = readings_of(known, &levels, freshness));
            }
            Some(known) => {
                // A different number of components than the first message had: nothing says
                // which part is which, so every part is invalid (plan call 2).
                debug!(
                    expected = known.len(),
                    got = parts.len(),
                    "battery count changed"
                );
                let raw = u32::try_from(levels.len()).unwrap_or(u32::MAX);
                self.state.send_modify(|s| {
                    s.battery = known
                        .iter()
                        .map(|part| PartReading {
                            part: *part,
                            reading: Reading::Error(ReadError::InvalidValue {
                                what: "battery count",
                                raw,
                            }),
                        })
                        .collect();
                });
            }
        }
        Ok(())
    }

    /// A noise control notification: the answer to our GET inside 5 s is a `Snapshot`, every
    /// other one is `Live`.
    fn apply_anc(&mut self, status: AncStatus) {
        let now = self.clock.now();
        let freshness = if self.get_in_flight() {
            Freshness::Snapshot { read_at: now }
        } else {
            Freshness::Live { received_at: now }
        };
        // Whose reply this is: the open GET's, else the oldest request whose wait ran out.
        // Neither can settle a write (no write starts while a GET is open).
        self.prune_owed();
        if let Some(write) = self.write.as_mut() {
            write.seen = write.seen.max(Seen::Reply);
        }
        let late = if self.get_open() {
            true
        } else if !self.owed.is_empty() {
            self.pay_off_owed();
            if let Some(write) = self.write.as_mut() {
                write.paid = true;
            }
            true
        } else {
            false
        };
        if self.get_open() {
            // init has settled: the answer came, so what is only ever pushed is not coming
            self.state.send_modify(not_reported_push_only);
        }
        self.get_due = None;
        self.get_expired = false;
        self.initialised = true;
        self.last_anc = Some(status);
        // A write sent while a debt could not be recorded is never decided by a reply, nor is
        // one while a ghost is live (Amendment 3b).
        let (ghost, long_ghost) = self.ghost_state();
        if long_ghost && let Some(write) = self.write.as_mut() {
            // Ruling 3b-e: only a forgotten read's ghost earns the write a short ghost
            write.seen = Seen::ReadGhost;
        }
        let late = late || self.write.as_ref().is_some_and(|w| w.undecidable) || ghost;
        let requested = self.write.as_ref().map(PendingWrite::requested);
        self.state.send_modify(|s| {
            if let Some(g) = s.gfps.as_mut() {
                match requested {
                    Some(_) if late => {
                        apply_anc_keep_pending(g, status, freshness);
                    }
                    Some(requested) => {
                        apply_anc(g, status, freshness);
                        write::unconfirmed(g, requested, status.state, freshness);
                    }
                    None => apply_anc(g, status, freshness),
                }
            }
        });
        if let Some(requested) = requested.filter(|_| !late) {
            self.conclude_write(status.state == requested);
        }
    }

    /// The session ends: every value turns stale, a write in flight is not confirmed, queued
    /// writes are refused.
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
        if let Some(held) = self.held.take() {
            let _ = held.reply.send(Err(ApiError::NotConnected));
        }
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

/// A message we recognise and do not act on. The bytes of the address and ID updates are
/// dropped by the decoder; only the fact, or the group, code and length, is logged.
fn log_ignored(message: &Message) {
    match message {
        Message::BleAddressUpdated => debug!("BLE address update ignored"),
        Message::EphemeralId => debug!("ephemeral ID message ignored"),
        Message::Unknown { group, code, len } => debug!(group, code, len, "message not handled"),
        Message::Battery(_) | Message::Anc(_) | Message::Firmware(_) | Message::ModelId(_) => {}
    }
}

/// A frame that did not decode: only group, code and length are logged.
fn log_undecoded(frame: &Frame) {
    debug!(
        group = frame.group,
        code = frame.code,
        len = frame.payload.len(),
        "message did not decode; nothing changed"
    );
}

/// Resolves at `due`, or never when there is none.
async fn wait_for(due: Option<Instant>) {
    match due {
        Some(due) => sleep_until(due).await,
        None => pending().await,
    }
}

/// The battery readings of `parts` from `levels`, all `Live` at `freshness`.
fn readings_of(
    parts: &[Part],
    levels: &[Level],
    freshness: Freshness,
) -> Vec<PartReading<CoreBattery>> {
    parts
        .iter()
        .zip(levels)
        .map(|(part, level)| PartReading {
            part: *part,
            reading: level_reading(*level, freshness),
        })
        .collect()
}

fn level_reading(level: Level, freshness: Freshness) -> Reading<CoreBattery> {
    match level {
        Level::Percent { percent, charging } => match Percent::new(percent) {
            Some(percent) => Reading::Value {
                value: CoreBattery {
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
        Level::Unknown { .. } => Reading::Error(ReadError::NotReported),
        Level::Invalid { raw } => Reading::Error(ReadError::InvalidValue {
            what: "battery level",
            raw: u32::from(raw),
        }),
    }
}

/// The noise control notification into the readings.
fn apply_anc(g: &mut GfpsReadings, status: AncStatus, freshness: Freshness) {
    use dc_protocol::gfps::messages::AncState;
    match status.state {
        AncState::Unknown(raw) => {
            g.noise_control = Reading::Error(ReadError::InvalidValue {
                what: "noise control state",
                raw: u32::from(raw),
            });
        }
        AncState::Off | AncState::Transparency | AncState::Adaptive | AncState::NoiseCancelling => {
            observe(&mut g.noise_control, status.state, freshness);
        }
    }
    g.noise_modes = Reading::Value {
        value: status.settable.listed(),
        freshness,
    };
}

/// A late reply while a write is pending: the noise control reading keeps showing the write as
/// pending, with what the device reports as the last confirmed value.
fn apply_anc_keep_pending(g: &mut GfpsReadings, status: AncStatus, freshness: Freshness) {
    use dc_protocol::gfps::messages::AncState;
    let pending = match &g.noise_control {
        Reading::Value {
            value: WriteState::Pending {
                requested, since, ..
            },
            ..
        } if !matches!(status.state, AncState::Unknown(_)) => Some((*requested, *since)),
        Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_) => None,
    };
    apply_anc(g, status, freshness);
    if let Some((requested, since)) = pending {
        g.noise_control = Reading::Value {
            value: WriteState::Pending {
                requested,
                last_confirmed: status.state,
                since,
            },
            freshness,
        };
    }
}

/// Firmware and model ID are only ever pushed: once init has settled without them they are
/// `NotReported` for this link (a later push still replaces that).
fn not_reported_push_only(s: &mut DeviceSnapshot) {
    fn fix<T>(reading: &mut Reading<T>) {
        if matches!(reading, Reading::Error(ReadError::NotReadYet)) {
            *reading = Reading::Error(ReadError::NotReported);
        }
    }
    fix(&mut s.firmware);
    if let Some(g) = s.gfps.as_mut() {
        fix(&mut g.model_id);
    }
}

/// Firmware and model ID are only ever pushed, so the last link's values are not this link's:
/// they are "not read yet" until a push arrives or init settles without one.
fn push_only_not_read_yet(s: &mut DeviceSnapshot) {
    s.firmware = Reading::Error(ReadError::NotReadYet);
    if let Some(g) = s.gfps.as_mut() {
        g.model_id = Reading::Error(ReadError::NotReadYet);
    }
}

/// A reading that said the device was not connected, that another app held the channel or that
/// it did not reply is "not read yet" on a fresh link.
fn not_read_yet(s: &mut DeviceSnapshot) {
    fn fix<T>(reading: &mut Reading<T>) {
        if matches!(
            reading,
            Reading::Error(
                ReadError::NotConnected
                    | ReadError::ControlChannelBusy
                    | ReadError::NoReply
                    | ReadError::NotReported
            )
        ) {
            *reading = Reading::Error(ReadError::NotReadYet);
        }
    }
    for part in &mut s.battery {
        fix(&mut part.reading);
    }
    fix(&mut s.firmware);
    if s.gfps.is_none() {
        gfps_unreadable(s, &ReadError::NotReadYet);
        return;
    }
    if let Some(g) = s.gfps.as_mut() {
        fix(&mut g.noise_control);
        fix(&mut g.noise_modes);
        fix(&mut g.model_id);
    }
}

/// The readings nothing has filled say the device did not reply.
fn no_reply(s: &mut DeviceSnapshot) {
    fn fix<T>(reading: &mut Reading<T>) {
        if matches!(reading, Reading::Error(ReadError::NotReadYet)) {
            *reading = Reading::Error(ReadError::NoReply);
        }
    }
    for part in &mut s.battery {
        fix(&mut part.reading);
    }
    if let Some(g) = s.gfps.as_mut() {
        fix(&mut g.noise_control);
        fix(&mut g.noise_modes);
    }
}

/// A reply that may still arrive for a request that was forgotten early.
struct Ghost {
    /// Until when it may arrive.
    until: Instant,
    /// A write's own short ghost (Ruling 3b-d), which never earns another write one (3b-e).
    short: bool,
}

#[cfg(test)]
mod tests;
