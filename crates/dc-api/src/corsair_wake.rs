//! Corsair changes are held for 30 seconds after the computer wakes.

use std::time::Duration;

use crate::ApiError;

const HOLD: Duration = Duration::from_secs(30);

/// Owned by one USB worker. Recorded devices never consult this computer's power state.
pub(crate) enum WakeGuard {
    System(SystemWake),
    #[cfg(any(test, feature = "testing"))]
    Replay,
}

impl WakeGuard {
    pub(crate) fn system() -> Self {
        Self::System(SystemWake {
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            last: None,
        })
    }

    pub(crate) fn for_service(recorded: bool) -> Self {
        #[cfg(any(test, feature = "testing"))]
        if recorded {
            return Self::replay();
        }
        let _ = recorded;
        Self::system()
    }

    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn replay() -> Self {
        Self::Replay
    }

    pub(crate) fn observe(&mut self) {
        // Only the systems without an exact timestamp benefit from observing between writes.
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        match self {
            Self::System(wake) => {
                let _ = wake.age();
            }
            #[cfg(any(test, feature = "testing"))]
            Self::Replay => {}
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        let _ = self;
    }

    pub(crate) fn check(&mut self) -> Result<(), ApiError> {
        match self {
            Self::System(wake) => allow(wake.age()),
            #[cfg(any(test, feature = "testing"))]
            Self::Replay => Ok(()),
        }
    }
}

fn allow(age: Option<Duration>) -> Result<(), ApiError> {
    let age = age.ok_or(ApiError::CorsairWakeUnavailable)?;
    let remaining = HOLD.saturating_sub(age);
    if remaining.is_zero() {
        Ok(())
    } else {
        Err(ApiError::CorsairCoolingDown { remaining })
    }
}

pub(crate) struct SystemWake {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    last: Option<(Sample, Duration)>,
}

impl SystemWake {
    #[cfg(windows)]
    fn age(&mut self) -> Option<Duration> {
        let _ = self;
        dc_desktop_windows::wake_age()
    }

    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    fn age(&mut self) -> Option<Duration> {
        let _ = self;
        None
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    fn age(&mut self) -> Option<Duration> {
        let sample = sample();
        let last = self.last.take();
        let sample = sample?;
        let (reference, since) = awake_since(last, sample);
        self.last = Some((reference, since));
        sample.awake.checked_sub(since)
    }
}

#[cfg(any(test, target_os = "linux", target_os = "macos"))]
#[derive(Clone, Copy)]
struct Sample {
    awake: Duration,
    // The readings bracket the sleep-inclusive clock to bound sampling error.
    slept_min: Duration,
    slept_max: Duration,
    suspend_count: Option<u64>,
}

#[cfg(any(test, target_os = "linux", target_os = "macos"))]
fn awake_since(last: Option<(Sample, Duration)>, mut now: Sample) -> (Sample, Duration) {
    match last {
        Some((previous, since))
            if previous.awake <= now.awake
                && previous.suspend_count == now.suspend_count
                && previous.slept_min <= now.slept_max
                && now.slept_min <= previous.slept_max =>
        {
            now.slept_min = now.slept_min.max(previous.slept_min);
            now.slept_max = now.slept_max.min(previous.slept_max);
            (now, since)
        }
        // The actual last wake is unknown. Start a full quiet period at first observation.
        Some(_) | None => (now, now.awake),
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn sample() -> Option<Sample> {
    #[cfg(target_os = "linux")]
    let (before, elapsed, awake, suspend_count) = {
        use rustix::time::{ClockId, clock_gettime};

        fn read(clock: ClockId) -> Option<Duration> {
            let t = clock_gettime(clock);
            Some(Duration::new(
                u64::try_from(t.tv_sec).ok()?,
                u32::try_from(t.tv_nsec).ok()?,
            ))
        }

        // The kernel count also detects very short suspends whose offset may be inside the
        // sampling interval. Older kernels and sandboxes may only expose the clocks.
        let suspend_count = std::fs::read_to_string("/sys/power/suspend_stats/success")
            .ok()
            .and_then(|count| count.trim().parse().ok());
        (
            read(ClockId::Monotonic)?,
            read(ClockId::Boottime)?,
            read(ClockId::Monotonic)?,
            suspend_count,
        )
    };
    #[cfg(target_os = "macos")]
    let (before, elapsed, awake, suspend_count) = {
        let (before, elapsed, awake) = dc_desktop_macos::wake_clocks()?;
        (before, elapsed, awake, None)
    };
    awake.checked_sub(before)?;
    Some(Sample {
        awake,
        slept_min: elapsed.saturating_sub(awake),
        slept_max: elapsed.checked_sub(before)?,
        suspend_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(awake: u64, slept: u64, count: u64) -> Sample {
        Sample {
            awake: Duration::from_secs(awake),
            slept_min: Duration::from_secs(slept),
            slept_max: Duration::from_secs(slept),
            suspend_count: Some(count),
        }
    }

    #[test]
    fn starts_with_a_quiet_period_even_if_the_last_resume_is_unknown() {
        let launch = reading(300, 6, 1);
        assert_eq!(awake_since(None, launch).1, launch.awake);
        assert_eq!(
            allow(Some(Duration::from_secs(29))),
            Err(ApiError::CorsairCoolingDown {
                remaining: Duration::from_secs(1)
            })
        );
        assert_eq!(allow(Some(HOLD)), Ok(()));
        assert_eq!(allow(None), Err(ApiError::CorsairWakeUnavailable));
    }

    #[test]
    fn another_resume_restarts_the_quiet_period_even_for_a_short_sleep() {
        let initial = reading(300, 6, 1);
        let later = reading(360, 6, 1);
        assert_eq!(
            awake_since(Some((initial, initial.awake)), later).1,
            initial.awake
        );
        let resumed = reading(361, 6, 2);
        assert_eq!(
            awake_since(Some((later, initial.awake)), resumed).1,
            resumed.awake
        );
        let slewed = reading(365, 60, 2);
        assert_eq!(
            awake_since(Some((resumed, resumed.awake)), slewed).1,
            slewed.awake
        );
    }
}
