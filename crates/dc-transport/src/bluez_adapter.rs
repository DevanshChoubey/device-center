//! The BlueZ half of the adapter-event contract ([`TransportEvent::Adapter`]): wait for an
//! adapter that is not there yet, and report every time it appears, powers on or off, or goes.
//!
//! The loop is generic over how an adapter is found and followed, so the tests run it on fakes
//! and the paused clock; `bluez.rs` plugs BlueZ into it.

use std::future::Future;
use std::time::Duration;

use bluer::{AdapterEvent, AdapterProperty};
use tokio::sync::mpsc;
use tokio::time::sleep;

use crate::TransportEvent;

/// Whether an adapter event is a power change, which the manager must list again for (clause 1
/// of the contract). A device appearing or leaving is `bluez.rs`'s own concern.
pub(crate) fn power_event(event: &AdapterEvent) -> Option<TransportEvent> {
    match event {
        AdapterEvent::PropertyChanged(AdapterProperty::Powered(_)) => Some(TransportEvent::Adapter),
        AdapterEvent::DeviceAdded(_)
        | AdapterEvent::DeviceRemoved(_)
        | AdapterEvent::PropertyChanged(_) => None,
    }
}

/// Polls `probe` every `every` until it finds something. The first probe is immediate.
pub(crate) async fn wait_for<T, F, Fut>(mut probe: F, every: Duration) -> T
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Option<T>>,
{
    loop {
        if let Some(found) = probe().await {
            return found;
        }
        sleep(every).await;
    }
}

/// Reports the adapter's comings and goings to `tx` until the caller drops the future.
///
/// For each adapter `probe` finds, it sends [`TransportEvent::Adapter`] (clauses 2 and 3: the
/// watch is armed, or the adapter appeared), then runs `follow` until that adapter goes away, and
/// sends it again. `follow` answers whether it was following (false: it could not subscribe, so
/// no event is sent for it, and the next probe waits `every` first so a broken adapter cannot
/// make a busy loop). A missing adapter never ends this loop (clause 3).
pub(crate) async fn keep_watching<A, P, PFut, R, RFut>(
    tx: &mpsc::Sender<TransportEvent>,
    mut probe: P,
    every: Duration,
    mut follow: R,
) where
    P: FnMut() -> PFut,
    PFut: Future<Output = Option<A>>,
    R: FnMut(A) -> RFut,
    RFut: Future<Output = bool>,
{
    loop {
        let adapter = wait_for(&mut probe, every).await;
        crate::bluez::emit(tx, TransportEvent::Adapter);
        if follow(adapter).await {
            crate::bluez::emit(tx, TransportEvent::Adapter);
        }
        sleep(every).await;
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use bluer::Address;
    use tokio::time::Instant;

    use super::*;

    const EVERY: Duration = Duration::from_secs(2);

    #[test]
    fn only_a_power_change_is_an_adapter_event() {
        // Behaviour defined here (contract clause 1): both directions, nothing else.
        for powered in [true, false] {
            assert_eq!(
                power_event(&AdapterEvent::PropertyChanged(AdapterProperty::Powered(
                    powered
                ))),
                Some(TransportEvent::Adapter)
            );
        }
        assert_eq!(
            power_event(&AdapterEvent::PropertyChanged(
                AdapterProperty::Discovering(true)
            )),
            None
        );
        assert_eq!(
            power_event(&AdapterEvent::DeviceAdded(Address([2, 0, 0, 0, 0, 1]))),
            None
        );
        assert_eq!(
            power_event(&AdapterEvent::DeviceRemoved(Address([2, 0, 0, 0, 0, 1]))),
            None
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_missing_adapter_is_waited_for_not_given_up_on() {
        // Contract clause 3: nothing is found for three probes (an app started at login), then
        // the adapter appears; the wait is the poll interval, not a busy loop.
        let start = Instant::now();
        let probes = AtomicUsize::new(0);
        let found = wait_for(
            || async {
                let n = probes.fetch_add(1, Ordering::SeqCst);
                (n >= 3).then_some(n)
            },
            EVERY,
        )
        .await;
        assert_eq!(found, 3);
        assert_eq!(start.elapsed(), EVERY * 3);
    }

    #[tokio::test(start_paused = true)]
    async fn every_appearance_and_disappearance_is_reported() {
        // Contract clauses 1 to 3 on a fake: no adapter for two probes, adapter 1 (followed until
        // it goes), a pause, then adapter 2 that stays. The stream never closes by itself.
        let (tx, mut rx) = mpsc::channel(16);
        let probes = AtomicUsize::new(0);
        let follows = Mutex::new(Vec::new());
        let task = tokio::spawn(async move {
            keep_watching(
                &tx,
                || async {
                    let n = probes.fetch_add(1, Ordering::SeqCst);
                    match n {
                        0 | 1 => None,
                        2 => Some(1u8),
                        _ => Some(2u8),
                    }
                },
                EVERY,
                |adapter| {
                    follows.lock().unwrap().push(adapter);
                    async move {
                        if adapter == 1 {
                            true
                        } else {
                            std::future::pending::<bool>().await
                        }
                    }
                },
            )
            .await;
        });
        let start = Instant::now();
        // It appeared after two empty polls.
        assert_eq!(rx.recv().await, Some(TransportEvent::Adapter));
        assert_eq!(start.elapsed(), EVERY * 2);
        // It went away.
        assert_eq!(rx.recv().await, Some(TransportEvent::Adapter));
        // The second adapter appeared after the pause.
        assert_eq!(rx.recv().await, Some(TransportEvent::Adapter));
        assert_eq!(start.elapsed(), EVERY * 3);
        assert!(!task.is_finished(), "the watch must not end by itself");
        assert!(rx.try_recv().is_err());
        task.abort();
    }

    #[tokio::test(start_paused = true)]
    async fn an_adapter_that_cannot_be_followed_is_not_reported_leaving() {
        // `follow` answers false (no event stream): one event for the appearance, none for a
        // departure that never was, and the next probe waits so there is no busy loop.
        let (tx, mut rx) = mpsc::channel(16);
        let task = tokio::spawn(async move {
            keep_watching(&tx, || async { Some(()) }, EVERY, |()| async { false }).await;
        });
        let start = Instant::now();
        assert_eq!(rx.recv().await, Some(TransportEvent::Adapter));
        assert_eq!(rx.recv().await, Some(TransportEvent::Adapter));
        assert_eq!(start.elapsed(), EVERY);
        task.abort();
    }
}
