//! The pure rules of the connection watcher: which `DeviceWatcher` and `ConnectionStatusChanged`
//! notifications become a [`RawEvent`], and which devices the watcher follows.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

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

/// The wait after a paired device first failed to open, before the next `Updated` may retry it.
/// Our choice; `pending` until hardware step W-9b.
pub const RETRY_BASE: Duration = Duration::from_secs(2);
/// The longest wait between retries: the wait doubles after each failure up to this.
pub const RETRY_MAX: Duration = Duration::from_secs(60);

/// The wait after the `failures`-th failed open in a row (1 is the first).
#[must_use]
pub fn retry_backoff(failures: u32) -> Duration {
    let doublings = failures.saturating_sub(1).min(16);
    RETRY_BASE.saturating_mul(1u32 << doublings).min(RETRY_MAX)
}

/// A paired device that did not open: how many times in a row, and the earliest next retry.
#[derive(Clone, Copy)]
struct OpenFailure {
    failures: u32,
    retry_at: Duration,
}

/// The paired devices a `DeviceWatcher` (filtered to paired devices) has reported, by device
/// interface ID. It decides which watcher notification produces an event.
// No `Debug`: the IDs and addresses it holds must never reach a log line.
#[derive(Default)]
pub struct Followed {
    enumerated: bool,
    by_id: BTreeMap<String, [u8; 6]>,
    /// Paired IDs whose `FromIdAsync` failed or timed out, so no connection handler is registered.
    unopened: BTreeMap<String, OpenFailure>,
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
        self.unopened.retain(|id, _| now.contains(id));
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
        self.unopened.remove(id);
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
        self.unopened.remove(id);
        let addr = self.by_id.remove(id)?;
        watch_event(addr, Some(true), false, None)
    }

    /// A paired device did not open (failed or timed out) at `now`, a monotonic offset. Its
    /// connection changes are not seen until a retry opens it: the next `Updated` after the
    /// backoff may retry ([`Self::should_retry_open`]). An ID already followed is ignored.
    pub fn open_failed(&mut self, id: &str, now: Duration) {
        if self.by_id.contains_key(id) {
            return;
        }
        let failures = self
            .unopened
            .get(id)
            .map_or(1, |f| f.failures.saturating_add(1));
        self.unopened.insert(
            id.to_owned(),
            OpenFailure {
                failures,
                retry_at: now.saturating_add(retry_backoff(failures)),
            },
        );
    }

    /// Whether an `Updated` for `id` at `now` should retry opening it: the device failed to open
    /// before, is not followed, and its backoff has passed. Never for an unknown ID.
    #[must_use]
    pub fn should_retry_open(&self, id: &str, now: Duration) -> bool {
        !self.by_id.contains_key(id) && self.unopened.get(id).is_some_and(|f| now >= f.retry_at)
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

    #[test]
    fn the_retry_backoff_doubles_and_is_bounded() {
        let secs = |n| Duration::from_secs(n);
        assert_eq!(retry_backoff(1), secs(2));
        assert_eq!(retry_backoff(2), secs(4));
        assert_eq!(retry_backoff(5), secs(32));
        assert_eq!(retry_backoff(6), RETRY_MAX);
        assert_eq!(retry_backoff(u32::MAX), RETRY_MAX);
        assert_eq!(retry_backoff(0), secs(2));
    }

    #[test]
    fn an_unopened_device_is_retried_on_an_update_after_its_backoff() {
        // W4b n4: a device whose open failed at start has no handler; its next `Updated` retries.
        let secs = Duration::from_secs;
        let mut f = Followed::new();
        f.open_failed("id-a", secs(10));
        // Too soon: nothing, and an unknown ID is never retried.
        assert!(!f.should_retry_open("id-a", secs(11)));
        assert!(!f.should_retry_open("nope", secs(1000)));
        assert!(f.should_retry_open("id-a", secs(12)));
        // A second failure doubles the wait.
        f.open_failed("id-a", secs(12));
        assert!(!f.should_retry_open("id-a", secs(15)));
        assert!(f.should_retry_open("id-a", secs(16)));
        // An open that works clears it, and a followed device is not retried.
        f.added("id-a", A);
        assert!(!f.should_retry_open("id-a", secs(1000)));
    }

    #[test]
    fn a_removed_or_gone_unopened_device_is_forgotten() {
        let secs = Duration::from_secs;
        let mut f = Followed::new();
        f.open_failed("id-a", secs(0));
        f.open_failed("id-b", secs(0));
        f.removed("id-a");
        assert!(!f.should_retry_open("id-a", secs(100)));
        // A resync listing without it forgets it; one with it keeps it (and asks to follow it).
        let (to_follow, _) = f.resync(&["id-b".to_owned()].into());
        assert_eq!(to_follow, vec!["id-b".to_owned()]);
        assert!(f.should_retry_open("id-b", secs(100)));
        f.resync(&BTreeSet::new());
        assert!(!f.should_retry_open("id-b", secs(100)));
    }

    #[test]
    fn a_followed_device_never_counts_as_unopened() {
        let mut f = Followed::new();
        f.added("id-a", A);
        f.open_failed("id-a", Duration::ZERO);
        assert!(!f.should_retry_open("id-a", Duration::from_secs(1000)));
    }
}
