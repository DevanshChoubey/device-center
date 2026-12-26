//! Keys that are played one after the other, and a text, as a person writes them.
//!
//! They say nothing about who plays them: the app, through the system, or a device that stores them. What a person types can
//! be a password, so `Debug` never shows a key, a wait or a letter.

use std::fmt;

use crate::input_keys::KeyStroke;

/// How long a key is held down, in milliseconds.
pub const HOLD_MS: u32 = 10;

/// One key of a sequence. It is pressed, let go, and then there is a wait.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Step {
    /// The key with what is held.
    pub key: KeyStroke,
    /// The wait after it, in milliseconds.
    pub wait_ms: u32,
}

/// Keys that are pressed one after the other.
#[derive(Clone, PartialEq, Eq)]
pub struct Sequence {
    /// The keys.
    pub steps: Vec<Step>,
    /// How often all of it is played.
    pub times: u8,
}

impl fmt::Debug for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("<a key>")
    }
}

impl fmt::Debug for Sequence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "<{} keys, {} times>", self.steps.len(), self.times)
    }
}

impl Sequence {
    /// How long it lasts, in milliseconds.
    #[must_use]
    pub fn lasts_ms(&self) -> u32 {
        let once = self.steps.iter().fold(0_u32, |sum, step| {
            sum.saturating_add(HOLD_MS).saturating_add(step.wait_ms)
        });
        once.saturating_mul(self.times.into())
    }
}

/// A text, a program, an argument, a path or an address. `Debug` says only how long it is.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct Private(String);

impl Private {
    /// Wraps `text`.
    #[must_use]
    pub fn new(text: String) -> Self {
        Self(text)
    }

    /// The text itself: for its page, its file and for doing the action. Never for a log or an error.
    #[must_use]
    pub fn reveal(&self) -> &str {
        &self.0
    }

    /// How many letters it has.
    #[must_use]
    pub fn letters(&self) -> usize {
        self.0.chars().count()
    }
}

impl fmt::Debug for Private {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "<{} letters>", self.letters())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_never_in_debug_output() {
        let text = Private::new("correct horse".to_owned());
        assert_eq!(format!("{text:?}"), "<13 letters>");
    }

    #[test]
    fn a_sequence_tells_only_its_size() {
        let steps = Vec::new();
        let none = Sequence { steps, times: 20 };
        assert_eq!(none.lasts_ms(), 0);
        assert_eq!(format!("{none:?}"), "<0 keys, 20 times>");
    }
}
