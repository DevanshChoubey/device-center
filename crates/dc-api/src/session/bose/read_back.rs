// Our addition, not upstream: BudsLink confirms no write. Listed in docs/upstream-sync.md.

//! What to do when the device may apply a write without a word (engineering rule H5).
//!
//! A SETGET is answered with the value the device now holds, but some models answer it only once
//! they accepted the notification subscription (observed on a Noise Cancelling Headphones 700 by
//! bosectl, `NOTES.md`, d712d95). So when the device did not accept the block of a setting, its
//! write is followed by one GET, which every captured model answers. The GET goes out only if the
//! write has no answer by the time it stops holding the queue, and the SET is never sent again.
//!
//! The QC35 family is never subscribed and answers without it (`captures/qc35_ii_4.8.1.txt`).

use dc_protocol::bose::guard::write_off;
use dc_protocol::bose::messages::{Request, request_function};

use super::{Session, reads};

/// Whether `blocks`, as the device reported them, hold the block of `function`. Block b is bit
/// `b % 8` of byte `3 - b / 8`.
fn has_block(blocks: [u8; 4], function: u16) -> bool {
    let block = function >> 8;
    u32::from_be_bytes(blocks)
        .checked_shr(u32::from(block))
        .is_some_and(|rest| rest & 1 == 1)
}

impl Session {
    /// Queues the GET that reads `write` back, if the device may not answer the write itself.
    pub(super) fn read_back(&mut self, write: Request) {
        let function = request_function(&write);
        let never_subscribed =
            write_off(self.model, request_function(&Request::Notifications)).is_some();
        if never_subscribed || has_block(self.subscribed, function) {
            return;
        }
        if let Some(get) = reads(self.model)
            .into_iter()
            .find(|r| request_function(r) == function)
        {
            self.queue.push(get);
        }
    }
}
