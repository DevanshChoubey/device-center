//! Which run loop hosts the IOBluetooth thread.
//!
//! `DC_MACOS_RUNLOOP=ns` selects [`RunLoopHost::NsRunLoopDefaultMode`]. The variable is a
//! diagnostic: it exists only so hardware gate HW-M0 can try the fallback without a rebuild.

/// The run loop the `dc-iobluetooth` thread enters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunLoopHost {
    /// `CFRunLoopRun` (the default).
    CfRunLoop,
    /// `[NSRunLoop runMode:beforeDate:]` in the default mode, looped until stopped.
    NsRunLoopDefaultMode,
}

/// Reads the `DC_MACOS_RUNLOOP` value: `Some("ns")` selects the `NSRunLoop`, anything else
/// (including `None`) the `CFRunLoop`.
#[must_use]
pub fn host_from_env(value: Option<&str>) -> RunLoopHost {
    match value {
        Some("ns") => RunLoopHost::NsRunLoopDefaultMode,
        Some(_) | None => RunLoopHost::CfRunLoop,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_loop_host_from_env() {
        // Behaviour defined here (review I7: the fallback is selectable without a rebuild).
        assert_eq!(host_from_env(None), RunLoopHost::CfRunLoop);
        assert_eq!(host_from_env(Some("ns")), RunLoopHost::NsRunLoopDefaultMode);
        assert_eq!(host_from_env(Some("main")), RunLoopHost::CfRunLoop);
    }
}
