// Shared by the Sony v1 and Galaxy sessions; derived from sonySocketV1.js (Sony) and galaxyBudsSocket.js (Galaxy: the extended status and update pushes that confirm a setting), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Reading bookkeeping every session shares: replace a reading in place, confirm a write from a
//! device report, time a pending write out. One copy, so the confirm/time-out rules cannot drift.

use dc_core::{Freshness, ReadError, Reading, WriteState};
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
