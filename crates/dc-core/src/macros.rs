//! A macro: a few keys and buttons that are pressed one after the other.
//!
//! A step is always "press, let go, then wait". There is no step that only presses, so nothing can be left down: a
//! mouse that plays a macro by itself does not let go of a key that the macro forgot.
//!
//! What a macro presses is the person's own. `Debug` says how long it is and nothing of what is in it, so that it cannot
//! reach a log by accident.

use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::input_keys::{KeyStroke, MediaKey, MouseButton};

/// The most steps of a macro.
pub const MOST_STEPS: usize = 100;
/// The longest wait after a step, in milliseconds.
pub const MOST_WAIT_MS: u16 = 5_000;
/// How often a macro can be played at one press.
pub const MOST_TIMES: u8 = 20;
/// How long all of it can last, in milliseconds. One that is played while a button is held: one round of it.
pub const MOST_MS: u32 = 30_000;
/// How long a key is down, in milliseconds: more than one picture of a game, which else could miss it.
pub const HOLD_MS: u16 = 20;

/// What one step presses and lets go.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MacroPress {
    /// A key, with the modifiers held with it.
    Key(KeyStroke),
    /// A button of the mouse, or one step of its wheel.
    Mouse(MouseButton),
    /// A media key.
    Media(MediaKey),
}

impl fmt::Debug for MacroPress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("MacroPress")
    }
}

/// One step: it presses, lets go, and waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacroStep {
    /// What is pressed and let go.
    pub press: MacroPress,
    /// The wait afterwards, in milliseconds.
    pub wait_ms: u16,
}

/// How a macro is played when its button is pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MacroPlay {
    /// So many times, from 1 to [`MOST_TIMES`].
    Times(u8),
    /// Again and again while the button is held.
    WhileHeld,
}

/// Why these steps are no macro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum NoMacro {
    /// It has no step.
    #[error("a macro needs at least one key")]
    Empty,
    /// It has more than [`MOST_STEPS`].
    #[error("a macro can have at most {MOST_STEPS} keys")]
    TooManySteps,
    /// A wait is longer than [`MOST_WAIT_MS`].
    #[error("a wait can be at most {} s", MOST_WAIT_MS / 1_000)]
    Wait,
    /// It is not played, or more than [`MOST_TIMES`].
    #[error("a macro can be played 1 to {MOST_TIMES} times")]
    Times,
    /// It lasts longer than [`MOST_MS`].
    #[error("a macro can last at most {} s", MOST_MS / 1_000)]
    TooLong,
}

/// A macro within its limits.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Parts", into = "Parts")]
pub struct Macro {
    steps: Vec<MacroStep>,
    play: MacroPlay,
}

/// [`Macro`] in a file: what is read back in keeps the limits, too.
#[derive(Serialize, Deserialize)]
struct Parts {
    steps: Vec<MacroStep>,
    play: MacroPlay,
}

impl Macro {
    /// These steps, played like this.
    ///
    /// # Errors
    /// [`NoMacro`] when it is outside a limit.
    pub fn new(steps: Vec<MacroStep>, play: MacroPlay) -> Result<Self, NoMacro> {
        if steps.is_empty() {
            return Err(NoMacro::Empty);
        }
        if steps.len() > MOST_STEPS {
            return Err(NoMacro::TooManySteps);
        }
        if steps.iter().any(|s| s.wait_ms > MOST_WAIT_MS) {
            return Err(NoMacro::Wait);
        }
        if let MacroPlay::Times(times) = play
            && !(1..=MOST_TIMES).contains(&times)
        {
            return Err(NoMacro::Times);
        }
        let new = Self { steps, play };
        if new.lasts_ms() > MOST_MS {
            return Err(NoMacro::TooLong);
        }
        Ok(new)
    }

    /// Its steps, in order.
    #[must_use]
    pub fn steps(&self) -> &[MacroStep] {
        &self.steps
    }

    /// How it is played.
    #[must_use]
    pub fn play(&self) -> MacroPlay {
        self.play
    }

    /// How long it lasts, in milliseconds; while a button is held, one round of it.
    #[must_use]
    pub fn lasts_ms(&self) -> u32 {
        let step = |s: &MacroStep| u32::from(s.wait_ms).saturating_add(HOLD_MS.into());
        let round = self.steps.iter().map(step).fold(0, u32::saturating_add);
        round.saturating_mul(match self.play {
            MacroPlay::Times(times) => times.into(),
            MacroPlay::WhileHeld => 1,
        })
    }
}

impl fmt::Debug for Macro {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Macro")
            .field("steps", &self.steps.len())
            .finish_non_exhaustive()
    }
}

impl TryFrom<Parts> for Macro {
    type Error = NoMacro;

    fn try_from(parts: Parts) -> Result<Self, Self::Error> {
        Self::new(parts.steps, parts.play)
    }
}

impl From<Macro> for Parts {
    fn from(from: Macro) -> Self {
        Self {
            steps: from.steps,
            play: from.play,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(usage: u8, wait_ms: u16) -> MacroStep {
        MacroStep {
            press: MacroPress::Key(KeyStroke::new(0, usage).unwrap()),
            wait_ms,
        }
    }

    #[test]
    fn a_macro_keeps_its_limits() {
        let once = MacroPlay::Times(1);
        let of = |steps: Vec<MacroStep>, play| Macro::new(steps, play).map(|m| m.lasts_ms());
        assert_eq!(of(vec![key(4, 0)], once), Ok(20));
        assert_eq!(
            of(vec![key(4, 50), key(5, 30)], MacroPlay::Times(2)),
            Ok(240)
        );
        assert_eq!(of(vec![key(4, 50)], MacroPlay::WhileHeld), Ok(70));
        assert_eq!(of(Vec::new(), once), Err(NoMacro::Empty));
        assert_eq!(of(vec![key(4, 0); 100], once), Ok(2_000));
        assert_eq!(of(vec![key(4, 0); 101], once), Err(NoMacro::TooManySteps));
        assert_eq!(of(vec![key(4, 5_001)], once), Err(NoMacro::Wait));
        for times in [0, 21, 255] {
            assert_eq!(
                of(vec![key(4, 0)], MacroPlay::Times(times)),
                Err(NoMacro::Times)
            );
        }
        assert_eq!(of(vec![key(4, 5_000); 6], once), Err(NoMacro::TooLong));
        assert_eq!(
            of(vec![key(4, 5_000); 6], MacroPlay::WhileHeld),
            Err(NoMacro::TooLong)
        );
    }

    #[test]
    fn nothing_of_what_is_in_it_is_said_by_debug() {
        let one = Macro::new(vec![key(0x1D, 1234)], MacroPlay::Times(1)).unwrap();
        let other = Macro::new(vec![key(0x04, 0)], MacroPlay::WhileHeld).unwrap();
        assert_eq!(format!("{one:?}"), format!("{other:?}"));
        assert!(!format!("{:?}", one.steps()[0].press).contains("29"));
    }
}
