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
    /// The device answered with another value, or no confirmation came in time (it may or may not
    /// have applied the write then).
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

    /// The device reported `reported`: [`Self::observe_as`] with `==` as the comparison.
    #[must_use]
    pub fn observe(self, reported: T) -> Self
    where
        T: PartialEq,
    {
        self.observe_as(reported, |requested, reported| requested == reported)
    }

    /// The device reported `reported`. `met(requested, reported)` says whether that is what was
    /// asked for.
    ///
    /// - The requested value confirms the write, also after the write ended.
    /// - Another value while the write is pending answers it: it is not confirmed.
    /// - After that, the same value again changes nothing, so a routine read does not hide that the
    ///   write failed. A new value is a new fact, and is confirmed.
    ///
    /// A report that is no answer to a pending write goes to [`Self::reopen`] afterwards, or never
    /// comes here.
    #[must_use]
    pub fn observe_as(self, reported: T, met: impl Fn(&T, &T) -> bool) -> Self
    where
        T: PartialEq,
    {
        match self {
            WriteState::Pending { requested, .. } if !met(&requested, &reported) => {
                WriteState::NotConfirmed {
                    requested,
                    last_confirmed: reported,
                }
            }
            WriteState::NotConfirmed {
                requested,
                last_confirmed,
            } if last_confirmed == reported && !met(&requested, &reported) => {
                WriteState::NotConfirmed {
                    requested,
                    last_confirmed: reported,
                }
            }
            WriteState::Pending { .. }
            | WriteState::NotConfirmed { .. }
            | WriteState::Confirmed(_) => WriteState::Confirmed(reported),
        }
    }

    /// The report that ended the write sent at `since` was not the answer to it: the write waits
    /// again, from the value just reported.
    #[must_use]
    pub fn reopen(self, since: Timestamp) -> Self {
        match self {
            WriteState::NotConfirmed {
                requested,
                last_confirmed,
            } => WriteState::Pending {
                requested,
                last_confirmed,
                since,
            },
            WriteState::Confirmed(_) | WriteState::Pending { .. } => self,
        }
    }

    /// The write of `requested` ended without its value: like [`Self::time_out`], and a value
    /// reported meanwhile by something that was no answer does not hide it either.
    #[must_use]
    pub fn fail(self, requested: T) -> Self
    where
        T: PartialEq,
    {
        match self {
            WriteState::Confirmed(last_confirmed) if last_confirmed != requested => {
                WriteState::NotConfirmed {
                    requested,
                    last_confirmed,
                }
            }
            WriteState::Confirmed(_)
            | WriteState::Pending { .. }
            | WriteState::NotConfirmed { .. } => self.time_out(),
        }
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

    fn failed(requested: u8, last_confirmed: u8) -> WriteState<u8> {
        WriteState::NotConfirmed {
            requested,
            last_confirmed,
        }
    }

    // The rule of 2026-12-21: a change the device answered with another value was not applied, and
    // the state says so (it used to be `Confirmed(3)`).
    #[test]
    fn different_report_while_pending_is_not_confirmed() {
        let s = WriteState::Confirmed(1u8)
            .request(2, Timestamp::from_millis(0))
            .unwrap();
        assert_eq!(s.clone().observe(1), failed(2, 1));
        assert_eq!(s.observe(3), failed(2, 3));
    }

    #[test]
    fn a_failed_write_is_told_until_the_device_says_something_new() {
        assert_eq!(failed(2, 1).observe(1), failed(2, 1));
        assert_eq!(failed(2, 1).observe(2), WriteState::Confirmed(2));
        assert_eq!(failed(2, 1).observe(3), WriteState::Confirmed(3));
        // Asked for what it already had: that value confirms it.
        assert_eq!(failed(1, 1).observe(1), WriteState::Confirmed(1));
    }

    #[test]
    fn the_caller_can_say_what_meets_a_write() {
        let pending = WriteState::Confirmed(10u8)
            .request(20, Timestamp::from_millis(0))
            .unwrap();
        let tens = |a: &u8, b: &u8| a / 10 == b / 10;
        assert_eq!(
            pending.clone().observe_as(21, tens),
            WriteState::Confirmed(21)
        );
        assert_eq!(pending.observe_as(11, tens), failed(20, 11));
    }

    #[test]
    fn a_write_that_failed_is_not_hidden_by_what_came_meanwhile() {
        assert_eq!(WriteState::Confirmed(1u8).fail(2), failed(2, 1));
        assert_eq!(WriteState::Confirmed(2u8).fail(2), WriteState::Confirmed(2));
        assert_eq!(failed(2, 3).fail(2), failed(2, 3));
        let pending = WriteState::Confirmed(1u8)
            .request(2, Timestamp::from_millis(0))
            .unwrap();
        assert_eq!(pending.fail(2), failed(2, 1));
    }

    #[test]
    fn a_report_that_was_no_answer_leaves_the_write_waiting() {
        let since = Timestamp::from_millis(5);
        assert_eq!(
            failed(2, 1).reopen(since),
            WriteState::Pending {
                requested: 2,
                last_confirmed: 1,
                since
            }
        );
        assert_eq!(
            WriteState::Confirmed(2u8).reopen(since),
            WriteState::Confirmed(2)
        );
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
