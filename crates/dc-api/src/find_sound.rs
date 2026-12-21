//! What is known of the find my earbuds sound this app started, the same for every brand it rings.
//!
//! Not a reading: no earbuds report a ringing state. It only says what was sent and what they
//! answered. It is kept when the link ends, as they may go on ringing, and it is the one thing the
//! manager looks at to stop them before it drops a link itself (`manager/sound.rs`).

use dc_core::Timestamp;

use crate::DeviceSnapshot;

/// What is known of the find-my-earbuds sound this app started on this device.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FindSound {
    /// Nothing this app started goes on: none was sent, or the earbuds said they stopped.
    #[default]
    Quiet,
    /// A start was sent and its answer is awaited (OPPO-family earbuds, which answer one).
    Starting {
        /// When the start was sent.
        sent_at: Timestamp,
    },
    /// The earbuds accepted the start: they should be ringing (OPPO-family earbuds).
    Accepted {
        /// When they accepted it.
        at: Timestamp,
    },
    /// A start was sent, the earbuds have not confirmed it (Galaxy earbuds never do), and no stop
    /// was sent. It is not known whether they ring.
    Sent {
        /// When the start was sent.
        at: Timestamp,
    },
    /// A stop was sent, and the earbuds have not said they stopped yet.
    Stopping {
        /// When the start was sent, or accepted.
        sent_at: Timestamp,
        /// Whether the earbuds had accepted the start.
        accepted: bool,
    },
    /// The earbuds did not say in time that they stopped: they may still ring.
    StopNotConfirmed {
        /// When the start was sent, or accepted.
        sent_at: Timestamp,
    },
    /// The link ended after the start and before a stop: they may still ring.
    LinkEnded {
        /// When the start was sent, or accepted.
        sent_at: Timestamp,
    },
}

impl FindSound {
    /// When the start was sent, or accepted; `None` when nothing may be ringing.
    #[must_use]
    pub fn sent_at(self) -> Option<Timestamp> {
        match self {
            Self::Quiet => None,
            Self::Accepted { at: sent_at }
            | Self::Sent { at: sent_at }
            | Self::Starting { sent_at }
            | Self::Stopping { sent_at, .. }
            | Self::StopNotConfirmed { sent_at }
            | Self::LinkEnded { sent_at } => Some(sent_at),
        }
    }

    /// Once a stop was sent. Quiet stays quiet.
    pub(crate) fn stopping(self) -> Self {
        match self.sent_at() {
            None => Self::Quiet,
            Some(sent_at) => Self::Stopping {
                sent_at,
                accepted: matches!(
                    self,
                    Self::Accepted { .. } | Self::Stopping { accepted: true, .. }
                ),
            },
        }
    }

    /// Once the stop was given up.
    pub(crate) fn stop_given_up(self) -> Self {
        match self {
            Self::Stopping { sent_at, .. } => Self::StopNotConfirmed { sent_at },
            Self::Quiet
            | Self::Starting { .. }
            | Self::Accepted { .. }
            | Self::Sent { .. }
            | Self::StopNotConfirmed { .. }
            | Self::LinkEnded { .. } => self,
        }
    }

    /// Once the link ended.
    pub(crate) fn link_ended(self) -> Self {
        match self.stop_given_up() {
            Self::Starting { sent_at }
            | Self::Accepted { at: sent_at }
            | Self::Sent { at: sent_at } => Self::LinkEnded { sent_at },
            other @ (Self::Quiet
            | Self::Stopping { .. }
            | Self::StopNotConfirmed { .. }
            | Self::LinkEnded { .. }) => other,
        }
    }
}

impl DeviceSnapshot {
    /// What is known of the find my earbuds sound this app started on this device; quiet for a
    /// device of a brand it does not ring.
    #[must_use]
    pub fn find_sound(&self) -> FindSound {
        let galaxy = self.galaxy.as_ref().map(|g| g.find);
        galaxy
            .or_else(|| self.oppo.as_ref().map(|o| o.find))
            .unwrap_or_default()
    }
}
