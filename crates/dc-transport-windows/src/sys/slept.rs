//! How long this computer slept since it was started.

use std::time::Duration;

use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::WindowsProgramming::QueryUnbiasedInterruptTime;

/// All sleep and hibernation since the system was started; `None` when it does not say.
///
/// The one count goes on while the computer sleeps, and the other "does not include time the system spends in sleep or hibernation" (Microsoft, `realtimeapiset.h`,
/// `QueryUnbiasedInterruptTime`; `sysinfoapi.h`, `GetTickCount64`, names it for "the time the system has spent in the working state").
#[must_use]
pub fn slept_so_far() -> Option<Duration> {
    let mut awake = 0_u64;
    // SAFETY: it writes one number to the place that is given, which is there until it returns.
    let said = unsafe { QueryUnbiasedInterruptTime(&raw mut awake) };
    if !said.as_bool() {
        return None;
    }
    // SAFETY: it takes nothing and only reads a counter.
    let all = unsafe { GetTickCount64() };
    // In units of 100 ns, and in milliseconds.
    let awake = Duration::from_millis(awake / 10_000);
    Some(Duration::from_millis(all).saturating_sub(awake))
}
