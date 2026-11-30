//! A bounded job queue from async code to the run-loop thread, with a wake callback.
//!
//! The run-loop thread owns the [`BridgeQueue`]; every async caller holds a [`Bridge`] clone.
//! `wake` signals the run-loop source so the thread drains the queue. Request/answer is the job's
//! own `tokio::sync::oneshot::Sender`; a dropped answer is `MacError::Stopped` on the async side.
//!
//! Contracts for the run-loop side:
//! - The wake is level-triggered (source signal plus `CFRunLoopWakeUp`), and stays safe to call
//!   after the run-loop thread exited.
//! - A perform callback drains until the queue is empty or a cap is reached
//!   ([`BridgeQueue::drain_up_to`]); at the cap it re-signals, so RFCOMM delegate callbacks are
//!   not starved.
//! - The run loop checks [`BridgeQueue::is_closed`] *before* its final drain, never after, so a
//!   job sent just before the last [`Bridge`] dropped still runs.

use crate::error::MacError;
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Weak};

/// Capacity of the command queue (constraint D2).
const QUEUE_CAPACITY: usize = 64;

/// The shared token; dropping the last one wakes the run loop so it sees the queue closed.
struct Token {
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl Drop for Token {
    fn drop(&mut self) {
        (self.wake)();
    }
}

/// The async side: a cloneable handle that enqueues jobs for the run-loop thread.
pub struct Bridge<J> {
    tx: SyncSender<J>,
    token: Arc<Token>,
}

impl<J> Clone for Bridge<J> {
    fn clone(&self) -> Self {
        Self {
            tx: self.tx.clone(),
            token: Arc::clone(&self.token),
        }
    }
}

impl<J> Bridge<J> {
    /// Makes a bridge and the queue the run-loop thread drains; `wake` signals that thread.
    pub fn new(wake: Arc<dyn Fn() + Send + Sync>) -> (Self, BridgeQueue<J>) {
        let (tx, rx) = mpsc::sync_channel(QUEUE_CAPACITY);
        let token = Arc::new(Token { wake });
        let queue = BridgeQueue {
            rx,
            token: Arc::downgrade(&token),
        };
        (Self { tx, token }, queue)
    }

    /// Enqueues a job and wakes the run loop. Never blocks.
    ///
    /// # Errors
    /// `Timeout` when the queue is full, `Stopped` when the run-loop thread dropped its queue.
    pub fn send(&self, job: J) -> Result<(), MacError> {
        match self.tx.try_send(job) {
            Ok(()) => {
                (self.token.wake)();
                Ok(())
            }
            Err(TrySendError::Full(_)) => Err(MacError::Timeout),
            Err(TrySendError::Disconnected(_)) => Err(MacError::Stopped),
        }
    }
}

/// The run-loop side: drains jobs without blocking.
pub struct BridgeQueue<J> {
    rx: Receiver<J>,
    token: Weak<Token>,
}

impl<J> BridgeQueue<J> {
    /// Runs every queued job, without blocking.
    pub fn drain(&self, mut run: impl FnMut(J)) {
        while let Ok(job) = self.rx.try_recv() {
            run(job);
        }
    }

    /// Runs at most `cap` queued jobs, without blocking. Returns `true` when jobs may remain, so
    /// the caller re-signals its source instead of starving other run-loop work.
    pub fn drain_up_to(&self, cap: usize, mut run: impl FnMut(J)) -> bool {
        for _ in 0..cap {
            match self.rx.try_recv() {
                Ok(job) => run(job),
                Err(_) => return false,
            }
        }
        true
    }

    /// Whether every [`Bridge`] was dropped (jobs may still be queued; drain once more, then stop).
    pub fn is_closed(&self) -> bool {
        self.token.strong_count() == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

    #[test]
    fn bridge_runs_jobs_and_wakes() {
        // Behaviour defined here (§5.3: run loop bridged to tokio channels).
        let woke = Arc::new(AtomicUsize::new(0));
        let w = Arc::clone(&woke);
        let (bridge, queue) = Bridge::<u8>::new(Arc::new(move || {
            w.fetch_add(1, SeqCst);
        }));
        bridge.send(7).unwrap();
        let mut seen = vec![];
        queue.drain(|j| seen.push(j));
        assert_eq!((seen, woke.load(SeqCst)), (vec![7], 1));
    }

    #[test]
    fn full_queue_is_timeout_and_closed_is_stopped() {
        let (bridge, queue) = Bridge::<u8>::new(Arc::new(|| {}));
        for i in 0..64 {
            bridge.send(i).unwrap();
        }
        assert_eq!(bridge.send(64), Err(MacError::Timeout));
        drop(queue);
        assert_eq!(bridge.send(1), Err(MacError::Stopped));
    }

    #[test]
    fn queue_closes_when_every_bridge_is_dropped() {
        let (bridge, queue) = Bridge::<u8>::new(Arc::new(|| {}));
        let second = bridge.clone();
        drop(bridge);
        assert!(!queue.is_closed());
        second.send(1).unwrap();
        drop(second);
        assert!(queue.is_closed());
        let mut seen = vec![];
        queue.drain(|j| seen.push(j));
        assert_eq!(seen, vec![1]); // a job sent before the last drop still runs
    }

    #[test]
    fn bounded_drain_stops_at_the_cap_and_reports_more() {
        // M2 review m1: a perform callback drains at most a cap of jobs, then re-signals.
        let (bridge, queue) = Bridge::<u8>::new(Arc::new(|| {}));
        for i in 0..5 {
            bridge.send(i).unwrap();
        }
        let mut seen = vec![];
        assert!(queue.drain_up_to(3, |j| seen.push(j)));
        assert_eq!(seen, vec![0, 1, 2]);
        assert!(!queue.drain_up_to(3, |j| seen.push(j)));
        assert_eq!(seen, vec![0, 1, 2, 3, 4]);
        assert!(!queue.drain_up_to(3, |j| seen.push(j)));
    }

    #[test]
    fn dropping_the_last_bridge_wakes_once() {
        // Review I4.
        let woke = Arc::new(AtomicUsize::new(0));
        let w = Arc::clone(&woke);
        let (bridge, queue) = Bridge::<u8>::new(Arc::new(move || {
            w.fetch_add(1, SeqCst);
        }));
        let second = bridge.clone();
        drop(bridge);
        assert_eq!(woke.load(SeqCst), 0);
        drop(second);
        assert_eq!(woke.load(SeqCst), 1);
        assert!(queue.is_closed());
    }
}
