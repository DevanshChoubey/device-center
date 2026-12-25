//! Running the main thread's run loop for a program with no UI loop of its own (`dcx`).
//!
//! IOBluetooth delivers every callback on the main thread's run loop (observed: macOS 26, owner's
//! Mac, 2026-12-07: with `main` asleep nothing arrived, and an SDP completion fired as soon as
//! `main` ran `CFRunLoopRunInMode`). The app's main thread runs `NSApplication`; a command-line
//! program must run the loop itself, or no open, connect or SDP query ever completes.

use objc2_core_foundation::{CFRunLoop, CFRunLoopRunResult, kCFRunLoopDefaultMode};
use std::time::Duration;

/// How long one run of the loop lasts before it checks whether the work ended, in seconds.
const SLICE_SECONDS: f64 = 0.1;
/// The pause when the loop has no source yet (it then returns at once), so it does not spin.
const IDLE: Duration = Duration::from_millis(50);

/// Runs `work` on a new thread with `stack` bytes of stack while the calling thread, which must be the main thread, runs its
/// run loop; returns `work`'s result, or the panic it ended with.
///
/// # Errors
/// The worker's panic payload, or an I/O error message when the thread could not start.
pub fn run_with_main_loop<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
    stack: usize,
) -> std::thread::Result<T> {
    let worker = match std::thread::Builder::new()
        .name("dc-main-work".to_owned())
        .stack_size(stack)
        .spawn(work)
    {
        Ok(worker) => worker,
        Err(error) => return Err(Box::new(error.to_string())),
    };
    // SAFETY: reading the extern static `kCFRunLoopDefaultMode`, which is always initialised.
    let mode = unsafe { kCFRunLoopDefaultMode };
    while !worker.is_finished() {
        let result = CFRunLoop::run_in_mode(mode, SLICE_SECONDS, true);
        if result == CFRunLoopRunResult::Finished {
            std::thread::sleep(IDLE);
        }
    }
    worker.join()
}
