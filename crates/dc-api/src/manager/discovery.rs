//! When a GATT open may run LE discovery, which can disturb the audio.
//!
//! - The first open of a supervisor may: once per connection of the device (owner ruling on #156).
//! - Later opens use an address the system still hears, or the one the last link was on.
//! - A JBL link that worked and was lost gets one more discovery when that did not bring it back,
//!   never within [`APART`] of the last one (the coordinator's decision, 2026-12-22): JBL's LE
//!   address often changes. No open, so no discovery, happens while a link is up.

use std::time::Duration;

use tokio::time::Instant;

/// The least time between two discoveries. Defined here.
const APART: Duration = Duration::from_secs(60);

/// What this supervisor did about discovery so far.
#[derive(Debug, Default)]
pub(super) struct Discovery {
    /// When the last open that could discover ended (or started, while it runs).
    last: Option<Instant>,
    /// The lost link that may be looked for once more, if any.
    lost: Option<Lost>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lost {
    /// Nothing was opened since.
    New,
    /// It was opened without discovery, which did not bring it back.
    Tried,
}

impl Discovery {
    /// A link that worked was lost, on a device that gets another discovery for it.
    pub(super) fn link_lost(&mut self) {
        self.lost = Some(Lost::New);
    }

    /// Whether a later open may still discover for the lost link.
    pub(super) fn to_come(&self) -> bool {
        self.lost.is_some()
    }

    /// Whether the open about to be made may discover; counts it.
    pub(super) fn open(&mut self) -> bool {
        let now = Instant::now();
        let allowed = match (self.last, self.lost) {
            (None, _) => true,
            (Some(last), Some(Lost::Tried)) => now.duration_since(last) >= APART,
            (Some(_), None | Some(Lost::New)) => false,
        };
        if allowed {
            self.last = Some(now);
            self.lost = None;
        } else if self.lost.is_some() {
            self.lost = Some(Lost::Tried);
        }
        allowed
    }

    /// The open that [`Self::open`] allowed to discover has ended.
    pub(super) fn ended(&mut self) {
        self.last = Some(Instant::now());
    }
}

#[cfg(test)]
mod tests {
    use tokio::time::advance;

    use super::*;

    // provenance: the module text (owner ruling on #156; the coordinator's decision, 2026-12-22).
    #[tokio::test(start_paused = true)]
    async fn only_the_first_open_and_a_lost_link_get_a_discovery() {
        let mut d = Discovery::default();
        assert!(d.open());
        d.ended();
        advance(APART * 10).await;
        assert!(!d.open(), "no link was lost");

        d.link_lost();
        assert!(!d.open(), "the address it had comes first");
        assert!(d.to_come());
        assert!(d.open());
        assert!(!d.to_come());
        // The 60 s count from the end of the discovery.
        advance(APART / 2).await;
        d.ended();

        d.link_lost();
        advance(Duration::from_millis(59_999)).await;
        assert!(!d.open());
        assert!(!d.open(), "too soon");
        advance(Duration::from_millis(1)).await;
        assert!(d.open());
        advance(APART * 10).await;
        assert!(!d.open(), "one for each lost link");
    }
}
