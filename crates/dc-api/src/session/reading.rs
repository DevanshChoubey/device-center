// Shared by the Sony v1, Galaxy and Xiaomi sessions; derived from sonySocketV1.js (Sony) and galaxyBudsSocket.js (Galaxy: the extended status and update pushes that confirm a setting), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Reading bookkeeping every session shares: replace a reading in place, confirm a write from a
//! device report, time a pending write out. One copy, so the confirm/time-out rules cannot drift.

use dc_core::{Freshness, ReadError, Reading, Timestamp, WriteState};

use crate::ApiError;

/// Replaces a reading in place with `f` of it.
pub(crate) fn update<T>(reading: &mut Reading<T>, f: impl FnOnce(Reading<T>) -> Reading<T>) {
    let old = std::mem::replace(reading, Reading::Error(ReadError::LinkDropped));
    *reading = f(old);
}

/// A pending write on this reading becomes not confirmed.
pub(crate) fn time_out<T>(reading: Reading<WriteState<T>>) -> Reading<WriteState<T>> {
    match reading {
        Reading::Value { value, freshness } => Reading::Value {
            value: value.time_out(),
            freshness,
        },
        Reading::Unsupported { .. } | Reading::Error(_) => reading,
    }
}

/// The device reported `value`: it is the confirmed value now (`WriteState::observe`).
pub(crate) fn observe<T>(reading: &mut Reading<WriteState<T>>, value: T, freshness: Freshness) {
    update(reading, |old| match old {
        Reading::Value { value: state, .. } => Reading::Value {
            value: state.observe(value),
            freshness,
        },
        Reading::Unsupported { .. } | Reading::Error(_) => Reading::Value {
            value: WriteState::Confirmed(value),
            freshness,
        },
    });
}

/// The reading a write is to, with the value a report must show to confirm it.
pub(crate) trait Slot {
    /// Marks the write pending (`WriteState::request`).
    fn start(&mut self, now: Timestamp) -> Result<(), ApiError>;
    /// Whether the write still waits for the device.
    fn is_pending(&self) -> bool;
    /// Whether the device confirmed exactly the requested value.
    fn is_confirmed(&self) -> bool;
    /// No report came in time: a pending write becomes not confirmed.
    fn time_out(&mut self);
}

pub(crate) struct Target<'a, T> {
    /// The reading the write is to.
    pub(crate) reading: &'a mut Reading<WriteState<T>>,
    /// The value that confirms it.
    pub(crate) want: T,
    /// The feature named when the reading has no value.
    pub(crate) feature: &'static str,
}

impl<T: Clone + PartialEq> Slot for Target<'_, T> {
    fn start(&mut self, now: Timestamp) -> Result<(), ApiError> {
        let feature = self.feature;
        match &mut *self.reading {
            Reading::Value { value, .. } => {
                *value = value
                    .clone()
                    .request(self.want.clone(), now)
                    .map_err(|_| ApiError::WritePending)?;
                Ok(())
            }
            Reading::Unsupported { .. } | Reading::Error(_) => {
                Err(ApiError::StateUnknown { feature })
            }
        }
    }

    fn is_pending(&self) -> bool {
        matches!(
            &*self.reading,
            Reading::Value {
                value: WriteState::Pending { .. },
                ..
            }
        )
    }

    fn is_confirmed(&self) -> bool {
        matches!(
            &*self.reading,
            Reading::Value { value: WriteState::Confirmed(reported), .. }
                if *reported == self.want
        )
    }

    fn time_out(&mut self) {
        update(self.reading, time_out);
    }
}

/// Why a reading of the model that the firmware does not send cannot be written.
const NOT_REPORTED: &str =
    "this firmware does not report this setting, so a change could not be confirmed";
/// The confirmed state of a reading a write can be built on: a value the device reported on this
/// link, with no write waiting.
pub(crate) fn usable<'a, T>(
    reading: &'a Reading<WriteState<T>>,
    feature: &'static str,
) -> Result<&'a WriteState<T>, ApiError> {
    match reading {
        Reading::Value { value, freshness } => match freshness {
            Freshness::Stale { .. } => Err(ApiError::StateUnknown { feature }),
            Freshness::Live { .. } | Freshness::Snapshot { .. } => match value {
                WriteState::Pending { .. } => Err(ApiError::WritePending),
                WriteState::Confirmed(_) | WriteState::NotConfirmed { .. } => Ok(value),
            },
        },
        Reading::Unsupported { .. } => Err(ApiError::NotSupported {
            reason: NOT_REPORTED,
        }),
        Reading::Error(_) => Err(ApiError::StateUnknown { feature }),
    }
}
