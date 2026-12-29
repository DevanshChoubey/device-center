use std::time::Duration;

#[repr(C)]
struct Timebase {
    numer: u32,
    denom: u32,
}

unsafe extern "C" {
    fn mach_timebase_info(info: *mut Timebase) -> i32;
    fn mach_absolute_time() -> u64;
    fn mach_continuous_time() -> u64;
}

/// The awake-only clock before and after the sleep-inclusive clock, all in the same units. The
/// two awake-only samples bound timing error when detecting sleep between observations.
/// <https://developer.apple.com/documentation/kernel/mach>
pub fn wake_clocks() -> Option<(Duration, Duration, Duration)> {
    let mut scale = Timebase { numer: 0, denom: 0 };
    // SAFETY: scale is an initialized, correctly aligned Mach timebase info output buffer.
    if unsafe { mach_timebase_info(&raw mut scale) } != 0 || scale.numer == 0 {
        return None;
    }
    // SAFETY: the Mach clock functions have no arguments and require no initialization.
    let before = unsafe { mach_absolute_time() };
    // SAFETY: the Mach clock functions have no arguments and require no initialization.
    let elapsed = unsafe { mach_continuous_time() };
    // SAFETY: the Mach clock functions have no arguments and require no initialization.
    let after = unsafe { mach_absolute_time() };
    let nanos = |value: u64| {
        let value = u128::from(value).checked_mul(u128::from(scale.numer))?;
        let value = value.checked_div(u128::from(scale.denom))?;
        Some(Duration::from_nanos(u64::try_from(value).ok()?))
    };
    Some((nanos(before)?, nanos(elapsed)?, nanos(after)?))
}
