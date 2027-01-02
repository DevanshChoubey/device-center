//! What a person can do with a button of a mouse while the app runs: press it, or hold it and move the mouse.

/// One way of using a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ButtonMove {
    /// Pressed, without moving the mouse.
    Press,
    /// Held while the mouse went up.
    Up,
    /// Held while the mouse went down.
    Down,
    /// Held while the mouse went left.
    Left,
    /// Held while the mouse went right.
    Right,
}

impl ButtonMove {
    /// All of them, as the pages list them.
    pub const ALL: [Self; 5] = [Self::Press, Self::Up, Self::Down, Self::Left, Self::Right];

    /// The word for it in files and on the command line.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Press => "press",
            Self::Up => "up",
            Self::Down => "down",
            Self::Left => "left",
            Self::Right => "right",
        }
    }

    /// The way of this word.
    #[must_use]
    pub fn of_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.word() == word)
    }

    /// Whether the mouse has to be moved, so that the movement must be told while the button is held.
    #[must_use]
    pub fn moves(self) -> bool {
        match self {
            Self::Press => false,
            Self::Up | Self::Down | Self::Left | Self::Right => true,
        }
    }
}
