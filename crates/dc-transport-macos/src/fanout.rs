//! Event fan-out to bounded subscriber channels.

use crate::raw::EVENT_CAPACITY;
use tokio::sync::mpsc::{self, error::TrySendError};

/// Sends each event to every subscriber without ever blocking.
#[derive(Debug)]
pub struct Fanout<E: Copy> {
    subscribers: Vec<mpsc::Sender<E>>,
}

impl<E: Copy> Default for Fanout<E> {
    fn default() -> Self {
        Self {
            subscribers: Vec::new(),
        }
    }
}

impl<E: Copy> Fanout<E> {
    /// Adds a subscriber with a bounded queue.
    pub fn subscribe(&mut self) -> mpsc::Receiver<E> {
        let (tx, rx) = mpsc::channel(EVENT_CAPACITY);
        self.subscribers.push(tx);
        rx
    }

    /// Adds a subscriber whose channel the caller made (the receiver stays on the caller's side).
    pub fn attach(&mut self, tx: mpsc::Sender<E>) {
        self.subscribers.push(tx);
    }

    /// Removes every subscriber whose receiver is gone, without sending anything.
    pub fn prune(&mut self) {
        self.subscribers.retain(|tx| !tx.is_closed());
    }

    /// Sends `e` to every subscriber. A full subscriber loses the event; a closed one is removed.
    pub fn emit(&mut self, e: E) {
        self.subscribers.retain(|tx| match tx.try_send(e) {
            Ok(()) | Err(TrySendError::Full(_)) => true,
            Err(TrySendError::Closed(_)) => false,
        });
    }

    /// Whether there are no subscribers.
    pub fn is_empty(&self) -> bool {
        self.subscribers.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn fanout_drops_when_full_and_prunes_closed() {
        // Calls made item 7: capacity 16, a full subscriber loses the event, a closed one is removed.
        let mut fanout = Fanout::<u8>::default();
        let mut slow = fanout.subscribe();
        let gone = fanout.subscribe();
        drop(gone);
        for e in 0..17 {
            fanout.emit(e);
        }
        let mut got = vec![];
        while let Ok(e) = slow.try_recv() {
            got.push(e);
        }
        assert_eq!(got, (0..16).collect::<Vec<_>>());
        assert!(!fanout.is_empty());
        drop(slow);
        fanout.emit(99);
        assert!(fanout.is_empty());
    }

    #[tokio::test]
    async fn attach_adds_a_caller_made_channel_and_prune_drops_closed_ones() {
        // M4b review I13: the caller makes the bounded channel; a gone receiver is pruned
        // without waiting for the next event.
        let mut fanout = Fanout::<u8>::default();
        let (tx, mut rx) = mpsc::channel(EVENT_CAPACITY);
        fanout.attach(tx);
        fanout.emit(5);
        assert_eq!(rx.try_recv().ok(), Some(5));
        fanout.prune();
        assert!(!fanout.is_empty());
        drop(rx);
        fanout.prune();
        assert!(fanout.is_empty());
    }
}
