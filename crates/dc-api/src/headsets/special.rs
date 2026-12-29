//! What is known of Corsair's special mode on a headset or mouse that takes a change only there, and when no visit is made.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use dc_core::Timestamp;

use crate::input_devices::whole;

/// Where such a device stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpecialMode {
    /// It needs none: every device but one headset and one mouse.
    Never,
    /// It is in its own mode as far as is known, and a change can be made.
    Before,
    /// It is owed the way back and did not say that it is back.
    Owed,
    /// The same, and it was plugged in again since: a mouse whose battery kept it running.
    StillOwed,
    /// The way back was owed, and it is back.
    Back,
    /// Another program had it in that mode when a change was asked for, and still has it.
    AnotherProgram,
    /// This computer woke up a moment ago, or may have: a program that has just started cannot always tell.
    JustWoke,
    /// There is no place for the note about the way back, or it cannot be read.
    NoNote,
}

impl SpecialMode {
    /// Whether a change can be asked for now. Without a place for the note it can, and the answer says why nothing was sent.
    #[must_use]
    pub const fn takes_a_change(self) -> bool {
        matches!(self, Self::Never | Self::Before | Self::Back | Self::NoNote)
    }

    /// Where it stands when this computer woke up a moment ago, or did not.
    pub(crate) const fn after_waking(self, woke: bool) -> Self {
        match self {
            Self::Before | Self::Back | Self::AnotherProgram if woke => Self::JustWoke,
            Self::JustWoke if !woke => Self::Before,
            Self::Never
            | Self::Before
            | Self::Back
            | Self::AnotherProgram
            | Self::JustWoke
            | Self::Owed
            | Self::StillOwed
            | Self::NoNote => self,
        }
    }
}

pub(crate) const NO_NOTE: &str = "nothing was sent, because Device Center must first save a note on this computer, and that failed";
pub(crate) const BUSY: &str = "nothing was sent, because another Device Center, the app or dcx, is changing a Corsair device now";
pub(super) const NO_ANSWER: &str =
    "nothing was sent, because the headset did not say what it has now";
pub(super) const ANOTHER: &str = "nothing was sent, because another program has this headset in Corsair's special mode. Close iCUE, OpenLinkHub or \
                                  ckb-next, then try again";
pub(super) const OWED: &str = "it may still be in Corsair's special mode. Turn it off and on again if its buttons or lights behave oddly";
/// Why no visit is made in the first half minute after waking up. It ends by itself.
pub const JUST_WOKE: &str =
    "this computer may have woken up a moment ago. Try again in half a minute";

/// How long after waking up no visit is made.
const REST: Duration = Duration::from_secs(30);
/// A look that comes this much too late means that the computer slept.
const SLEPT: Duration = Duration::from_secs(15);

/// Two counts of the same sleep are never further apart than this, and no sleep is that short.
const SAME: Duration = Duration::from_millis(500);
/// The sleep that was seen, for the next program that starts.
const FILE: &str = "last-sleep.json";

/// How long the computer slept since it was started; `None` when it does not say.
pub(crate) type Slept = fn() -> Option<Duration>;

/// Notices that the computer slept.
///
/// The system says how long it slept in all ([`dc_transport::slept_so_far`]), but not when. So what it said half a minute after the last sleep is
/// kept on the disk. A program that starts and finds the same number there knows that there was no sleep since; with another one it takes it that the
/// computer woke up just now, and waits.
///
/// Beside that it looks at the clocks: that of the programs stands still meanwhile on Linux and macOS, and the time of day does not; on Windows both
/// go on, so that a look comes much too late.
#[derive(Debug, Default)]
pub(crate) struct Wakes {
    /// `None` for a recording and for tests: there is no sleep then but what the clocks tell.
    slept: Option<Slept>,
    /// The sleep that is known to be over.
    known: Option<Duration>,
    /// Where it is kept.
    dir: Option<PathBuf>,
    last: Option<(Instant, Timestamp)>,
    woke: Option<Instant>,
}

impl Wakes {
    /// For the devices of this computer.
    pub(crate) fn told_by(slept: Slept) -> Self {
        Self {
            slept: Some(slept),
            ..Self::default()
        }
    }

    /// What is known is kept in this folder, also by other programs. Before the first look, or to be looked at again.
    pub(crate) fn keep_in(&mut self, dir: &Path) {
        self.dir = Some(dir.to_owned());
        let kept = whole::read(dir, FILE).ok().flatten();
        let kept = kept.and_then(|bytes| serde_json::from_slice::<u64>(&bytes).ok());
        let Some(kept) = kept.map(Duration::from_millis) else {
            return;
        };
        let now = self.slept.and_then(|slept| slept());
        if now.is_some_and(|now| now.abs_diff(kept) < SAME) {
            (self.known, self.woke) = (Some(kept), None);
        }
    }

    /// Looks at the clocks; `rest` is the longest time between two looks.
    pub(crate) fn look(&mut self, at: Instant, now: Timestamp, rest: Duration) {
        if let Some((last, then)) = self.last {
            let gone = at.saturating_duration_since(last);
            let day = now.as_millis().saturating_sub(then.as_millis());
            let day = Duration::from_millis(u64::try_from(day).unwrap_or(0));
            if gone > rest.saturating_add(SLEPT) || day > gone.saturating_add(SLEPT) {
                self.woke = Some(at);
            }
        }
        let first = self.last.is_none();
        self.last = Some((at, now));
        let Some(slept) = self.slept else { return };
        match slept() {
            // It never slept since it was started.
            Some(slept) if slept < SAME => self.known = Some(slept),
            Some(slept) => {
                if self.known.is_none_or(|known| slept.abs_diff(known) >= SAME) {
                    self.woke = Some(at);
                    self.known = Some(slept);
                }
            }
            None if first => self.woke = Some(at),
            None => {}
        }
    }

    /// Keeps what is known now, once the last sleep is over for long enough. Only for a computer with a device that needs it.
    pub(crate) fn remember(&self, at: Instant) {
        let (Some(dir), Some(known)) = (&self.dir, self.known) else {
            return;
        };
        if known < SAME || self.just_now(at) {
            return;
        }
        let Ok(bytes) = serde_json::to_vec(&u64::try_from(known.as_millis()).unwrap_or(0)) else {
            return;
        };
        let kept = whole::read(dir, FILE).ok().flatten();
        if kept.as_deref() != Some(&*bytes)
            && let Err(failure) = whole::write(dir, FILE, &bytes)
        {
            tracing::debug!(?failure, "the last sleep was not kept");
        }
    }

    /// Whether it woke up a moment ago, or may have.
    pub(crate) fn just_now(&self, at: Instant) -> bool {
        self.woke
            .is_some_and(|woke| at.saturating_duration_since(woke) < REST)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_waits_after_waking_and_one_that_is_owed_stays_so() {
        for before in [SpecialMode::Before, SpecialMode::Back] {
            let woke = before.after_waking(true);
            assert_eq!(woke, SpecialMode::JustWoke);
            assert!(!woke.takes_a_change());
            assert_eq!(woke.after_waking(false), SpecialMode::Before);
        }
        for same in [
            SpecialMode::Never,
            SpecialMode::Owed,
            SpecialMode::StillOwed,
            SpecialMode::NoNote,
        ] {
            assert_eq!(same.after_waking(true), same);
        }
    }

    #[test]
    fn a_computer_that_slept_is_noticed_on_every_system() {
        let start = Instant::now();
        let at = |secs: u64| start + Duration::from_secs(secs);
        let day = |secs: i64| Timestamp::from_millis(1_797_900_000_000 + secs * 1000);
        let rest = Duration::from_secs(5);
        let mut wakes = Wakes::default();
        // Ordinary looks, one of them late.
        for (clock, time) in [(0, 0), (5, 5), (17, 17)] {
            wakes.look(at(clock), day(time), rest);
            assert!(!wakes.just_now(at(clock)));
        }
        // Linux and macOS: one hour of the day in five seconds.
        wakes.look(at(22), day(3622), rest);
        assert!(wakes.just_now(at(22)) && wakes.just_now(at(51)));
        assert!(!wakes.just_now(at(52)));
        // Windows: both clocks go on.
        let mut wakes = Wakes::default();
        wakes.look(at(0), day(0), rest);
        wakes.look(at(3600), day(3600), rest);
        assert!(wakes.just_now(at(3600)));
        // The time of day set back is no sleep.
        let mut wakes = Wakes::default();
        wakes.look(at(0), day(0), rest);
        wakes.look(at(5), day(-9000), rest);
        assert!(!wakes.just_now(at(5)));
    }

    thread_local! {
        static SLEPT_SO_FAR: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
    }

    fn slept() -> Option<Duration> {
        SLEPT_SO_FAR.get().map(Duration::from_secs)
    }

    /// A program that starts now: whether it takes it that the computer woke up a moment ago.
    fn starts(dir: &Path, at: Instant) -> Wakes {
        let mut wakes = Wakes::told_by(slept);
        wakes.keep_in(dir);
        wakes.look(at, Timestamp::from_millis(0), Duration::from_secs(5));
        wakes
    }

    #[test]
    fn a_program_that_starts_right_after_waking_waits_and_a_later_one_does_not() {
        let dir = tempfile::tempdir().unwrap();
        let start = Instant::now();
        let at = |secs: u64| start + Duration::from_secs(secs);
        // It never slept.
        SLEPT_SO_FAR.set(Some(0));
        assert!(!starts(dir.path(), at(0)).just_now(at(0)));
        // It slept an hour. Nobody knows when.
        SLEPT_SO_FAR.set(Some(3600));
        let mut first = starts(dir.path(), at(5));
        assert!(first.just_now(at(5)));
        // What is not over for half a minute is not kept, so another program waits, too.
        first.remember(at(20));
        assert!(starts(dir.path(), at(21)).just_now(at(21)));
        assert!(!first.just_now(at(35)));
        first.remember(at(35));
        assert!(!starts(dir.path(), at(36)).just_now(at(36)));
        // And once more, also for a program that runs all the time.
        SLEPT_SO_FAR.set(Some(3700));
        assert!(starts(dir.path(), at(40)).just_now(at(40)));
        first.look(
            at(40),
            Timestamp::from_millis(35_000),
            Duration::from_secs(5),
        );
        assert!(first.just_now(at(40)));
    }

    #[test]
    fn a_system_that_does_not_say_how_long_it_slept_costs_half_a_minute_at_the_start() {
        let dir = tempfile::tempdir().unwrap();
        SLEPT_SO_FAR.set(None);
        let start = Instant::now();
        let mut wakes = starts(dir.path(), start);
        assert!(wakes.just_now(start));
        let later = start + Duration::from_secs(5);
        wakes.look(later, Timestamp::from_millis(5000), Duration::from_secs(5));
        assert!(wakes.just_now(start + Duration::from_secs(29)));
        assert!(!wakes.just_now(start + Duration::from_secs(30)));
        // Without a folder, or with something else in the file, nobody knows either.
        SLEPT_SO_FAR.set(Some(60));
        std::fs::write(dir.path().join(FILE), b"soon").unwrap();
        assert!(starts(dir.path(), start).just_now(start));
    }
}
