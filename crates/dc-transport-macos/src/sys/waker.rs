//! Wakes the `dc-iobluetooth` run loop from any thread.

use objc2_core_foundation::{CFRetained, CFRunLoop, CFRunLoopSource};

/// A run loop and one of its sources; `wake` makes the loop run the source's perform callback.
pub(crate) struct Waker {
    run_loop: CFRetained<CFRunLoop>,
    source: CFRetained<CFRunLoopSource>,
}

// SAFETY: objc2-core-foundation 0.3.2 marks these types not thread-safe (thread_safety.rs:208),
// but Apple documents the Core Foundation run-loop functions as callable from any thread.
// derived-doc: https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/Multithreading/RunLoopManagement/RunLoopManagement.html
// (read 2026-11-30): "Thread Safety and Run Loop Objects" says the Core Foundation run-loop
// functions are generally thread-safe, and Listing 3-9 signals a source and wakes a run loop from
// another thread with exactly `CFRunLoopSourceSignal` and `CFRunLoopWakeUp`, which is all this
// type does. Signalling an invalidated source (after the thread exited) does nothing.
unsafe impl Send for Waker {}
// SAFETY: as above; `wake` takes `&self` and only calls those two functions.
unsafe impl Sync for Waker {}

impl Waker {
    /// Pairs a run loop with the source it runs.
    pub(crate) fn new(
        run_loop: CFRetained<CFRunLoop>,
        source: CFRetained<CFRunLoopSource>,
    ) -> Self {
        Self { run_loop, source }
    }

    /// Level-triggered wake: signals the source, then wakes the run loop.
    pub(crate) fn wake(&self) {
        self.source.signal();
        self.run_loop.wake_up();
    }
}
