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
/// Only a permanent cause refuses (permission denied or unknown, no adapter): a closed stream is
/// then the truth. A switched-off radio (or a transient power state) must still register, so a
/// device that connects after Bluetooth is turned on is announced and the manager lists again,
/// instead of showing the stale "Bluetooth is off" listing error until restart (rule A1).
/// Whether IOBluetooth accepts the registration with the radio off is hardware gate HW-M.
#[must_use]
pub fn subscription_allowed(error: &MacError) -> bool {
    match error {
        MacError::AdapterOff | MacError::PowerState(_) => true,
        MacError::PermissionDenied
        | MacError::AdapterMissing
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_switched_off_radio_still_subscribes() {
        // Review I2 (behaviour defined here): only permanent causes refuse.
        assert!(subscription_allowed(&MacError::AdapterOff));
        assert!(subscription_allowed(&MacError::PowerState(0xFF)));
        assert!(!subscription_allowed(&MacError::PermissionDenied));
        assert!(!subscription_allowed(&MacError::AdapterMissing));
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
}
