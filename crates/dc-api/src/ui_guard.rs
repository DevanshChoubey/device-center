//! A test seam for "the UI thread never blocks" (CLAUDE.md). A front end marks its per-frame
//! work with [`Frame::enter`]; every blocking call of this crate, and the front end's own, calls
//! [`may_block`] first. With the `test-seams` feature (on only in front-end tests) or in this
//! crate's own tests, a blocking call made inside a frame fails at once: no timing is involved.
//! Otherwise both are empty and nothing is kept.

#[cfg(any(test, feature = "test-seams"))]
thread_local! {
    /// Whether this thread is running a front end's frame.
    static IN_FRAME: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The current thread runs a front end's frame while this lives.
#[must_use = "the frame ends when this is dropped"]
#[derive(Debug)]
pub struct Frame {
    /// The mark before this frame, put back when it ends (frames can nest).
    #[cfg(any(test, feature = "test-seams"))]
    was: bool,
}

impl Frame {
    /// Marks the current thread as running a frame until the value is dropped.
    pub fn enter() -> Self {
        #[cfg(any(test, feature = "test-seams"))]
        return Self {
            was: IN_FRAME.with(|f| f.replace(true)),
        };
        #[cfg(not(any(test, feature = "test-seams")))]
        Self {}
    }
}

impl Drop for Frame {
    fn drop(&mut self) {
        #[cfg(any(test, feature = "test-seams"))]
        IN_FRAME.with(|f| f.set(self.was));
    }
}

/// Called by every blocking call before it blocks: `what` names it. Under the seam it fails
/// when the current thread runs a frame.
///
/// # Panics
/// Only under the seam (tests), inside a frame.
pub fn may_block(what: &str) {
    #[cfg(any(test, feature = "test-seams"))]
    assert!(
        !IN_FRAME.with(std::cell::Cell::get),
        "{what} blocks the UI thread: it was called inside a frame"
    );
    #[cfg(not(any(test, feature = "test-seams")))]
    let _ = what;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[should_panic(expected = "Ticket::wait blocks the UI thread")]
    fn a_blocking_call_inside_a_frame_fails() {
        let _frame = Frame::enter();
        let _ = crate::Ticket::ready(Ok(())).wait();
    }

    #[test]
    fn outside_a_frame_and_after_it_blocking_is_allowed() {
        may_block("before");
        {
            let _outer = Frame::enter();
            {
                let _inner = Frame::enter();
            }
            // Still inside the outer frame.
            assert!(std::panic::catch_unwind(|| may_block("inside")).is_err());
        }
        may_block("after");
    }
}
