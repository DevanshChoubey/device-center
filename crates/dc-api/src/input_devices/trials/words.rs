//! What the app and `dcx` say about a trial, the same in both.

use dc_core::input::{InputField, InputSetting, LightEffect, LightZone};
use dc_protocol::input::trial::{Before, Trial, Value, tried};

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

/// The words for one value of a Razer mouse or keyboard.
fn value_words(trial: Trial, value: Value) -> TrialWords {
    match value {
        Value::WheelModes => TrialWords {
            title: "How the wheel turns",
            unsure: tried(trial).unsure,
            other: tried(trial).unsure,
            change: "The wheel is to turn in fine steps, or in its usual steps if they are fine already.",
            question: "Does the wheel feel different when you turn it slowly?",
            value: "another way for the wheel",
            then: "You can now choose between three ways on the page of this mouse.",
        },
        Value::ReceiverLamp => TrialWords {
            title: "Lamp of the receiver",
            unsure: tried(trial).unsure,
            other: tried(trial).unsure,
            change: "The lamp of the receiver is to show the battery of the mouse, or the connection if it shows the battery already.",
            question: "Did the lamp of the receiver change, or does it still shine as it should?",
            value: "something else for the lamp",
            then: "You can now choose what the lamp shows on the page of this mouse.",
        },
        Value::LiftOff => TrialWords {
            title: "Lift-off distance",
            unsure: tried(trial).unsure,
            other: tried(trial).unsure,
            change: "The mouse is to notice the table from higher up: 3 mm, or 1 mm if it is 3 mm already. Lift it a little and move it.",
            question: "Does the pointer stop at another height than before?",
            value: "another height",
            then: "You can now choose 1, 2 or 3 mm on the page of this mouse.",
        },
        Value::DimOnBattery => TrialWords {
            title: "Light gets darker, on the battery",
            unsure: tried(trial).unsure,
            other: tried(trial).unsure,
            change: "The light is to get darker after 1 minute without a key, or 2 if it is 1 already. That is only on the battery, so you will not see it within this half minute.",
            question: "Is the light as before, and do the keys still type?",
            value: "another time",
            then: "You can now choose the time on the page of this keyboard.",
        },
        Value::TunedPresses => TrialWords {
            title: "Key presses made for typing",
            unsure: tried(trial).unsure,
            other: tried(trial).unsure,
            change: "The keyboard is to tell two presses apart as is best for typing, or for games if it does so for typing already. Open a place where you can type, and type a few words.",
            question: "Does every press still type one letter?",
            value: "the other way",
            then: "You can now choose this on the page of this keyboard.",
        },
        Value::Dial => TrialWords {
            title: "What the dial does",
            unsure: tried(trial).unsure,
            other: tried(trial).unsure,
            change: "The dial is to go to the next and the previous track, or to change the volume if it does that already. Play some music and turn it.",
            question: "Did the dial go to another track, or change the volume?",
            value: "something else for the dial",
            then: "You can now choose what the dial does on the page of this keyboard.",
        },
    }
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
        Trial::SideLight => TrialWords {
            title: "Light at the sides",
            unsure: tried(trial).unsure,
            other: tried(trial).unsure,
            change: "The light at the sides is to go dark if it is bright now, or bright if it is dark now.",
            question: "Did the light at the sides go dark, or become bright if it was dark?",
            value: "another brightness of the light at the sides",
            then: "You can now choose the brightness of the light at the sides on the page of this keyboard.",
        },
        Trial::LogoBrightness => TrialWords {
            title: "Brightness of the logo",
            unsure: tried(trial).unsure,
            other: tried(trial).unsure,
            change: "The logo is to go dark if it is bright now, or bright if it is dark now.",
            question: "Did the logo go dark, or become bright if it was dark?",
            value: "another brightness of the logo",
            then: "You can now choose the brightness of the logo on the page of this mouse.",
        },
        Trial::LogoLight => TrialWords {
            title: "Effect of the logo",
            unsure: tried(trial).unsure,
            other: tried(trial).unsure,
            change: "The logo is to shine in one colour: blue, or red if it is blue already.",
            question: "Does the logo shine in one colour, blue or red, without changing?",
            value: "one colour for the logo",
            then: "You can now choose the effect and colour of the logo on the page of this mouse.",
        },
        Trial::Profile => TrialWords {
            title: "Stored profile",
            unsure: tried(trial).unsure,
            other: tried(trial).unsure,
            change: "The mouse is to use its next stored profile. Its resolution, lights and buttons can then be others.",
            question: "Does the light for the profile on the mouse show another profile than before?",
            value: "another stored profile",
            then: "You can now choose the stored profile on the page of this mouse.",
        },
        Trial::KeyboardProfile => TrialWords {
            title: "Stored profile",
            unsure: tried(trial).unsure,
            other: tried(trial).unsure,
            change: "The keyboard is to use its next stored profile. Its light and its keys can then be others.",
            question: "Does the keyboard show another light, or do its keys do what you set in that profile?",
            value: "another stored profile",
            then: "You can now choose the stored profile on the page of this keyboard.",
        },
        Trial::Value(value) => value_words(trial, value),
        Trial::LastWins => TrialWords {
            title: "Last key wins",
            unsure: tried(trial).unsure,
            other: tried(trial).unsure,
            change: "A and D become a pair: while both are held, only the one pressed last counts. Open a place where you can type. Hold A, then hold D as \
                     well: the d comes. Let go of D and keep A: the a comes again. Let go of both when you are done.",
            question: "Did the a come again when you let go of D and still held A?",
            value: "A and D as a pair",
            then: "A and D are ordinary keys again. You can now choose pairs of your own on the page \"Second jobs\" of this keyboard.",
        },
        Trial::TapHold => TrialWords {
            title: "Tap and hold",
            unsure: tried(trial).unsure,
            other: tried(trial).unsure,
            change: "F types b when it is only tapped, and f when it is held. Open a place where you can type. Tap F once, then hold it for a second.",
            question: "Did a tap of F type b, and holding it f? With another layout of the letters: two different letters?",
            value: "F with another letter when it is only tapped",
            then: "F is an ordinary key again. You can now choose this for other keys on the page \"Second jobs\" of this keyboard.",
        },
    }
}

/// The old value of `before`, in words.
pub(super) fn old_value(before: &Before) -> Option<String> {
    let setting = before.setting()?;
    if let InputSetting::Brightness(_, percent) = setting {
        Some(format!("brightness {percent}%"))
    } else if let InputSetting::Profile(profile) = setting {
        let number = u16::from(profile).saturating_add(1);
        Some(format!("stored profile {number}"))
    } else if let InputSetting::Light(_, light) = setting {
        let effect = effect_word(light.effect);
        Some(light.colour.map_or_else(
            || effect.to_owned(),
            |c| format!("{effect}, colour #{:02X}{:02X}{:02X}", c.r, c.g, c.b),
        ))
    } else {
        // One value: what it is called, and what it was.
        Some(super::super::check::value(&setting))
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
        // Not asked for before the trial, and not shown.
        Trial::SideLight
        | Trial::LogoBrightness
        | Trial::LogoLight
        | Trial::Profile
        | Trial::KeyboardProfile
        | Trial::Value(_) => None,
        // Only such keys are tried.
        Trial::LastWins => Some("two ordinary keys".to_owned()),
        Trial::TapHold => Some("an ordinary key".to_owned()),
    }
}
