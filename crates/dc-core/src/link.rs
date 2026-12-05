//! The state of the link to a device (rule A2: a dropped link never reads as current).

use crate::time::Timestamp;

/// Where the connection to a device stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum LinkState {
    /// A connection attempt is in progress.
    Connecting,
    /// Connected.
    Connected {
        /// When the link came up.
        since: Timestamp,
    },
    /// The link dropped and a reconnect is in progress.
    Reconnecting {
        /// When the link dropped.
        lost_at: Timestamp,
    },
    /// The link dropped and no reconnect is running.
    Lost {
        /// When the link dropped.
        at: Timestamp,
    },
    /// Not connected.
    NotConnected {
        /// When the device was last connected, if ever.
        last_seen: Option<Timestamp>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn not_connected_without_last_seen_is_distinct_from_lost() {
        assert_ne!(
            LinkState::NotConnected { last_seen: None },
            LinkState::Lost {
                at: Timestamp::from_millis(1)
            }
        );
    }
}
