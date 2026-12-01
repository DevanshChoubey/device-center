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
    /// An `Updated` arrived inside the backoff window: retry once at `retry_at`.
    wanted: bool,
    /// Its address, when the open got far enough to read it (its handler failed to register).
    addr: Option<[u8; 6]>,
}

/// A repeated job with a bounded backoff: the failures in a row and the next time it may run.
#[derive(Clone, Copy, Default)]
struct Timer {
    failures: u32,
    at: Option<Duration>,
}

impl Timer {
    fn fail(&mut self, now: Duration) {
        self.failures = self.failures.saturating_add(1);
        self.at = Some(now.saturating_add(retry_backoff(self.failures)));
    }

    fn reset(&mut self) {
        *self = Self::default();
    }

    /// Whether the job is due at `now`; a due job is taken (it runs, and calls `fail` or `reset`).
    fn take_if_due(&mut self, now: Duration) -> bool {
        if self.at.is_some_and(|at| now >= at) {
            self.at = None;
            true
        } else {
            false
        }
    }
}

/// What is due at a monotonic offset, from [`Followed::take_due`].
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Due {
    /// Unopened IDs to try to open again, in ID order.
    pub open: Vec<String>,
    /// The resync whose listing failed or timed out is to run again.
    pub resync: bool,
    /// The radio that could not be followed is to be looked up again.
    pub radio: bool,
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
    /// The retry of a resync whose listing failed, so the repair it owed is not lost.
    resync_retry: Timer,
    /// The retry of the radio lookup (no adapter yet, an app started at login).
    radio_retry: Timer,
}

/// Why a resync ran: it decides whether the manager must list again afterwards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResyncCause {
    /// The radio changed. The radio change itself was reported first, so one more relist is due
    /// only when the repair changed the set.
    Radio,
    /// The command queue overflowed, or a failed resync is being retried. A dropped `Updated` for
    /// a device that is already followed leaves the set unchanged, yet its name or identity may
    /// have moved on, so one relist is always due.
    Overflow,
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

    /// Whether the manager must list again after a resync that ran for `cause` and did (or did
    /// not) change the followed set.
    #[must_use]
    pub fn relist_after(cause: ResyncCause, changed: bool) -> bool {
        match cause {
            ResyncCause::Radio => changed,
            ResyncCause::Overflow => true,
        }
    }

    /// Repairs the set against a fresh list of the paired IDs (after a notification was lost).
    /// Returns the IDs to follow and the followed devices that are gone (already forgotten here).
    pub fn resync(&mut self, now: &BTreeSet<String>) -> (Vec<String>, Vec<(String, [u8; 6])>) {
        let mut unlisted = Vec::new();
        self.unopened.retain(|id, failure| {
            let listed = now.contains(id);
            if !listed && let Some(addr) = failure.addr {
                unlisted.push((id.clone(), addr));
            }
            listed
        });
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
        let mut dropped: Vec<(String, [u8; 6])> = gone
            .into_iter()
            .filter_map(|id| self.by_id.remove(&id).map(|addr| (id, addr)))
            .collect();
        dropped.extend(unlisted);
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
        let unopened = self.unopened.remove(id).and_then(|f| f.addr);
        let addr = self.by_id.remove(id).or(unopened)?;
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
                wanted: false,
                addr: None,
            },
        );
    }

    /// Whether an `Updated` for `id` at `now` should retry opening it: the device failed to open
    /// before, is not followed, and its backoff has passed. Never for an unknown ID.
    #[must_use]
    pub fn should_retry_open(&self, id: &str, now: Duration) -> bool {
        !self.by_id.contains_key(id) && self.unopened.get(id).is_some_and(|f| now >= f.retry_at)
    }

    /// An `Updated` arrived for `id` while it is unopened and inside its backoff window: remember
    /// to retry it once, at its `retry_at` ([`Self::next_deadline`], [`Self::take_due`]). Any
    /// number of calls in one window schedule one retry. Returns whether `id` is unopened.
    pub fn defer_retry(&mut self, id: &str) -> bool {
        if self.by_id.contains_key(id) {
            return false;
        }
        match self.unopened.get_mut(id) {
            Some(failure) => {
                failure.wanted = true;
                true
            }
            None => false,
        }
    }

    /// A paired device opened but its connection handler could not be registered. It is reported
    /// like [`Self::added`] (a new device makes the manager list), but is not counted as followed:
    /// it is recorded as unopened, with its address, so the retry rules apply and an unpair is
    /// still reported.
    pub fn added_without_handler(
        &mut self,
        id: &str,
        addr: [u8; 6],
        now: Duration,
    ) -> Option<RawEvent> {
        let event = self.added(id, addr);
        self.by_id.remove(id);
        self.open_failed(id, now);
        if let Some(failure) = self.unopened.get_mut(id) {
            failure.addr = Some(addr);
        }
        event
    }

    /// The resync's listing of the paired IDs failed or timed out at `now`: run it again after a
    /// bounded backoff, so the repair an overflow or radio change asked for is not lost.
    pub fn resync_failed(&mut self, now: Duration) {
        self.resync_retry.fail(now);
    }

    /// A resync listing worked: forget earlier failures.
    pub fn resync_done(&mut self) {
        self.resync_retry.reset();
    }

    /// The radio could not be followed at `now` (no adapter yet): look it up again after a
    /// bounded backoff.
    pub fn radio_missing(&mut self, now: Duration) {
        self.radio_retry.fail(now);
    }

    /// The radio is followed: stop looking.
    pub fn radio_found(&mut self) {
        self.radio_retry.reset();
    }

    /// The earliest time something is due ([`Self::take_due`]), if anything is: one `sleep_until`
    /// serves every retry. An unopened device counts only once an `Updated` asked for its retry.
    #[must_use]
    pub fn next_deadline(&self) -> Option<Duration> {
        let opens = self
            .unopened
            .iter()
            .filter(|(id, f)| f.wanted && !self.by_id.contains_key(*id))
            .map(|(_, f)| f.retry_at);
        opens
            .chain(self.resync_retry.at)
            .chain(self.radio_retry.at)
            .min()
    }

    /// Takes what is due at `now`: each retry is returned once. The caller runs it and reports the
    /// result with `open_failed`, `resync_failed` or `radio_missing` (or the success calls).
    pub fn take_due(&mut self, now: Duration) -> Due {
        let mut open = Vec::new();
        for (id, failure) in &mut self.unopened {
            if failure.wanted && now >= failure.retry_at && !self.by_id.contains_key(id) {
                failure.wanted = false;
                open.push(id.clone());
            }
        }
        Due {
            open,
            resync: self.resync_retry.take_if_due(now),
            radio: self.radio_retry.take_if_due(now),
        }
    }

    /// The followed addresses, in address order.
    #[must_use]
    pub fn addrs(&self) -> Vec<[u8; 6]> {
        let mut all: Vec<[u8; 6]> = self
            .by_id
            .values()
            .copied()
            .chain(self.unopened.values().filter_map(|f| f.addr))
            .collect();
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

    #[test]
    fn an_update_inside_the_backoff_window_retries_once_at_the_allowed_time() {
        // LinkIo review m5: the XM4's open timed out at 10 s, its one `Updated` arrives at 11 s
        // (inside the 2 s window ending at 12 s) and used to be dropped. It must schedule exactly
        // one retry at 12 s; a second `Updated` in the window must not schedule a second one.
        let secs = Duration::from_secs;
        let mut f = Followed::new();
        f.open_failed("id-a", secs(10));
        assert_eq!(f.next_deadline(), None, "nothing is wanted yet");
        assert!(!f.should_retry_open("id-a", secs(11)));
        assert!(f.defer_retry("id-a"));
        assert!(f.defer_retry("id-a"));
        assert_eq!(f.next_deadline(), Some(secs(12)));
        assert_eq!(f.take_due(secs(11)), Due::default());
        assert_eq!(
            f.take_due(secs(12)),
            Due {
                open: vec!["id-a".to_owned()],
                ..Due::default()
            }
        );
        // Taken: no second retry, and no deadline left.
        assert_eq!(f.take_due(secs(500)), Due::default());
        assert_eq!(f.next_deadline(), None);
    }

    #[test]
    fn only_an_unopened_device_can_defer_a_retry() {
        let mut f = Followed::new();
        assert!(!f.defer_retry("nope"));
        f.added("id-a", A);
        assert!(!f.defer_retry("id-a"));
        assert_eq!(f.next_deadline(), None);
        // A device that opened by the time the timer fires is not retried.
        let mut f = Followed::new();
        f.open_failed("id-b", Duration::ZERO);
        assert!(f.defer_retry("id-b"));
        f.added("id-b", B);
        assert_eq!(f.next_deadline(), None);
        assert_eq!(f.take_due(Duration::from_secs(100)), Due::default());
    }

    #[test]
    fn a_failed_retry_starts_a_new_window_and_needs_a_new_update() {
        let secs = Duration::from_secs;
        let mut f = Followed::new();
        f.open_failed("id-a", secs(0));
        assert!(f.defer_retry("id-a"));
        assert_eq!(f.take_due(secs(2)).open, vec!["id-a".to_owned()]);
        // The retry failed too: a longer wait, and nothing wanted until another `Updated`.
        f.open_failed("id-a", secs(2));
        assert_eq!(f.next_deadline(), None);
        assert!(f.defer_retry("id-a"));
        assert_eq!(f.next_deadline(), Some(secs(6)));
    }

    #[test]
    fn an_overflow_resync_always_asks_for_one_relist() {
        // W4b I1 step 3 (review I1): a dropped `Updated` for a device that is already followed
        // leaves the set unchanged, so only an unconditional relist refreshes its name or its
        // "not identified yet" state (rule A1).
        let mut f = Followed::new();
        let id = "dev-a".to_owned();
        assert_eq!(f.added(&id, [1; 6]), None);
        let paired: BTreeSet<String> = [id].into();
        let (to_follow, dropped) = f.resync(&paired);
        let changed = !to_follow.is_empty() || !dropped.is_empty();
        assert!(!changed, "the set did not change");
        assert!(Followed::relist_after(ResyncCause::Overflow, changed));
    }

    #[test]
    fn a_radio_resync_relists_only_when_the_set_changed() {
        // The radio change was already reported, so an unchanged set needs no second relist.
        assert!(!Followed::relist_after(ResyncCause::Radio, false));
        assert!(Followed::relist_after(ResyncCause::Radio, true));
    }

    #[test]
    fn a_failed_resync_listing_is_retried_with_a_bounded_backoff() {
        // LinkIo review m1: the repair an overflow asked for must not be lost when the listing
        // times out, and a listing that keeps failing must not make a loop.
        let secs = Duration::from_secs;
        let mut f = Followed::new();
        assert_eq!(f.next_deadline(), None);
        f.resync_failed(secs(100));
        assert_eq!(f.next_deadline(), Some(secs(102)));
        assert_eq!(f.take_due(secs(101)), Due::default());
        assert_eq!(
            f.take_due(secs(102)),
            Due {
                resync: true,
                ..Due::default()
            }
        );
        f.resync_failed(secs(112));
        assert_eq!(f.next_deadline(), Some(secs(116)));
        for _ in 0..20 {
            f.take_due(Duration::MAX);
            f.resync_failed(secs(1000));
        }
        assert_eq!(f.next_deadline(), Some(secs(1000) + RETRY_MAX));
        // A listing that worked forgets it.
        f.resync_done();
        assert_eq!(f.next_deadline(), None);
        f.resync_failed(secs(2000));
        assert_eq!(f.next_deadline(), Some(secs(2002)));
    }

    #[test]
    fn a_missing_radio_is_looked_up_again_until_it_appears() {
        // Contract clause 3: an adapter that is not there at start is waited for.
        let secs = Duration::from_secs;
        let mut f = Followed::new();
        f.radio_missing(secs(0));
        assert_eq!(f.next_deadline(), Some(secs(2)));
        assert_eq!(
            f.take_due(secs(2)),
            Due {
                radio: true,
                ..Due::default()
            }
        );
        f.radio_missing(secs(2));
        assert_eq!(f.next_deadline(), Some(secs(6)));
        f.radio_found();
        assert_eq!(f.next_deadline(), None);
    }

    #[test]
    fn the_earliest_deadline_wins() {
        let secs = Duration::from_secs;
        let mut f = Followed::new();
        f.open_failed("id-a", secs(10));
        assert!(f.defer_retry("id-a"));
        f.radio_missing(secs(0));
        f.resync_failed(secs(30));
        assert_eq!(f.next_deadline(), Some(secs(2)));
        let due = f.take_due(secs(40));
        assert_eq!(
            due,
            Due {
                open: vec!["id-a".to_owned()],
                resync: true,
                radio: true
            }
        );
        assert_eq!(f.next_deadline(), None);
    }

    #[test]
    fn a_device_whose_handler_failed_is_retried_and_not_lost() {
        // LinkIo review m2: `follow_device` failed after the device opened. The newly paired
        // device is still reported (its `Changed` is what makes the manager list it), but it is
        // not counted as followed, so the retry rules apply to it.
        let secs = Duration::from_secs;
        let mut f = Followed::new();
        f.enumeration_completed();
        assert_eq!(
            f.added_without_handler("id-a", A, secs(5)),
            Some(RawEvent::Changed(A))
        );
        assert_eq!(f.updated("id-a"), None, "not followed: no handler");
        assert!(f.should_retry_open("id-a", secs(7)));
        // Unpaired meanwhile: still reported once (its address is known), then forgotten.
        assert_eq!(f.removed("id-a"), Some(RawEvent::Changed(A)));
        assert_eq!(f.removed("id-a"), None);
        assert!(!f.should_retry_open("id-a", secs(100)));
        // A resync that no longer lists it reports it as gone.
        f.added_without_handler("id-b", B, secs(5));
        let (to_follow, dropped) = f.resync(&BTreeSet::new());
        assert_eq!(to_follow, Vec::<String>::new());
        assert_eq!(dropped, vec![("id-b".to_owned(), B)]);
        assert!(!f.should_retry_open("id-b", secs(100)));
    }

    #[test]
    fn a_retry_that_opens_the_device_is_followed_normally() {
        let secs = Duration::from_secs;
        let mut f = Followed::new();
        f.enumeration_completed();
        f.added_without_handler("id-a", A, secs(0));
        assert_eq!(f.addrs(), vec![A]);
        assert_eq!(f.added("id-a", A), Some(RawEvent::Changed(A)));
        assert_eq!(f.updated("id-a"), Some(RawEvent::Changed(A)));
        assert!(!f.should_retry_open("id-a", secs(1000)));
    }
}
