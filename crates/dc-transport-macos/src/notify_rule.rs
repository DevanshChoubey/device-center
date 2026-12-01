//! The pure rule that turns an IOBluetooth connect or disconnect callback into events.
//!
//! macOS reports no pairing changes: there is no "paired" or "unpaired" notification. A device
//! that is paired shows up the first time it connects (or disconnects) while we are registered,
//! so the first sighting of a paired address also sends [`RawEvent::Changed`], which makes the
//! manager list again (rule A1: a new device never waits for a restart).
//!
//! Contract for dropped events (review m2): a subscriber's queue is full only while at least a
//! queue's worth of earlier events are still pending, and the manager lists again on every event
//! on the same serial `dc-iobluetooth` thread that ran the dropping callback. The listing reads
//! live OS state, so a dropped connect, disconnect or identification is reflected by the relists
//! the pending events cause. A change to the manager that coalesces events must keep one relist
//! after the last event, or this stops holding.

use crate::error::MacError;
use crate::raw::RawEvent;
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

/// How often the run-loop thread reads the adapter's power state while a subscriber is attached.
/// IOBluetooth has no public power notification that fits the run-loop thread, so power is
/// polled, as the scan does on Linux (`dc_transport::ADAPTER_POLL`, 2 s). Bounded and only while
/// someone listens (rule D9). `pending` HW-M row: that this catches a power change within it.
pub const POWER_POLL: Duration = Duration::from_secs(2);

/// Whether the power poll is due at `now`: `next` is when it was scheduled, `None` when none is.
#[must_use]
pub fn power_poll_due(next: Option<Instant>, now: Instant) -> bool {
    next.is_some_and(|at| now >= at)
}

/// The adapter's readiness, as far as a front end's listing would tell it apart: a change of
/// class is a change the manager must list again for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Readiness {
    Ready,
    Off,
    Missing,
    Denied,
    Other,
}

fn readiness(check: &Result<(), MacError>) -> Readiness {
    match check {
        Ok(()) => Readiness::Ready,
        Err(MacError::AdapterOff) => Readiness::Off,
        Err(MacError::AdapterMissing) => Readiness::Missing,
        Err(MacError::PermissionDenied | MacError::AuthorizationUnknown(_)) => Readiness::Denied,
        Err(
            MacError::PowerState(_)
            | MacError::NotPaired
            | MacError::NotConnected
            | MacError::ServiceNotFound
            | MacError::ProfileBusy
            | MacError::Timeout
            | MacError::Unpair
            | MacError::Stopped
            | MacError::IoReturn(_),
        ) => Readiness::Other,
    }
}

/// Turns successive readiness checks into [`RawEvent::Adapter`] (contract clauses 1 to 3 of
/// `dc_transport::TransportEvent::Adapter`): one event at the first check, so a change before the
/// watch was armed is not lost, and one at every change of readiness after it, whether or not
/// any device is paired or connected.
#[derive(Debug, Default)]
pub struct PowerWatch {
    last: Option<Readiness>,
}

impl PowerWatch {
    /// Records the result of `check_ready`; `Some(Adapter)` when the readiness changed.
    pub fn observe(&mut self, check: &Result<(), MacError>) -> Option<RawEvent> {
        let now = readiness(check);
        let changed = self.last != Some(now);
        self.last = Some(now);
        changed.then_some(RawEvent::Adapter)
    }
}

/// Failed registration polls (2 s each) after which one warning is logged: about 60 s.
pub const REGISTRATION_WARN_AFTER: u32 = 30;

/// Counts consecutive power polls on which the adapter was ready but connect notifications were
/// still not registered, and says when to log the one warning of the streak (review r3).
///
/// A streak ends when registration succeeds or the adapter is no longer `Ready`; a later streak
/// warns again. Pure, so the count is tested without a run loop.
#[derive(Debug, Default)]
pub struct RegistrationStreak {
    failed_polls: u32,
}

impl RegistrationStreak {
    /// Records one power poll. `true` exactly once per streak, on the poll that makes it
    /// [`REGISTRATION_WARN_AFTER`] failures long.
    pub fn observe(&mut self, ready: &Result<(), MacError>, registered: bool) -> bool {
        if registered || ready.is_err() {
            self.failed_polls = 0;
            return false;
        }
        self.failed_polls = self.failed_polls.saturating_add(1);
        self.failed_polls == REGISTRATION_WARN_AFTER
    }
}

/// The events for one connect (`connected: true`) or disconnect callback of the device at `addr`.
///
/// Unpaired devices give nothing. The first time a paired address is seen the result is
/// `[Changed(addr), Connected(addr) or Disconnected(addr)]`; later, only the connect or
/// disconnect event. `seen` is the set of paired addresses already announced.
///
/// Behaviour defined here, matching `watch_events_follow_paired_devices_only` on Windows.
pub fn notify_event(
    seen: &mut BTreeSet<[u8; 6]>,
    addr: [u8; 6],
    paired: bool,
    connected: bool,
) -> Vec<RawEvent> {
    if !paired {
        return Vec::new();
    }
    let change = if connected {
        RawEvent::Connected(addr)
    } else {
        RawEvent::Disconnected(addr)
    };
    if seen.insert(addr) {
        vec![RawEvent::Changed(addr), change]
    } else {
        vec![change]
    }
}

/// Whether a failed readiness check still allows registering for notifications (review I2).
///
/// Only a permanent cause refuses (permission denied or unknown): a closed stream is then the
/// truth. A switched-off radio, a transient power state and a missing adapter must still
/// register: an app started at login can run before the controller is ready (M4b n4), and the
/// power poll then reports the adapter appearing (contract clause 3), so the stream is not closed
/// for the whole session and the stale "Bluetooth is off" listing error does not stay (rule A1).
/// Whether IOBluetooth accepts the registration with the radio off is hardware gate HW-M.
#[must_use]
pub fn subscription_allowed(error: &MacError) -> bool {
    match error {
        MacError::AdapterOff | MacError::PowerState(_) | MacError::AdapterMissing => true,
        MacError::PermissionDenied
        | MacError::AuthorizationUnknown(_)
        | MacError::NotPaired
        | MacError::NotConnected
        | MacError::ServiceNotFound
        | MacError::ProfileBusy
        | MacError::Timeout
        | MacError::Unpair
        | MacError::Stopped
        | MacError::IoReturn(_) => false,
    }
}

/// Whether the power poll must try to register for connect notifications now (review m13).
///
/// While nothing is registered and the adapter is usable (on, or off but present), a failed
/// earlier attempt is tried again on every poll. macOS gives no notification when it becomes
/// possible, so without this the stream would stay open and silent for devices.
#[must_use]
pub fn registration_due(ready: &Result<(), MacError>, registered: bool) -> bool {
    !registered && matches!(ready, Ok(()) | Err(MacError::AdapterOff))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_registration_is_retried_while_the_adapter_is_usable() {
        // Review m13: the retry does not wait for a readiness change.
        assert!(registration_due(&Ok(()), false));
        assert!(registration_due(&Err(MacError::AdapterOff), false));
        assert!(!registration_due(&Ok(()), true));
        assert!(!registration_due(&Err(MacError::AdapterMissing), false));
        assert!(!registration_due(&Err(MacError::PermissionDenied), false));
    }

    #[test]
    fn a_long_failed_registration_streak_warns_once() {
        // Review r3: one warning after about 60 s (30 polls of 2 s) with the adapter ready.
        let mut streak = RegistrationStreak::default();
        for _ in 1..REGISTRATION_WARN_AFTER {
            assert!(!streak.observe(&Ok(()), false));
        }
        assert!(streak.observe(&Ok(()), false));
        for _ in 0..100 {
            assert!(
                !streak.observe(&Ok(()), false),
                "not again in the same streak"
            );
        }
    }

    #[test]
    fn a_streak_ends_on_success_or_when_the_adapter_is_not_ready() {
        let mut streak = RegistrationStreak::default();
        for _ in 1..REGISTRATION_WARN_AFTER {
            assert!(!streak.observe(&Ok(()), false));
        }
        // Registered: the streak is over, so the next failures count from zero.
        assert!(!streak.observe(&Ok(()), true));
        for _ in 1..REGISTRATION_WARN_AFTER {
            assert!(!streak.observe(&Ok(()), false));
        }
        // The adapter went off: not a failure of a ready adapter, and it resets the count.
        assert!(!streak.observe(&Err(MacError::AdapterOff), false));
        for _ in 1..REGISTRATION_WARN_AFTER {
            assert!(!streak.observe(&Ok(()), false));
        }
        assert!(streak.observe(&Ok(()), false));
        // A new streak warns again.
        assert!(!streak.observe(&Ok(()), true));
        for _ in 1..REGISTRATION_WARN_AFTER {
            assert!(!streak.observe(&Ok(()), false));
        }
        assert!(streak.observe(&Ok(()), false));
    }

    #[test]
    fn a_switched_off_radio_still_subscribes() {
        // Review I2 (behaviour defined here): only permanent causes refuse.
        assert!(subscription_allowed(&MacError::AdapterOff));
        assert!(subscription_allowed(&MacError::PowerState(0xFF)));
        assert!(!subscription_allowed(&MacError::PermissionDenied));
        // M4b n4 (mandated change of the earlier `!`): an app started at login can run before the
        // controller is ready, and must not be refused for the whole session.
        assert!(subscription_allowed(&MacError::AdapterMissing));
        assert!(!subscription_allowed(&MacError::AuthorizationUnknown(9)));
    }

    #[test]
    fn notifications_follow_paired_devices_and_announce_new_ones() {
        // Behaviour defined here, matching watch_events_follow_paired_devices_only on Windows.
        const A: [u8; 6] = [2, 0, 0, 0, 0, 1];
        let mut seen = BTreeSet::new();
        assert_eq!(notify_event(&mut seen, A, false, true), vec![]);
        assert_eq!(
            notify_event(&mut seen, A, true, true),
            vec![RawEvent::Changed(A), RawEvent::Connected(A)]
        );
        assert_eq!(
            notify_event(&mut seen, A, true, false),
            vec![RawEvent::Disconnected(A)]
        );
        assert_eq!(
            notify_event(&mut seen, A, true, true),
            vec![RawEvent::Connected(A)]
        );
    }

    #[test]
    fn each_address_is_announced_once() {
        const A: [u8; 6] = [2, 0, 0, 0, 0, 1];
        const B: [u8; 6] = [2, 0, 0, 0, 0, 2];
        let mut seen = BTreeSet::new();
        notify_event(&mut seen, A, true, true);
        assert_eq!(
            notify_event(&mut seen, B, true, false),
            vec![RawEvent::Changed(B), RawEvent::Disconnected(B)]
        );
    }

    #[test]
    fn power_is_reported_at_the_first_check_and_at_every_change() {
        // Contract clauses 1 and 2: the first check arms the watch (one event), a steady state is
        // silent, and each change of readiness is one event, with no device in sight.
        let mut watch = PowerWatch::default();
        let off = Err(MacError::AdapterOff);
        let on = Ok(());
        assert_eq!(watch.observe(&off), Some(RawEvent::Adapter));
        assert_eq!(watch.observe(&off), None);
        assert_eq!(watch.observe(&on), Some(RawEvent::Adapter));
        assert_eq!(watch.observe(&on), None);
        assert_eq!(watch.observe(&off), Some(RawEvent::Adapter));
    }

    #[test]
    fn an_adapter_that_appears_after_login_is_reported() {
        // Contract clause 3 (M4b n4): `AdapterMissing` at start, then the controller initialises.
        let mut watch = PowerWatch::default();
        assert_eq!(
            watch.observe(&Err(MacError::AdapterMissing)),
            Some(RawEvent::Adapter)
        );
        assert_eq!(watch.observe(&Err(MacError::AdapterMissing)), None);
        assert_eq!(
            watch.observe(&Err(MacError::AdapterOff)),
            Some(RawEvent::Adapter)
        );
        assert_eq!(watch.observe(&Ok(())), Some(RawEvent::Adapter));
    }

    #[test]
    fn a_permission_change_is_reported_too() {
        let mut watch = PowerWatch::default();
        watch.observe(&Err(MacError::PermissionDenied));
        assert_eq!(watch.observe(&Ok(())), Some(RawEvent::Adapter));
    }

    #[test]
    fn the_power_poll_is_due_only_once_scheduled_and_reached() {
        let now = Instant::now();
        assert!(!power_poll_due(None, now));
        let later = now.checked_add(POWER_POLL).unwrap();
        assert!(!power_poll_due(Some(later), now));
        assert!(power_poll_due(Some(later), later));
    }
}
