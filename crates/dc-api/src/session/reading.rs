// Shared by the Sony v1 and Galaxy sessions; derived from sonySocketV1.js (Sony) and galaxyBudsSocket.js (Galaxy: the extended status and update pushes that confirm a setting), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Reading bookkeeping every session shares: replace a reading in place, confirm a write from a
//! device report, time a pending write out. One copy, so the confirm/time-out rules cannot drift.

use dc_core::{Freshness, ReadError, Reading, Timestamp, WriteState};
use tokio::sync::watch;

use crate::DeviceSnapshot;

/// The session's last first read was answered or given up: nothing more is awaited
/// ([`DeviceSnapshot::awaiting_first_read`]). Publishes only a change.
pub(crate) fn first_read_over(state: &watch::Sender<DeviceSnapshot>) {
    state.send_if_modified(|s| std::mem::replace(&mut s.awaiting_first_read, false));
}

/// The device is asked again after it had no reply: the reading is awaited once more.
pub(crate) fn asked_again<T>(reading: &mut Reading<T>) {
    if matches!(reading, Reading::Error(ReadError::NoReply)) {
        *reading = Reading::Error(ReadError::NotReadYet);
    }
}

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

/// The device reported `value`: it confirms the write on this reading or, with another value, ends
/// it as not confirmed (`WriteState::observe`). For a report that may not end a pending write, see
/// [`waiting_since`].
pub(crate) fn observe<T: PartialEq>(
    reading: &mut Reading<WriteState<T>>,
    value: T,
    freshness: Freshness,
) {
    observe_as(reading, value, freshness, |requested, reported| {
        requested == reported
    });
}

/// [`observe`], where `met(requested, reported)` says whether the report is what was asked for.
pub(crate) fn observe_as<T: PartialEq>(
    reading: &mut Reading<WriteState<T>>,
    value: T,
    freshness: Freshness,
    met: impl Fn(&T, &T) -> bool,
) {
    update(reading, |old| {
        let value = match old {
            // The first report after a link was lost is no answer to a change of the old link.
            Reading::Value {
                value: WriteState::Confirmed(_) | WriteState::NotConfirmed { .. },
                freshness: Freshness::Stale { .. },
            }
            | Reading::Unsupported { .. }
            | Reading::Error(_) => WriteState::Confirmed(value),
            Reading::Value { value: state, .. } => state.observe_as(value, met),
        };
        Reading::Value { value, freshness }
    });
}

/// The write of `requested` on this reading ended without its value (`WriteState::fail`).
pub(crate) fn fail<T: PartialEq>(reading: &mut Reading<WriteState<T>>, requested: T) {
    update(reading, |old| match old {
        Reading::Value { value, freshness } => Reading::Value {
            value: value.fail(requested),
            freshness,
        },
        Reading::Unsupported { .. } | Reading::Error(_) => old,
    });
}

/// When the pending write on this reading was sent. A session that applies a report which is not
/// the answer takes this first and gives it to [`reopen`] afterwards.
pub(crate) fn waiting_since<T>(reading: &Reading<WriteState<T>>) -> Option<Timestamp> {
    match reading {
        Reading::Value {
            value: WriteState::Pending { since, .. },
            ..
        } => Some(*since),
        Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_) => None,
    }
}

/// The report just applied was not the answer to the write sent at `since`: it waits again
/// (`WriteState::reopen`).
pub(crate) fn reopen<T>(reading: &mut Reading<WriteState<T>>, since: Timestamp) {
    update(reading, |old| match old {
        Reading::Value { value, freshness } => Reading::Value {
            value: value.reopen(since),
            freshness,
        },
        Reading::Unsupported { .. } | Reading::Error(_) => old,
    });
}
