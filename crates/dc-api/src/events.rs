//! Change events for front ends: bounded, coalescing, never blocking a session (rule D2).
//!
//! Each subscriber has a bounded channel (capacity [`EVENT_CAPACITY`]) and a set of device ids
//! that changed and have not been sent yet. [`Hub::changed`] only adds the id to every
//! subscriber's set and wakes that subscriber's sender task; it never waits. The sender task moves
//! ids from the set into the channel, waiting for room when the channel is full. While it waits,
//! further changes of the same device merge into the one id already in the set, so a slow reader
//! costs at most one pending entry per device, and every changed id is still reported once the
//! reader catches up. Order within the set is by id: an event says only "this device changed;
//! read its snapshot".

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use dc_core::DeviceId;
use tokio::runtime::Handle;
use tokio::sync::{Notify, mpsc};

/// Capacity of each subscriber's event channel.
pub(crate) const EVENT_CAPACITY: usize = 256;

/// Something a front end may want to react to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceEvent {
    /// The device's snapshot changed (or the device appeared or went away); read
    /// [`DeviceManager::devices`](crate::DeviceManager::devices) again.
    Changed(DeviceId),
}

struct Subscriber {
    dirty: Mutex<BTreeSet<DeviceId>>,
    wake: Notify,
}

impl Subscriber {
    fn dirty(&self) -> MutexGuard<'_, BTreeSet<DeviceId>> {
        self.dirty.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Fans device changes out to subscribers.
#[derive(Default)]
pub(crate) struct Hub {
    subscribers: Mutex<Vec<Arc<Subscriber>>>,
}

impl Hub {
    fn subscribers(&self) -> MutexGuard<'_, Vec<Arc<Subscriber>>> {
        self.subscribers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// A new subscriber; its sender task runs on `runtime` until the receiver is dropped.
    pub(crate) fn subscribe(self: &Arc<Self>, runtime: &Handle) -> mpsc::Receiver<DeviceEvent> {
        let (tx, rx) = mpsc::channel(EVENT_CAPACITY);
        let subscriber = Arc::new(Subscriber {
            dirty: Mutex::new(BTreeSet::new()),
            wake: Notify::new(),
        });
        self.subscribers().push(Arc::clone(&subscriber));
        let hub = Arc::clone(self);
        runtime.spawn(async move {
            send_loop(&subscriber, &tx).await;
            hub.subscribers().retain(|s| !Arc::ptr_eq(s, &subscriber));
        });
        rx
    }

    /// Device `id` changed. Never blocks.
    pub(crate) fn changed(&self, id: DeviceId) {
        for subscriber in self.subscribers().iter() {
            subscriber.dirty().insert(id);
            subscriber.wake.notify_one();
        }
    }
}

/// Moves dirty ids into the channel until the receiver is dropped.
async fn send_loop(subscriber: &Subscriber, tx: &mpsc::Sender<DeviceEvent>) {
    loop {
        tokio::select! {
            () = subscriber.wake.notified() => {}
            () = tx.closed() => return,
        }
        loop {
            // Wait for room first, so an id stays in the set (and keeps merging) while full.
            let Ok(permit) = tx.reserve().await else {
                return;
            };
            let next = subscriber.dirty().pop_first();
            match next {
                Some(id) => permit.send(DeviceEvent::Changed(id)),
                None => break,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::sync::mpsc::error::TryRecvError;

    use super::*;

    fn id(n: u8) -> DeviceId {
        DeviceId::from_bytes([n; 16])
    }

    async fn settle() {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }

    #[tokio::test(start_paused = true)]
    async fn full_channel_coalesces_and_never_blocks() {
        let hub = Arc::new(Hub::default());
        let mut rx = hub.subscribe(&Handle::current());
        // Fill the channel with distinct ids, then keep changing two more devices many times.
        for n in 0..=u8::MAX {
            hub.changed(id(n));
            settle().await;
        }
        for _ in 0..10_000 {
            // Synchronous: returning at all shows no session would block here.
            hub.changed(id(1));
            hub.changed(id(2));
        }
        settle().await;
        let mut seen = Vec::new();
        while let Ok(DeviceEvent::Changed(got)) = rx.try_recv() {
            seen.push(got);
        }
        assert_eq!(seen.len(), EVENT_CAPACITY);
        // The changes made while full come through once there is room, one entry per device.
        settle().await;
        let mut later = Vec::new();
        while let Ok(DeviceEvent::Changed(got)) = rx.try_recv() {
            later.push(got);
        }
        assert_eq!(later, vec![id(1), id(2)]);
        assert_eq!(rx.try_recv(), Err(TryRecvError::Empty));
    }

    #[tokio::test(start_paused = true)]
    async fn id_changed_while_full_of_other_ids_is_still_reported() {
        let hub = Arc::new(Hub::default());
        let mut rx = hub.subscribe(&Handle::current());
        for n in 0..=u8::MAX {
            hub.changed(id(n));
            settle().await;
        }
        hub.changed(id(0));
        // Nothing else changes; reading one event makes room for the waiting one.
        assert_eq!(rx.recv().await, Some(DeviceEvent::Changed(id(0))));
        settle().await;
        let mut rest = Vec::new();
        while let Ok(DeviceEvent::Changed(got)) = rx.try_recv() {
            rest.push(got);
        }
        assert_eq!(rest.len(), EVENT_CAPACITY);
        assert_eq!(rest.last(), Some(&id(0)));
    }

    #[tokio::test(start_paused = true)]
    async fn dropped_receiver_unsubscribes() {
        let hub = Arc::new(Hub::default());
        let rx = hub.subscribe(&Handle::current());
        drop(rx);
        settle().await;
        hub.changed(id(1));
        assert!(hub.subscribers().is_empty());
    }
}
