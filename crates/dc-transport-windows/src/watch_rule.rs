//! The pure rules of the connection watcher: which `DeviceWatcher` and `ConnectionStatusChanged`
//! notifications become a [`RawEvent`], and which devices the watcher follows.

use std::collections::{BTreeMap, BTreeSet};

use crate::raw::RawEvent;

/// What one notification about a device means.
///
/// Same rules as `bluez.rs` `device_event`: only paired devices produce events, and a change of
/// the paired state is `Changed`. `was_paired` is the last known paired state (`None`: not seen
/// before), `now_paired` the state the notification reports, `connected_change` a new connection
/// state if the notification is a connection change.
#[must_use]
pub fn watch_event(
    addr: [u8; 6],
    was_paired: Option<bool>,
    now_paired: bool,
    connected_change: Option<bool>,
) -> Option<RawEvent> {
    let pairing_changed = match was_paired {
        None => now_paired,
        Some(was) => was != now_paired,
    };
    if pairing_changed {
        return Some(RawEvent::Changed(addr));
    }
    if !now_paired {
        return None;
    }
    Some(match connected_change {
        Some(true) => RawEvent::Connected(addr),
        Some(false) => RawEvent::Disconnected(addr),
        None => RawEvent::Changed(addr),
    })
}

/// The paired devices a `DeviceWatcher` (filtered to paired devices) has reported, by device
/// interface ID. It decides which watcher notification produces an event.
// No `Debug`: the IDs and addresses it holds must never reach a log line.
#[derive(Default)]
pub struct Followed {
    enumerated: bool,
    by_id: BTreeMap<String, [u8; 6]>,
}

impl Followed {
    /// An empty set; the watcher is still in its initial enumeration.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The watcher finished its initial enumeration: later additions are real changes. Returns
    /// one `Changed` when anything is followed, so the manager lists once after every handler is
    /// registered (a change made before its handler existed would otherwise be lost).
    pub fn enumeration_completed(&mut self) -> Option<RawEvent> {
        self.enumerated = true;
        self.addrs().first().map(|a| RawEvent::Changed(*a))
    }

    /// Repairs the set against a fresh list of the paired IDs (after a notification was lost).
    /// Returns the IDs to follow and the followed devices that are gone (already forgotten here).
    pub fn resync(&mut self, now: &BTreeSet<String>) -> (Vec<String>, Vec<(String, [u8; 6])>) {
        let to_follow = now
            .iter()
            .filter(|id| !self.by_id.contains_key(*id))
            .cloned()
            .collect();
        let gone: Vec<String> = self
            .by_id
            .keys()
            .filter(|id| !now.contains(*id))
            .cloned()
            .collect();
        let dropped = gone
            .into_iter()
            .filter_map(|id| self.by_id.remove(&id).map(|addr| (id, addr)))
            .collect();
        (to_follow, dropped)
    }

    /// A paired device appeared. The initial enumeration only fills the set (the manager lists
    /// devices itself at start, so no event for those). A device seen again counts as updated.
    pub fn added(&mut self, id: &str, addr: [u8; 6]) -> Option<RawEvent> {
        let was_paired = self.by_id.insert(id.to_owned(), addr).map(|_| true);
        if !self.enumerated {
            return None;
        }
        watch_event(addr, was_paired, true, None)
    }

    /// A property of a followed device changed. An unknown ID is ignored.
    #[must_use]
    pub fn updated(&self, id: &str) -> Option<RawEvent> {
        let addr = *self.by_id.get(id)?;
        watch_event(addr, Some(true), true, None)
    }

    /// A device left the paired set (unpaired or removed). An unknown ID gives `None`.
    pub fn removed(&mut self, id: &str) -> Option<RawEvent> {
        let addr = self.by_id.remove(id)?;
        watch_event(addr, Some(true), false, None)
    }

    /// The followed addresses, in address order.
    #[must_use]
    pub fn addrs(&self) -> Vec<[u8; 6]> {
        let mut all: Vec<[u8; 6]> = self.by_id.values().copied().collect();
        all.sort_unstable();
        all.dedup();
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: [u8; 6] = [2, 0, 0, 0, 0, 1];
    const B: [u8; 6] = [2, 0, 0, 0, 0, 2];

    #[test]
    fn watch_events_follow_paired_devices_only() {
        // Behaviour defined here, mirroring bluez `device_events_follow_paired_devices_only`.
        assert_eq!(
            watch_event(A, Some(true), true, Some(true)),
            Some(RawEvent::Connected(A))
        );
        assert_eq!(
            watch_event(A, Some(true), true, Some(false)),
            Some(RawEvent::Disconnected(A))
        );
        assert_eq!(watch_event(A, Some(false), false, Some(true)), None);
        assert_eq!(
            watch_event(A, Some(false), true, None),
            Some(RawEvent::Changed(A))
        );
        // unpaired
        assert_eq!(
            watch_event(A, Some(true), false, None),
            Some(RawEvent::Changed(A))
        );
        // newly added and paired
        assert_eq!(watch_event(A, None, true, None), Some(RawEvent::Changed(A)));
        assert_eq!(watch_event(A, None, false, None), None);
        // another property of a paired device
        assert_eq!(
            watch_event(A, Some(true), true, None),
            Some(RawEvent::Changed(A))
        );
        assert_eq!(watch_event(A, Some(false), false, None), None);
    }

    #[test]
    fn the_initial_enumeration_is_silent() {
        // Behaviour defined here: the manager lists devices at start, so the watcher's initial
        // enumeration must not make one relist per paired device.
        let mut f = Followed::new();
        assert_eq!(f.added("id-a", A), None);
        assert_eq!(f.added("id-b", B), None);
        // I2: once every device is followed, one relist covers changes made before each handler
        // was registered.
        assert_eq!(f.enumeration_completed(), Some(RawEvent::Changed(A)));
        assert_eq!(f.addrs(), vec![A, B]);
        // After it, a new device is a change; a device seen again is an update.
        assert_eq!(
            f.added("id-c", [2, 0, 0, 0, 0, 3]),
            Some(RawEvent::Changed([2, 0, 0, 0, 0, 3]))
        );
        assert_eq!(f.added("id-a", A), Some(RawEvent::Changed(A)));
    }

    #[test]
    fn enumeration_completed_with_nothing_followed_is_silent() {
        let mut f = Followed::new();
        assert_eq!(f.enumeration_completed(), None);
    }

    #[test]
    fn resync_follows_missing_devices_and_drops_gone_ones() {
        // I1: a lost `Added` or `Removed` is repaired from a fresh listing of the paired IDs.
        let mut f = Followed::new();
        f.added("id-a", A);
        f.added("id-b", B);
        f.enumeration_completed();
        let now: BTreeSet<String> = ["id-b", "id-c"].map(str::to_owned).into();
        let (to_follow, dropped) = f.resync(&now);
        assert_eq!(to_follow, vec!["id-c".to_owned()]);
        assert_eq!(dropped, vec![("id-a".to_owned(), A)]);
        assert_eq!(f.addrs(), vec![B]);
        // Nothing to repair: nothing returned.
        let (to_follow, dropped) = f.resync(&["id-b".to_owned()].into());
        assert!(to_follow.is_empty() && dropped.is_empty());
    }

    #[test]
    fn updates_and_removals_follow_known_ids_only() {
        let mut f = Followed::new();
        f.added("id-a", A);
        f.enumeration_completed();
        assert_eq!(f.updated("id-a"), Some(RawEvent::Changed(A)));
        assert_eq!(f.updated("nope"), None);
        assert_eq!(f.removed("nope"), None);
        // A removal is an unpair: reported once, then forgotten.
        assert_eq!(f.removed("id-a"), Some(RawEvent::Changed(A)));
        assert_eq!(f.removed("id-a"), None);
        assert_eq!(f.updated("id-a"), None);
        assert_eq!(f.addrs(), Vec::<[u8; 6]>::new());
    }
}
