//! Settings that only a few models have. Their names, words and values are here once, for every front end.

use serde::{Deserialize, Serialize};

/// A setting that only a few models have. Its value is a number ([`More::form`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum More {
    /// After how many seconds without a key the light of a keyboard gets darker while it runs on its battery; 0 is never.
    DimOnBattery,
    /// Whether two presses of a key are told apart as is best for typing, and not for games.
    TunedPresses,
    /// What the dial of a keyboard does.
    Dial,
    /// Which of the DPI stages a mouse uses, counted from 0. Only of one whose stages themselves are not known here.
    StageInUse,
}

/// What the values of a setting are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoreForm {
    /// 0 is off and 1 is on.
    Switch,
    /// One of these, by its place: a word for programs, and its name.
    OneOf(&'static [(&'static str, &'static str)]),
    /// Seconds, of which only whole minutes are offered; 0 is never.
    Seconds,
}

/// What a dial can do, in the order the keyboard counts it.
const DIAL: &[(&str, &str)] = &[
    ("volume", "Volume"),
    ("tracks", "Next and previous track"),
    ("screen", "Brightness of its screen"),
    ("light", "Brightness of its light"),
    ("programs", "Switch programs"),
    ("zoom", "Zoom"),
    ("within-track", "Move within a track"),
    ("scroll", "Scroll up and down"),
    ("scroll-sideways", "Scroll sideways"),
];

/// The stages of a mouse, by their number.
const STAGES: &[(&str, &str)] = &[("1", "1"), ("2", "2"), ("3", "3"), ("4", "4"), ("5", "5")];

impl More {
    /// Every one of them.
    pub const ALL: [Self; 4] = [
        Self::DimOnBattery,
        Self::TunedPresses,
        Self::Dial,
        Self::StageInUse,
    ];

    /// What it is called, as a title.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::DimOnBattery => "Light gets darker, on the battery",
            Self::TunedPresses => "Key presses made for typing",
            Self::Dial => "What the dial does",
            Self::StageInUse => "Stage in use",
        }
    }

    /// The same within a sentence.
    #[must_use]
    pub const fn within(self) -> &'static str {
        match self {
            Self::DimOnBattery => "when the light gets darker on the battery",
            Self::TunedPresses => "key presses made for typing",
            Self::Dial => "what the dial does",
            Self::StageInUse => "DPI stage in use",
        }
    }

    /// Its word for programs.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::DimOnBattery => "dim-on-battery",
            Self::TunedPresses => "typing-presses",
            Self::Dial => "dial",
            Self::StageInUse => "stage",
        }
    }

    /// The one with this word.
    #[must_use]
    pub fn of_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.word() == word)
    }

    /// What more there is to know about it, for the page of the device.
    #[must_use]
    pub const fn about(self) -> &'static str {
        match self {
            Self::DimOnBattery => "When no key was pressed for this long",
            Self::TunedPresses => "Off: as fast as games need it",
            Self::Dial => "When you turn it or press it",
            Self::StageInUse => "The stages themselves are set in Corsair's app",
        }
    }

    /// What its values are.
    #[must_use]
    pub const fn form(self) -> MoreForm {
        match self {
            Self::DimOnBattery => MoreForm::Seconds,
            Self::TunedPresses => MoreForm::Switch,
            Self::Dial => MoreForm::OneOf(DIAL),
            Self::StageInUse => MoreForm::OneOf(STAGES),
        }
    }

    /// The word of a value for programs, as [`More::value_of`] takes it.
    #[must_use]
    pub fn value_word(self, value: u16) -> String {
        match self.form() {
            MoreForm::Switch => if value == 0 { "off" } else { "on" }.to_owned(),
            MoreForm::OneOf(all) => {
                let one = all.get(usize::from(value));
                one.map_or_else(|| value.to_string(), |(word, _)| (*word).to_owned())
            }
            MoreForm::Seconds if value == 0 => "never".to_owned(),
            MoreForm::Seconds => value.to_string(),
        }
    }

    /// The value with this word.
    #[must_use]
    pub fn value_of(self, word: &str) -> Option<u16> {
        match self.form() {
            MoreForm::Switch => match word {
                "on" => Some(1),
                "off" => Some(0),
                _ => None,
            },
            MoreForm::OneOf(all) => {
                let place = all.iter().position(|(w, _)| *w == word)?;
                u16::try_from(place).ok()
            }
            MoreForm::Seconds if word == "never" => Some(0),
            MoreForm::Seconds => word.parse().ok(),
        }
    }

    /// A value in plain words.
    #[must_use]
    pub fn value_name(self, value: u16) -> String {
        match self.form() {
            MoreForm::Switch => if value == 0 { "Off" } else { "On" }.to_owned(),
            MoreForm::OneOf(all) => {
                let one = all.get(usize::from(value));
                one.map_or_else(|| value.to_string(), |(_, name)| (*name).to_owned())
            }
            MoreForm::Seconds => match (value, value.checked_div(60), value.checked_rem(60)) {
                (0, _, _) => "Never".to_owned(),
                (_, Some(1), Some(0)) => "After 1 minute".to_owned(),
                (_, Some(minutes), Some(0)) => format!("After {minutes} minutes"),
                _ => format!("After {value} seconds"),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_value_has_a_word_that_leads_back_to_it() {
        for more in More::ALL {
            assert_eq!(More::of_word(more.word()), Some(more));
            let values = match more.form() {
                MoreForm::Switch => vec![0, 1],
                MoreForm::OneOf(all) => (0..u16::try_from(all.len()).unwrap()).collect(),
                MoreForm::Seconds => vec![0, 60, 900],
            };
            for value in values {
                let word = more.value_word(value);
                assert_eq!(more.value_of(&word), Some(value), "{word}");
                assert_ne!(more.value_name(value), "");
            }
        }
        assert_eq!(More::Dial.value_of("coffee"), None);
        assert_eq!(More::DimOnBattery.value_name(300), "After 5 minutes");
        // One that this version does not know is shown as its number.
        assert_eq!(More::Dial.value_name(40), "40");
    }
}
