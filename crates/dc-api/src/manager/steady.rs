//! When the reconnect schedule starts over after a session that worked.
//!
//! A session that worked is not enough. Some earbuds talk to one controller at a time (Pixel
//! Buds), and a phone or another program that wants the channel closes ours again and again: a
//! schedule that starts over every time reopens it every second, for as long as both are on. So
//! after a few short sessions in a row the delays keep growing until a session lasts.

use std::time::Duration;

/// How long a session must last to count as steady.
///
/// derived-doc: bluez `fc302ab` profiles/fastpair/fastpair.c `fastpair_stream_was_stable` and
/// `FASTPAIR_RECONNECT_MAX`: `BlueZ`'s own client of these earbuds starts its delay over only
/// after 60 s (read 2026-12-21).
const STEADY: Duration = Duration::from_secs(60);

/// How many short sessions in a row still start the schedule over. Our choice: earbuds also
/// close the channel once or twice for ordinary reasons, such as a bud taken out.
const FORGIVEN: u32 = 2;

/// The short sessions in a row on this connection of the device.
#[derive(Debug, Default)]
pub(super) struct ShortSessions(u32);

impl ShortSessions {
    /// Counts a session that worked and ended after `lasted`. Whether the schedule starts over.
    pub(super) fn starts_over(&mut self, lasted: Duration) -> bool {
        self.0 = if lasted >= STEADY {
            0
        } else {
            self.0.saturating_add(1)
        };
        self.0 <= FORGIVEN
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_sessions_in_a_row_stop_starting_the_schedule_over_until_one_lasts() {
        // provenance: derived-doc for the 60 s (see `STEADY`); the two forgiven are defined here.
        let mut sessions = ShortSessions::default();
        let short = Duration::from_millis(59_999);
        let answers = [short, short, short, short, STEADY, short, short, short]
            .map(|lasted| sessions.starts_over(lasted));
        assert_eq!(answers, [true, true, false, false, true, true, true, false]);
    }
}
