//! Timestamps and the injectable clock (rule C6: the clock is passed in, never global).

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// A point in time, in milliseconds since the Unix epoch.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct Timestamp(i64);

impl Timestamp {
    /// Builds a timestamp from milliseconds since the Unix epoch.
    pub fn from_millis(ms: i64) -> Self {
        Self(ms)
    }

    /// Milliseconds since the Unix epoch.
    pub fn as_millis(self) -> i64 {
        self.0
    }
}

#[derive(Clone)]
enum Source {
    System,
    Fixed(Arc<AtomicI64>),
    Custom(Arc<dyn Fn() -> Timestamp + Send + Sync>),
}

/// A source of the current time. Cloning a fixed clock shares its time.
#[derive(Clone)]
pub struct Clock(Source);

impl fmt::Debug for Clock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Source::System => f.write_str("Clock::System"),
            Source::Fixed(t) => write!(f, "Clock::Fixed({})", t.load(Ordering::Relaxed)),
            Source::Custom(_) => f.write_str("Clock::Source"),
        }
    }
}

impl Clock {
    /// The operating system's wall clock.
    pub fn system() -> Self {
        Self(Source::System)
    }

    /// A clock that stays at `start` until [`Clock::advance`] moves it. For tests.
    pub fn fixed(start: Timestamp) -> Self {
        Self(Source::Fixed(Arc::new(AtomicI64::new(start.0))))
    }

    /// A clock that asks `source` for the time, e.g. tokio's paused time in async tests.
    pub fn from_source(source: Arc<dyn Fn() -> Timestamp + Send + Sync>) -> Self {
        Self(Source::Custom(source))
    }

    /// The current time.
    pub fn now(&self) -> Timestamp {
        match &self.0 {
            Source::System => system_now(),
            Source::Fixed(t) => Timestamp(t.load(Ordering::Relaxed)),
            Source::Custom(f) => f(),
        }
    }

    /// Moves a fixed clock forward by `ms`. Does nothing on a system or source clock.
    pub fn advance(&self, ms: i64) {
        match &self.0 {
            Source::Fixed(t) => {
                t.fetch_add(ms, Ordering::Relaxed);
            }
            Source::System | Source::Custom(_) => {}
        }
    }
}

fn system_now() -> Timestamp {
    let ms = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => i64::try_from(d.as_millis()).unwrap_or(i64::MAX),
        Err(e) => i64::try_from(e.duration().as_millis()).map_or(i64::MIN, i64::wrapping_neg),
    };
    Timestamp(ms)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn fixed_clock_advances_shared() {
        let c = Clock::fixed(Timestamp::from_millis(0));
        let d = c.clone();
        c.advance(250);
        assert_eq!(d.now(), Timestamp::from_millis(250));
    }

    #[test]
    fn from_source_reads_the_source_and_ignores_advance() {
        let c = Clock::from_source(Arc::new(|| Timestamp::from_millis(42)));
        c.advance(1000);
        assert_eq!(c.now(), Timestamp::from_millis(42));
    }

    #[test]
    fn system_clock_is_after_2020_and_ignores_advance() {
        let c = Clock::system();
        c.advance(1_000_000_000);
        assert!(c.now() > Timestamp::from_millis(1_577_836_800_000));
    }
}
