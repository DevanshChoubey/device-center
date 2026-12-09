//! Recovering a control channel that macOS refuses over a live link.
//!
//! When the buds bring the link up themselves (out of the case, say), macOS's Bluetooth daemon
//! can lose track of the RFCOMM multiplexer they opened. Every channel open is then refused
//! (`OI_RFCOMM_Connect failed (status=911)` in bluetoothd's log) and the delegate is never called,
//! so each open ends in `Timeout`, while audio plays and macOS shows the device connected. It
//! lasts until the link drops. Dropping the link once and having the Mac dial the device rebuilds
//! the multiplexer.
//!
//! observed: Galaxy Buds Pro on the owner's Mac (macOS 26, device-center 0.1.10, 2026-12-07:
//! status 911 on every open; 2026-12-09: disconnecting and reconnecting the buds from the Mac's
//! Bluetooth menu let the open succeed). The recovery follows galaxy-buds-mac
//! (`vedatkilic/galaxy-buds-mac`, MIT, `Sources/Bluetooth/BluetoothManager.swift`, commit
//! "Recover a stuck control channel and connect in one click", 2026-11-10, read 2026-12-09),
//! which saw the same on Buds4 Pro: reset after every attempt failed over a live link, at most
//! once per 300 s.
//!
//! Dropping the link stops the audio for a few seconds, so it happens only after
//! [`TIMEOUTS_BEFORE_RESET`] timed-out open over a live link, and at most once per
//! [`RESET_INTERVAL`] per device. One is enough: on the owner's Mac (macOS 26, Galaxy Buds Pro,
//! 2026-12-09) the hold came from macOS's Braille service on RFCOMM channel 1, the reset cleared
//! it, and the next open finished in about 50 ms, so waiting out a second 10 s open only delayed
//! the session (observed, `dcx --log debug watch`: about 25 s to the session with two timeouts).

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// Timed-out opens in a row, over a live link, before the link is reset.
pub const TIMEOUTS_BEFORE_RESET: u8 = 1;
/// The shortest time between two resets of one device's link.
pub const RESET_INTERVAL: Duration = Duration::from_secs(300);
/// How long the link stays down before the Mac dials the device again.
pub const RESET_PAUSE: Duration = Duration::from_secs(3);

/// How an open ended, as far as the recovery cares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenOutcome {
    /// The channel opened.
    Opened,
    /// The open timed out while the device was connected.
    TimedOutOverLiveLink,
    /// Any other failure: says nothing about a stuck multiplexer.
    OtherFailure,
}

#[derive(Debug, Default, Clone, Copy)]
struct Track {
    timeouts: u8,
    last_reset: Option<Instant>,
}

/// Per-device count of timed-out opens and time of the last reset.
#[derive(Debug, Default)]
pub struct StuckLinks {
    devices: BTreeMap<[u8; 6], Track>,
}

impl StuckLinks {
    /// Records how an open of `addr` ended at `now`; `true` when the link must be reset now.
    pub fn after_open(&mut self, addr: [u8; 6], outcome: OpenOutcome, now: Instant) -> bool {
        let track = self.devices.entry(addr).or_default();
        match outcome {
            OpenOutcome::Opened | OpenOutcome::OtherFailure => {
                track.timeouts = 0;
                false
            }
            OpenOutcome::TimedOutOverLiveLink => {
                track.timeouts = track.timeouts.saturating_add(1);
                let rested = track
                    .last_reset
                    .is_none_or(|at| now.saturating_duration_since(at) >= RESET_INTERVAL);
                if track.timeouts >= TIMEOUTS_BEFORE_RESET && rested {
                    track.timeouts = 0;
                    track.last_reset = Some(now);
                    true
                } else {
                    false
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: [u8; 6] = [1, 2, 3, 4, 5, 6];
    const B: [u8; 6] = [6, 5, 4, 3, 2, 1];
    const STUCK: OpenOutcome = OpenOutcome::TimedOutOverLiveLink;

    #[test]
    fn one_timeout_over_a_live_link_resets_the_link() {
        // observed: once the hold was cleared, the open finished in about 50 ms (owner's Mac,
        // Galaxy Buds Pro, 2026-12-09), so a second 10 s timeout only delays the recovery.
        let mut links = StuckLinks::default();
        assert!(links.after_open(A, STUCK, Instant::now()));
    }

    #[test]
    fn a_success_or_another_error_never_resets() {
        let mut links = StuckLinks::default();
        let t = Instant::now();
        assert!(!links.after_open(A, OpenOutcome::Opened, t));
        assert!(!links.after_open(A, OpenOutcome::OtherFailure, t));
    }

    #[test]
    fn a_link_is_reset_at_most_once_per_interval() {
        // The audio stops during a reset: buds that truly refuse the channel must not lose it
        // every few seconds.
        let mut links = StuckLinks::default();
        let t = Instant::now();
        assert!(links.after_open(A, STUCK, t));
        let soon = t + (RESET_INTERVAL.saturating_sub(Duration::from_secs(1)));
        assert!(!links.after_open(A, STUCK, soon));
        assert!(!links.after_open(A, STUCK, soon));
        // Still timing out once the interval has passed: the next timeout resets.
        let later = t + RESET_INTERVAL;
        assert!(links.after_open(A, STUCK, later));
        assert!(!links.after_open(A, STUCK, later));
    }

    #[test]
    fn devices_are_counted_apart() {
        let mut links = StuckLinks::default();
        let t = Instant::now();
        assert!(links.after_open(A, STUCK, t));
        assert!(links.after_open(B, STUCK, t));
        assert!(!links.after_open(A, STUCK, t));
    }
}
