// Our addition, not upstream: BudsLink ignores acknowledgements. Listed in docs/upstream-sync.md.

//! What the device says about a SET itself: `ff 01` (accepted, with the state) and `ff 02` (refused,
//! with the reason).
//!
//! Every captured Pixel Buds Pro 2 sends one of them after each SET, then a noise control
//! notification (`docs/gfps-id-audit.md`). Both name the SET, so neither can be the answer to a GET.
//! They could still be late answers to an earlier SET: those are kept in [`Unanswered`], and such
//! an answer decides nothing.

use dc_protocol::gfps::messages::{AncState, RefusedBecause};
use tokio::time::Instant;
use tracing::debug;

use super::{MAX_OWED, OWED_FORGET, Session};
use crate::session::reading::{observe, time_out, update};
use crate::{ApiError, WriteOutcome};

/// Why a mode the device offers cannot be set at this moment.
pub(super) const NOT_NOW: &str =
    "the device does not allow this change right now; it may have to be worn";

/// A SET the device has neither accepted nor refused.
#[derive(Debug)]
pub(super) struct Unanswered {
    /// The state asked for.
    pub(super) requested: AncState,
    /// When its answer stops being expected.
    pub(super) until: Instant,
}

impl Session {
    /// A SET ended without an answer of its own: one may still come.
    pub(super) fn left_unanswered(&mut self, requested: AncState) {
        let now = Instant::now();
        self.unanswered.retain(|u| u.until > now);
        if self.unanswered.len() >= MAX_OWED {
            self.unanswered.remove(0);
        }
        self.unanswered.push(Unanswered {
            requested,
            until: now.checked_add(OWED_FORGET).unwrap_or(now),
        });
    }

    /// Takes the oldest earlier SET that `is_it` fits, if its answer may still come.
    fn earlier_set(&mut self, is_it: impl Fn(&Unanswered) -> bool) -> bool {
        let now = Instant::now();
        self.unanswered.retain(|u| u.until > now);
        let Some(at) = self.unanswered.iter().position(is_it) else {
            return false;
        };
        self.unanswered.remove(at);
        if let Some(write) = self.write.as_mut() {
            write.answered = true;
        }
        true
    }

    /// The device accepted a SET and repeated its state.
    pub(super) fn set_accepted(&mut self, state: AncState) {
        if self.earlier_set(|u| u.requested == state) {
            debug!("late answer to an earlier change");
            return;
        }
        if self.write.as_ref().is_none_or(|w| w.requested() != state) {
            debug!("an acceptance that is not for the change in flight");
            return;
        }
        let freshness = self.live();
        self.state.send_modify(|s| {
            if let Some(g) = s.gfps.as_mut() {
                observe(&mut g.noise_control, state, freshness);
            }
        });
        self.answered();
        self.conclude_write(Ok(WriteOutcome::Confirmed));
    }

    /// The device refused a SET. It is not sent again.
    pub(super) fn set_refused(&mut self, because: RefusedBecause) {
        let reason = match because {
            RefusedBecause::NotSupported | RefusedBecause::Unauthenticated => {
                "the device refused the change; it may accept it only from its own buttons or a phone"
            }
            RefusedBecause::Busy => "the device is busy; try again",
            RefusedBecause::NotAllowedNow => NOT_NOW,
            RefusedBecause::Unknown(_) => "the device refused the change",
            // It is in that state already, so a notification can still say so.
            RefusedBecause::Redundant => return,
        };
        if self.earlier_set(|_| true) || self.write.is_none() {
            debug!(?because, "a refusal that is not for the change in flight");
            return;
        }
        debug!(?because, "the device refused the change");
        self.state.send_modify(|s| {
            if let Some(g) = s.gfps.as_mut() {
                update(&mut g.noise_control, time_out);
            }
        });
        self.answered();
        self.conclude_write(Err(ApiError::Refused { reason }));
    }

    fn answered(&mut self) {
        if let Some(write) = self.write.as_mut() {
            write.answered = true;
        }
    }
}
