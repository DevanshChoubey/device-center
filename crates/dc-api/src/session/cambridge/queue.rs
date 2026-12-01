// Derived from BudsLink cambridgeBuds/cambridgeBudsSocket.js (TX queue :15, :87-98), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The transmit queue of a Cambridge session: one frame per [`TX_INTERVAL`], and the GETs sent
//! but not yet answered.
//!
//! Upstream sends one queued frame per 100 ms and never waits for a reply. We keep the pacing for
//! every frame, writes included, and add the waits: a GET that is not answered within
//! [`READ_WAIT`] (a read) or [`WRITE_WAIT`] (the GET that confirms a write) of the moment it left
//! the queue has failed (plan call 7). Replies are matched to the oldest GET of the same reply
//! key, so a reply to a write's own GET is told apart from one to an earlier read.

use std::collections::VecDeque;
use std::time::Duration;

use dc_protocol::cambridge::messages::Request;
use tokio::time::Instant;

/// The time between two frames we send (upstream `TX_INTERVAL_MS`).
pub(super) const TX_INTERVAL: Duration = Duration::from_millis(100);
/// How long a read GET waits for its reply, counted from when it left the queue.
pub(super) const READ_WAIT: Duration = Duration::from_secs(5);
/// How long a write waits for the reply to its confirming GET, counted from when that GET left
/// the queue.
pub(super) const WRITE_WAIT: Duration = Duration::from_secs(5);
/// How long the session remembers a GET that went unanswered, to recognise its late reply.
pub(super) const LAPSED_KEEP: Duration = Duration::from_secs(30);

/// Why a frame is in the queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Purpose {
    /// An init or refresh request.
    Read,
    /// The SET of a write.
    WriteSet,
    /// The GET that confirms a write.
    WriteGet,
}

/// A frame waiting for its turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Queued {
    pub(super) request: Request,
    pub(super) purpose: Purpose,
}

/// A GET that has been sent and not answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct InFlight {
    pub(super) request: Request,
    pub(super) purpose: Purpose,
    pub(super) sent_at: Instant,
    /// Set when a reply that paid off an older, forgotten-soon GET left this one still owed: the
    /// moment that older GET ran out. If this GET runs out too, it is forgotten with that one.
    owed_since: Option<Instant>,
}

impl InFlight {
    fn due(&self) -> Instant {
        let wait = match self.purpose {
            Purpose::WriteGet => WRITE_WAIT,
            Purpose::Read | Purpose::WriteSet => READ_WAIT,
        };
        self.sent_at.checked_add(wait).unwrap_or(self.sent_at)
    }
}

/// The reply key of a GET: the vendor and command its reply carries (`CaRsp`, request id +
/// 0x0100). `None` for a request that has no reply to wait for.
pub(super) fn reply_key(request: &Request) -> Option<(u16, u16)> {
    match request {
        Request::GetAppVersion
        | Request::GetBattery
        | Request::GetEqSlot
        | Request::GetEqBands
        | Request::GetGesture(_)
        | Request::GetNoiseControl
        | Request::GetVoicePrompt
        | Request::GetAutoPowerOff
        | Request::GetDynamicEq
        | Request::GetGamingMode
        | Request::GetWearDetection
        | Request::GetMono
        | Request::GetSleep
        | Request::GetCodecs => {
            let frame = request.frame();
            Some((frame.vendor.0, frame.command.saturating_add(0x0100)))
        }
        Request::CsrHello
        | Request::SetTransportInfo
        | Request::RegisterNotification(_)
        | Request::SetEqSlot(_)
        | Request::SetEqBands(_)
        | Request::SetGesture(..)
        | Request::SetNoiseControl(_)
        | Request::SetVoicePrompt(_)
        | Request::SetAutoPowerOff(_)
        | Request::SetToggle(..)
        | Request::SetLdac(_) => None,
    }
}

/// The paced transmit queue and the GETs awaiting a reply.
#[derive(Debug)]
pub(super) struct TxQueue {
    queue: VecDeque<Queued>,
    inflight: VecDeque<InFlight>,
    /// GETs whose wait ran out, with when: their replies may still come, and must not be taken
    /// for the reply to a later GET of the same key.
    lapsed: VecDeque<(Request, Instant)>,
    /// Until when each entry that was forgotten before its own time stays a ghost (exec brief,
    /// Amendment 3b): its own expiry plus [`LAPSED_KEEP`].
    ghosts: Vec<Instant>,
    /// Until when a write that was quarantined leaves its own reply unable to confirm the next
    /// write (exec brief, Rulings 3b-d and 3b-e). These never lead to more of their kind.
    short_ghosts: Vec<Instant>,
    /// The earliest the next frame may go out.
    next_at: Instant,
}

impl TxQueue {
    pub(super) fn new(now: Instant) -> Self {
        Self {
            queue: VecDeque::new(),
            inflight: VecDeque::new(),
            lapsed: VecDeque::new(),
            ghosts: Vec::new(),
            short_ghosts: Vec::new(),
            next_at: now,
        }
    }

    pub(super) fn push(&mut self, request: Request, purpose: Purpose) {
        self.queue.push_back(Queued { request, purpose });
    }

    /// Queues a read GET unless the same GET is already queued or awaiting its reply (a write's
    /// confirming GET counts).
    pub(super) fn push_read(&mut self, request: Request) {
        if !self.has(&request) {
            self.push(request, Purpose::Read);
        }
    }

    /// Whether this request is queued or awaits its reply.
    pub(super) fn has(&self, request: &Request) -> bool {
        self.queue.iter().any(|q| q.request == *request)
            || self.inflight.iter().any(|f| f.request == *request)
    }

    /// Nothing is queued and a frame may go out at `now`: the moment a write can be built and sent
    /// with nothing handled in between.
    pub(super) fn is_idle(&self, now: Instant) -> bool {
        self.queue.is_empty() && now >= self.next_at
    }

    /// The earliest the next frame may go out.
    pub(super) fn next_slot(&self) -> Instant {
        self.next_at
    }

    /// Whether `key` is the reply key of a GET whose wait ran out, and `accept` holds for it: the
    /// reply is late. The oldest such GET is forgotten (it has had its reply).
    pub(super) fn late(
        &mut self,
        key: (u16, u16),
        now: Instant,
        accept: impl Fn(&Request) -> bool,
    ) -> bool {
        // Residual risk, accepted by the controller (exec brief, Amendment 2): without request ids
        // a lost reply cannot be told from a late one, so an owed reply is forgotten 30 s after its
        // GET ran out. A reply that is later than that and arrives while a GET of the same key is
        // out would be taken for that GET's reply. RFCOMM is ordered and reliable, so a reply more
        // than 30 s late is not a realistic event.
        self.lapsed
            .retain(|(_, at)| at.checked_add(LAPSED_KEEP).is_some_and(|until| until > now));
        let Some(index) = self
            .lapsed
            .iter()
            .position(|(r, _)| reply_key(r) == Some(key) && accept(r))
        else {
            return false;
        };
        let paid = self.lapsed.remove(index).map(|(_, at)| at);
        if let Some(paid) = paid {
            self.pass_on(key, paid, &accept);
        }
        true
    }

    /// Pay-off is oldest first, so the reply that paid off a GET leaves the next one of its key
    /// owed in its place. That one is forgotten when the paid one would have been (exec brief,
    /// Amendment 3): one dropped reply is forgotten 30 s after it ran out, however often the app
    /// polls or writes since.
    fn pass_on(&mut self, key: (u16, u16), paid: Instant, accept: &impl Fn(&Request) -> bool) {
        if let Some((_, at)) = self
            .lapsed
            .iter_mut()
            .find(|(r, _)| reply_key(r) == Some(key) && accept(r))
        {
            if paid < *at {
                self.ghosts.push(at.checked_add(LAPSED_KEEP).unwrap_or(*at));
                *at = paid;
            }
        } else if let Some(f) = self
            .inflight
            .iter_mut()
            .find(|f| reply_key(&f.request) == Some(key) && accept(&f.request))
        {
            let natural = f.due().checked_add(LAPSED_KEEP).unwrap_or(f.due());
            if f.owed_since.is_none_or(|o| paid < o) {
                f.owed_since = Some(paid);
            }
            self.ghosts.push(natural);
        }
    }

    /// A write's GET got a quarantined reply instead of its own, and a forgotten read's ghost is
    /// what quarantined it: the write's own reply may still come, and for one reply timeout past
    /// the end of its window it must not confirm the next write (exec brief, Ruling 3b-d). A
    /// write held only by another write's short ghost leaves none (Ruling 3b-e).
    pub(super) fn quarantined(&mut self, flight: &InFlight, now: Instant) {
        if self.ghost_live(now) {
            let until = flight.due().checked_add(READ_WAIT).unwrap_or(flight.due());
            self.short_ghosts.push(until);
        }
    }

    /// Whether an entry forgotten before its time is still a ghost at `now`.
    pub(super) fn ghost_live(&mut self, now: Instant) -> bool {
        self.ghosts.retain(|until| *until > now);
        !self.ghosts.is_empty()
    }

    /// Whether no frame may decide a write at `now`, because a forgotten entry's ghost or a short
    /// ghost of a quarantined write is live: a stray late reply cannot be told from the reply to
    /// the write's own GET (exec brief, Amendments 3b and Ruling 3b-d).
    pub(super) fn quarantine_live(&mut self, now: Instant) -> bool {
        self.short_ghosts.retain(|until| *until > now);
        self.ghost_live(now) || !self.short_ghosts.is_empty()
    }

    /// The next frame, if its turn has come; the next one is then due [`TX_INTERVAL`] later.
    pub(super) fn pop_due(&mut self, now: Instant) -> Option<Queued> {
        if now < self.next_at {
            return None;
        }
        let queued = self.queue.pop_front()?;
        self.next_at = now.checked_add(TX_INTERVAL).unwrap_or(now);
        Some(queued)
    }

    /// A GET left the queue: its reply is awaited from `now`.
    pub(super) fn sent(&mut self, queued: &Queued, now: Instant) {
        if reply_key(&queued.request).is_some() {
            self.inflight.push_back(InFlight {
                request: queued.request.clone(),
                purpose: queued.purpose,
                sent_at: now,
                owed_since: None,
            });
        }
    }

    /// The oldest awaited GET whose reply key is `key` and for which `accept` holds, removed.
    pub(super) fn take_reply(
        &mut self,
        key: (u16, u16),
        accept: impl Fn(&Request) -> bool,
    ) -> Option<InFlight> {
        let index = self
            .inflight
            .iter()
            .position(|f| reply_key(&f.request) == Some(key) && accept(&f.request))?;
        let taken = self.inflight.remove(index)?;
        // Taking the owed entry leaves the debt with the next one of its key.
        if let Some(owed) = taken.owed_since {
            self.pass_on(key, owed, &accept);
        }
        Some(taken)
    }

    /// When the next queued frame may go out, if one is queued.
    pub(super) fn next_send(&self) -> Option<Instant> {
        (!self.queue.is_empty()).then_some(self.next_at)
    }

    /// When the earliest awaited reply stops counting, if any is awaited.
    pub(super) fn next_expiry(&self) -> Option<Instant> {
        self.inflight.iter().map(InFlight::due).min()
    }

    /// The awaited GETs whose wait is over, removed, oldest first.
    pub(super) fn expired(&mut self, now: Instant) -> Vec<InFlight> {
        let mut out = Vec::new();
        let mut keep = VecDeque::new();
        for f in self.inflight.drain(..) {
            if f.due() <= now {
                let since = f.owed_since.map_or(now, |o| o.min(now));
                self.lapsed.push_back((f.request.clone(), since));
                out.push(f);
            } else {
                keep.push_back(f);
            }
        }
        self.inflight = keep;
        out
    }

    /// Drops everything queued or awaited (the link ended).
    pub(super) fn clear(&mut self) {
        self.queue.clear();
        self.inflight.clear();
        self.lapsed.clear();
        self.ghosts.clear();
        self.short_ghosts.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(now: Instant, ms: u64) -> Instant {
        now.checked_add(Duration::from_millis(ms)).unwrap()
    }

    // derived-upstream: TX_INTERVAL_MS = 100 (cambridgeBudsSocket.js :15, :87-98), c7d169b.
    #[tokio::test(start_paused = true)]
    async fn frames_leave_one_per_interval() {
        let t0 = Instant::now();
        let mut q = TxQueue::new(t0);
        q.push(Request::CsrHello, Purpose::Read);
        q.push(Request::GetBattery, Purpose::Read);
        assert!(q.pop_due(t0).is_some());
        assert!(q.pop_due(at(t0, 99)).is_none());
        assert_eq!(q.next_send(), Some(at(t0, 100)));
        assert!(q.pop_due(at(t0, 100)).is_some());
        assert_eq!(q.next_send(), None);
    }

    // synthetic, from plan call 7: upstream has no reply timeout, ours is 5 s from the send.
    #[tokio::test(start_paused = true)]
    async fn a_get_waits_from_the_moment_it_is_sent() {
        let t0 = Instant::now();
        let mut q = TxQueue::new(t0);
        q.push(Request::CsrHello, Purpose::Read);
        q.push(Request::GetBattery, Purpose::Read);
        let first = q.pop_due(t0).unwrap();
        q.sent(&first, t0);
        let second = q.pop_due(at(t0, 100)).unwrap();
        q.sent(&second, at(t0, 100));
        assert_eq!(q.next_expiry(), Some(at(t0, 5_100)));
        assert_eq!(q.expired(at(t0, 5_099)).len(), 0);
        let gone = q.expired(at(t0, 5_100));
        assert_eq!(gone.len(), 1);
        assert_eq!(gone[0].request, Request::GetBattery);
    }

    // derived-upstream: a GET reply id is its request id + 0x0100 (cambridgeBudsConfig.js :23-34
    // QcCmd, :36-42 QcRsp: 0x1A01 -> 0x1B01), vendor Qualcomm 0x001D, c7d169b; matching to the
    // oldest GET of the key is plan call 1.
    #[tokio::test(start_paused = true)]
    async fn a_reply_goes_to_the_oldest_get_of_its_key() {
        let t0 = Instant::now();
        let mut q = TxQueue::new(t0);
        q.push(Request::GetBattery, Purpose::Read);
        q.push(Request::GetBattery, Purpose::WriteGet);
        for step in 0..2 {
            let item = q.pop_due(at(t0, 100 * step)).unwrap();
            q.sent(&item, at(t0, 100 * step));
        }
        let key = reply_key(&Request::GetBattery).unwrap();
        assert_eq!(key, (0x001D, 0x1B01));
        assert_eq!(q.take_reply(key, |_| true).unwrap().purpose, Purpose::Read);
        assert_eq!(
            q.take_reply(key, |_| true).unwrap().purpose,
            Purpose::WriteGet
        );
        assert!(q.take_reply(key, |_| true).is_none());
    }

    // synthetic, from plan call 7 and the notification handling (a second 0x0A82 queues no second
    // read): upstream queues one per notification.
    #[tokio::test(start_paused = true)]
    async fn a_read_is_not_queued_twice() {
        let t0 = Instant::now();
        let mut q = TxQueue::new(t0);
        q.push_read(Request::GetBattery);
        q.push_read(Request::GetBattery);
        let item = q.pop_due(t0).unwrap();
        q.sent(&item, t0);
        // awaiting its reply counts too
        q.push_read(Request::GetBattery);
        assert_eq!(q.next_send(), None);
    }

    // derived-upstream: reply ids are request id + 0x0100, `CaCmd.GET_NOISE_CONTROL` 0x000D ->
    // 0x010D under vendor 0x0B9E (cambridgeBudsConfig.js :60-96), c7d169b.
    #[test]
    fn only_gets_have_a_reply_key() {
        assert_eq!(reply_key(&Request::CsrHello), None);
        assert_eq!(
            reply_key(&Request::SetNoiseControl(
                dc_protocol::cambridge::values::NoiseControl::Off
            )),
            None
        );
        assert_eq!(reply_key(&Request::GetNoiseControl), Some((0x0B9E, 0x010D)));
    }

    // synthetic, from the fix-round-2 ruling: a late reply to a GET whose wait ran out is not the
    // reply to a GET sent since. Upstream keeps no record of requests.
    #[tokio::test(start_paused = true)]
    async fn a_late_reply_is_recognised_once_and_forgotten_after_30_s() {
        let t0 = Instant::now();
        let mut q = TxQueue::new(t0);
        q.push(Request::GetBattery, Purpose::Read);
        let item = q.pop_due(t0).unwrap();
        q.sent(&item, t0);
        assert_eq!(q.expired(at(t0, 5_000)).len(), 1);
        let key = reply_key(&Request::GetBattery).unwrap();
        // another key is not it
        assert!(!q.late((0x001D, 0x0105), at(t0, 6_000), |_| true));
        assert!(q.late(key, at(t0, 6_000), |_| true));
        assert!(!q.late(key, at(t0, 6_100), |_| true));
        // a record is kept for 30 s from the moment the wait ran out
        q.push(Request::GetBattery, Purpose::Read);
        let item = q.pop_due(at(t0, 7_000)).unwrap();
        q.sent(&item, at(t0, 7_000));
        assert_eq!(q.expired(at(t0, 12_000)).len(), 1);
        assert!(!q.late(key, at(t0, 42_000), |_| true));
    }

    // synthetic, from exec brief Amendment 3: without request ids the session cannot tell a late
    // reply from a lost one, and pays off oldest first. The GET sent after a paid one is then
    // owed: it takes the forget time of the one paid, so one dropped reply is forgotten 30 s after
    // it ran out, however often GETs are sent since.
    #[tokio::test(start_paused = true)]
    async fn the_get_left_owed_is_forgotten_with_the_one_paid_off() {
        let t0 = Instant::now();
        let mut q = TxQueue::new(t0);
        let key = reply_key(&Request::GetBattery).unwrap();
        // the first GET is lost and runs out at 5000
        q.push(Request::GetBattery, Purpose::Read);
        let item = q.pop_due(t0).unwrap();
        q.sent(&item, t0);
        assert_eq!(q.expired(at(t0, 5_000)).len(), 1);
        // a second, sent at 20000: its reply pays off the first
        q.push(Request::GetBattery, Purpose::Read);
        let item = q.pop_due(at(t0, 20_000)).unwrap();
        q.sent(&item, at(t0, 20_000));
        assert!(q.late(key, at(t0, 20_050), |_| true));
        // the second runs out at 25000: it is forgotten at 35000 (30 s after the first), not 55000
        assert_eq!(q.expired(at(t0, 25_000)).len(), 1);
        assert!(!q.late(key, at(t0, 35_000), |_| true));
        // a record that is not owed on account of an older one keeps its own 30 s
        q.push(Request::GetBattery, Purpose::Read);
        let item = q.pop_due(at(t0, 40_000)).unwrap();
        q.sent(&item, at(t0, 40_000));
        assert_eq!(q.expired(at(t0, 45_000)).len(), 1);
        assert!(q.late(key, at(t0, 74_000), |_| true));
    }

    // synthetic, from exec brief Amendments 3 and 3b: two entries of one key are owed (both ran
    // out). The reply that pays off the first pulls the second's forget time back to the first's
    // (the lapsed branch: "the entry now at the front"), and the second becomes a ghost until its
    // own natural forget time.
    #[tokio::test(start_paused = true)]
    async fn paying_off_an_entry_shortens_the_next_lapsed_one_and_leaves_a_ghost() {
        let t0 = Instant::now();
        let mut q = TxQueue::new(t0);
        let key = reply_key(&Request::GetBattery).unwrap();
        for sent in [0, 10_000] {
            q.push(Request::GetBattery, Purpose::Read);
            let item = q.pop_due(at(t0, sent)).unwrap();
            q.sent(&item, at(t0, sent));
        }
        // they run out at 5000 and 15000
        assert_eq!(q.expired(at(t0, 5_000)).len(), 1);
        assert_eq!(q.expired(at(t0, 15_000)).len(), 1);
        assert!(!q.ghost_live(at(t0, 16_000)));
        assert!(q.late(key, at(t0, 20_000), |_| true));
        // the second would be kept until 45000: it is forgotten at 35000 instead
        assert!(q.ghost_live(at(t0, 44_999)));
        assert!(!q.ghost_live(at(t0, 45_000)));
        assert!(!q.late(key, at(t0, 35_000), |_| true));
    }

    // synthetic, from the re-review of fix round 4 (m-5): the reply to a write's GET is taken by
    // the owed read in front of it (oldest first). That read leaves its forget time to the write's
    // own GET, so the debt does not start again when that runs out.
    #[tokio::test(start_paused = true)]
    async fn taking_the_owed_entry_leaves_its_forget_time_to_the_next() {
        let t0 = Instant::now();
        let mut q = TxQueue::new(t0);
        let key = reply_key(&Request::GetBattery).unwrap();
        // the first read is lost (runs out at 5000); the second is sent at 15000 and its reply at
        // 15050 pays the first off: the second is owed since 5000
        q.push(Request::GetBattery, Purpose::Read);
        let item = q.pop_due(t0).unwrap();
        q.sent(&item, t0);
        assert_eq!(q.expired(at(t0, 5_000)).len(), 1);
        q.push(Request::GetBattery, Purpose::Read);
        let item = q.pop_due(at(t0, 15_000)).unwrap();
        q.sent(&item, at(t0, 15_000));
        assert!(q.late(key, at(t0, 15_050), |_| true));
        // the write's GET goes out and its reply is taken by the second read
        q.push(Request::GetBattery, Purpose::WriteGet);
        let item = q.pop_due(at(t0, 15_200)).unwrap();
        q.sent(&item, at(t0, 15_200));
        assert_eq!(q.take_reply(key, |_| true).unwrap().purpose, Purpose::Read);
        // the write's GET runs out at 20200; it is forgotten at 35000, not 50200
        assert_eq!(q.expired(at(t0, 20_200)).len(), 1);
        assert!(q.late(key, at(t0, 34_999), |_| true));
        q.push(Request::GetBattery, Purpose::Read);
        assert!(!q.late(key, at(t0, 35_000), |_| true));
    }
}
