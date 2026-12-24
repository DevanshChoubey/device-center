//! Tickets: the answer to a request, polled by a front end each frame (rule D1).

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use tokio::runtime::Handle;
use tokio::sync::{Notify, oneshot};

use crate::ApiError;

/// Called to wake the front end (for example to schedule an egui repaint) when something it
/// shows changed: a device snapshot, or a ticket that completed. It must return quickly.
pub type Repaint = Arc<dyn Fn() + Send + Sync>;

struct Slot<T> {
    result: Mutex<Option<Result<T, ApiError>>>,
    ready: Condvar,
    /// For [`Ticket::answer`]; keeps its permit, so an answer before the wait is not missed.
    answered: Notify,
}

impl<T> Slot<T> {
    fn lock(&self) -> MutexGuard<'_, Option<Result<T, ApiError>>> {
        self.result.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The answer to one request, available once the device API has it.
///
/// Front ends call [`Ticket::poll`] (never blocks). If the device API goes away before answering,
/// the ticket resolves to [`ApiError::Shutdown`]; it never stays unanswered.
pub struct Ticket<T> {
    slot: Arc<Slot<T>>,
}

impl<T> std::fmt::Debug for Ticket<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ticket").finish_non_exhaustive()
    }
}

impl<T: Clone> Ticket<T> {
    /// The answer, if it has arrived. Never blocks; it can be called every frame, and keeps
    /// returning the same answer once there is one.
    pub fn poll(&self) -> Option<Result<T, ApiError>> {
        self.slot.lock().clone()
    }
}

impl<T> Ticket<T> {
    /// Blocks the calling thread until the answer arrives.
    ///
    /// Never call this on a UI thread (rule D1: use [`Ticket::poll`] there) or on a thread that
    /// drives an async runtime; it is for command-line tools and tests.
    ///
    /// # Errors
    /// The request's own error, or [`ApiError::Shutdown`] if the device API went away first.
    pub fn wait(self) -> Result<T, ApiError> {
        crate::ui_guard::may_block("Ticket::wait");
        let mut result = self.slot.lock();
        loop {
            if let Some(answer) = result.take() {
                return answer;
            }
            result = self
                .slot
                .ready
                .wait(result)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// The answer, for a task.
    #[cfg(any(unix, windows))]
    pub(crate) async fn answer(self) -> Result<T, ApiError> {
        loop {
            if let Some(answer) = self.slot.lock().take() {
                return answer;
            }
            self.slot.answered.notified().await;
        }
    }

    /// A ticket for something a front end could not ask for at all.
    #[must_use]
    pub fn refused(why: ApiError) -> Self {
        Self::ready(Err(why))
    }

    /// A ticket that is answered already.
    pub(crate) fn ready(result: Result<T, ApiError>) -> Self {
        Self {
            slot: Arc::new(Slot {
                result: Mutex::new(Some(result)),
                ready: Condvar::new(),
                answered: Notify::new(),
            }),
        }
    }

    /// A ticket and the [`Completer`] that answers it.
    pub(crate) fn pending(repaint: Repaint) -> (Self, Completer<T>) {
        let slot = Arc::new(Slot {
            result: Mutex::new(None),
            ready: Condvar::new(),
            answered: Notify::new(),
        });
        (
            Self {
                slot: Arc::clone(&slot),
            },
            Completer {
                slot: Some(slot),
                repaint,
            },
        )
    }
}

impl<T: Send + 'static> Ticket<T> {
    /// A ticket answered by `rx` (a session's reply), bridged on `runtime`. A dropped sender, or a
    /// runtime that is gone, answers [`ApiError::Shutdown`].
    pub(crate) fn from_reply(
        runtime: &Handle,
        rx: oneshot::Receiver<Result<T, ApiError>>,
        repaint: Repaint,
    ) -> Self {
        let (ticket, completer) = Self::pending(repaint);
        runtime.spawn(async move {
            completer.complete(rx.await.unwrap_or(Err(ApiError::Shutdown)));
        });
        ticket
    }
}

/// Answers one [`Ticket`]; dropping it unanswered answers [`ApiError::Shutdown`].
pub(crate) struct Completer<T> {
    slot: Option<Arc<Slot<T>>>,
    repaint: Repaint,
}

impl<T> Completer<T> {
    /// Whether nobody holds the ticket any more.
    pub(crate) fn abandoned(&self) -> bool {
        self.slot.as_ref().is_none_or(|s| Arc::strong_count(s) == 1)
    }

    /// Answers the ticket and wakes the front end.
    pub(crate) fn complete(mut self, result: Result<T, ApiError>) {
        self.fill(result);
    }

    fn fill(&mut self, result: Result<T, ApiError>) {
        if let Some(slot) = self.slot.take() {
            *slot.lock() = Some(result);
            slot.ready.notify_all();
            slot.answered.notify_one();
            (self.repaint)();
        }
    }
}

impl<T> Drop for Completer<T> {
    fn drop(&mut self) {
        self.fill(Err(ApiError::Shutdown));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    fn counter() -> (Repaint, Arc<AtomicUsize>) {
        let count = Arc::new(AtomicUsize::new(0));
        let c = Arc::clone(&count);
        (
            Arc::new(move || {
                c.fetch_add(1, Ordering::SeqCst);
            }),
            count,
        )
    }

    #[test]
    fn poll_is_none_until_completed_then_stays() {
        let (repaint, count) = counter();
        let (ticket, completer) = Ticket::<u8>::pending(repaint);
        assert_eq!(ticket.poll(), None);
        completer.complete(Ok(7));
        assert_eq!(ticket.poll(), Some(Ok(7)));
        assert_eq!(ticket.poll(), Some(Ok(7)));
        assert_eq!(count.load(Ordering::SeqCst), 1);
        assert_eq!(ticket.wait(), Ok(7));
    }

    #[test]
    fn dropped_completer_answers_shutdown() {
        let (repaint, _) = counter();
        let (ticket, completer) = Ticket::<()>::pending(repaint);
        drop(completer);
        assert_eq!(ticket.wait(), Err(ApiError::Shutdown));
    }

    #[test]
    fn wait_blocks_until_another_thread_completes() {
        let (repaint, _) = counter();
        let (ticket, completer) = Ticket::<u8>::pending(repaint);
        let worker = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(20));
            completer.complete(Ok(3));
        });
        assert_eq!(ticket.wait(), Ok(3));
        worker.join().unwrap();
    }

    #[test]
    fn ready_ticket_answers_at_once() {
        let ticket = Ticket::<()>::ready(Err(ApiError::DeviceUnknown));
        assert_eq!(ticket.poll(), Some(Err(ApiError::DeviceUnknown)));
    }

    #[tokio::test]
    async fn reply_sender_dropped_answers_shutdown() {
        let (repaint, _) = counter();
        let (tx, rx) = oneshot::channel::<Result<u8, ApiError>>();
        let ticket = Ticket::from_reply(&Handle::current(), rx, repaint);
        drop(tx);
        let answer = tokio::task::spawn_blocking(move || ticket.wait())
            .await
            .unwrap();
        assert_eq!(answer, Err(ApiError::Shutdown));
    }
}
