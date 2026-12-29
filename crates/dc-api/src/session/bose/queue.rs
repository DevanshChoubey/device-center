// Ported from BudsLink (https://github.com/maniacx/BudsLink), boseBuds/boseBudsSocket.js
// (`_processQueue` :60-87, `_completePendingRequest` :89-102, `_handleMessage` :116-127), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The request queue: one request in flight, as upstream (plan call 4).
//!
//! The request in flight is released by the first frame with the same function id on any
//! operator, or after [`QUEUE_RELEASE`]. A reply that comes later still applies; it is just no
//! longer the answer to the request in flight.

use std::collections::VecDeque;
use std::time::Duration;

use dc_protocol::bose::messages::{Request, request_function};
use tokio::time::Instant;

/// How long a request in flight holds the queue (`:80`).
pub(crate) const QUEUE_RELEASE: Duration = Duration::from_millis(250);

/// The request in flight.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Flight {
    /// Its function id.
    pub(crate) function: u16,
    /// Whether it only reads (a GET, or the setup frames), so an ERROR for it says the device
    /// does not have the reading.
    pub(crate) is_get: bool,
    /// When it stops holding the queue.
    pub(crate) until: Instant,
    /// A debt of its function was paid off while it was in flight: if it expires unanswered, its
    /// own debt is forgotten no later than the paid one's time (amendment 3).
    cap: Option<Instant>,
}

/// Whether a request only reads. Every variant is named (rule A3).
pub(crate) fn is_get(request: Request) -> bool {
    match request {
        Request::Init
        | Request::Notifications
        | Request::GetFirmware
        | Request::GetBattery
        | Request::GetCharging
        | Request::GetInEar
        | Request::GetEq
        | Request::GetAnr
        | Request::GetAudioMode
        | Request::GetCnc
        | Request::GetSpatial
        | Request::GetMultipoint
        | Request::GetSidetone
        | Request::GetAutoAnswer
        | Request::GetAutoPause
        | Request::GetAutoTransparency
        | Request::GetVoicePrompts
        | Request::GetAutoPowerOff
        | Request::GetShortcut
        | Request::GetOwn(_) => true,
        Request::SetAnr(_)
        | Request::SetCnc { .. }
        | Request::SetEqBand { .. }
        | Request::SelectAudioMode(_)
        | Request::SetSpatial(_)
        | Request::SetMultipoint(_)
        | Request::SetSidetone(_)
        | Request::SetAutoAnswer(_)
        | Request::SetAutoPause(_)
        | Request::SetAutoTransparency(_)
        | Request::SetVoicePrompts { .. }
        | Request::SetAutoPowerOff(_)
        | Request::SetShortcut { .. }
        | Request::SetOwn { .. } => false,
    }
}

/// How long an owed reply is expected after its request expired. Without request ids a dropped
/// reply cannot be told from a late one, so a debt older than this is forgotten (a reply more than
/// 30 s late on an ordered, reliable RFCOMM link is not a realistic event: accepted residual risk).
pub(crate) const OWED_FORGET: Duration = Duration::from_secs(30);

/// A reply a request expired without, still owed by the device.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Owed {
    /// The function of the request.
    pub(crate) function: u16,
    /// When the debt is forgotten (never later than `natural`).
    pub(crate) forget_at: Instant,
    /// When the debt would be forgotten by its own request alone: its expiry + 30 s. A debt
    /// forgotten earlier leaves a ghost until then (amendment 3b).
    pub(crate) natural: Instant,
}

/// A ghost: until when, and whether it is a short one (a quarantined write's own, ruling 3b-d).
#[derive(Debug, Clone, Copy)]
struct Ghost {
    until: Instant,
    short: bool,
}

/// Requests waiting to go out, and the one in flight.
#[derive(Debug, Default)]
pub(crate) struct Queue {
    waiting: VecDeque<Request>,
    flight: Option<Flight>,
    /// Replies owed for requests that expired, oldest first. Each frame of the function pays off
    /// exactly one, until the debt is forgotten.
    owed: Vec<Owed>,
    /// Debts forgotten earlier than their own natural time live on as ghosts until that time: a
    /// reply that pays nothing may still be one of them, so while any ghost lives no frame decides
    /// a write as confirmed (amendment 3b).
    ghosts: Vec<Ghost>,
}

impl Queue {
    /// Adds a request behind the others.
    pub(crate) fn push(&mut self, request: Request) {
        self.waiting.push_back(request);
    }

    /// Nothing waits and nothing is in flight.
    pub(crate) fn is_idle(&self) -> bool {
        self.waiting.is_empty() && self.flight.is_none()
    }

    /// The next request, if none is in flight. The caller sends it and then calls
    /// [`Queue::sent`].
    pub(crate) fn next(&mut self) -> Option<Request> {
        if self.flight.is_some() {
            return None;
        }
        self.waiting.pop_front()
    }

    /// `request` went out at `now`: it holds the queue.
    pub(crate) fn sent(&mut self, request: Request, now: Instant) {
        self.flight = Some(Flight {
            function: request_function(&request),
            is_get: is_get(request),
            until: now.checked_add(QUEUE_RELEASE).unwrap_or(now),
            cap: None,
        });
    }

    /// The request in flight belongs to the write in flight: if it expires no reply is owed for it
    /// here and no reading is touched, as the write's own wait covers both.
    pub(crate) fn flight_is_the_writes(&mut self) {
        if let Some(flight) = self.flight.as_mut() {
            flight.is_get = false;
        }
    }

    /// Drops the read-back still waiting behind a write that was answered. Nothing else can wait
    /// here: a write starts on an idle queue, and reads and the silence probe hold off until it ends.
    pub(crate) fn drop_waiting(&mut self) {
        self.waiting.clear();
    }

    /// A frame for `function` arrived: if it is the request in flight's, that request is
    /// released and returned.
    pub(crate) fn release(&mut self, function: u16) -> Option<Flight> {
        match self.flight {
            Some(flight) if flight.function == function => self.flight.take(),
            Some(_) | None => None,
        }
    }

    /// The request in flight, if its time is up at `now`. A GET that timed out leaves a reply
    /// owed.
    pub(crate) fn expire(&mut self, now: Instant) -> Option<Flight> {
        let expired = match self.flight {
            Some(flight) if flight.until <= now => self.flight.take(),
            Some(_) | None => None,
        };
        if let Some(flight) = expired
            && flight.is_get
        {
            let own = now.checked_add(OWED_FORGET).unwrap_or(now);
            let forget_at = flight.cap.map_or(own, |cap| cap.min(own));
            self.ghost_if_earlier(forget_at, own);
            self.owe(Owed {
                function: flight.function,
                forget_at,
                natural: own,
            });
        }
        expired
    }

    /// A reply is owed for a request of `owed.function`.
    pub(crate) fn owe(&mut self, owed: Owed) {
        self.owed.push(owed);
    }

    /// Drops the debts forgotten by `now`, and the ghosts that lapsed.
    fn forget(&mut self, now: Instant) {
        self.owed.retain(|o| o.forget_at > now);
        self.ghosts.retain(|g| g.until > now);
    }

    /// A debt due at `natural` is forgotten at `forget_at`: if that is earlier, it is a ghost
    /// until `natural` (amendment 3b).
    pub(crate) fn ghost_if_earlier(&mut self, forget_at: Instant, natural: Instant) {
        if forget_at < natural {
            self.ghosts.push(Ghost {
                until: natural,
                short: false,
            });
        }
    }

    /// A short ghost until `until`: a write's own late reply must not decide the next write
    /// (ruling 3b-d). Short ghosts never come from other short ghosts (ruling 3b-e).
    pub(crate) fn short_ghost(&mut self, until: Instant) {
        self.ghosts.push(Ghost { until, short: true });
    }

    /// Whether a ghost of a forgotten read (not a short one) lives at `now`.
    pub(crate) fn read_ghost_live(&self, now: Instant) -> bool {
        self.ghosts.iter().any(|g| !g.short && g.until > now)
    }

    /// Whether a ghost lives at `now`: no frame may decide a write as confirmed.
    pub(crate) fn ghost_live(&self, now: Instant) -> bool {
        self.ghosts.iter().any(|g| g.until > now)
    }

    /// A frame for `function` arrived: if a reply is owed for it, the oldest debt is paid off and
    /// the frame is a late reply. The debt now at the front, and the GET of the function still in
    /// flight, are forgotten no later than the paid debt was: the clock does not roll forward
    /// however often the app polls (amendment 3).
    pub(crate) fn pay(&mut self, function: u16, now: Instant) -> bool {
        self.forget(now);
        let Some(index) = self.owed.iter().position(|o| o.function == function) else {
            return false;
        };
        let paid = self.owed.remove(index);
        let mut ghost = None;
        if let Some(next) = self.owed.iter_mut().find(|o| o.function == function) {
            next.forget_at = next.forget_at.min(paid.forget_at);
            ghost = Some((next.forget_at, next.natural));
        }
        if let Some((forget_at, natural)) = ghost {
            self.ghost_if_earlier(forget_at, natural);
        }
        if let Some(flight) = self.flight.as_mut().filter(|f| f.function == function) {
            flight.cap = Some(flight.cap.map_or(paid.forget_at, |c| c.min(paid.forget_at)));
        }
        true
    }

    /// Hands the debts for `function` to a write that is about to go out, oldest first.
    pub(crate) fn take_owed(&mut self, function: u16, now: Instant) -> Vec<Owed> {
        self.forget(now);
        let (taken, kept) = std::mem::take(&mut self.owed)
            .into_iter()
            .partition(|o| o.function == function);
        self.owed = kept;
        taken
    }

    /// When the request in flight stops holding the queue.
    pub(crate) fn deadline(&self) -> Option<Instant> {
        self.flight.map(|f| f.until)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // derived-upstream: boseBudsSocket.js _processQueue :60-87 (one request in flight, 250 ms
    // timer) and _completePendingRequest :89-102 (released by the same function id), c7d169b.
    #[test]
    fn one_in_flight_released_by_its_function_or_the_timer() {
        let t0 = Instant::now();
        let mut q = Queue::default();
        q.push(Request::GetFirmware);
        q.push(Request::GetBattery);
        let first = q.next().unwrap();
        q.sent(first, t0);
        assert!(q.next().is_none(), "one request in flight");
        assert!(
            q.release(0x0202).is_none(),
            "another function does not release"
        );
        assert!(q.expire(t0).is_none());
        assert!(q.release(0x0005).is_some());
        let second = q.next().unwrap();
        q.sent(second, t0);
        assert!(q.expire(t0.checked_add(QUEUE_RELEASE).unwrap()).is_some());
        assert!(q.is_idle());
    }
}
