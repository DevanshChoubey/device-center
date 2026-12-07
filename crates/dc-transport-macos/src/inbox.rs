//! What IOBluetooth callbacks hand to the `dc-iobluetooth` thread.
//!
//! IOBluetooth delivers its callbacks (RFCOMM delegate, connect and disconnect notifications, SDP
//! completion) on the main thread's run loop, not on the thread that made the call (observed:
//! macOS 26, device-center 0.1.10, Galaxy Buds Pro and WH-1000XM4 on the owner's Mac,
//! 2026-12-07). The thread's state lives on `dc-iobluetooth`, so a callback only records what
//! happened here and wakes that thread, which acts on it at its next turn.
//!
//! The inbox never drops a note, and stays bounded without a capacity: notes are kept per address
//! or per channel and merged, so it holds at most one entry per paired device and per open
//! channel. A merge keeps every transition a reader must see: a disconnect followed by a connect
//! is kept as both, so a device that dropped and came back is never shown as connected all along.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The pending connect and disconnect notifications of one address, merged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkNote {
    /// The device connected.
    Up {
        /// Whether it was paired when it connected.
        paired: bool,
    },
    /// The device disconnected.
    Down {
        /// Whether it was paired when it disconnected.
        paired: bool,
    },
    /// The device disconnected, then connected again.
    DownThenUp {
        /// Whether it was paired when it disconnected.
        down_paired: bool,
        /// Whether it was paired when it connected again.
        up_paired: bool,
    },
}

impl LinkNote {
    /// The merged note after one more notification (`connected`, with `paired`).
    #[must_use]
    pub fn then(self, connected: bool, paired: bool) -> Self {
        match (self, connected) {
            // A connect no one has seen yet, then a disconnect: the device is down.
            (Self::Up { .. } | Self::Down { .. } | Self::DownThenUp { .. }, false) => {
                Self::Down { paired }
            }
            (Self::Up { .. }, true) => Self::Up { paired },
            (
                Self::Down {
                    paired: down_paired,
                }
                | Self::DownThenUp { down_paired, .. },
                true,
            ) => Self::DownThenUp {
                down_paired,
                up_paired: paired,
            },
        }
    }

    /// The note for a first notification.
    #[must_use]
    pub fn first(connected: bool, paired: bool) -> Self {
        if connected {
            Self::Up { paired }
        } else {
            Self::Down { paired }
        }
    }

    /// The notifications to act on, in order: `(connected, paired)`.
    #[must_use]
    pub fn steps(self) -> Vec<(bool, bool)> {
        match self {
            Self::Up { paired } => vec![(true, paired)],
            Self::Down { paired } => vec![(false, paired)],
            Self::DownThenUp {
                down_paired,
                up_paired,
            } => vec![(false, down_paired), (true, up_paired)],
        }
    }
}

/// What happened to an open RFCOMM channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelNote {
    /// The device or the system closed it: forget it, without closing it again.
    Closed,
    /// Its sink overflowed or the host dropped its receiver: close it.
    Broken,
}

impl ChannelNote {
    /// The merged note: a channel the system closed needs no second close.
    #[must_use]
    pub fn then(self, next: Self) -> Self {
        match (self, next) {
            (Self::Closed, Self::Closed | Self::Broken) | (Self::Broken, Self::Closed) => {
                Self::Closed
            }
            (Self::Broken, Self::Broken) => Self::Broken,
        }
    }
}

/// A finished SDP query: which target answered, and its status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SdpNote {
    /// The answering target's address, compared with the stored query's own.
    pub target: usize,
    /// The query's `IOReturn`.
    pub status: i32,
}

/// Everything recorded since the last [`Inbox::take`].
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Pending {
    /// Connect and disconnect notifications, by address.
    pub links: BTreeMap<[u8; 6], LinkNote>,
    /// Finished SDP queries, by address; a later completion replaces an earlier one.
    pub sdp: BTreeMap<[u8; 6], SdpNote>,
    /// Ended RFCOMM channels, by channel id.
    pub channels: BTreeMap<u64, ChannelNote>,
}

impl Pending {
    /// Whether nothing is recorded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.links.is_empty() && self.sdp.is_empty() && self.channels.is_empty()
    }
}

/// The notes callbacks leave for the `dc-iobluetooth` thread, from any thread.
pub struct Inbox {
    pending: Mutex<Pending>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl std::fmt::Debug for Inbox {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Inbox").finish_non_exhaustive()
    }
}

impl Inbox {
    /// An empty inbox; `wake` asks the `dc-iobluetooth` thread for a turn. It must stay safe to
    /// call after that thread ended.
    pub fn new(wake: Arc<dyn Fn() + Send + Sync>) -> Self {
        Self {
            pending: Mutex::new(Pending::default()),
            wake,
        }
    }

    /// A lock that a panic elsewhere cannot make unusable: the notes are plain data.
    fn lock(&self) -> MutexGuard<'_, Pending> {
        self.pending.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Records a connect (`connected: true`) or disconnect notification of `addr`, and wakes.
    pub fn link(&self, addr: [u8; 6], connected: bool, paired: bool) {
        {
            let mut pending = self.lock();
            let note = match pending.links.get(&addr) {
                Some(note) => note.then(connected, paired),
                None => LinkNote::first(connected, paired),
            };
            pending.links.insert(addr, note);
        }
        (self.wake)();
    }

    /// Records the end of the SDP query of `addr`, and wakes.
    pub fn sdp_complete(&self, addr: [u8; 6], note: SdpNote) {
        self.lock().sdp.insert(addr, note);
        (self.wake)();
    }

    /// Records what happened to channel `id`, and wakes.
    pub fn channel(&self, id: u64, note: ChannelNote) {
        {
            let mut pending = self.lock();
            let merged = match pending.channels.get(&id) {
                Some(old) => old.then(note),
                None => note,
            };
            pending.channels.insert(id, merged);
        }
        (self.wake)();
    }

    /// Takes everything recorded so far, leaving the inbox empty.
    pub fn take(&self) -> Pending {
        std::mem::take(&mut *self.lock())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

    const A: [u8; 6] = [1, 2, 3, 4, 5, 6];
    const B: [u8; 6] = [6, 5, 4, 3, 2, 1];

    fn counting() -> (Inbox, Arc<AtomicUsize>) {
        let woke = Arc::new(AtomicUsize::new(0));
        let w = Arc::clone(&woke);
        let inbox = Inbox::new(Arc::new(move || {
            w.fetch_add(1, SeqCst);
        }));
        (inbox, woke)
    }

    #[test]
    fn a_disconnect_then_a_connect_keeps_both_in_order() {
        // Behaviour defined here: a device that dropped and came back between two turns must
        // still be seen dropping (rule: never show stale state as current).
        let (inbox, _) = counting();
        inbox.link(A, false, true);
        inbox.link(A, true, true);
        let pending = inbox.take();
        assert_eq!(
            pending.links.get(&A).map(|n| n.steps()),
            Some(vec![(false, true), (true, true)])
        );
    }

    #[test]
    fn link_notes_merge_to_what_a_reader_must_see() {
        // Behaviour defined here.
        let up = LinkNote::first(true, true);
        let down = LinkNote::first(false, true);
        assert_eq!(up.then(false, true).steps(), vec![(false, true)]);
        assert_eq!(up.then(true, true).steps(), vec![(true, true)]);
        assert_eq!(down.then(false, true).steps(), vec![(false, true)]);
        assert_eq!(
            down.then(true, false).steps(),
            vec![(false, true), (true, false)]
        );
        let both = down.then(true, true);
        assert_eq!(both.then(false, true).steps(), vec![(false, true)]);
        assert_eq!(
            both.then(true, true).steps(),
            vec![(false, true), (true, true)]
        );
    }

    #[test]
    fn every_note_wakes_and_take_empties() {
        let (inbox, woke) = counting();
        inbox.link(A, true, true);
        inbox.link(B, false, false);
        inbox.sdp_complete(
            A,
            SdpNote {
                target: 7,
                status: 0,
            },
        );
        inbox.channel(3, ChannelNote::Broken);
        assert_eq!(woke.load(SeqCst), 4);
        let pending = inbox.take();
        assert_eq!(pending.links.len(), 2);
        assert_eq!(
            pending.sdp.get(&A),
            Some(&SdpNote {
                target: 7,
                status: 0
            })
        );
        assert_eq!(pending.channels.get(&3), Some(&ChannelNote::Broken));
        assert!(inbox.take().is_empty());
    }

    #[test]
    fn a_closed_channel_is_not_closed_again() {
        // Behaviour defined here: `rfcommChannelClosed:` means the system already closed it.
        let (inbox, _) = counting();
        inbox.channel(9, ChannelNote::Broken);
        inbox.channel(9, ChannelNote::Closed);
        inbox.channel(9, ChannelNote::Broken);
        assert_eq!(inbox.take().channels.get(&9), Some(&ChannelNote::Closed));
    }

    #[test]
    fn the_inbox_holds_one_entry_per_address_and_channel() {
        // Bounded without dropping: a burst of notifications for one device stays one entry.
        let (inbox, _) = counting();
        for i in 0..1000 {
            inbox.link(A, i % 2 == 0, true);
            inbox.channel(1, ChannelNote::Broken);
        }
        let pending = inbox.take();
        assert_eq!((pending.links.len(), pending.channels.len()), (1, 1));
    }

    #[test]
    fn notes_from_another_thread_reach_the_reader() {
        // The point of the inbox: callbacks run on the main thread, the reader on another.
        let (inbox, woke) = counting();
        let inbox = Arc::new(inbox);
        let writer = Arc::clone(&inbox);
        std::thread::spawn(move || writer.link(A, true, true))
            .join()
            .unwrap();
        assert_eq!(woke.load(SeqCst), 1);
        assert_eq!(
            inbox.take().links.get(&A),
            Some(&LinkNote::Up { paired: true })
        );
    }

    #[test]
    fn the_inbox_is_shareable_across_threads() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<Inbox>();
    }
}
