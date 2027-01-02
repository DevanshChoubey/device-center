//! Battery level and the part of a device a reading belongs to.

use crate::reading::Reading;

/// A percentage from 0 to 100.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
#[serde(into = "u8", try_from = "u8")]
pub struct Percent(u8);

impl Percent {
    /// `None` when `value` is above 100.
    pub fn new(value: u8) -> Option<Percent> {
        (value <= 100).then_some(Percent(value))
    }

    /// The value, 0 to 100.
    pub fn get(self) -> u8 {
        self.0
    }
}

impl From<Percent> for u8 {
    fn from(p: Percent) -> u8 {
        p.0
    }
}

impl TryFrom<u8> for Percent {
    type Error = &'static str;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::new(value).ok_or("a percentage above 100")
    }
}

/// A battery level. An unknown level is a missing reading, never 0%.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Battery {
    /// Charge level.
    pub percent: Percent,
    /// Whether it is charging, if the device says.
    pub charging: Option<bool>,
}

/// A separately reported piece of a device.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Part {
    /// A device without parts, such as headphones or a watch.
    Single,
    /// Left earbud.
    Left,
    /// Right earbud.
    Right,
    /// Charging case.
    Case,
    /// One of two earbuds, where the device's report does not tell which ear it is: the first it lists.
    FirstEarbud,
    /// The other one.
    SecondEarbud,
}

/// A reading tagged with the part it belongs to.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PartReading<T> {
    /// Which part.
    pub part: Part,
    /// Its reading.
    pub reading: Reading<T>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_rejects_above_100() {
        assert!(Percent::new(101).is_none());
        assert_eq!(Percent::new(100).map(Percent::get), Some(100));
        assert_eq!(Percent::new(0).map(Percent::get), Some(0));
    }
}
