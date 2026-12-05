//! The write state machine (rule A5): a change counts as applied only when the device says so.

use crate::time::Timestamp;
use thiserror::Error;

/// Why a write request was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum WriteError {
    /// An earlier write has not been confirmed yet; writes are not queued or retried.
    #[error("a change to this setting is already waiting for the device to confirm it")]
    AlreadyPending,
}

/// A setting that is changed on the device and confirmed by the device.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WriteState<T> {
    /// The device reported this value.
    Confirmed(T),
    /// A write was sent and has not been confirmed yet.
    Pending {
        /// The value the user asked for.
        requested: T,
        /// The last value the device reported.
        last_confirmed: T,
        /// When the write was sent.
        since: Timestamp,
    },
    /// No confirmation came in time; the device may or may not have applied the write.
    NotConfirmed {
        /// The value the user asked for.
        requested: T,
        /// The last value the device reported.
        last_confirmed: T,
    },
}

impl<T> WriteState<T> {
    /// The value to show: the last one the device confirmed, never the requested one.
    pub fn shown(&self) -> &T {
        match self {
            WriteState::Confirmed(value) => value,
            WriteState::Pending { last_confirmed, .. }
            | WriteState::NotConfirmed { last_confirmed, .. } => last_confirmed,
        }
    }

    /// Starts a write of `value` at `now`.
    ///
    /// # Errors
    /// [`WriteError::AlreadyPending`] if an earlier write is still waiting for confirmation.
    pub fn request(self, value: T, now: Timestamp) -> Result<Self, WriteError> {
        match self {
            WriteState::Pending { .. } => Err(WriteError::AlreadyPending),
            WriteState::Confirmed(last_confirmed)
            | WriteState::NotConfirmed { last_confirmed, .. } => Ok(WriteState::Pending {
                requested: value,
                last_confirmed,
                since: now,
            }),
        }
    }

    /// The device reported `reported`. It is confirmed in every state, even when it differs from
    /// what was requested: the device is the truth.
    #[must_use]
    pub fn observe(self, reported: T) -> Self {
        WriteState::Confirmed(reported)
    }

    /// No confirmation arrived in time: a pending write becomes not confirmed.
    #[must_use]
    pub fn time_out(self) -> Self {
        match self {
            WriteState::Pending {
                requested,
                last_confirmed,
                ..
            } => WriteState::NotConfirmed {
                requested,
                last_confirmed,
            },
            WriteState::Confirmed(_) | WriteState::NotConfirmed { .. } => self,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::Timestamp;

    #[test]
    fn pending_then_matching_report_confirms() {
        let s = WriteState::Confirmed(1u8)
            .request(2, Timestamp::from_millis(0))
            .unwrap();
        assert_eq!(s.shown(), &1);
        assert_eq!(s.observe(2), WriteState::Confirmed(2));
    }

    #[test]
    fn timeout_keeps_last_confirmed() {
        let s = WriteState::Confirmed(1u8)
            .request(2, Timestamp::from_millis(0))
            .unwrap()
            .time_out();
        assert_eq!(
            s,
            WriteState::NotConfirmed {
                requested: 2,
                last_confirmed: 1
            }
        );
        assert_eq!(s.shown(), &1);
    }

    #[test]
    fn second_request_while_pending_is_refused() {
        let s = WriteState::Confirmed(1u8)
            .request(2, Timestamp::from_millis(0))
            .unwrap();
        assert_eq!(
            s.request(3, Timestamp::from_millis(1)),
            Err(WriteError::AlreadyPending)
        );
    }

    #[test]
    fn different_report_while_pending_wins() {
        let s = WriteState::Confirmed(1u8)
            .request(2, Timestamp::from_millis(0))
            .unwrap();
        assert_eq!(s.observe(3), WriteState::Confirmed(3));
    }

    #[test]
    fn report_after_not_confirmed_confirms() {
        let s = WriteState::Confirmed(1u8)
            .request(2, Timestamp::from_millis(0))
            .unwrap()
            .time_out();
        assert_eq!(s.observe(2), WriteState::Confirmed(2));
    }

    #[test]
    fn can_request_again_after_not_confirmed_from_last_confirmed() {
        let s = WriteState::Confirmed(1u8)
            .request(2, Timestamp::from_millis(0))
            .unwrap()
            .time_out();
        let s = s.request(3, Timestamp::from_millis(9)).unwrap();
        assert_eq!(
            s,
            WriteState::Pending {
                requested: 3,
                last_confirmed: 1,
                since: Timestamp::from_millis(9)
            }
        );
    }

    #[test]
    fn time_out_leaves_confirmed_unchanged() {
        assert_eq!(
            WriteState::Confirmed(1u8).time_out(),
            WriteState::Confirmed(1)
        );
    }
}
