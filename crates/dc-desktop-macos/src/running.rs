//! The programs that run: `NSWorkspace`'s list, which has the apps and not the helpers of the system. The calls are in
//! `src/sys/running.rs`; not reached by tests (rule E5), the hardware checklist covers them.
// derived-doc: <https://developer.apple.com/documentation/appkit/nsworkspace/runningapplications>, read 2026-12-27. The list
// changes only while the main run loop runs, as it does in the app; `NSRunningApplication` is thread safe.

#[cfg(target_os = "macos")]
pub use crate::sys::running::programs;
