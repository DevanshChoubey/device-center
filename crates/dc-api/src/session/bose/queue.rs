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
        | Request::GetAutoPowerOff => true,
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
        | Request::SetAutoPowerOff(_) => false,
    }
}

/// Requests waiting to go out, and the one in flight.
#[derive(Debug, Default)]
pub(crate) struct Queue {
    waiting: VecDeque<Request>,
    flight: Option<Flight>,
    /// Functions of GETs (and of writes whose 5 s ran out) that got no reply at all, until any frame for the function
    /// arrives.
    unanswered: Vec<u16>,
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
        });
    }

    /// A frame for `function` arrived: if it is the request in flight's, that request is
    /// released and returned.
    pub(crate) fn release(&mut self, function: u16) -> Option<Flight> {
        match self.flight {
            Some(flight) if flight.function == function => self.flight.take(),
            Some(_) | None => None,
        }
    }

    /// The request in flight, if its time is up at `now`. A GET that timed out stays
    /// unanswered until a frame for its function arrives.
    pub(crate) fn expire(&mut self, now: Instant) -> Option<Flight> {
        let expired = match self.flight {
            Some(flight) if flight.until <= now => self.flight.take(),
            Some(_) | None => None,
        };
        if let Some(flight) = expired
            && flight.is_get
            && !self.unanswered.contains(&flight.function)
        {
            self.unanswered.push(flight.function);
        }
        expired
    }

    /// A write to `function` ran out of time with no report: a late report of it could still
    /// arrive and would be taken for the next write's, so the function stays unanswered until a
    /// frame for it arrives.
    pub(crate) fn mark_unanswered(&mut self, function: u16) {
        if !self.unanswered.contains(&function) {
            self.unanswered.push(function);
        }
    }

    /// A frame for `function` arrived, so a timed-out request of it of it is no longer unanswered.
    pub(crate) fn heard(&mut self, function: u16) {
        self.unanswered.retain(|f| *f != function);
    }

    /// Whether a read of `function` is still waiting for its reply: in flight, queued, or timed
    /// out and not heard from since.
    pub(crate) fn get_unanswered(&self, function: u16) -> bool {
        self.unanswered.contains(&function)
            || self
                .flight
                .is_some_and(|f| f.is_get && f.function == function)
            || self
                .waiting
                .iter()
                .any(|r| is_get(*r) && request_function(r) == function)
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
