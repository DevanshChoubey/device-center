//! What is known of the find my earbuds sound this app started, the same for every brand it rings.
//!
//! Not a reading: no earbuds report a ringing state. It only says what was sent and what they
//! answered. It is kept when the link ends, as they may go on ringing, and it is the one thing the
//! manager looks at to stop them before it drops a link itself (`manager/sound.rs`).

use dc_core::Timestamp;

use crate::DeviceSnapshot;

/// Why a start that waited for the session was not sent: a stop came first. Nobody hears a loud
/// sound after pressing Stop.
pub(crate) const STOPPED_BEFORE_SENT: &str = "it was stopped before it was sent";

/// What is known of the find-my-earbuds sound this app started on this device.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FindSound {
    /// Nothing this app started goes on: none was sent, the earbuds said they stopped, or both went
    /// back in the case and a stop was sent (Galaxy earbuds; the session still stops them when one is
    /// worn before they answered).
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

/// The stops sent to Galaxy earbuds that they have not answered. Their 0xA1 has no number, so one that
/// comes after a new start may be the late answer to an earlier stop, and then says nothing of the new
/// sound. It belongs to the device, not to a link: nothing shows that the earbuds cannot send an old
/// answer on their next link.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FindAnswers {
    /// Stops with no 0xA1 yet, however long ago.
    open: u8,
    /// How many of them were sent before the last start.
    old: u8,
    /// When the sound was started that is shown as over only because both earbuds went back in the case:
    /// a stop was sent for it and never answered, so it may go on once they are out again.
    #[serde(default)]
    put_away: Option<Timestamp>,
}

impl FindAnswers {
    /// A start was sent: every answer still open is an old one.
    pub(crate) fn started(&mut self) {
        self.old = self.open;
        self.put_away = None;
    }

    /// Both earbuds are in the case and did not answer the stop of the sound started at `sent_at`.
    pub(crate) fn put_away(&mut self, sent_at: Option<Timestamp>) {
        self.put_away = sent_at.or(self.put_away);
    }

    /// Whether a sound that is no longer shown may go on, and when it was started.
    pub(crate) fn hidden(self) -> Option<Timestamp> {
        self.put_away
    }

    /// The sound is shown again.
    pub(crate) fn shown_again(&mut self) -> Option<Timestamp> {
        self.put_away.take()
    }

    /// A stop was sent. The count ends at 255 and never holds up a start.
    pub(crate) fn stop_sent(&mut self) {
        self.open = self.open.saturating_add(1);
    }

    /// An 0xA1 came. Whether it is news of the sound started last: `false` while it may answer an
    /// older stop, which it then pays off. An old answer that was lost makes a real one count as old,
    /// so the sound "may still be ringing" until the next stop is answered: the safe side.
    pub(crate) fn stopped(&mut self) -> bool {
        self.open = self.open.saturating_sub(1);
        if self.old == 0 {
            self.put_away = None;
            return true;
        }
        self.old = self.old.saturating_sub(1);
        false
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

#[cfg(test)]
mod tests {
    use super::FindAnswers;

    // It ends at its highest value instead of growing or wrapping, and answers bring it back down.
    #[test]
    fn the_count_of_unanswered_stops_is_bounded() {
        let mut answers = FindAnswers::default();
        for _ in 0..1000 {
            answers.stop_sent();
        }
        answers.started();
        for _ in 0..u8::MAX {
            assert!(!answers.stopped());
        }
        assert!(answers.stopped());
        assert_eq!(answers, FindAnswers::default());
    }

    // The first 0xA1 may answer the stop before the start; the second cannot.
    #[test]
    fn only_a_stop_sent_before_the_last_start_is_an_old_one() {
        let mut answers = FindAnswers::default();
        answers.stop_sent();
        answers.started();
        answers.stop_sent();
        assert!(!answers.stopped());
        assert!(answers.stopped());
    }
}
