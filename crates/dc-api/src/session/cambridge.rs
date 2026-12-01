// Ported from BudsLink (https://github.com/maniacx/BudsLink), cambridgeBuds/cambridgeBudsSocket.js (init :37-63, processData :100-141, handlers :143-265, setters :267-322), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Cambridge Audio session: paced init, reads, pushes, confirmed writes, stale on drop.
//!
//! Behaviour ported from upstream:
//! - The init exchange: the CSR hello, the transport info, nine notification registrations, then
//!   the reads, one frame per 100 ms (`postConnectInitialization`, :37-63; `TX_INTERVAL_MS`, :15).
//! - Replies: the firmware text (0x0105), battery (0x1B01), EQ slot (0x0B02), EQ bands (0x0B05),
//!   gestures (0x1704), the Cambridge settings, and the status push 0x0103 (`processData`).
//! - Notifications 0x0A82 (EQ bands changed) and 0x1680 (a gesture changed) make upstream read
//!   again; so do we, once.
//!
//! Our deviations (rule A5 and friends), not upstream:
//! - No write at connect. Upstream selects the user EQ slot whenever the device is on another
//!   (:166-171); we show the slot and leave it (plan call 2).
//! - Every GET has a clock. A GET not answered within 5 s of the moment it left the queue turns
//!   its reading into `Error(NoReply)` (plan call 7).
//! - A reply to a GET is a `Snapshot`; a push, a reply nobody waited for and a SET reply with no
//!   write pending are `Live`.
//! - A write sends its SET once, then one GET, and counts only when that GET's reply is the
//!   requested value (plan call 1; see `write`). It is never re-sent and there is one at a time.
//! - A write waits until nothing is queued and a frame may go out; everything received is handled
//!   first, then it is checked, marked pending and its SET leaves with nothing handled between.
//!   A GET that ran out of time is remembered for 30 s, so its late reply is not taken for the
//!   reply to a GET sent since.
//! - A frame that does not decode, a checksummed frame and an unknown frame are logged at debug by
//!   vendor, command and length, and change nothing else (plan calls 3 and 9).

use std::collections::VecDeque;
use std::convert::Infallible;
use std::future::pending;
use std::time::Duration;

use dc_core::{Clock, Freshness, LinkState, ReadError};
use dc_protocol::cambridge::frame::{Decoder, Frame, FrameError, encode};
use dc_protocol::cambridge::messages::{
    Message, MessageError, NOTIFICATION_FEATURES, Op, Request, decode,
};
use dc_protocol::cambridge::models::CambridgeModel;
use dc_protocol::cambridge::values::Gesture;
use dc_transport::Link;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::{Instant, sleep_until};
use tracing::{Instrument as _, debug, info, info_span};

mod queue;
mod values;
mod write;

use self::queue::{InFlight, Purpose, Queued, TxQueue};
use self::values::{Local, Settle, apply, battery_answered, fail_request, not_yet, slot_confirmed};
use self::write::{Step, Target, WritePlan, get_of, plan_for};
use super::SessionCommand;
use super::sony_v1::SessionEnd;
use crate::cambridge_snapshot::cambridge_unreadable;
use crate::{ApiError, DeviceSnapshot, Setting, WriteOutcome};

/// The four gestures, in `Object.values(Gesture)` order (upstream :37-63).
const GESTURES: [Gesture; 4] = [
    Gesture::Single,
    Gesture::Triple,
    Gesture::Double,
    Gesture::Long,
];

/// The feature named when a Cambridge session is asked for a setting of another brand.
const FEATURE_OTHER: &str = "settings of another brand";

/// The command id of a gesture reply (`QcRsp`, 0x1704).
const GESTURE_REPLY: u16 = 0x1704;

/// Drives one Cambridge Audio device over `link` until the link closes or
/// [`SessionCommand::Close`] arrives (or every command sender is dropped).
///
/// `state` must already hold the device's id, name, model and class; the session publishes every
/// change to the readings and the link state through it. On return every value is stale and
/// queued writes are refused with [`ApiError::NotConnected`].
pub(crate) async fn run_cambridge(
    link: Link,
    model: &'static CambridgeModel,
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

/// A received frame waiting to be handled.
enum Inbound {
    Frame(Frame),
    /// A frame with the checksum flag: its payload was not read, only its vendor and command.
    Unverified {
        vendor: u16,
        command: u16,
    },
}

/// The write in flight.
struct PendingWrite {
    target: Target,
    /// The steps still to send, after the one in flight.
    rest: VecDeque<Step>,
    /// The step whose SET and GET are queued or sent.
    step: Step,
    /// When the SET of the step in flight was queued: a change handled after it is not in the
    /// entries the write was built from, even when it arrives before the GET leaves.
    started: Instant,
    reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
}

struct Session {
    rx: mpsc::Receiver<Vec<u8>>,
    tx: mpsc::Sender<Vec<u8>>,
    decoder: Decoder,
    /// Frames decoded from received bytes and not handled yet, in arrival order.
    inbox: VecDeque<Inbound>,
    model: &'static CambridgeModel,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
    queue: TxQueue,
    local: Local,
    /// A reply to one of our GETs arrived on this link.
    initialised: bool,
    write: Option<PendingWrite>,
    /// A write asked for and not started: it starts when nothing is queued and a frame may go out,
    /// so it is built from what was received up to that moment and its SET leaves at once.
    deferred: Option<Deferred>,
    /// When each GET was last answered on this link (by any reply to it, late or not).
    answered: Vec<(Request, Instant)>,
    /// When the device last said the reading a GET reads had changed (a change notification),
    /// whether or not a GET was sent for it: one folded into a GET already out is not read again.
    changed: Vec<(Request, Instant)>,
}

/// A write asked for and not started, with when it was asked.
struct Deferred {
    setting: Setting,
    reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
    since: Instant,
}

impl Deferred {
    /// When the hold ends.
    fn deadline(&self) -> Instant {
        self.since.checked_add(HOLD_LIMIT).unwrap_or(self.since)
    }
}

/// How long a write may be held until the send queue is empty. Past it the write is refused with
/// [`ApiError::TooManyRequests`]; nothing was sent.
const HOLD_LIMIT: Duration = Duration::from_secs(5);

impl Session {
    fn new(
        link: Link,
        model: &'static CambridgeModel,
        clock: Clock,
        state: watch::Sender<DeviceSnapshot>,
        commands: mpsc::Receiver<SessionCommand>,
    ) -> Self {
        Self {
            rx: link.rx,
            tx: link.tx,
            decoder: Decoder::new(),
            inbox: VecDeque::new(),
            model,
            clock,
            state,
            commands,
            queue: TxQueue::new(Instant::now()),
            local: Local::default(),
            initialised: false,
            write: None,
            deferred: None,
            answered: Vec::new(),
            changed: Vec::new(),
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
            if s.cambridge.is_none() {
                cambridge_unreadable(s, model, &ReadError::NotReadYet);
            } else {
                s.make_stale(now);
                not_yet(s);
            }
        });
        for request in self.init_requests() {
            self.queue.push(request, Purpose::Read);
        }
    }

    /// The init exchange, in upstream's order (:37-63). A feature the model lacks is not asked.
    fn init_requests(&self) -> Vec<Request> {
        let mut out = vec![Request::CsrHello, Request::SetTransportInfo];
        out.extend(
            NOTIFICATION_FEATURES
                .iter()
                .map(|f| Request::RegisterNotification(*f)),
        );
        out.extend(self.read_requests());
        out
    }

    /// Every GET: what a refresh asks again.
    fn read_requests(&self) -> Vec<Request> {
        let caps = &self.model.caps;
        let mut out = vec![Request::GetAppVersion, Request::GetBattery];
        if caps.eq.is_some() {
            out.push(Request::GetEqSlot);
            out.push(Request::GetEqBands);
        }
        if caps.touch_controls {
            out.extend(GESTURES.iter().map(|g| Request::GetGesture(*g)));
        }
        if !caps.noise_modes.is_empty() {
            out.push(Request::GetNoiseControl);
        }
        if !caps.voice_prompts.is_empty() {
            out.push(Request::GetVoicePrompt);
        }
        if !caps.auto_power_off.is_empty() {
            out.push(Request::GetAutoPowerOff);
        }
        for (has, request) in [
            (caps.dynamic_eq, Request::GetDynamicEq),
            (caps.gaming_mode, Request::GetGamingMode),
            (caps.wear_detection, Request::GetWearDetection),
            (caps.mono, Request::GetMono),
            (caps.sleep_mode, Request::GetSleep),
            (caps.ldac, Request::GetCodecs),
        ] {
            if has {
                out.push(request);
            }
        }
        out
    }

    async fn serve(&mut self) -> Result<Infallible, Stop> {
        loop {
            // Everything already received is handled before the next frame goes out or a command
            // is looked at (cross-brand ruling): a notification that waits must not be overtaken
            // by a write built on what it changes.
            self.drain()?;
            if let Some(inbound) = self.inbox.pop_front() {
                self.handle_inbound(inbound);
                continue;
            }
            let now = Instant::now();
            if self.deferred.as_ref().is_some_and(|d| d.deadline() <= now)
                && !self.queue.is_idle(now)
            {
                if let Some(held) = self.deferred.take() {
                    debug!("write held too long behind the send queue");
                    let _ = held.reply.send(Err(ApiError::TooManyRequests));
                }
                continue;
            }
            if self.deferred.is_some() && self.queue.is_idle(now) {
                self.start_write(now).await?;
                continue;
            }
            if let Some(queued) = self.queue.pop_due(now) {
                self.send(queued, now).await?;
                continue;
            }
            let expired = self.queue.expired(now);
            if !expired.is_empty() {
                for flight in expired {
                    self.expire(&flight);
                }
                continue;
            }
            let slot = (self.deferred.is_some() && self.queue.next_send().is_none())
                .then(|| self.queue.next_slot());
            let hold = self.deferred.as_ref().map(Deferred::deadline);
            let wake = [self.queue.next_send(), self.queue.next_expiry(), slot, hold]
                .into_iter()
                .flatten()
                .min();
            tokio::select! {
                chunk = self.rx.recv() => self.receive(chunk)?,
                command = self.commands.recv() => match command {
                    Some(command) => {
                        self.drain()?;
                        self.handle_inbox();
                        self.command(command);
                    }
                    None => return Err(Stop::Closed),
                },
                () = async {
                    match wake {
                        Some(at) => sleep_until(at).await,
                        None => pending().await,
                    }
                } => {}
            }
        }
    }

    /// Takes every chunk that is already waiting on the link, without waiting for more.
    fn drain(&mut self) -> Result<(), Stop> {
        loop {
            match self.rx.try_recv() {
                Ok(chunk) => self.receive(Some(chunk))?,
                Err(mpsc::error::TryRecvError::Empty) => return Ok(()),
                Err(mpsc::error::TryRecvError::Disconnected) => return self.receive(None),
            }
        }
    }

    /// Handles every frame received so far, in order.
    fn handle_inbox(&mut self) {
        while let Some(inbound) = self.inbox.pop_front() {
            self.handle_inbound(inbound);
        }
    }

    fn handle_inbound(&mut self, inbound: Inbound) {
        match inbound {
            Inbound::Frame(frame) => self.handle_frame(&frame),
            Inbound::Unverified { vendor, command } => self.unverified(vendor, command),
        }
    }

    fn receive(&mut self, chunk: Option<Vec<u8>>) -> Result<(), Stop> {
        let Some(bytes) = chunk else {
            return Err(Stop::LinkLost);
        };
        for result in self.decoder.push(&bytes) {
            match result {
                Ok(frame) => self.inbox.push_back(Inbound::Frame(frame)),
                // Vendor and command only: nothing from the payload goes to a log.
                Err(error) => {
                    debug!(%error, "frame dropped");
                    if let FrameError::ChecksumNotVerified { vendor, command } = error {
                        self.inbox
                            .push_back(Inbound::Unverified { vendor, command });
                    }
                }
            }
        }
        Ok(())
    }

    /// Sends one queued frame. A GET's wait starts now.
    async fn send(&mut self, queued: Queued, now: Instant) -> Result<(), Stop> {
        match encode(&queued.request.frame()) {
            Ok(bytes) => {
                self.queue.sent(&queued, now);
                self.tx.send(bytes).await.map_err(|_| Stop::LinkLost)
            }
            Err(error) => {
                debug!(%error, "request not sent");
                Ok(())
            }
        }
    }

    fn command(&mut self, command: SessionCommand) {
        match command {
            SessionCommand::Set(setting, reply) => self.set(setting, reply),
            SessionCommand::Refresh => {
                for request in self.read_requests() {
                    self.queue.push_read(request);
                }
            }
            // Handled by `serve` through the closed channel: `Close` ends the session there.
            SessionCommand::Close => self.commands.close(),
        }
    }

    /// A write is asked for. It is started by [`Self::start_write`] once nothing is queued and a
    /// frame may go out: everything received up to then is handled first, and nothing is handled
    /// between the checks and the SET leaving.
    fn set(&mut self, setting: Setting, reply: oneshot::Sender<Result<WriteOutcome, ApiError>>) {
        if self.write.is_some() || self.deferred.is_some() {
            let _ = reply.send(Err(ApiError::WritePending));
            return;
        }
        // A write that cannot be made says so now; one that can waits for its turn, and is checked
        // again when it starts.
        match self.plan(setting) {
            Ok(_) => {
                self.deferred = Some(Deferred {
                    setting,
                    reply,
                    since: Instant::now(),
                });
            }
            Err(error) => {
                let _ = reply.send(Err(error));
            }
        }
    }

    /// Checks the deferred setting and, if it can be written, marks it pending and sends its SET.
    async fn start_write(&mut self, now: Instant) -> Result<(), Stop> {
        let Some(Deferred { setting, reply, .. }) = self.deferred.take() else {
            return Ok(());
        };
        match self.begin(setting) {
            Ok(plan) => {
                let WritePlan { target, steps } = plan;
                let mut rest: VecDeque<Step> = steps.into();
                let Some(step) = rest.pop_front() else {
                    let _ = reply.send(Err(ApiError::StateUnknown {
                        feature: "settings",
                    }));
                    return Ok(());
                };
                self.queue_step(&step);
                self.write = Some(PendingWrite {
                    target,
                    rest,
                    step,
                    started: Instant::now(),
                    reply,
                });
                // The queue was empty and the gap is over: this is the SET.
                if let Some(queued) = self.queue.pop_due(now) {
                    self.send(queued, now).await?;
                }
            }
            Err(error) => {
                let _ = reply.send(Err(error));
            }
        }
        Ok(())
    }

    /// The checks that need only the readings: the setting is of this brand and model, and what the
    /// write builds on was reported on this link. Nothing is sent and nothing changes.
    fn plan(&self, setting: Setting) -> Result<WritePlan, ApiError> {
        let setting = match setting {
            Setting::Cambridge(setting) => setting,
            Setting::Listening(_)
            | Setting::EqPreset(_)
            | Setting::EqBands(_)
            | Setting::SpeakToChat(_)
            | Setting::SpeakToChatConfig(_)
            | Setting::Dsee(_)
            | Setting::PauseWhenTakenOff(_)
            | Setting::AutoPowerOff(_)
            | Setting::VoiceNotifications(_)
            | Setting::Galaxy(_) => {
                return Err(ApiError::FeatureNotOnModel {
                    feature: FEATURE_OTHER,
                    model: self.model.name,
                });
            }
        };
        if self.write.is_some() {
            return Err(ApiError::WritePending);
        }
        let readings = self.state.borrow().cambridge.clone();
        let readings = readings.ok_or(ApiError::StateUnknown {
            feature: "settings",
        })?;
        plan_for(&setting, &readings, self.model, &self.local)
    }

    fn begin(&mut self, setting: Setting) -> Result<WritePlan, ApiError> {
        let plan = self.plan(setting)?;
        // A touch write rewrites the whole entry list from what was read. A read of that gesture
        // is still out: its reply may say the device is not where the readings think it is.
        // Every other write is built from the value asked for (an equalizer write also takes its
        // steps from the slot reading), not from a reply still owed, so an owed reply never
        // refuses it (exec brief, Amendment 2); its own GET is decided by the replies after it.
        if matches!(plan.target, Target::Touch(..))
            && plan.steps.iter().any(|step| self.queue.has(&step.get))
        {
            return Err(ApiError::WritePending);
        }
        let now = self.clock.now();
        let target = plan.target.clone();
        let mut result = Ok(());
        self.state.send_if_modified(|s| match s.cambridge.as_mut() {
            Some(c) => match target.mark_pending(c, now) {
                Ok(()) => true,
                Err(error) => {
                    result = Err(error);
                    false
                }
            },
            None => false,
        });
        result?;
        Ok(plan)
    }

    fn queue_step(&mut self, step: &Step) {
        self.queue.push(step.set.clone(), Purpose::WriteSet);
        self.queue.push(step.get.clone(), Purpose::WriteGet);
    }

    fn handle_frame(&mut self, frame: &Frame) {
        let key = (frame.vendor.0, frame.command);
        match decode(frame) {
            Ok(Message::Unknown {
                vendor,
                command,
                len,
            }) => {
                debug!(vendor, command, len, "message not handled");
            }
            Ok(message) => self.handle_message(key, message),
            Err(MessageError::BadLength { command, len }) => {
                debug!(
                    command,
                    len, "reply does not fit its layout; nothing applied"
                );
                self.bad_reply(key, command, &frame.payload);
            }
        }
    }

    /// A reply that did not decode: the GET it answers, if any, ends with `InvalidValue`. A
    /// gesture reply names its gesture in its first payload byte, when it has one.
    fn bad_reply(&mut self, key: (u16, u16), command: u16, payload: &[u8]) {
        let named = match (key.1, payload.first()) {
            (GESTURE_REPLY, Some(raw)) => Gesture::from_raw(*raw),
            _ => None,
        };
        let error = ReadError::InvalidValue {
            what: "reply length",
            raw: u32::try_from(payload.len()).unwrap_or(u32::MAX),
        };
        debug!(command, "get answered with a reply that does not fit");
        self.fail_reply(key, named, &error);
    }

    /// A frame with the checksum flag: its payload is not read, so a GET it may answer ends with a
    /// typed error, not with a wait for a reply that has already come (coordinator ruling, fix
    /// round 1). With no GET waiting for it, it changes nothing.
    fn unverified(&mut self, vendor: u16, command: u16) {
        let error = ReadError::InvalidValue {
            what: "checksum not verified",
            raw: 0,
        };
        self.fail_reply((vendor, command), None, &error);
    }

    /// Ends the oldest awaited GET of reply key `key` (of `gesture`, when one is named) with
    /// `error`.
    fn fail_reply(&mut self, key: (u16, u16), gesture: Option<Gesture>, error: &ReadError) {
        let wanted = |request: &Request| match (gesture, request) {
            (Some(want), Request::GetGesture(got)) => want == *got,
            (Some(_) | None, _) => true,
        };
        // A late reply to a GET whose wait ran out says nothing about the GETs sent since.
        if self.queue.late(key, Instant::now(), wanted) {
            return;
        }
        let Some(flight) = self.queue.take_reply(key, wanted) else {
            return;
        };
        let InFlight {
            request, purpose, ..
        } = flight;
        match purpose {
            Purpose::WriteGet => self.conclude(false, false),
            Purpose::Read | Purpose::WriteSet => {
                self.state.send_modify(|s| {
                    fail_request(s, &mut self.local, &request, error);
                });
            }
        }
    }

    fn handle_message(&mut self, key: (u16, u16), message: Message) {
        match message {
            Message::EqBandsChanged => {
                note_at(&mut self.changed, Request::GetEqBands);
                self.queue.push_read(Request::GetEqBands);
                return;
            }
            Message::GestureChanged(gesture) => {
                note_at(&mut self.changed, Request::GetGesture(gesture));
                self.queue.push_read(Request::GetGesture(gesture));
                return;
            }
            Message::AppVersion(_)
            | Message::Battery(_)
            | Message::StatusBattery { .. }
            | Message::EqSlot(_)
            | Message::EqBands(_)
            | Message::Gesture { .. }
            | Message::NoiseControl { .. }
            | Message::VoicePrompt { .. }
            | Message::AutoPowerOff { .. }
            | Message::Toggle { .. }
            | Message::Ldac(_)
            | Message::Unknown { .. } => {}
        }
        let now = self.clock.now();
        // A SET reply never answers one of our GETs; everything else may.
        let answers_get = !matches!(reply_op(&message), Some(Op::Set));
        let message_ref = &message;
        // The late reply to a GET whose wait ran out is not the reply to a GET sent since: it is
        // a report received now, and no more.
        let late = answers_get
            && self
                .queue
                .late(key, Instant::now(), |request| answers(request, message_ref));
        let flight = if answers_get && !late {
            self.queue
                .take_reply(key, |request| answers(request, message_ref))
        } else {
            None
        };
        if answers_get {
            self.note_answered(&message);
        }
        let model = self.model;
        match flight {
            Some(
                flight @ InFlight {
                    purpose: Purpose::WriteGet,
                    ..
                },
            ) => {
                let at = Instant::now();
                if self.queue.quarantine_live(at) {
                    // The write owes no debt for this reply, but its own reply may still come:
                    // it must not confirm the next write (exec brief, Ruling 3b-d).
                    self.queue.quarantined(&flight, at);
                    self.report_without_settling(message);
                } else {
                    self.settle(message);
                }
            }
            Some(InFlight { .. }) => {
                self.initialised = true;
                let freshness = Freshness::Snapshot { read_at: now };
                self.state.send_modify(|s| {
                    battery_answered(s, model, &message);
                    apply(
                        s,
                        model,
                        &mut self.local,
                        message,
                        freshness,
                        Settle::Report,
                    );
                });
            }
            None => {
                // A push, a SET reply, or a reply nobody waits for: current as received. A late
                // reply to a GET that ran out is a report too, kept by a pending reading.
                let freshness = Freshness::Live { received_at: now };
                let settle = if late { Settle::Report } else { Settle::No };
                self.state.send_modify(|s| {
                    apply(s, model, &mut self.local, message, freshness, settle);
                });
            }
        }
    }

    /// The reply to a write's GET while an entry forgotten before its time is a ghost: it may be
    /// that entry's own late reply, so it is a report and not the write's confirmation (exec
    /// brief, Amendment 3b). The write ends `NotConfirmed`.
    fn report_without_settling(&mut self, message: Message) {
        let model = self.model;
        let freshness = Freshness::Snapshot {
            read_at: self.clock.now(),
        };
        self.state.send_modify(|s| {
            apply(
                s,
                model,
                &mut self.local,
                message,
                freshness,
                Settle::Report,
            );
        });
        self.conclude(false, false);
    }

    /// Remembers that the GET `message` answers was answered now.
    fn note_answered(&mut self, message: &Message) {
        if let Some(request) = request_of(message) {
            note_at(&mut self.answered, request);
        }
    }

    /// The reply to the GET that confirms the write.
    fn settle(&mut self, message: Message) {
        let now = self.clock.now();
        let model = self.model;
        let Some(write) = self.write.as_ref() else {
            return;
        };
        let verdict = write.step.expect.verdict(&message);
        let more = !write.rest.is_empty();
        let freshness = Freshness::Snapshot { read_at: now };
        match verdict {
            // Not a usable report of the setting: the write is not confirmed.
            None => self.conclude(false, false),
            // The slot step of a two-step equalizer write went through: the bands follow.
            Some(true) if more => {
                let slot = match &message {
                    Message::EqSlot(slot) => Some(*slot),
                    Message::AppVersion(_)
                    | Message::Battery(_)
                    | Message::StatusBattery { .. }
                    | Message::EqBands(_)
                    | Message::EqBandsChanged
                    | Message::Gesture { .. }
                    | Message::GestureChanged(_)
                    | Message::NoiseControl { .. }
                    | Message::VoicePrompt { .. }
                    | Message::AutoPowerOff { .. }
                    | Message::Toggle { .. }
                    | Message::Ldac(_)
                    | Message::Unknown { .. } => None,
                };
                self.state.send_modify(|s| {
                    apply(s, model, &mut self.local, message, freshness, Settle::No);
                    // The device has said it is on this slot: a later time-out must not show the
                    // old one as the last confirmed value.
                    if let Some(slot) = slot {
                        slot_confirmed(s, slot);
                    }
                });
                self.next_step();
            }
            Some(verdict) => {
                self.state.send_modify(|s| {
                    apply(
                        s,
                        model,
                        &mut self.local,
                        message,
                        freshness,
                        Settle::Yes(Some(verdict)),
                    );
                });
                self.conclude(verdict, true);
            }
        }
    }

    fn next_step(&mut self) {
        let Some(write) = self.write.as_mut() else {
            return;
        };
        match write.rest.pop_front() {
            Some(step) => {
                write.step = step.clone();
                write.started = Instant::now();
                self.queue_step(&step);
            }
            None => self.conclude(false, false),
        }
    }

    /// Ends the write. `applied` says the reading already shows the device's report; otherwise
    /// the pending state is timed out.
    fn conclude(&mut self, confirmed: bool, applied: bool) {
        let Some(write) = self.write.take() else {
            return;
        };
        if !applied {
            self.state.send_modify(|s| {
                if let Some(c) = s.cambridge.as_mut() {
                    write.target.time_out(c);
                }
            });
        }
        let outcome = if confirmed {
            WriteOutcome::Confirmed
        } else {
            WriteOutcome::NotConfirmed
        };
        let _ = write.reply.send(Ok(outcome));
    }

    /// An awaited GET got no reply in time.
    fn expire(&mut self, flight: &InFlight) {
        match flight.purpose {
            Purpose::WriteGet => {
                let started = self.write.as_ref().map_or(flight.sent_at, |w| w.started);
                self.conclude(false, false);
                // A change the device announced after the write started (its SET was queued)
                // was folded into this GET, or came while it was out: the entries held are out
                // of date and nothing read them again.
                if self
                    .changed
                    .iter()
                    .any(|(r, at)| *r == flight.request && *at >= started)
                {
                    self.queue.push_read(flight.request.clone());
                }
            }
            Purpose::Read | Purpose::WriteSet => {
                // A reply to this GET came after it was sent (a late reply to an older one, which
                // is all we can tell): the reading was answered since, and is not "no reply".
                // A change the device announced after that answer makes it out of date again: the
                // re-read that change calls for was folded into this GET, so it is not sent.
                let bar = self
                    .changed
                    .iter()
                    .filter(|(r, _)| *r == flight.request)
                    .map(|(_, at)| *at)
                    .fold(flight.sent_at, Instant::max);
                if self
                    .answered
                    .iter()
                    .any(|(r, at)| *r == flight.request && *at > bar)
                {
                    debug!("get expired, but its reading was answered since it was sent");
                    return;
                }
                debug!("no reply within 5 s");
                self.state.send_modify(|s| {
                    fail_request(s, &mut self.local, &flight.request, &ReadError::NoReply);
                });
            }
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
        if let Some(write) = self.write.take() {
            let _ = write.reply.send(Ok(WriteOutcome::NotConfirmed));
        }
        if let Some(held) = self.deferred.take() {
            let _ = held.reply.send(Err(ApiError::NotConnected));
        }
        self.queue.clear();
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

/// Records `now` as the time of `request` in `list`.
fn note_at(list: &mut Vec<(Request, Instant)>, request: Request) {
    let now = Instant::now();
    match list.iter_mut().find(|(r, _)| *r == request) {
        Some(entry) => entry.1 = now,
        None => list.push((request, now)),
    }
}

/// The GET a decoded reply answers; none for a notification, a status push or a SET reply.
fn request_of(message: &Message) -> Option<Request> {
    match message {
        Message::AppVersion(_) => Some(Request::GetAppVersion),
        Message::Battery(_) => Some(Request::GetBattery),
        Message::EqSlot(_) => Some(Request::GetEqSlot),
        Message::EqBands(_) => Some(Request::GetEqBands),
        Message::Gesture { gesture, .. } => Some(Request::GetGesture(*gesture)),
        Message::Ldac(_) => Some(Request::GetCodecs),
        Message::NoiseControl { reply_to, .. } => {
            (*reply_to == Op::Get).then_some(Request::GetNoiseControl)
        }
        Message::VoicePrompt { reply_to, .. } => {
            (*reply_to == Op::Get).then_some(Request::GetVoicePrompt)
        }
        Message::AutoPowerOff { reply_to, .. } => {
            (*reply_to == Op::Get).then_some(Request::GetAutoPowerOff)
        }
        Message::Toggle {
            toggle, reply_to, ..
        } => (*reply_to == Op::Get).then(|| get_of(*toggle)),
        Message::StatusBattery { .. }
        | Message::EqBandsChanged
        | Message::GestureChanged(_)
        | Message::Unknown { .. } => None,
    }
}

/// Which request a decoded reply answers, where the message says (a notification never does).
fn reply_op(message: &Message) -> Option<Op> {
    match message {
        Message::NoiseControl { reply_to, .. }
        | Message::VoicePrompt { reply_to, .. }
        | Message::AutoPowerOff { reply_to, .. }
        | Message::Toggle { reply_to, .. } => Some(*reply_to),
        Message::AppVersion(_)
        | Message::Battery(_)
        | Message::StatusBattery { .. }
        | Message::EqSlot(_)
        | Message::EqBands(_)
        | Message::EqBandsChanged
        | Message::Gesture { .. }
        | Message::GestureChanged(_)
        | Message::Ldac(_)
        | Message::Unknown { .. } => None,
    }
}

/// Whether `message` can be the reply to `request` beyond the reply key: a gesture reply names
/// its gesture.
fn answers(request: &Request, message: &Message) -> bool {
    match request {
        Request::GetGesture(want) => match message {
            Message::Gesture { gesture, .. } => want == gesture,
            Message::AppVersion(_)
            | Message::Battery(_)
            | Message::StatusBattery { .. }
            | Message::EqSlot(_)
            | Message::EqBands(_)
            | Message::EqBandsChanged
            | Message::GestureChanged(_)
            | Message::NoiseControl { .. }
            | Message::VoicePrompt { .. }
            | Message::AutoPowerOff { .. }
            | Message::Toggle { .. }
            | Message::Ldac(_)
            | Message::Unknown { .. } => false,
        },
        Request::CsrHello
        | Request::SetTransportInfo
        | Request::RegisterNotification(_)
        | Request::GetAppVersion
        | Request::GetBattery
        | Request::GetEqSlot
        | Request::GetEqBands
        | Request::SetEqSlot(_)
        | Request::SetEqBands(_)
        | Request::SetGesture(..)
        | Request::GetNoiseControl
        | Request::SetNoiseControl(_)
        | Request::GetVoicePrompt
        | Request::SetVoicePrompt(_)
        | Request::GetAutoPowerOff
        | Request::SetAutoPowerOff(_)
        | Request::GetDynamicEq
        | Request::GetGamingMode
        | Request::GetWearDetection
        | Request::GetMono
        | Request::GetSleep
        | Request::SetToggle(..)
        | Request::GetCodecs
        | Request::SetLdac(_) => true,
    }
}

#[cfg(test)]
mod tests;
