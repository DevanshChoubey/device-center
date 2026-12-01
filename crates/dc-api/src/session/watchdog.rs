//! The silence timer every session shares: after [`SILENCE`] with no frame from the device the
//! session asks its brand's normal status request once, and if nothing comes back within
//! [`REPLY_WAIT`] the device is [`crate::Silence::Silent`] until any frame arrives.
//!
//! This is our addition, not upstream behaviour (BudsLink keeps no such timer); it is listed
//! under the deviations in `docs/upstream-sync.md`.
//!
//! The timer is pure: it holds instants it is given and never reads a clock or does I/O, so its
//! tests need no runtime. A session owns one, feeds it every decoded frame ([`Watchdog::heard`]),
//! and waits for [`Watchdog::deadline`] only where it is idle.
//!
//! Precedence (the one place it is decided):
//! - A session consults the timer only in its idle loop. While a request, a write or a reply is
//!   awaited (init, a refresh, a write's read-back) the session is already waiting on the device
//!   with its own 5 s limits, so no probe is sent and none is counted; the frames it receives
//!   still reset the timer.
//! - A frame at any time (an ACK, a push, a reply) restarts the 60 s and clears an unanswered
//!   probe. The silence period is over, and a new one needs a new 60 s.
//! - One probe per silence period. Once [`Due::Probe`] has fired the timer sends nothing more
//!   until a frame arrives, however long the device stays quiet.

use std::time::Duration;

use dc_core::Timestamp;
use tokio::time::Instant;

/// How long a connected device may send nothing before it is asked its status.
pub(crate) const SILENCE: Duration = Duration::from_secs(60);
/// How long the probe's reply is awaited before the device is shown as not answering. The
/// same 5 s every session gives a request's reply.
pub(crate) const REPLY_WAIT: Duration = Duration::from_secs(5);

/// Where the silence timer stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Waiting for [`SILENCE`] after the last frame.
    Listening { last_frame: Instant },
    /// The status request went out at `sent_at`; its reply is due [`REPLY_WAIT`] later.
    Probed { sent_at: Instant },
    /// The probe went unanswered. Nothing more is sent.
    Unanswered,
}

/// What a deadline that has passed means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Due {
    /// 60 s of silence: send the status request now, then call [`Watchdog::probe_sent`].
    Probe,
    /// The probe's 5 s ran out: the device is not answering.
    Unanswered,
}

/// The silence timer of one link.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Watchdog {
    phase: Phase,
    /// When the last frame arrived, for the snapshot (the readings are no newer than this).
    last_frame_at: Timestamp,
}

impl Watchdog {
    /// A timer for a link that came up at `now` (`at` on the clock the snapshot uses). The link
    /// coming up counts as the device being heard.
    pub(crate) fn new(now: Instant, at: Timestamp) -> Self {
        Self {
            phase: Phase::Listening { last_frame: now },
            last_frame_at: at,
        }
    }

    /// A frame arrived. Returns whether the device had been judged not answering, so the caller
    /// publishes the change.
    pub(crate) fn heard(&mut self, now: Instant, at: Timestamp) -> bool {
        let was_unanswered = self.phase == Phase::Unanswered;
        self.phase = Phase::Listening { last_frame: now };
        self.last_frame_at = at;
        was_unanswered
    }

    /// When [`Watchdog::expire`] next has something to say, or `None` once the device is judged
    /// not answering (nothing is due until a frame arrives).
    pub(crate) fn deadline(&self) -> Option<Instant> {
        match self.phase {
            Phase::Listening { last_frame } => last_frame.checked_add(SILENCE),
            Phase::Probed { sent_at } => sent_at.checked_add(REPLY_WAIT),
            Phase::Unanswered => None,
        }
    }

    /// What is due at `now`, if anything. Call it when [`Watchdog::deadline`] has passed.
    pub(crate) fn expire(&self, now: Instant) -> Option<Due> {
        if self.deadline().is_none_or(|due| now < due) {
            return None;
        }
        match self.phase {
            Phase::Listening { .. } => Some(Due::Probe),
            Phase::Probed { .. } => Some(Due::Unanswered),
            Phase::Unanswered => None,
        }
    }

    /// The status request went out (or was adopted: one already in flight is the probe) at
    /// `now`. Call it before sending, so a frame that arrives while the request is written
    /// still clears the timer.
    pub(crate) fn probe_sent(&mut self, now: Instant) {
        self.phase = Phase::Probed { sent_at: now };
    }

    /// The probe's 5 s ran out: the device is not answering.
    pub(crate) fn gave_up(&mut self) {
        self.phase = Phase::Unanswered;
    }

    /// When the last frame arrived.
    pub(crate) fn last_frame_at(&self) -> Timestamp {
        self.last_frame_at
    }
}

/// Resolves at `deadline`, never when there is none. The idle loops of the sessions wait on it
/// beside the link and the commands.
pub(crate) async fn until(deadline: Option<Instant>) {
    match deadline {
        Some(at) => tokio::time::sleep_until(at).await,
        None => std::future::pending().await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(t: i64) -> Timestamp {
        Timestamp::from_millis(t)
    }

    fn at(base: Instant, secs: u64) -> Instant {
        base.checked_add(Duration::from_secs(secs)).unwrap()
    }

    #[test]
    fn nothing_is_due_before_sixty_seconds() {
        let base = Instant::now();
        let w = Watchdog::new(base, ms(0));
        assert_eq!(w.deadline(), Some(at(base, 60)));
        assert_eq!(w.expire(at(base, 59)), None);
        assert_eq!(w.expire(at(base, 60)), Some(Due::Probe));
    }

    #[test]
    fn probe_then_five_seconds_then_unanswered_then_nothing() {
        let base = Instant::now();
        let mut w = Watchdog::new(base, ms(0));
        w.probe_sent(at(base, 60));
        assert_eq!(w.deadline(), Some(at(base, 65)));
        assert_eq!(w.expire(at(base, 64)), None);
        assert_eq!(w.expire(at(base, 65)), Some(Due::Unanswered));
        w.gave_up();
        // One probe per silence period: nothing is ever due again until a frame.
        assert_eq!(w.deadline(), None);
        assert_eq!(w.expire(at(base, 100_000)), None);
    }

    #[test]
    fn a_frame_restarts_the_sixty_seconds_and_clears_the_verdict() {
        let base = Instant::now();
        let mut w = Watchdog::new(base, ms(0));
        // Traffic at 40 s: the probe is due 60 s after it, not after the link came up.
        assert!(!w.heard(at(base, 40), ms(40_000)));
        assert_eq!(w.expire(at(base, 99)), None);
        assert_eq!(w.expire(at(base, 100)), Some(Due::Probe));
        w.probe_sent(at(base, 100));
        w.gave_up();
        // A later frame clears it, and says so.
        assert!(w.heard(at(base, 200), ms(200_000)));
        assert_eq!(w.last_frame_at(), ms(200_000));
        assert_eq!(w.deadline(), Some(at(base, 260)));
    }

    #[test]
    fn a_reply_inside_five_seconds_goes_back_to_listening() {
        let base = Instant::now();
        let mut w = Watchdog::new(base, ms(0));
        w.probe_sent(at(base, 60));
        // Not judged silent, so no change to publish.
        assert!(!w.heard(at(base, 62), ms(62_000)));
        assert_eq!(w.expire(at(base, 65)), None);
        assert_eq!(w.deadline(), Some(at(base, 122)));
    }
}
