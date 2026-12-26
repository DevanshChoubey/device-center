//! What the app and `dcx` say about a trial, the same in both.

use dc_core::input::{InputField, InputSetting, LightEffect, LightZone};
use dc_protocol::input::trial::{Before, Trial, tried};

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
        // No trial is about another setting.
        None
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
        Trial::SideLight | Trial::LogoBrightness | Trial::LogoLight | Trial::Profile => None,
    }
}
