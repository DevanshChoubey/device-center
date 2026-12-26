//! What the app and `dcx` say about a trial, the same in both.

use dc_core::input::{InputField, InputSetting, LightEffect, LightZone};
use dc_protocol::input::trial::{Trial, tried};

use super::super::{InputSnapshot, effect_word};

/// The words for one trial.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrialWords {
    /// What it is called, as a title.
    pub title: &'static str,
    /// What is not certain.
    pub unsure: &'static str,
    /// The same, once the first value did not work.
    pub other: &'static str,
    /// What the device is to do, after "One change is sent".
    pub change: &'static str,
    /// What the person is asked.
    pub question: &'static str,
    /// The value that is tried, in a few words.
    pub value: &'static str,
    /// What can be done once it is open.
    pub then: &'static str,
}

/// The words for `trial`.
#[must_use]
pub fn trial_words(trial: Trial) -> TrialWords {
    match trial {
        Trial::LightColour => TrialWords {
            title: "Colour of the light",
            unsure: tried(trial).unsure,
            other: "The first number did not work. Now the other one is sent.",
            change: "All keys are to shine in one colour: blue, or red if they are blue already.",
            question: "Do all keys shine in one colour, blue or red, without changing?",
            value: "one colour",
            then: "You can now choose a colour on the page of this keyboard.",
        },
    }
}

/// What the device has now, in words; `None` while that is not known.
#[must_use]
pub fn trial_old_value(trial: Trial, snapshot: &InputSnapshot) -> Option<String> {
    match trial {
        Trial::LightColour => {
            let field = InputField::Light(LightZone::Keys);
            let settings = snapshot.settings.as_ref();
            let reading = settings.and_then(|s| s.values.get(&field));
            let InputSetting::Light(_, light) = reading?.value()?.shown() else {
                return None;
            };
            Some(match (light.effect, light.speed) {
                (LightEffect::Other | LightEffect::Unknown(_), _) => {
                    "an effect of its own".to_owned()
                }
                (effect, Some(speed)) => format!("{}, speed {speed}", effect_word(effect)),
                (effect, None) => effect_word(effect).to_owned(),
            })
        }
    }
}
