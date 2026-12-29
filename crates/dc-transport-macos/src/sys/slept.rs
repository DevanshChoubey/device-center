//! How long this Mac slept since it was started.

use std::ffi::c_uint;
use std::time::Duration;

/// `CLOCK_MONOTONIC_RAW` of `time.h`: goes on while the system is asleep.
const ALL: c_uint = 4;
/// `CLOCK_UPTIME_RAW`: "does not increment while the system is asleep".
const AWAKE: c_uint = 8;

unsafe extern "C" {
    /// `clock_gettime(3)`: the time of a clock in nanoseconds, 0 on an error. Since macOS 10.12.
    fn clock_gettime_nsec_np(clock: c_uint) -> u64;
}

/// All sleep since the system was started; `None` when it does not say.
#[must_use]
pub fn slept_so_far() -> Option<Duration> {
    // SAFETY: it takes a number, reads a counter and gives a number back.
    let awake = unsafe { clock_gettime_nsec_np(AWAKE) };
    // SAFETY: as above.
    let all = unsafe { clock_gettime_nsec_np(ALL) };
    if awake == 0 || all == 0 {
        return None;
    }
    Some(Duration::from_nanos(all.saturating_sub(awake)))
}
