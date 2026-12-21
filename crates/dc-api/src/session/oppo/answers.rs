//! The answers to what the earbuds ask of us.

use dc_protocol::oppo::answer::answer;
use dc_protocol::oppo::frame::Frame;
use tracing::{debug, warn};

use super::Session;

impl Session {
    /// A request of the earbuds gets its answer at once, ahead of any request of ours that follows
    /// (derived-private: PN-OPPO-400, PN-OPPO-402). Only a frame the earbuds sent is answered. It is
    /// not a request of ours: nothing waits for a reply, and the request in flight is untouched. A
    /// clock outside what four bytes of Unix seconds hold gives no time answer: no time is made up.
    pub(super) fn answer(&self, frame: &Frame) {
        let Some(answer) = answer(frame, self.unix_seconds(frame)) else {
            return;
        };
        match answer.encode() {
            // The channel is bounded and the link task drains it; a full one drops this answer.
            Ok(bytes) => match self.tx.try_send(bytes) {
                Ok(()) => debug!(
                    command = answer.command,
                    "answered a request of the earbuds"
                ),
                // Some earbuds drop the link when an answer does not come, so it is a warning.
                Err(error) => warn!(command = answer.command, %error, "answer not sent"),
            },
            Err(error) => debug!(%error, "answer not sent"),
        }
    }

    /// The clock in the whole seconds of a time answer, or `None` when four bytes do not hold it; the
    /// log then says why a time request gets no answer.
    fn unix_seconds(&self, frame: &Frame) -> Option<u32> {
        let seconds = u32::try_from(self.clock.now().as_millis().div_euclid(1000)).ok();
        if seconds.is_none() && frame.command == 0x0500 {
            debug!("time request not answered: the clock does not fit");
        }
        seconds
    }
}
