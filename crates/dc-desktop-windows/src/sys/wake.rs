use std::time::Duration;

use windows::Win32::System::Power::{CallNtPowerInformation, LastWakeTime};
use windows::Win32::System::WindowsProgramming::QueryInterruptTimePrecise;

/// Time since the kernel last resumed. Zero in the wake slot means there has been no resume
/// since boot, so uptime is used in that case.
///
/// The two readings use the interrupt clock's 100 ns ticks, independent of wall-clock
/// corrections. <https://learn.microsoft.com/en-us/windows/win32/api/powerbase/nf-powerbase-callntpowerinformation>
pub fn wake_age() -> Option<Duration> {
    // SAFETY: the interrupt clock query has no arguments and needs no initialization.
    let now = unsafe { QueryInterruptTimePrecise() };
    let mut wake = 0u64;
    // SAFETY: LastWakeTime takes no input and writes one ULONGLONG through this aligned pointer.
    let status =
        unsafe { CallNtPowerInformation(LastWakeTime, None, 0, Some((&raw mut wake).cast()), 8) };
    if status.0 != 0 {
        return None;
    }
    let ticks = now.checked_sub(wake)?;
    Some(Duration::from_nanos(ticks.checked_mul(100)?))
}
