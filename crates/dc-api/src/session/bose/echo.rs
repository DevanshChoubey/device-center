// Our addition, not upstream: BudsLink confirms no write. Listed in docs/upstream-sync.md.

//! A QC35 II reports each noise control change twice, the second time 50 to 80 ms after the first
//! (`captures/qc35_ii_4.8.1.txt` in `dc-protocol`). If the next write is already out by then, that
//! second report still says the old value and would end it as not confirmed. So the report that
//! settled a write (or an equalizer band) is remembered for a moment, and one exact repeat of it is
//! not taken for an answer to the next request.

use std::time::Duration;

use dc_protocol::bose::messages::{Message, request_function};
use tokio::time::Instant;
use tracing::debug;

use super::Session;
use super::plan::Target;
use super::values::function_of;

/// How long after a report its repeat is expected (observed: up to 80 ms).
const REPEAT_WAIT: Duration = Duration::from_millis(250);

/// The report that settled the last write or equalizer band.
#[derive(Debug)]
pub(super) struct Settled {
    message: Message,
    target: Target,
    until: Instant,
}

impl Session {
    /// `message` just settled the write in flight, or one band of it.
    pub(super) fn settled_by(&mut self, message: &Message) {
        let now = Instant::now();
        self.settled = self.write.as_ref().map(|write| Settled {
            message: message.clone(),
            target: write.target.clone(),
            until: now.checked_add(REPEAT_WAIT).unwrap_or(now),
        });
    }

    /// A write of `target` is about to go out. If it asks for what the last one did, a repeated
    /// report is as good an answer as a new one.
    pub(super) fn expect_answer_to(&mut self, target: &Target) {
        if self.settled.as_ref().is_some_and(|s| s.target == *target) {
            self.settled = None;
        }
    }

    /// Whether `message` is the repeat of the report that settled the last write, arriving while
    /// another write of the same function waits. What it says has already been applied.
    pub(super) fn is_repeat(&mut self, message: &Message) -> bool {
        let Some(settled) = self.settled.take_if(|s| s.message == *message) else {
            return false;
        };
        let waits = self
            .write
            .as_ref()
            .is_some_and(|w| request_function(&w.current) == function_of(message));
        let repeat = waits && Instant::now() < settled.until;
        if repeat {
            debug!("repeated report ignored");
        }
        repeat
    }
}
