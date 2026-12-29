//! What is known of Corsair's special mode on a headset or mouse that takes a change only there, and when no visit is made.

use std::time::{Duration, Instant};

use dc_core::Timestamp;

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
    /// This computer woke up a moment ago.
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
pub(crate) const WOKE: &str = "this computer woke up a moment ago. Try again in half a minute";

/// How long after waking up no visit is made.
const REST: Duration = Duration::from_secs(30);
/// A look that comes this much too late means that the computer slept.
const SLEPT: Duration = Duration::from_secs(15);

/// Notices that the computer slept. The clock of the programs stands still meanwhile on Linux and macOS, and the time of day does not; on
/// Windows both go on, so that a look comes much too late.
#[derive(Debug, Default)]
pub(crate) struct Wakes {
    last: Option<(Instant, Timestamp)>,
    woke: Option<Instant>,
}

impl Wakes {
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
        self.last = Some((at, now));
    }

    /// Whether it woke up a moment ago.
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
}
