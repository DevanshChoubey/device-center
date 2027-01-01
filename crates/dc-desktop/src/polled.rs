//! One state of the computer that is looked at again and again, on a thread of its own, while somebody wants to know it.

use std::fmt;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// What is known of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Said<T> {
    /// The first look is not over.
    NotYet,
    /// It is so.
    Is(T),
    /// This system does not say it, or stopped saying it.
    NotHere,
}

/// One look; `None` when the system did not say it.
pub(crate) type Look<T> = Box<dyn FnMut() -> Option<T>>;

/// Looks until it is dropped.
pub struct Polled<T> {
    said: Arc<Mutex<Said<T>>>,
    /// The thread ends when this is dropped; none for a test's.
    _until: Option<Sender<()>>,
}

impl<T: fmt::Debug + Copy> fmt::Debug for Polled<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Polled").field(&self.said()).finish()
    }
}

impl<T: Copy> Polled<T> {
    /// What is known now.
    #[must_use]
    pub fn said(&self) -> Said<T> {
        *self.said.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// One that says this, and what changes it (tests).
    #[cfg(any(test, feature = "fake"))]
    pub fn fake(said: Said<T>) -> (Self, impl Fn(Said<T>) + 'static)
    where
        T: 'static,
    {
        let slot = Arc::new(Mutex::new(said));
        let theirs = Arc::clone(&slot);
        let polled = Self {
            said: slot,
            _until: None,
        };
        let set = move |said| *theirs.lock().unwrap_or_else(PoisonError::into_inner) = said;
        (polled, set)
    }
}

/// Looks every `every`. `open` finds out on the thread how; `None` when this system does not say it. `changed` is called after each change.
pub(crate) fn poll<T: Copy + PartialEq + Send + 'static>(
    name: &str,
    every: Duration,
    open: impl FnOnce() -> Option<Look<T>> + Send + 'static,
    changed: Arc<dyn Fn() + Send + Sync>,
) -> Polled<T> {
    let said = Arc::new(Mutex::new(Said::NotYet));
    let slot = Arc::clone(&said);
    let (until, ended) = channel::<()>();
    let put = move |new: Said<T>| {
        let mut now = slot.lock().unwrap_or_else(PoisonError::into_inner);
        let differs = *now != new;
        *now = new;
        drop(now);
        if differs {
            changed();
        }
    };
    let never = put.clone();
    let spawned = std::thread::Builder::new()
        .name(name.to_owned())
        .spawn(move || {
            let Some(mut look) = open() else {
                put(Said::NotHere);
                return;
            };
            loop {
                let Some(now) = look() else {
                    put(Said::NotHere);
                    return;
                };
                put(Said::Is(now));
                if ended.recv_timeout(every) != Err(RecvTimeoutError::Timeout) {
                    return;
                }
            }
        });
    if spawned.is_err() {
        never(Said::NotHere);
    }
    Polled {
        said,
        _until: Some(until),
    }
}

/// As [`poll`], for what can fail once and work again: after a look that failed it says [`Said::NotHere`], waits
/// `pause` and opens anew.
pub(crate) fn poll_again<T: Copy + PartialEq + Send + 'static>(
    name: &str,
    every: Duration,
    pause: Duration,
    open: impl Fn() -> Option<Look<T>> + Send + 'static,
    changed: Arc<dyn Fn() + Send + Sync>,
) -> Polled<T> {
    let said = Arc::new(Mutex::new(Said::NotYet));
    let slot = Arc::clone(&said);
    let (until, ended) = channel::<()>();
    let put = move |new: Said<T>| {
        let mut now = slot.lock().unwrap_or_else(PoisonError::into_inner);
        let differs = *now != new;
        *now = new;
        drop(now);
        if differs {
            changed();
        }
    };
    let never = put.clone();
    let spawned = std::thread::Builder::new()
        .name(name.to_owned())
        .spawn(move || {
            loop {
                if let Some(mut look) = open() {
                    while let Some(now) = look() {
                        put(Said::Is(now));
                        if ended.recv_timeout(every) != Err(RecvTimeoutError::Timeout) {
                            return;
                        }
                    }
                }
                put(Said::NotHere);
                if ended.recv_timeout(pause) != Err(RecvTimeoutError::Timeout) {
                    return;
                }
            }
        });
    if spawned.is_err() {
        never(Said::NotHere);
    }
    Polled {
        said,
        _until: Some(until),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Instant;

    use super::*;

    fn until(what: impl Fn() -> bool) {
        let began = Instant::now();
        while !what() {
            assert!(began.elapsed() < Duration::from_mins(1), "it never came");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn it_tells_changes_and_ends_when_nobody_wants_it() {
        let looks = Arc::new(AtomicUsize::new(0));
        let told = Arc::new(AtomicUsize::new(0));
        let (counted, heard) = (Arc::clone(&looks), Arc::clone(&told));
        let open = move || {
            let look = move || Some(counted.fetch_add(1, Ordering::Relaxed) >= 3);
            Some(Box::new(look) as Look<bool>)
        };
        let changed = Arc::new(move || {
            heard.fetch_add(1, Ordering::Relaxed);
        });
        let polled = poll("test", Duration::from_millis(1), open, changed);
        until(|| polled.said() == Said::Is(true));
        until(|| looks.load(Ordering::Relaxed) > 6);
        assert_eq!(told.load(Ordering::Relaxed), 2, "once for each change");
        drop(polled);
        // The closures go with the thread.
        until(|| Arc::strong_count(&looks) == 1);
    }

    #[test]
    fn what_the_system_does_not_say_is_said_so() {
        let quiet = || Arc::new(|| {}) as Arc<dyn Fn() + Send + Sync>;
        let every = Duration::from_millis(1);
        let never = poll::<bool>("test", every, || None, quiet());
        until(|| never.said() == Said::NotHere);
        let stops = || Some(Box::new(|| None) as Look<bool>);
        let stopped = poll("test", every, stops, quiet());
        until(|| stopped.said() == Said::NotHere);
    }

    #[test]
    fn one_that_is_tried_again_comes_back_after_a_failed_look() {
        let looks = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&looks);
        let open = move || {
            let counted = Arc::clone(&counted);
            let look = move || {
                // The third look fails, once.
                let n = counted.fetch_add(1, Ordering::Relaxed);
                (n != 2).then_some(n > 2)
            };
            Some(Box::new(look) as Look<bool>)
        };
        let every = Duration::from_millis(1);
        let polled = poll_again("test", every, every, open, Arc::new(|| {}));
        until(|| polled.said() == Said::Is(true));
    }
}
