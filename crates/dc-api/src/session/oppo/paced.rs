// Our code. The behaviour it follows is derived-private: PN-OPPO-404 to PN-OPPO-408 and
// PN-OPPO-410 to PN-OPPO-412 (owner ruling 2026-12-17: the Nord rows take the session of that
// source).

//! The paced session of the Nord rows ([`SessionRules::Paced`]).
//!
//! - The init waits 300 ms, then sends the handshake, the product id and the event codes 200 ms
//!   apart, then the subscription, then the reads 200 ms apart, without waiting for replies. A
//!   read the command bitmap does not list is not sent (its reading is `NotReported`); with the
//!   batch bit these reads go out in one `0x012F`. Before the bitmap arrives every read counts as
//!   listed, and the batch does not: the reads then go one by one. A batch nothing of which is answered
//!   within 2 s is followed by its reads one by one.
//! - A product id that is not answered is asked for once more after the reads, and later by the idle
//!   session ([`super::identity`]).
//! - Then four reads go one at a time, 200 ms apart and never in the batch: the gesture table, the
//!   custom equalizer list, the dual connection list (each behind [`Session::admit`]) and the
//!   hearing profile's own switch read. The replies of the first three are the large ones, and a
//!   batch reply the earbuds cut into pieces would be lost whole, battery and noise control with it.
//!   The second and third are sent only with their bit; a bitmap that comes late, while the init
//!   still waits for a reply, sends them then.
//! - The switch read of the init carries sequence number `00` (the hearing profile's does not), its
//!   battery read `F0`; everything else, and every request after the init, the counter `01`-`BF`.
//! - The init ends when every read is answered or its 5 s are over (`NoReply`). A reply counts only
//!   with the command and sequence number of a read that waits.
//! - The battery is read again every 5 minutes after the init.
//! - A link with no byte from the earbuds 8 s after it opened is ended: it is silent.
//!
//! Deliberately not taken (`docs/oppo-id-audit.md`, "The Nord rows' session"): the reads of settings this
//! app does not have, the subscription to more than battery, wearing and noise control, a later
//! switch read with `00`, and applying a read reply whatever its sequence number.

use std::time::Duration;

use dc_core::ReadError;
use dc_protocol::oppo::frame::{Frame, next_seq};
use dc_protocol::oppo::init::{
    BATCH, BATCH_REPLY, INIT_BATTERY_SEQ, InitRequest, OFFERED_REPLY, STATUS_SEQ, next_paced_seq,
    offered_codes, unbatch,
};
use dc_protocol::oppo::messages::Request;
use dc_protocol::oppo::models::{
    Feature, HEARING_PROFILE_QUERY, OppoModel, SessionRules, all_models,
};
use tokio::time::Instant;
use tracing::debug;

use super::reads::bass_read;
use super::values::{Target, fail, no_reply, target_of_request};
use super::{Identity, Session, Stop};
use crate::REPLY_WAIT;

/// Before the first frame.
const FIRST: Duration = Duration::from_millis(300);
/// Between two frames of the init.
const SPACING: Duration = Duration::from_millis(200);
/// Between two battery reads after the init.
pub(super) const BATTERY_POLL: Duration = Duration::from_secs(300);
/// No byte from the earbuds this long after the link opened: the link is silent.
pub(super) const SILENT_AFTER: Duration = Duration::from_secs(8);

/// How long the batch waits for any answer before its reads go out one by one. Their late answers still
/// count. Our choice: real answers took up to 3.6 s, and a read that is answered twice does no harm.
const BATCH_WAIT: Duration = Duration::from_secs(2);

/// The batch of the init while nothing of it is answered.
#[derive(Debug)]
pub(super) struct Batch {
    /// Its reads, each with its fixed sequence number when it goes alone.
    reads: Vec<(Request, Option<u8>)>,
    /// When they go out alone.
    due: Instant,
}

/// The events the session subscribes to: battery, wearing, noise control.
const EVENTS: [u8; 3] = [0x01, 0x02, 0x03];

/// A read that goes alone after the others, and whether a model has it.
type AloneRead = (Request, fn(&OppoModel) -> bool);

/// The reads that go alone, in this order. The hearing profile's has the switch read's command, and
/// two of one command in a batch share a sequence number, so their answers could not be told apart;
/// the replies of the others are large, and one cut into pieces is lost whole.
const ALONE: [AloneRead; 4] = [
    (Request::Gestures, |m| m.gestures().is_some()),
    (Request::CustomEqList, OppoModel::has_custom_eq),
    (Request::Hosts, |m| m.has(Feature::DualConnection)),
    (Request::FeatureSwitches(&HEARING_PROFILE_QUERY), |m| {
        m.has(Feature::HearingProfile)
    }),
];

/// A read of the paced init that waits for its reply.
#[derive(Debug)]
pub(super) struct Outstanding {
    /// The command its reply carries.
    command: u16,
    /// The sequence number its reply carries.
    seq: u8,
    /// The readings it asks about; `None` for the handshake, product id, event codes and
    /// subscription.
    target: Option<Target>,
    /// It went out in a batch.
    batch: bool,
    /// The init waits for it: a read with readings, or the product id. The acknowledgements of the
    /// handshake, event codes and subscription are not waited for (two models of the family never
    /// acknowledge the subscription).
    settles: bool,
    /// When it is given up.
    deadline: Instant,
}

/// The paced model a device named `name` is, if its name is a Nord row's label (the source finds
/// the model by the exact name first).
pub(super) fn paced_by_name(name: Option<&str>) -> Option<&'static OppoModel> {
    let name = name?;
    all_models().find(|m| m.session == SessionRules::Paced && m.label() == name)
}

/// The model with this name, where its link needs care before the product id reply names it.
pub(super) fn quirky_by_name(name: Option<&str>) -> Option<&'static OppoModel> {
    let name = name?;
    all_models().find(|m| (m.ends_silent_link() || m.repeats_first_read()) && m.label() == name)
}

impl Session {
    /// The next sequence number of the counter.
    pub(super) fn next_seq(&self) -> u8 {
        if self.rules == SessionRules::Paced {
            next_paced_seq(self.seq)
        } else {
            next_seq(self.seq)
        }
    }

    /// Whether the bitmap lists `command`; before it arrives, or when the reply has no bitmap byte,
    /// every command is listed (derived-private: PN-OPPO-410). For the choice of reads only: neither
    /// the batch nor a write gate counts a missing bitmap as leave.
    fn allows(&self, command: u16) -> bool {
        self.caps
            .as_ref()
            .filter(|caps| caps.covers(0))
            .is_none_or(|caps| caps.allows(command))
    }

    /// Whether the bitmap says that the earbuds take the batch. A missing one, or a reply without a
    /// bitmap byte, does not.
    fn takes_batch(&self) -> bool {
        self.caps
            .as_ref()
            .is_some_and(|caps| caps.covers(0) && caps.allows(BATCH))
    }

    /// Whether `request` may go out after the init: on the paced session only what the bitmap
    /// lists.
    pub(super) fn listed(&self, request: &Request) -> bool {
        self.rules != SessionRules::Paced || self.allows(request.command())
    }

    /// The paced init.
    pub(super) async fn init_paced(&mut self) -> Result<(), Stop> {
        let t0 = Instant::now();
        let mut at = t0.checked_add(FIRST).unwrap_or(t0);
        self.wait_until(at).await?;
        self.send_read(Request::Handshake, None).await?;
        at = later(at);
        self.wait_until(at).await?;
        self.send_read(Request::ProductId, None).await?;
        at = later(at);
        self.wait_until(at).await?;
        self.send_init(InitRequest::BroadcastCodes, OFFERED_REPLY)
            .await?;
        at = later(at);
        self.wait_until(at).await?;
        self.subscribe().await?;
        let read_for;
        (at, read_for) = self.send_reads(at).await?;
        let unread = self.send_alone(&ALONE, at).await?;
        self.ask_product_id_twice().await?;
        let now = Instant::now();
        self.battery_due = Some(now.checked_add(BATTERY_POLL).unwrap_or(now));
        self.settle_reads(unread).await?;
        if self.unnamed() {
            debug!("no product id reply");
            self.state.send_modify(|s| no_reply(s, Target::Everything));
            self.ask_product_id_later();
        } else if self.model.is_some() && self.model != read_for {
            // The product id came after the reads of another model had gone out.
            self.refresh_due = true;
        }
        Ok(())
    }

    /// The product id once more, after the reads, if it is not answered yet. The init does not wait for
    /// this answer; it counts whenever it comes.
    async fn ask_product_id_twice(&mut self) -> Result<(), Stop> {
        if self.unnamed() {
            self.wait_until(later(Instant::now())).await?;
        }
        if self.unnamed() {
            self.send_read(Request::ProductId, None).await?;
            if let Some(asked) = self.reads.last_mut() {
                asked.settles = false;
            }
        }
        Ok(())
    }

    /// Sends the reads of the init, the first one spacing after `at`: in one batch when the bitmap
    /// lists it, else one by one. Without a bitmap nothing says that the earbuds take a batch, and one
    /// they ignore would cost every reading in it. Returns when the last one went out, and the model
    /// they are for.
    async fn send_reads(
        &mut self,
        mut at: Instant,
    ) -> Result<(Instant, Option<&'static OppoModel>), Stop> {
        let mut due = later(at);
        self.wait_until(due).await?;
        self.read_by_name();
        let model = self.paced_model();
        let reads = self.paced_reads();
        if self.takes_batch() && !reads.is_empty() {
            at = due;
            self.send_batch(reads).await?;
        } else {
            for (request, seq) in reads {
                self.wait_until(due).await?;
                at = due;
                self.send_read(request, seq).await?;
                due = later(at);
            }
        }
        Ok((at, model))
    }

    /// Sends the reads of a batch nothing of which was answered in time one by one, with the pause of
    /// the init before each.
    async fn send_unanswered_batch(&mut self) -> Result<(), Stop> {
        let now = Instant::now();
        let Some(batch) = self.batch.take_if(|b| b.due <= now) else {
            return Ok(());
        };
        debug!("no answer to the batch; reading one by one");
        for (n, (request, seq)) in batch.reads.into_iter().enumerate() {
            if n > 0 {
                self.wait_until(later(Instant::now())).await?;
            }
            self.send_read(request, seq).await?;
        }
        Ok(())
    }

    /// Sends those of `reads` the model has and the bitmap lets out, one at a time, the first one
    /// spacing after `at`. Both are asked when a read is due, not before. Returns the reads held
    /// back while this link has no bitmap.
    async fn send_alone(
        &mut self,
        reads: &[AloneRead],
        mut at: Instant,
    ) -> Result<Vec<AloneRead>, Stop> {
        let mut unread = Vec::new();
        for read in reads {
            let (request, wanted) = read;
            let due = later(at).max(Instant::now());
            self.wait_until(due).await?;
            if !self.paced_model().is_some_and(wanted) {
                continue;
            }
            if self.admit(request) {
                at = due;
                self.send_read(*request, None).await?;
            } else if self.caps.is_none() {
                unread.push(*read);
            }
        }
        Ok(unread)
    }

    /// Handles frames until `at`; a command meanwhile is held, but a stop of
    /// find my earbuds goes out as soon as it may.
    async fn wait_until(&mut self, at: Instant) -> Result<(), Stop> {
        while self.pump_until(at, |s| s.stop_held().is_some()).await? {
            self.send_held_stop().await?;
        }
        Ok(())
    }

    /// Subscribes to the events the earbuds offer: in one `0x0205` when the bitmap lists it, else
    /// one `0x0201` per event, back to back.
    async fn subscribe(&mut self) -> Result<(), Stop> {
        let mut events = EVENTS.to_vec();
        if let Some(offered) = &self.offered {
            events.retain(|e| offered.contains(e));
        }
        if events.is_empty() {
            return Ok(());
        }
        if self.allows(0x0205) {
            return self.send_init(InitRequest::Subscribe(events), 0x8205).await;
        }
        for event in events {
            self.send_init(InitRequest::SubscribeOne(event), 0x8201)
                .await?;
        }
        Ok(())
    }

    /// The model the paced init reads for. The name or an earlier link only stands in until the
    /// product id answers; an id outside the table reads nothing, as in lockstep.
    fn paced_model(&self) -> Option<&'static OppoModel> {
        match self.identity {
            Identity::Unknown => self.model.or(self.expected),
            Identity::Known => self.model,
            Identity::NotInTable => None,
        }
    }

    /// The reads of the model that may share a batch, in the source's order, with the fixed sequence
    /// number of each when it goes alone. A read the bitmap does not list is left out and its
    /// readings are `NotReported`. The other reads are in [`ALONE`].
    fn paced_reads(&mut self) -> Vec<(Request, Option<u8>)> {
        let Some(model) = self.paced_model() else {
            return Vec::new();
        };
        let mut wanted: Vec<(Request, Option<u8>)> = Vec::new();
        if !model.features.is_empty() {
            wanted.push((Request::FeatureSwitches(model.features), Some(STATUS_SEQ)));
        }
        if !model.noise.is_empty() {
            wanted.push((Request::NoiseControl, None));
        }
        wanted.push((Request::Battery, Some(INIT_BATTERY_SEQ)));
        wanted.push((Request::Version, None));
        if !model.eq_presets.is_empty() {
            wanted.push((Request::EqPreset, None));
        }
        wanted.extend(bass_read(model).map(|read| (read, None)));
        let (listed, left_out): (Vec<_>, Vec<_>) = wanted
            .into_iter()
            .partition(|(r, _)| self.allows(r.command()));
        for (request, _) in left_out {
            debug!(
                command = request.command(),
                "not read: the earbuds do not list it"
            );
            if let Some(target) = target_of_request(&request) {
                self.state
                    .send_modify(|s| fail(s, target, &ReadError::NotReported));
            }
        }
        listed
    }

    /// Sends a read and lets its reply count until its deadline. `seq` is its fixed sequence
    /// number, or `None` for the counter's.
    async fn send_read(&mut self, request: Request, seq: Option<u8>) -> Result<(), Stop> {
        self.drain()?;
        let seq = seq.unwrap_or_else(|| self.counted());
        let bytes = match request.encode(seq) {
            Ok(bytes) => bytes,
            Err(error) => {
                debug!(%error, "request not sent");
                return Ok(());
            }
        };
        // The product id has the init's own "no reply" at the end.
        let settles = target_of_request(&request).is_some();
        let target = target_of_request(&request).filter(|t| *t != Target::Everything);
        if request == Request::ProductId {
            self.note_product_ask(seq);
        }
        self.wait_for(request.reply_command(), seq, target, false, settles);
        self.tx.send(bytes).await.map_err(|_| Stop::LinkLost)
    }

    /// Sends a request of the init that [`Request`] does not have.
    async fn send_init(&mut self, request: InitRequest, reply: u16) -> Result<(), Stop> {
        self.drain()?;
        let seq = self.counted();
        let bytes = match request.encode(seq) {
            Ok(bytes) => bytes,
            Err(error) => {
                debug!(%error, "request not sent");
                return Ok(());
            }
        };
        self.wait_for(reply, seq, None, false, false);
        self.tx.send(bytes).await.map_err(|_| Stop::LinkLost)
    }

    /// Sends `reads` in one batch; each answer counts with the batch's sequence number.
    async fn send_batch(&mut self, reads: Vec<(Request, Option<u8>)>) -> Result<(), Stop> {
        self.drain()?;
        let seq = self.counted();
        let request = InitRequest::Batch(reads.iter().map(|(r, _)| *r).collect());
        let bytes = match request.encode(seq) {
            Ok(bytes) => bytes,
            Err(error) => {
                debug!(%error, "batch not sent");
                return Ok(());
            }
        };
        for (read, _) in &reads {
            self.wait_for(
                read.reply_command(),
                seq,
                target_of_request(read),
                true,
                true,
            );
        }
        let now = Instant::now();
        self.batch = Some(Batch {
            reads,
            due: now.checked_add(BATCH_WAIT).unwrap_or(now),
        });
        self.tx.send(bytes).await.map_err(|_| Stop::LinkLost)
    }

    /// Takes the counter's next sequence number.
    fn counted(&mut self) -> u8 {
        self.seq = self.next_seq();
        self.seq
    }

    fn wait_for(
        &mut self,
        command: u16,
        seq: u8,
        target: Option<Target>,
        batch: bool,
        settles: bool,
    ) {
        let now = Instant::now();
        self.reads.push(Outstanding {
            command,
            seq,
            target,
            batch,
            settles,
            deadline: now.checked_add(REPLY_WAIT).unwrap_or(now),
        });
    }

    /// Waits until every read of the init is answered or given up; an acknowledgement still
    /// missing then is not waited for any more. `unread` was held back for lack of a bitmap: if the
    /// bitmap comes meanwhile, it decides, so no reading goes on saying that it is missing.
    async fn settle_reads(&mut self, mut unread: Vec<AloneRead>) -> Result<(), Stop> {
        let settled = |s: &Self| s.reads.iter().all(|r| !r.settles);
        while !settled(self) {
            let Some(first) = self.reads.iter().map(|r| r.deadline).min() else {
                break;
            };
            let first = self.batch.as_ref().map_or(first, |b| first.min(b.due));
            let bitmap_wanted = !unread.is_empty();
            self.pump_until(first, |s| {
                settled(s) || (bitmap_wanted && s.caps.is_some()) || s.stop_held().is_some()
            })
            .await?;
            self.send_held_stop().await?;
            self.send_unanswered_batch().await?;
            self.expire_reads();
            if bitmap_wanted && self.caps.is_some() {
                let late = std::mem::take(&mut unread);
                self.send_alone(&late, Instant::now()).await?;
            }
        }
        self.reads.clear();
        self.batch = None;
        Ok(())
    }

    /// The reads whose 5 s are over: what they ask about turns from "not read yet" to `NoReply`, unless
    /// the same is asked by a read that still waits (a batch that was asked again one by one).
    fn expire_reads(&mut self) {
        let now = Instant::now();
        let (late, waiting): (Vec<Outstanding>, Vec<Outstanding>) =
            self.reads.drain(..).partition(|r| r.deadline <= now);
        self.reads = waiting;
        for read in late {
            debug!(command = read.command, "no reply in time");
            let asked_again = self.reads.iter().any(|r| r.target == read.target);
            if let Some(target) = read.target.filter(|_| !asked_again) {
                self.state.send_modify(|s| no_reply(s, target));
            }
        }
    }

    /// A reply to a read of the paced init; whether it was one.
    pub(super) fn paced_reply(&mut self, frame: &Frame) -> bool {
        if frame.command == BATCH_REPLY {
            if !self.reads.iter().any(|r| r.batch && r.seq == frame.seq) {
                return false;
            }
            for answer in unbatch(frame) {
                if self.one_reply(&answer) {
                    self.batch = None;
                } else {
                    debug!(command = answer.command, "batch answer dropped: not asked");
                }
            }
            return true;
        }
        self.one_reply(frame)
    }

    fn one_reply(&mut self, frame: &Frame) -> bool {
        let Some(i) = self
            .reads
            .iter()
            .position(|r| r.command == frame.command && r.seq == frame.seq)
        else {
            return false;
        };
        let read = self.reads.swap_remove(i);
        self.reply(frame, read.target);
        true
    }

    /// What the paced init keeps from a reply besides the bitmap: the offered event codes.
    pub(super) fn remember(&mut self, frame: &Frame) {
        if frame.command == OFFERED_REPLY {
            self.offered = offered_codes(&frame.payload);
        }
    }

    /// When the 8 s rule ends the link, if no byte has come yet.
    pub(super) fn silent_due(&self) -> Option<Instant> {
        self.silent_at
    }

    /// Ends the session when the 8 s are over and no byte came.
    pub(super) fn check_silent(&self) -> Result<(), Stop> {
        match self.silent_due() {
            Some(due) if Instant::now() >= due => Err(Stop::Silent),
            _ => Ok(()),
        }
    }

    /// The battery read every 5 minutes.
    pub(super) async fn poll_battery(&mut self) -> Result<(), Stop> {
        let now = Instant::now();
        self.battery_due = Some(now.checked_add(BATTERY_POLL).unwrap_or(now));
        self.ask(Request::Battery, REPLY_WAIT).await.map(|_| ())
    }
}

fn later(at: Instant) -> Instant {
    at.checked_add(SPACING).unwrap_or(at)
}
