//! What an action does with the pointer of the computer: a click, turning the wheel, or a way to go.
//!
//! It is about the computer only. What the buttons of a device do is [`crate::input_keys`].

/// The most clicks, and steps of the wheel, of one action.
pub const MOST_TIMES: u8 = 20;
/// The farthest that one action moves the pointer, each way.
pub const FARTHEST: i16 = 2_000;

/// A button that is clicked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClickButton {
    /// The left one.
    Left,
    /// The wheel, pressed.
    Middle,
    /// The right one.
    Right,
}

impl ClickButton {
    /// All of them, as a page shows them.
    pub const ALL: [Self; 3] = [Self::Left, Self::Middle, Self::Right];
}

/// Which way the wheel turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WheelWay {
    /// To the top of a page.
    Up,
    /// To its end.
    Down,
    /// To its left side.
    Left,
    /// To its right side.
    Right,
}

impl WheelWay {
    /// All of them, as a page shows them.
    pub const ALL: [Self; 4] = [Self::Up, Self::Down, Self::Left, Self::Right];
}

/// What an action does with the pointer. It always has an end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerWork {
    /// It clicks where the pointer is, 1 to [`MOST_TIMES`] times.
    Click(ClickButton, u8),
    /// It turns the wheel by 1 to [`MOST_TIMES`] steps.
    Wheel(WheelWay, u8),
    /// It moves the pointer from where it is: to the right and down, or with a minus to the left and up. Not further than [`FARTHEST`].
    Move {
        /// To the right.
        right: i16,
        /// Down.
        down: i16,
    },
}

/// One part of it, for the system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerStep {
    /// Presses this button, and lets it go.
    Click(ClickButton),
    /// One step of the wheel.
    Wheel(WheelWay),
    /// The whole way, to the right and down.
    Move(i16, i16),
}

impl PointerWork {
    /// Whether it does something, and not more than one action may.
    #[must_use]
    pub fn is_allowed(self) -> bool {
        match self {
            Self::Click(_, times) | Self::Wheel(_, times) => (1..=MOST_TIMES).contains(&times),
            Self::Move { right, down } => {
                let near = |way: i16| way.unsigned_abs() <= FARTHEST.unsigned_abs();
                (right, down) != (0, 0) && near(right) && near(down)
            }
        }
    }

    /// Its parts: which, and how many times. `None` for what is not allowed.
    #[must_use]
    pub fn steps(self) -> Option<(PointerStep, u8)> {
        self.is_allowed().then_some(match self {
            Self::Click(button, times) => (PointerStep::Click(button), times),
            Self::Wheel(way, times) => (PointerStep::Wheel(way), times),
            Self::Move { right, down } => (PointerStep::Move(right, down), 1),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_has_an_end_and_does_something() {
        let click = |times| PointerWork::Click(ClickButton::Left, times);
        let wheel = |times| PointerWork::Wheel(WheelWay::Down, times);
        let to = |right, down| PointerWork::Move { right, down };
        for good in [click(1), click(20), wheel(20), to(0, -2_000), to(2_000, 1)] {
            assert!(good.is_allowed() && good.steps().is_some(), "{good:?}");
        }
        let far = to(2_001, 0);
        for bad in [
            click(0),
            click(21),
            wheel(0),
            wheel(255),
            to(0, 0),
            far,
            to(0, i16::MIN),
        ] {
            assert_eq!(bad.steps(), None, "{bad:?}");
        }
        assert_eq!(to(-5, 7).steps(), Some((PointerStep::Move(-5, 7), 1)));
    }
}
