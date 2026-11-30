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

/// What a perform callback does after [`BridgeQueue::perform_step`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// The queue is empty and a bridge is alive: wait for the next wake.
    Idle,
    /// The cap was reached and jobs may remain: re-signal the source.
    Resignal,
    /// Every bridge is gone and the queue is empty: end the loop.
    Stop,
    /// A job panicked: end the loop and drop the queue, so later sends and pending answers are
    /// `Stopped`. Nothing unwinds into the run loop's C frames.
    Panicked,
}

/// What the perform callback does to the run loop after a step (or when it finds the loop
/// already stopped).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopAction {
    /// Call `CFRunLoopStop` on the current run.
    pub stop: bool,
    /// Signal the source again: an outer run that a nested run's stop missed gets another turn
    /// (M2b review m8), and a capped drain gets its next one.
    pub wake: bool,
    /// Mark the loop stopped, so later perform callbacks run no job.
    pub mark_stopped: bool,
}

impl LoopAction {
    /// What a perform callback does when the loop is already marked stopped: stop this run and
    /// wake, so every nesting level stops in turn, and run no job.
    pub const ALREADY_STOPPED: Self = Self {
        stop: true,
        wake: true,
        mark_stopped: false,
    };

    /// What a perform callback does after `step`.
    #[must_use]
    pub fn after(step: Step) -> Self {
        match step {
            Step::Idle => Self {
                stop: false,
                wake: false,
                mark_stopped: false,
            },
            Step::Resignal => Self {
                stop: false,
                wake: true,
                mark_stopped: false,
            },
            Step::Stop | Step::Panicked => Self {
                stop: true,
                wake: true,
                mark_stopped: true,
            },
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

    /// One perform callback: reads `is_closed` *before* draining (a job sent just before the last
    /// bridge dropped still runs), drains up to `cap` jobs, and says what to do next. A panic in
    /// a job is caught and reported as [`Step::Panicked`].
    pub fn perform_step(&self, cap: usize, mut run: impl FnMut(J)) -> Step {
        let closed = self.is_closed();
        let drained = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.drain_up_to(cap, &mut run)
        }));
        match drained {
            Err(_) => Step::Panicked,
            Ok(true) => Step::Resignal,
            Ok(false) if closed => Step::Stop,
            Ok(false) => Step::Idle,
        }
    }

    /// Whether every [`Bridge`] was dropped (jobs may still be queued; drain once more, then stop).
    pub fn is_closed(&self) -> bool {
        self.token.strong_count() == 0
    }
}

/// Awaits a job's answer for at most `limit`.
///
/// # Errors
/// `Timeout` when the run-loop thread has not answered in time (D2); `Stopped` when the answer was
/// dropped unsent. Otherwise the job's own result.
pub async fn answer_within<T>(
    wait: tokio::sync::oneshot::Receiver<Result<T, MacError>>,
    limit: std::time::Duration,
) -> Result<T, MacError> {
    match tokio::time::timeout(limit, wait).await {
        Err(_elapsed) => Err(MacError::Timeout),
        Ok(Err(_dropped)) => Err(MacError::Stopped),
        Ok(Ok(result)) => result,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
    use tokio::sync::oneshot;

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
    fn perform_step_orders_closed_check_before_drain() {
        // M2 review m2 / M2b review m4.
        let (bridge, queue) = Bridge::<u8>::new(Arc::new(|| {}));
        assert_eq!(queue.perform_step(3, |_| {}), Step::Idle);
        bridge.send(1).unwrap();
        drop(bridge);
        let mut seen = vec![];
        assert_eq!(queue.perform_step(3, |j| seen.push(j)), Step::Stop);
        assert_eq!(seen, vec![1]); // the job sent before the last drop still ran

        let (bridge, queue) = Bridge::<u8>::new(Arc::new(|| {}));
        for i in 0..5 {
            bridge.send(i).unwrap();
        }
        assert_eq!(queue.perform_step(3, |_| {}), Step::Resignal);
        assert_eq!(queue.perform_step(3, |_| {}), Step::Idle);
    }

    #[test]
    fn loop_action_stops_and_wakes_so_every_nesting_level_ends() {
        // M2b review m8 and M3 review m2: after a stop, wake again (an outer run may have missed
        // the stop); a callback that finds the loop stopped stops and wakes too, at any depth.
        let a = |stop, wake, mark_stopped| LoopAction {
            stop,
            wake,
            mark_stopped,
        };
        assert_eq!(LoopAction::after(Step::Idle), a(false, false, false));
        assert_eq!(LoopAction::after(Step::Resignal), a(false, true, false));
        assert_eq!(LoopAction::after(Step::Stop), a(true, true, true));
        assert_eq!(LoopAction::after(Step::Panicked), a(true, true, true));
        assert_eq!(LoopAction::ALREADY_STOPPED, a(true, true, false));
    }

    #[test]
    fn a_panicking_job_ends_the_queue_and_answers_stopped() {
        // M2b review I1: a panic must not wedge the bridge.
        type Job = Box<dyn FnOnce() + Send>;
        let (bridge, queue) = Bridge::<Job>::new(Arc::new(|| {}));
        let (tx, mut rx) = oneshot::channel::<u8>();
        bridge.send(Box::new(|| panic!("job bug"))).unwrap();
        bridge.send(Box::new(move || drop(tx))).unwrap(); // pending answer, never run
        let step = queue.perform_step(64, |job| job());
        assert_eq!(step, Step::Panicked);
        drop(queue); // thread_main frees the state, dropping the queue
        assert_eq!(bridge.send(Box::new(|| {})), Err(MacError::Stopped));
        // the pending sender was dropped with the queue: the async side sees Stopped
        assert!(matches!(
            rx.try_recv(),
            Err(oneshot::error::TryRecvError::Closed)
        ));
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

    #[tokio::test(start_paused = true)]
    async fn a_silent_run_loop_answers_timeout() {
        // M3 review m4 / D2: a call has a time bound.
        let limit = std::time::Duration::from_secs(10);
        let (answer, wait) = oneshot::channel::<Result<u8, MacError>>();
        let pending = tokio::spawn(answer_within(wait, limit));
        assert_eq!(pending.await.unwrap(), Err(MacError::Timeout));
        drop(answer);
        let (answer, wait) = oneshot::channel::<Result<u8, MacError>>();
        drop(answer);
        assert_eq!(answer_within(wait, limit).await, Err(MacError::Stopped));
        let (answer, wait) = oneshot::channel::<Result<u8, MacError>>();
        answer.send(Err(MacError::AdapterOff)).unwrap();
        assert_eq!(answer_within(wait, limit).await, Err(MacError::AdapterOff));
    }
}
