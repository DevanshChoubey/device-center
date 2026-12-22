//! Readings: a value with its freshness, or a typed reason there is none (rules A1, A2).

use crate::time::Timestamp;
use thiserror::Error;

/// How current a value is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Freshness {
    /// Pushed by the device.
    Live {
        /// When the push arrived.
        received_at: Timestamp,
    },
    /// Polled from the device.
    Snapshot {
        /// When the poll answered.
        read_at: Timestamp,
    },
    /// The link dropped; the value is the last one known, not current.
    Stale {
        /// When the link dropped.
        since: Timestamp,
    },
}

impl Freshness {
    /// Marks the value stale as of `since`. An already stale value keeps its first `since`.
    #[must_use]
    pub fn make_stale(self, since: Timestamp) -> Freshness {
        match self {
            Freshness::Live { .. } | Freshness::Snapshot { .. } => Freshness::Stale { since },
            Freshness::Stale { .. } => self,
        }
    }
}

/// Why a reading has no value.
#[derive(Debug, Clone, PartialEq, Eq, Error, serde::Serialize, serde::Deserialize)]
pub enum ReadError {
    /// The device is not connected.
    #[error("the device is not connected")]
    NotConnected,
    /// The link is up and the device has not answered this reading on it yet. Nothing from an
    /// earlier link stands in for it.
    #[error("not read from the device yet")]
    NotReadYet,
    /// The device's model is not one we know.
    #[error("this device's model is not recognised")]
    ModelNotRecognised,
    /// The model does not have this feature.
    #[error("this feature is not available on this model")]
    FeatureNotOnModel,
    /// The device did not answer in time.
    #[error("the device did not reply")]
    NoReply,
    /// The connection dropped before the device answered.
    #[error("the connection to the device dropped")]
    LinkDropped,
    /// Another program holds the device's control channel, so it cannot be read (the device
    /// itself may well be connected, for audio).
    #[error("another app is using the device's control channel")]
    ControlChannelBusy,
    /// The computer's own Bluetooth service holds the control channel (BlueZ 5.88 and later reads
    /// Fast Pair batteries itself when its experimental features are on). There is no app to close.
    #[error("the computer's own Bluetooth service is using the device's control channel")]
    HeldBySystem,
    /// The device refused the connection to its control channel, for example because another phone
    /// has it. The connection is tried again.
    #[error("the device refused the connection")]
    ConnectionRefused,
    /// The device answered but did not report this part (for example a bud that is not in its
    /// case or not linked). The part has no value: it is neither 0% nor its previous value.
    #[error("the device did not report this part")]
    NotReported,
    /// The device sent a value outside the allowed range.
    #[error("the device reported an invalid {what} (raw value {raw})")]
    InvalidValue {
        /// What was being read.
        #[serde(deserialize_with = "crate::constants::text")]
        what: crate::constants::Text,
        /// The raw value received.
        raw: u32,
    },
}

/// The outcome of reading one thing from a device.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Reading<T> {
    /// A value and how current it is.
    Value {
        /// The value.
        value: T,
        /// How current it is.
        freshness: Freshness,
    },
    /// The thing is not handled; `reason` says what.
    Unsupported {
        /// What is not handled.
        reason: String,
    },
    /// The read failed.
    Error(ReadError),
}

impl<T> Reading<T> {
    /// The value, if there is one.
    pub fn value(&self) -> Option<&T> {
        match self {
            Reading::Value { value, .. } => Some(value),
            Reading::Unsupported { .. } | Reading::Error(_) => None,
        }
    }

    /// Marks a value stale as of `since`; unsupported and error readings are unchanged.
    #[must_use]
    pub fn make_stale(self, since: Timestamp) -> Self {
        match self {
            Reading::Value { value, freshness } => Reading::Value {
                value,
                freshness: freshness.make_stale(since),
            },
            Reading::Unsupported { .. } | Reading::Error(_) => self,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_keeps_first_since() {
        let f = Freshness::Live {
            received_at: Timestamp::from_millis(10),
        }
        .make_stale(Timestamp::from_millis(20))
        .make_stale(Timestamp::from_millis(30));
        assert_eq!(
            f,
            Freshness::Stale {
                since: Timestamp::from_millis(20)
            }
        );
    }

    #[test]
    fn make_stale_leaves_unsupported_and_errors() {
        let r: Reading<u8> = Reading::Error(ReadError::NoReply);
        assert_eq!(r.clone().make_stale(Timestamp::from_millis(5)), r);
        let u: Reading<u8> = Reading::Unsupported {
            reason: "x".to_owned(),
        };
        assert_eq!(u.clone().make_stale(Timestamp::from_millis(5)), u);
    }

    #[test]
    fn make_stale_changes_value_freshness() {
        let r = Reading::Value {
            value: 7u8,
            freshness: Freshness::Snapshot {
                read_at: Timestamp::from_millis(1),
            },
        };
        let s = r.make_stale(Timestamp::from_millis(9));
        assert_eq!(s.value(), Some(&7));
        assert_eq!(
            s,
            Reading::Value {
                value: 7,
                freshness: Freshness::Stale {
                    since: Timestamp::from_millis(9)
                }
            }
        );
    }

    #[test]
    fn value_is_none_for_non_values() {
        let r: Reading<u8> = Reading::Error(ReadError::NotConnected);
        assert_eq!(r.value(), None);
    }
}
