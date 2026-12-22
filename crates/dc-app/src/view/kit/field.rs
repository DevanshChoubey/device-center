//! What a row reads: a reading, and the facts the page needs of it.

use dc_api::DeviceSnapshot;
use dc_core::{Freshness, ReadError, Reading, Timestamp, WriteState};

use super::sentence;
use crate::view::device::{display_name, link_is_connected};
use crate::view::sony_touch::{BUSY, HELD, NOT_CONNECTED};

/// Whether the model has the reading at all: not `Unsupported`. A row is drawn only then, unless
/// the page means to show why the model does not have it.
pub fn has<T>(reading: &Reading<T>) -> bool {
    !matches!(reading, Reading::Unsupported { .. })
}

/// The reading behind a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field<T> {
    pub(super) reading: Reading<WriteState<T>>,
    /// A write of the whole reading waits, whether or not it changes this part of it.
    pub(super) waits: bool,
    /// The number of a value that could not be read is not a code of the device's.
    codeless: bool,
}

impl<T: Clone> From<&Reading<WriteState<T>>> for Field<T> {
    fn from(reading: &Reading<WriteState<T>>) -> Self {
        Self {
            reading: reading.clone(),
            waits: matches!(
                reading,
                Reading::Value {
                    value: WriteState::Pending { .. },
                    ..
                }
            ),
            codeless: false,
        }
    }
}

impl<T> Field<T> {
    /// A field whose [`ReadError::InvalidValue`] carries a number that says nothing about the
    /// value (a length): the row then says that the value could not be read, without the number.
    #[must_use]
    pub fn codeless(self) -> Self {
        Self {
            codeless: true,
            ..self
        }
    }

    /// A reading the device only reports (no write state), for [`super::Kit::value`].
    pub fn reported(reading: &Reading<T>) -> Self
    where
        T: Clone,
    {
        let reading = match reading {
            Reading::Value { value, freshness } => Reading::Value {
                value: WriteState::Confirmed(value.clone()),
                freshness: *freshness,
            },
            Reading::Unsupported { reason } => Reading::Unsupported {
                reason: reason.clone(),
            },
            Reading::Error(error) => Reading::Error(error.clone()),
        };
        Self {
            reading,
            waits: false,
            codeless: false,
        }
    }

    /// One part of the value: a mode's level, one equalizer band. A write that does not change
    /// this part is not this row's: the row stays confirmed, though the page still waits.
    #[must_use]
    pub fn map<U: PartialEq>(self, part: impl Fn(T) -> U) -> Field<U> {
        let reading = match self.reading {
            Reading::Value { value, freshness } => Reading::Value {
                value: match value {
                    WriteState::Confirmed(v) => WriteState::Confirmed(part(v)),
                    WriteState::Pending {
                        requested,
                        last_confirmed,
                        since,
                    } => {
                        let (requested, last_confirmed) = (part(requested), part(last_confirmed));
                        if requested == last_confirmed {
                            WriteState::Confirmed(last_confirmed)
                        } else {
                            WriteState::Pending {
                                requested,
                                last_confirmed,
                                since,
                            }
                        }
                    }
                    WriteState::NotConfirmed {
                        requested,
                        last_confirmed,
                    } => {
                        let (requested, last_confirmed) = (part(requested), part(last_confirmed));
                        if requested == last_confirmed {
                            WriteState::Confirmed(last_confirmed)
                        } else {
                            WriteState::NotConfirmed {
                                requested,
                                last_confirmed,
                            }
                        }
                    }
                },
                freshness,
            },
            Reading::Unsupported { reason } => Reading::Unsupported { reason },
            Reading::Error(error) => Reading::Error(error),
        };
        Field {
            reading,
            waits: self.waits,
            codeless: self.codeless,
        }
    }

    /// The value the device last confirmed.
    pub fn shown(&self) -> Option<&T> {
        self.reading.value().map(WriteState::shown)
    }

    /// When the value shown is from, if it has one.
    pub(super) fn dated(&self) -> Option<Timestamp> {
        match &self.reading {
            Reading::Value { freshness, .. } => Some(match *freshness {
                Freshness::Live { received_at } => received_at,
                Freshness::Snapshot { read_at } => read_at,
                Freshness::Stale { since } => since,
            }),
            Reading::Unsupported { .. } | Reading::Error(_) => None,
        }
    }

    /// The raw code of a value dc-api could not name.
    pub(super) fn raw(&self) -> Option<u32> {
        match &self.reading {
            Reading::Error(ReadError::InvalidValue { raw, .. }) if !self.codeless => Some(*raw),
            Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_) => None,
        }
    }

    /// Why there is no value.
    pub(super) fn no_value(&self, s: &DeviceSnapshot) -> String {
        let name = display_name(s);
        match &self.reading {
            Reading::Unsupported { reason } => sentence(reason),
            Reading::Value { .. } | Reading::Error(_) if !link_is_connected(s) => {
                NOT_CONNECTED.to_owned()
            }
            Reading::Value { .. } => format!("{name} did not report this setting."),
            Reading::Error(error) => read_error_words(&name, error),
        }
    }
}

/// Why a setting of the device called `name` has no value, on a link that is up.
pub(crate) fn read_error_words(name: &str, error: &ReadError) -> String {
    match error {
        // Past the session's reply wait the device has not answered (`view::skeleton`).
        ReadError::NotReadYet | ReadError::NoReply | ReadError::LinkDropped => {
            format!("{name} did not answer.")
        }
        ReadError::ControlChannelBusy => BUSY.to_owned(),
        ReadError::HeldBySystem => HELD.to_owned(),
        ReadError::ConnectionRefused => format!("{name} refused the connection."),
        ReadError::InvalidValue { .. } => {
            format!("{name} sent a value Device Center could not read.")
        }
        // The device answered and left the value out.
        ReadError::NotReported => "Your device does not report this.".to_owned(),
        ReadError::FeatureNotOnModel | ReadError::ModelNotRecognised => {
            format!("{name} did not report this setting.")
        }
        ReadError::NotConnected => NOT_CONNECTED.to_owned(),
    }
}
