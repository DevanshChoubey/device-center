//! The pure rule that turns an IOBluetooth connect or disconnect callback into events.
//!
//! macOS reports no pairing changes: there is no "paired" or "unpaired" notification. A device
//! that is paired shows up the first time it connects (or disconnects) while we are registered,
//! so the first sighting of a paired address also sends [`RawEvent::Changed`], which makes the
//! manager list again (rule A1: a new device never waits for a restart).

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

#[cfg(test)]
mod tests {
    use super::*;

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
