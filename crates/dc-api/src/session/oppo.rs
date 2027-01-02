// Ported from BudsLink (https://github.com/maniacx/BudsLink), opoBuds/opoBudsSocket.js
// (`postConnectInitialization` :41-84, `_parseData` :317-418, the request wait and the product id
// re-ask), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The OPPO-family session: init, reads, pushes, stale on drop.
//!
//! Behaviour ported from upstream: the init order (handshake, notification registration, product
//! id, firmware version, then batteries, noise control, feature switches, EQ preset and bass
//! level, each only for a model that has it), one wait for each reply with no retry, and one
//! more product id request 2 s after the first when the model is still unknown.
//!
//! Our deviations (rule A5 and friends), not upstream:
//! - A reply is awaited for 5 s (upstream: 500 ms). Real earbuds took up to 3.6 s.
//! - The earbuds' own requests, such as the time (`0x0500`), are answered at once with their sequence
//!   number, on every model (derived-private: PN-OPPO-400 to PN-OPPO-402; upstream answers none). A
//!   firmware that waits for the time answer stops answering queries without it.
//! - One request is in flight at a time. Frames waiting on the link are handled BEFORE the next
//!   request goes out, so nothing that arrived earlier can be taken for its reply.
//! - A reply counts only when its command and sequence number are those of the request in
//!   flight. A reply that arrives after its wait has expired, or that nobody asked for, is
//!   dropped and logged by command; it never feeds a reading or confirms a write.
//! - A request that is not answered in time turns what was "not read yet" into `NoReply`; a
//!   value read earlier stays as it was, with the time it was read. No reading stays "not read
//!   yet" for the whole link.
//! - A reply with a non-zero status, one too short for its message, or with a byte outside what
//!   the message allows, is a typed error on the readings it was about; a part the reply lacks
//!   is `NotReported`. A byte value we cannot name is `InvalidValue` with the raw value, never
//!   mapped to a default, and nothing is clamped.
//! - Link start turns what failed on an earlier link ("not reported", "no reply", an invalid
//!   value) back into "not read yet", and every earlier value stale.
//! - A battery level of 0 is `NotReported`, above 100 `InvalidValue`; never a battery of 0%.
//! - A model no source gives a battery shape for (`OppoModel::parts_from_reply`) shows the parts its
//!   battery reply or push names: one battery until two or more are named, then those, growing only.
//! - The command bitmap of the handshake answer is kept for this link only. Game mode and 3D audio
//!   on the rows it settles are changed only when it came and allows it; else they are refused
//!   before any byte (`guard::write_off_on_link`).
//! - The gesture table is read last (`0x0108`, no payload) on every model with gestures; upstream
//!   does not read it (derived-private: PN-OPPO-248). It is kept for this link only: a gesture
//!   write takes its buttons from it, and a reply with no entry, or one that does not decode, is no
//!   table, so no gesture is written. Where this link's bitmap has bit 3 clear the table is not
//!   asked for and the gestures say so; a handshake answer with no bitmap byte still reads it.
//! - The model comes from the product id reply only. An id outside the table makes every
//!   reading `Unsupported` and nothing is written.
//! - A noise report that names no mode of the model is kept as bytes too (`OppoReadings::noise_unread`),
//!   for the person to send us.
//! - Earbuds that do not name their model are asked a few times more, and a late answer to any of
//!   those questions counts. Meanwhile, if their Bluetooth name is a model's full name, they are read as that
//!   model, and on a confirmed model what they reported is changed, see [`identity`].
//! - A link on which nothing at all came is ended, so that it is opened again: after 8 s on the models
//!   known for it, else, while no model is known, when no question of the init was answered.
//! - On the shared service of the Bluetooth chip (`OPPO_SHARED_UUID`), which other makers' devices have
//!   too, the product id is asked for first, and nothing else goes out before the reply names a model of
//!   the table: no handshake, no answer to a request of the device, and no change, whatever model an
//!   earlier link named. Without a reply, or with an id outside the table, nothing more is sent.
//! - The Nord rows (`SessionRules::Paced`) take another session altogether, see [`paced`]
//!   (owner ruling 2026-12-17; derived-private: PN-OPPO-404 to PN-OPPO-412). It is chosen once
//!   when the link opens: the model an earlier link named, or a device name equal to a Nord row's
//!   label. A Nord the product id names first finishes that link in lockstep.

use std::collections::VecDeque;
use std::convert::Infallible;
use std::time::Duration;

use dc_core::{Clock, Freshness, LinkState, ReadError};
use dc_protocol::model::{OPPO_SHARED_UUID, Uuid128};
use dc_protocol::oppo::bitmap::Capabilities;
use dc_protocol::oppo::frame::{Decoder, Frame};
use dc_protocol::oppo::gestures::GestureEntry;
use dc_protocol::oppo::messages::{Message, Request, decode};
use dc_protocol::oppo::models::{
    AncLevel, NoiseMode, OppoModel, SessionRules, model_by_answer, model_by_full_name,
    model_by_product_id, speaker_by_product_id,
};
use dc_transport::Link;
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, sleep_until};
use tracing::{Instrument as _, debug, info, info_span, warn};

mod answers;
mod curve;
mod find;
mod identity;
mod paced;
mod probe;
mod reads;
mod values;
mod write;

use self::paced::{Batch, Outstanding, paced_by_name, quirky_by_name};
use self::reads::bass_read;
use self::values::{
    Target, apply, apply_one_switch, fail, identify, keep_by_name, keep_unread_noise, no_reply,
    noise_seen, read_error, recognised_speaker, restart, stale, target_of_push, target_of_request,
    unrecognised,
};
use self::write::PendingWrite;
use super::reading::first_read_over;
use super::sony_v1::SessionEnd;
use super::watchdog::{Watchdog, until};
use super::{COMMAND_CAPACITY, SessionCommand};
use crate::oppo::model_of;
use crate::saved_curves::Curves;
use crate::{ApiError, DeviceSnapshot, REPLY_WAIT, Silence};

/// How long to wait for the acknowledgement of the event registration: the Air 7 and Air 7 Pro never
/// send one (docs/oppo-id-audit.md), and nothing depends on it.
const REGISTER_WAIT: Duration = Duration::from_millis(500);
/// How long after the first product id request a second one is sent while the model is unknown.
const PRODUCT_ID_REASK: Duration = Duration::from_secs(2);
/// How long the first request waits before it is sent once more, on a model that sometimes leaves it
/// unanswered ([`OppoModel::repeats_first_read`]). An owner's client calls a link silent after 3 s
/// without this answer (S1M0N38/opnb3p `c034d1b`, `BluetoothLinkDelegate.swift` L96).
const FIRST_READ_WAIT: Duration = Duration::from_secs(3);
/// How long a setting may wait for the session to be free before it is refused (cross-brand
/// ruling: a hold is at most 5 s and ends in a typed result).
const HOLD_LIMIT: Duration = Duration::from_secs(5);

/// A setting asked for while the session was busy, and when it gives up waiting.
struct Held {
    command: SessionCommand,
    deadline: Instant,
}

/// Drives one OPPO-family device over `link` until the link closes or [`SessionCommand::Close`]
/// arrives (or every command sender is dropped).
///
/// `state` must already hold the device's id, name and class; the session publishes every change
/// to the readings and the link state through it. On return every value is stale and queued
/// writes are refused with [`ApiError::NotConnected`].
///
/// `service` is the RFCOMM service the link is on. On [`OPPO_SHARED_UUID`], which other makers'
/// devices have too, only the product id is asked for until the reply names a model of the table.
pub(crate) async fn run_oppo(
    link: Link,
    service: Uuid128,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
    curves: Curves,
) -> SessionEnd {
    let span = info_span!("session", device = %state.borrow().id.short());
    let mut session = Session::new(link, service, clock, state, commands);
    session.curves = curves;
    session.run().instrument(span).await
}

/// Why the session ends.
#[derive(Debug, Clone, Copy)]
enum Stop {
    /// The link closed.
    LinkLost,
    /// The owner asked to close, or dropped every command sender.
    Closed,
    /// No byte came from the earbuds: in the 8 s after the link opened
    /// ([`OppoModel::ends_silent_link`]), or, on earbuds nothing names a model of, to any question of
    /// the init.
    Silent,
}

/// What the product id reply has said on this link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Identity {
    /// No product id reply yet.
    Unknown,
    /// The id is in the model table.
    Known,
    /// The id is not in the table.
    NotInTable,
}

/// The request in flight.
#[derive(Debug)]
struct Awaiting {
    /// The command its reply carries.
    command: u16,
    /// The sequence number its reply echoes.
    seq: u8,
    /// The readings it asks about.
    target: Option<Target>,
    /// Its reply arrived.
    answered: bool,
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts of one link, each set at its own moment"
)]
struct Session {
    rx: mpsc::Receiver<Vec<u8>>,
    tx: mpsc::Sender<Vec<u8>>,
    decoder: Decoder,
    /// Frames decoded from received bytes and not handled yet, in arrival order.
    inbox: VecDeque<Frame>,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
    /// The model the product id named (or the earlier link did).
    model: Option<&'static OppoModel>,
    identity: Identity,
    /// The link is on the shared service: nothing but the product id is asked for before the reply
    /// names a model ([`Self::not_ours_yet`]).
    identify_first: bool,
    /// The sequence number of the last request.
    seq: u8,
    awaiting: Option<Awaiting>,
    /// The write in flight, if any.
    write: Option<PendingWrite>,
    /// Where a curve is kept before it is changed.
    curves: Curves,
    /// How many custom curve lists this link has given.
    list_replies: u32,
    /// The status the earbuds refused a change with.
    refused: Option<u8>,
    /// The status byte of the last write acknowledgement, `None` if it carried none.
    ack_status: Option<u8>,
    /// The silence timer (see [`probe`]).
    watchdog: Watchdog,
    /// The earbuds answered an earlier probe of this link.
    probed: bool,
    /// The earbuds answered the product id at least once on this link.
    initialised: bool,
    /// The command bitmap of the handshake answer on this link; `None` until it came with a zero
    /// status. This link's write gates (`guard::write_off_on_link`) and the choice of its reads
    /// take it from here.
    caps: Option<Capabilities>,
    /// The gesture table the earbuds last reported on this link; `None` until a reply with
    /// entries came. A gesture write takes its buttons from it, and nothing else does.
    table: Option<Vec<GestureEntry>>,
    /// The number of the equalizer in use, as the earbuds last reported it on this link. The bass belongs to it.
    eq_id: Option<u8>,
    /// The equalizer in use changed, so the bass is read again once the session is idle.
    bass_due: bool,
    /// Settings asked for while the session waited on the device, in order (bounded by
    /// [`COMMAND_CAPACITY`]).
    deferred: VecDeque<Held>,
    /// A refresh was asked for while the session was busy; it runs once the held settings have.
    refresh_due: bool,
    /// The model the device's Bluetooth name is the full name of, on the family's own service and
    /// while no earlier link named one ([`model_by_full_name`]).
    named: Option<&'static OppoModel>,
    /// [`Self::named`], once the readings are read as that model's because the earbuds have not said
    /// which they are ([`identity`]). Changes take [`Self::changed_as`].
    by_name: Option<&'static OppoModel>,
    /// So many commands still in the channel were asked for as another model than the earbuds have
    /// named since ([`identity`]).
    outdated: usize,
    /// The earbuds answered a read while they were only known by name.
    worked_by_name: bool,
    /// A byte came on this link.
    heard_any: bool,
    /// The sequence numbers the product id was asked with on this link.
    product_asks: Vec<u8>,
    /// When the product id is asked for again while the session is idle, and how many of those asks
    /// went out.
    product_due: Option<Instant>,
    product_idle_asks: usize,
    /// The batch of the paced init, until something of it is answered.
    batch: Option<Batch>,
    /// How the session talks to the earbuds (the Nord rows: [`paced`]), decided once when the
    /// link opens.
    rules: SessionRules,
    /// The model the session reads for: the remembered one, or the Nord row the name is.
    /// Nothing shows it; only the product id reply sets the model.
    expected: Option<&'static OppoModel>,
    /// The noise mode the earbuds last pushed on this link; `None` before a push named one.
    noise_pushed: Option<NoiseMode>,
    /// The first request is sent once more if it gets no answer.
    repeat_first: bool,
    /// The event codes the earbuds offer; `None` before their reply.
    offered: Option<Vec<u8>>,
    /// The reads of the paced init that wait for their reply.
    reads: Vec<Outstanding>,
    /// When the link ends as silent if no byte has come by then ([`OppoModel::ends_silent_link`];
    /// `None` once a byte came).
    silent_at: Option<Instant>,
    /// When the battery is read again (paced session, after the init).
    battery_due: Option<Instant>,
}

impl Session {
    fn new(
        link: Link,
        service: Uuid128,
        clock: Clock,
        state: watch::Sender<DeviceSnapshot>,
        commands: mpsc::Receiver<SessionCommand>,
    ) -> Self {
        let identify_first = service == OPPO_SHARED_UUID;
        // What an earlier link named says nothing on a service other makers' devices have too.
        let model = model_of(&state.borrow()).filter(|_| !identify_first);
        let expected = model.or_else(|| paced_by_name(state.borrow().name.as_deref()));
        let rules = expected.map_or(SessionRules::Lockstep, |m| m.session);
        let watchdog = Watchdog::new(Instant::now(), clock.now());
        let named = if model.is_none() && !identify_first {
            state.borrow().name.as_deref().and_then(model_by_full_name)
        } else {
            None
        };
        // Before the product id reply only an earlier link or the name says which model it is.
        let likely = expected.or_else(|| quirky_by_name(state.borrow().name.as_deref()));
        Self {
            rx: link.rx,
            tx: link.tx,
            decoder: Decoder::new(),
            inbox: VecDeque::new(),
            clock,
            state,
            commands,
            model,
            identity: Identity::Unknown,
            identify_first,
            seq: 0,
            awaiting: None,
            write: None,
            curves: Curves::default(),
            list_replies: 0,
            refused: None,
            ack_status: None,
            watchdog,
            probed: false,
            initialised: false,
            caps: None,
            table: None,
            eq_id: None,
            bass_due: false,
            deferred: VecDeque::new(),
            refresh_due: false,
            named,
            by_name: None,
            outdated: 0,
            worked_by_name: false,
            heard_any: false,
            product_asks: Vec::new(),
            product_due: None,
            product_idle_asks: 0,
            batch: None,
            rules,
            expected,
            noise_pushed: None,
            repeat_first: likely.is_some_and(OppoModel::repeats_first_read),
            offered: None,
            reads: Vec::new(),
            silent_at: likely
                .is_some_and(OppoModel::ends_silent_link)
                .then(|| Instant::now().checked_add(paced::SILENT_AFTER))
                .flatten(),
            battery_due: None,
        }
    }

    async fn run(mut self) -> SessionEnd {
        info!("session started");
        self.start();
        let Err(stop) = self.serve().await;
        if matches!(stop, Stop::Closed) {
            self.stop_ringing_before_close().await;
        }
        self.finish(stop);
        info!(?stop, "session ended");
        SessionEnd {
            initialised: self.initialised || self.worked_by_name,
        }
    }

    async fn serve(&mut self) -> Result<Infallible, Stop> {
        self.init().await?;
        first_read_over(&self.state);
        self.idle().await
    }

    /// Link up: what an earlier link left is stale, and what failed then is "not read yet".
    fn start(&mut self) {
        let now = self.clock.now();
        self.caps = None;
        self.table = None;
        let named = self.named;
        let mut kept = false;
        self.state.send_modify(|s| {
            s.link = LinkState::Connected { since: now };
            s.awaiting_first_read = true;
            // The last link was ended because nothing came: until a byte does, they do not respond.
            s.silence = if s.oppo.as_ref().is_some_and(|o| o.silent_link) {
                Silence::Silent { last_frame: now }
            } else {
                Silence::Answering
            };
            kept = keep_by_name(s, named);
            restart(s, now);
        });
        self.by_name = named.filter(|_| kept);
    }

    /// The upstream init: handshake, registration, product id, version, then the readings of the
    /// model.
    async fn init(&mut self) -> Result<(), Stop> {
        if self.rules == SessionRules::Paced {
            return self.init_paced().await;
        }
        if self.not_ours_yet() && !self.identify_device().await? {
            return Ok(());
        }
        // A read, so it may be sent again; once, and only on the model known to need it.
        if !self.repeat_first || !self.ask(Request::Handshake, FIRST_READ_WAIT).await? {
            self.ask(Request::Handshake, REPLY_WAIT).await?;
        }
        self.ask(Request::RegisterNotification, REGISTER_WAIT)
            .await?;
        let asked_at = Instant::now();
        if !self.identify_first {
            self.ask(Request::ProductId, REPLY_WAIT).await?;
        }
        self.ask(Request::Version, REPLY_WAIT).await?;
        if self.model.is_none() && self.identity == Identity::Unknown {
            let due = asked_at.checked_add(PRODUCT_ID_REASK).unwrap_or(asked_at);
            self.pump_until(due, |s| s.identity != Identity::Unknown)
                .await?;
            if self.identity == Identity::Unknown {
                self.ask(Request::ProductId, REPLY_WAIT).await?;
            }
        }
        if self.unnamed() {
            debug!("no product id reply");
            if !self.heard_any {
                // Five questions and not one byte: a link like this one delivers nothing.
                return Err(Stop::Silent);
            }
            self.read_by_name();
            self.read_all().await?;
            self.state.send_modify(|s| no_reply(s, Target::Everything));
            self.ask_product_id_later();
            return Ok(());
        }
        self.read_all().await
    }

    /// Whether the link is on the shared service and nothing has shown that the device is ours.
    fn not_ours_yet(&self) -> bool {
        self.identify_first && self.identity != Identity::Known
    }

    /// Asks for the product id, once more if no reply comes, and nothing else. Returns whether the
    /// reply named a model of the table. A device that named another id is not asked again.
    async fn identify_device(&mut self) -> Result<bool, Stop> {
        for _ in 0..2 {
            if self.identity == Identity::Unknown {
                self.ask(Request::ProductId, REPLY_WAIT).await?;
            }
        }
        match self.identity {
            Identity::Known => {}
            Identity::Unknown => {
                debug!("no product id reply on the shared service; nothing more is sent");
                self.state.send_modify(|s| {
                    no_reply(s, Target::Everything);
                    no_reply(s, Target::Firmware);
                });
            }
            // The firmware is not asked for either, so it does not stay "not read yet".
            Identity::NotInTable => self
                .state
                .send_modify(|s| fail(s, Target::Firmware, &ReadError::ModelNotRecognised)),
        }
        Ok(self.identity == Identity::Known)
    }

    /// Handles commands and incoming frames until the session ends.
    async fn idle(&mut self) -> Result<Infallible, Stop> {
        loop {
            if let Some(frame) = self.inbox.pop_front() {
                self.handle_frame(&frame);
                continue;
            }
            self.expire_held();
            if let Some(held) = self.deferred.pop_front() {
                self.command(held.command).await?;
                continue;
            }
            if self.bass_due {
                self.bass_due = false;
                if let Some(read) = self.model.or(self.by_name).and_then(bass_read)
                    && self.admit(&read)
                {
                    self.ask(read, REPLY_WAIT).await?;
                }
                continue;
            }
            if self.refresh_due {
                self.refresh_due = false;
                self.command(SessionCommand::Refresh).await?;
                continue;
            }
            let silence = self.silence_due();
            let silent = self.silent_due();
            let battery = self.battery_due;
            let product = self.product_due;
            tokio::select! {
                chunk = self.rx.recv() => self.receive(chunk)?,
                command = self.commands.recv() => match command {
                    Some(command) => {
                        if let Some(command) = self.still_meant(command) {
                            self.command(command).await?;
                        }
                    }
                    None => return Err(Stop::Closed),
                },
                () = until(silence) => self.watchdog_due().await?,
                () = until(silent) => return Err(Stop::Silent),
                () = until(battery) => self.poll_battery().await?,
                () = until(product) => self.ask_product_id_again().await?,
            }
        }
    }

    async fn command(&mut self, command: SessionCommand) -> Result<(), Stop> {
        match command {
            SessionCommand::Set(setting, reply) => self.set(setting, reply).await,
            SessionCommand::Refresh if !self.initialised || self.not_ours_yet() => {
                self.init().await
            }
            SessionCommand::Refresh => {
                if self.listed(&Request::Version) {
                    self.ask(Request::Version, REPLY_WAIT).await?;
                }
                self.read_all().await
            }
            SessionCommand::Allow(_) => Ok(()),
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
            self.check_silent()?;
            self.expire_held();
            let wake = [self.next_hold_deadline(), self.silent_due()]
                .into_iter()
                .flatten()
                .fold(deadline, Instant::min);
            tokio::select! {
                chunk = self.rx.recv() => self.receive(chunk)?,
                command = self.commands.recv() => self.hold(command)?,
                () = sleep_until(wake) => {
                    if Instant::now() >= deadline {
                        // Both can fall due at once; nothing more is asked on a silent link.
                        self.check_silent()?;
                        return Ok(false);
                    }
                }
            }
        }
    }

    /// A command that arrived while waiting on the device: a setting is refused at once while a
    /// write waits, else held for up to [`HOLD_LIMIT`] until the session is idle (the held queue
    /// is bounded, rule D2); a refresh is remembered and runs when the session is idle.
    fn hold(&mut self, command: Option<SessionCommand>) -> Result<(), Stop> {
        let command = match command {
            Some(command) => match self.still_meant(command) {
                Some(command) => Some(command),
                None => return Ok(()),
            },
            None => None,
        };
        if matches!(&command, Some(SessionCommand::Set(setting, _)) if find::is_stop(setting)) {
            self.cancel_held_start();
        }
        match command {
            None | Some(SessionCommand::Close) => Err(Stop::Closed),
            Some(SessionCommand::Set(setting, reply))
                if self.write.is_some() && !find::is_stop(&setting) =>
            {
                // One write at a time, never queued behind another write.
                let _ = reply.send(Err(ApiError::WritePending));
                Ok(())
            }
            Some(SessionCommand::Set(_, reply)) if self.deferred.len() >= COMMAND_CAPACITY => {
                let _ = reply.send(Err(ApiError::TooManyRequests));
                Ok(())
            }
            Some(command @ SessionCommand::Set(..)) => {
                let deadline = Instant::now()
                    .checked_add(HOLD_LIMIT)
                    .unwrap_or_else(Instant::now);
                self.deferred.push_back(Held { command, deadline });
                Ok(())
            }
            Some(SessionCommand::Allow(_)) => Ok(()),
            // Not dropped: it runs when the session is idle again.
            Some(SessionCommand::Refresh) => {
                self.refresh_due = true;
                Ok(())
            }
        }
    }

    /// The first moment a held setting gives up.
    fn next_hold_deadline(&self) -> Option<Instant> {
        self.deferred.iter().map(|h| h.deadline).min()
    }

    /// Refuses the held settings whose 5 s are over (`WritePending`: an earlier request still
    /// has the session).
    fn expire_held(&mut self) {
        let now = Instant::now();
        let (late, waiting): (VecDeque<Held>, VecDeque<Held>) =
            self.deferred.drain(..).partition(|h| h.deadline <= now);
        self.deferred = waiting;
        for held in late {
            if let SessionCommand::Set(_, reply) = held.command {
                let _ = reply.send(Err(ApiError::WritePending));
            }
        }
    }

    fn receive(&mut self, chunk: Option<Vec<u8>>) -> Result<(), Stop> {
        let Some(bytes) = chunk else {
            return Err(Stop::LinkLost);
        };
        if !bytes.is_empty() {
            self.silent_at = None;
            self.first_byte();
        }
        for result in self.decoder.push(&bytes) {
            match result {
                Ok(frame) => {
                    self.heard();
                    self.inbox.push_back(frame);
                }
                Err(error) => debug!(%error, "frame dropped"),
            }
        }
        Ok(())
    }

    /// Handles every frame that is waiting, before a request goes out. Nothing waits for the
    /// network here: bytes already received are read, nothing more.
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

    /// Sends one request and waits up to `wait` for its reply. Returns whether it came. Frames
    /// that were waiting are handled first; an unanswered request turns what it asks about from
    /// "not read yet" into `NoReply`.
    async fn ask(&mut self, request: Request, wait: Duration) -> Result<bool, Stop> {
        self.send_held_stop().await?;
        self.drain()?;
        self.exchange(request, wait).await
    }

    /// [`Self::ask`] without the drain: the caller has drained and must not await before this.
    /// The wait also ends when the earbuds report the value of the write in flight.
    async fn exchange(&mut self, request: Request, wait: Duration) -> Result<bool, Stop> {
        self.exchange_until(request, wait, |s| s.write.is_some() && s.settled())
            .await
    }

    /// Sends one request and waits up to `wait` for its reply, or until `over`. Returns whether the
    /// reply came.
    async fn exchange_until(
        &mut self,
        request: Request,
        wait: Duration,
        over: impl Fn(&Self) -> bool,
    ) -> Result<bool, Stop> {
        self.awaiting = None;
        self.seq = self.next_seq();
        let seq = self.seq;
        let bytes = match request.encode(seq) {
            Ok(bytes) => bytes,
            Err(error) => {
                debug!(%error, "request not sent");
                return Ok(false);
            }
        };
        if request == Request::ProductId {
            self.note_product_ask(seq);
        }
        let target = target_of_request(&request);
        let sent_at = Instant::now();
        let due = sent_at.checked_add(wait).unwrap_or(sent_at);
        self.awaiting = Some(Awaiting {
            command: request.reply_command(),
            seq,
            target,
            answered: false,
        });
        self.tx.send(bytes).await.map_err(|_| Stop::LinkLost)?;
        let done = self
            .pump_until(due, |s| {
                s.awaiting.as_ref().is_none_or(|a| a.answered) || over(s)
            })
            .await?;
        let answered = self.awaiting.take().is_some_and(|a| a.answered);
        if !done {
            debug!(command = request.command(), "no reply in time");
            // The product id has its own re-ask; the init says "no reply" once that is over.
            if let Some(target) = target.filter(|_| request != Request::ProductId) {
                self.state.send_modify(|s| no_reply(s, target));
            }
        }
        Ok(answered)
    }

    /// Sends a frame that is no [`Request`] and waits up to `wait` for its reply.
    async fn send_frame(
        &mut self,
        seq: u8,
        reply: u16,
        bytes: Vec<u8>,
        wait: Duration,
    ) -> Result<(), Stop> {
        self.seq = seq;
        let now = Instant::now();
        self.awaiting = Some(Awaiting {
            command: reply,
            seq,
            target: None,
            answered: false,
        });
        self.tx.send(bytes).await.map_err(|_| Stop::LinkLost)?;
        self.pump_until(now.checked_add(wait).unwrap_or(now), |s| {
            s.awaiting.as_ref().is_none_or(|a| a.answered)
        })
        .await?;
        self.awaiting = None;
        Ok(())
    }

    fn handle_frame(&mut self, frame: &Frame) {
        if frame.command & 0x8000 == 0 {
            if self.not_ours_yet() {
                debug!("frame dropped: the device has not said that it is one of ours");
                return;
            }
            self.answer(frame);
            self.push(frame);
            return;
        }
        let own_seq = self.replies_with_own_seq(frame);
        let target = match self.awaiting.as_mut() {
            Some(a)
                if !a.answered && a.command == frame.command && (a.seq == frame.seq || own_seq) =>
            {
                a.answered = true;
                a.target
            }
            Some(_) | None => {
                if self.paced_reply(frame) || self.late_product_id(frame) {
                    return;
                }
                // Late, repeated or unasked for: never counted (a late reply must not confirm
                // a later write).
                debug!(
                    command = frame.command,
                    "reply dropped: no request waits for it"
                );
                return;
            }
        };
        self.reply(frame, target);
    }

    /// The earbuds answer with their own sequence number (the realme Buds T100, T110 and T01), so
    /// `frame` is paired with the request in flight by its command alone: the model says so, or,
    /// before it is known, the product id in `frame` names such a model. Every other model's reply
    /// must carry the request's number (derived-private: PN-OPPO-144, PN-OPPO-150; a public client
    /// pairs by command: realme-buds-control, MIT, e0952011a13e, buds/device.py:190).
    fn replies_with_own_seq(&self, frame: &Frame) -> bool {
        match self.model.or(self.by_name) {
            Some(model) if model.replies_with_own_seq() => true,
            Some(_) if self.model.is_some() => false,
            Some(_) | None => matches!(
                decode(frame),
                Ok(Message::ProductId { id })
                    if model_by_product_id(id).is_some_and(OppoModel::replies_with_own_seq)
            ),
        }
    }

    /// The reply to the request in flight.
    fn reply(&mut self, frame: &Frame, target: Option<Target>) {
        self.take_reply(frame, target);
        if frame.command == Request::NoiseControl.reply_command() {
            self.keep_unread_noise(frame);
        }
    }

    fn keep_unread_noise(&self, frame: &Frame) {
        self.state
            .send_if_modified(|s| keep_unread_noise(s, &frame.payload));
    }

    fn take_reply(&mut self, frame: &Frame, target: Option<Target>) {
        self.remember(frame);
        let now = self.clock.now();
        let model = self.model.or(self.by_name);
        if frame.command == Request::Handshake.reply_command() {
            self.caps = Capabilities::from_reply(&frame.payload);
            self.show_link_switches();
        }
        match decode(frame) {
            Ok(Message::ProductId { id }) => self.product_id(id),
            Ok(Message::WriteAck { status, .. }) => {
                self.ack_status = status;
                self.refused = status.filter(|s| *s != 0);
            }
            Ok(message) => {
                self.worked_by_name |= self.by_name.is_some();
                if let Message::Gestures(entries) = &message {
                    // A reply with no entry is no table: nothing is written from it.
                    self.table = (!entries.is_empty()).then(|| entries.clone());
                }
                self.note_bass(&message);
                let freshness = Freshness::Snapshot { read_at: now };
                if let Some(mode) = self.level_auto_may_hide(&message) {
                    self.state.send_modify(|s| noise_seen(s, mode, freshness));
                    return;
                }
                // The read of one switch alone: the row's other switches are not in it.
                if let Some(Target::Feature(feature)) = target {
                    self.state.send_modify(|s| {
                        apply_one_switch(s, model, feature, &message, freshness);
                    });
                } else {
                    self.state
                        .send_modify(|s| apply(s, model, &message, freshness, true));
                }
                if matches!(message, Message::CustomEq(_)) {
                    self.list_replies = self.list_replies.wrapping_add(1);
                    self.show_kept_curves();
                }
            }
            Err(error) => {
                debug!(%error, "reply did not decode");
                if target == Some(Target::Gestures) {
                    // A table that did not decode is no table: no write takes buttons from it.
                    self.table = None;
                }
                if let Some(target) = target {
                    let why = read_error(target, &error);
                    self.state.send_modify(|s| fail(s, target, &why));
                }
            }
        }
    }

    /// What a noise mode read says where the earbuds answer the level Auto chose, not Auto
    /// ([`OppoModel::read_hides_auto`]): the last pushed mode where the answer agrees with it, else
    /// noise cancelling with no level, which is all that is known. `None` for any other message.
    fn level_auto_may_hide(&self, message: &Message) -> Option<NoiseMode> {
        let Message::NoiseControl { event } = message else {
            return None;
        };
        let read = self
            .model
            .or(self.by_name)
            .filter(|m| m.read_hides_auto())?
            .mode_of_event(event)?;
        let NoiseMode::NoiseCancelling { level: Some(_) } = read else {
            return None;
        };
        let auto = NoiseMode::NoiseCancelling {
            level: Some(AncLevel::Auto),
        };
        let known = self.noise_pushed.filter(|m| *m == auto || *m == read);
        Some(known.unwrap_or(if read == auto {
            auto
        } else {
            NoiseMode::NoiseCancelling { level: None }
        }))
    }

    /// Keeps the equalizer in use a reply or push reports: the bass belongs to it.
    fn note_bass(&mut self, message: &Message) {
        if let Message::EqPreset(id) = message
            && self.eq_id.replace(*id).is_some_and(|old| old != *id)
        {
            self.forget_bass();
        }
    }

    /// The bass the earbuds reported was that of another equalizer: it is not shown for the one in use, and is read again.
    pub(super) fn forget_bass(&mut self) {
        if self
            .model
            .or(self.by_name)
            .is_none_or(|m| m.bass().is_none())
        {
            return;
        }
        self.bass_due = true;
        self.state
            .send_modify(|s| fail(s, Target::Bass, &ReadError::NotReadYet));
    }

    /// A push: the earbuds report a value on their own.
    fn push(&mut self, frame: &Frame) {
        let now = self.clock.now();
        let model = self.model.or(self.by_name);
        match decode(frame) {
            Ok(message) => {
                self.note_bass(&message);
                if let (Message::NoiseControl { event }, Some(model)) = (&message, model) {
                    self.noise_pushed = model.mode_of_event(event);
                }
                let freshness = Freshness::Live { received_at: now };
                self.state
                    .send_modify(|s| apply(s, model, &message, freshness, false));
            }
            Err(error) => {
                // Nothing from the payload goes to a log; nothing is applied.
                debug!(%error, target = ?target_of_push(frame), "push did not decode; nothing changed");
            }
        }
        if target_of_push(frame) == Some(Target::Noise) {
            self.keep_unread_noise(frame);
        }
    }

    /// Puts in the snapshot what this link's capabilities say about the model's switches. The model
    /// is the one the product id named, here or on an earlier link, or the one the readings are read as; a
    /// write is checked again.
    fn show_link_switches(&self) {
        let Some(model) = self.model.or(self.by_name) else {
            return;
        };
        let now = crate::oppo::link_switches(model, self.caps.as_ref());
        self.state.send_if_modified(|s| {
            let Some(o) = s.oppo.as_mut().filter(|o| o.link_switches != now) else {
                return false;
            };
            o.link_switches = now;
            true
        });
    }

    /// The product id reply: the model, or an id outside the table (a speaker's is named, and like
    /// every id outside the table nothing more is asked of it).
    fn product_id(&mut self, id: u32) {
        self.initialised = true;
        self.product_due = None;
        let answered = model_by_answer(id, self.state.borrow().name.as_deref());
        if let Some(taken_for) = self.by_name.take()
            && answered != Some(taken_for)
        {
            self.not_what_the_name_says();
        }
        if let Some(model) = answered {
            self.identity = Identity::Known;
            self.model = Some(model);
            self.state.send_modify(|s| identify(s, model));
            self.show_link_switches();
        } else {
            self.identity = Identity::NotInTable;
            self.model = None;
            self.state.send_modify(|s| match speaker_by_product_id(id) {
                Some(speaker) => recognised_speaker(s, speaker),
                None => unrecognised(s, id),
            });
        }
    }

    /// The session ends: every value turns stale, queued writes are refused.
    fn finish(&mut self, stop: Stop) {
        let now = self.clock.now();
        if matches!(stop, Stop::Silent) {
            warn!("no byte from the earbuds since the link opened: the link is silent; ending it");
            self.state.send_modify(|s| {
                no_reply(s, Target::Everything);
                if let Some(o) = s.oppo.as_mut() {
                    o.silent_link = true;
                }
            });
        }
        let link = match stop {
            Stop::LinkLost | Stop::Silent => LinkState::Lost { at: now },
            Stop::Closed => LinkState::NotConnected {
                last_seen: Some(now),
            },
        };
        self.state.send_modify(|s| {
            s.awaiting_first_read = false;
            s.link = link;
            s.silence = Silence::Answering;
            stale(s, now);
        });
        self.abandon_write();
        self.commands.close();
        let mut left: Vec<SessionCommand> = self.deferred.drain(..).map(|h| h.command).collect();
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
