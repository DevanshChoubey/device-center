//! What the app and `dcx` say about a trial, the same in both.

use dc_core::input::{InputField, InputSetting, LightEffect, LightZone};
use dc_core::input_keys::RapidMove;
use dc_protocol::input::trial::{Before, Trial, Value, tried};

use super::super::{InputSnapshot, distance_words, effect_word};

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
    /// What to take care of, where that is more than usual; else no harm is known.
    pub care: Option<&'static str>,
    /// What to do for the answer, where that is not said before.
    pub how: Option<&'static str>,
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
            care: None,
            how: None,
            then: "You can now choose between three ways on the page of this mouse.",
        },
        Value::ReceiverLamp => TrialWords {
            title: "Lamp of the receiver",
            unsure: tried(trial).unsure,
            other: tried(trial).unsure,
            change: "The lamp of the receiver is to show the battery of the mouse, or the connection if it shows the battery already.",
            question: "Did the lamp of the receiver change, or does it still shine as it should?",
            value: "something else for the lamp",
            care: None,
            how: None,
            then: "You can now choose what the lamp shows on the page of this mouse.",
        },
        Value::DimOnBattery => TrialWords {
            title: "Light gets darker, on the battery",
            unsure: tried(trial).unsure,
            other: tried(trial).unsure,
            change: "The light is to get darker after 1 minute without a key, or 2 if it is 1 already. That is only on the battery, so you will not see it within this half minute.",
            question: "Is the light as before, and do the keys still type?",
            value: "another time",
            care: None,
            how: None,
            then: "You can now choose the time on the page of this keyboard.",
        },
        Value::TunedPresses => TrialWords {
            title: "Key presses made for typing",
            unsure: tried(trial).unsure,
            other: tried(trial).unsure,
            change: "The keyboard is to tell two presses apart as is best for typing, or for games if it does so for typing already. Open a place where you can type, and type a few words.",
            question: "Does every press still type one letter?",
            value: "the other way",
            care: None,
            how: None,
            then: "You can now choose this on the page of this keyboard.",
        },
        Value::Dial => TrialWords {
            title: "What the dial does",
            unsure: tried(trial).unsure,
            other: tried(trial).unsure,
            change: "The dial is to go to the next and the previous track, or to change the volume if it does that already. Play some music and turn it.",
            question: "Did the dial go to another track, or change the volume?",
            value: "something else for the dial",
            care: None,
            how: None,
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
            care: None,
            how: None,
        },
        Trial::SideLight => TrialWords {
            title: "Light at the sides",
            unsure: tried(trial).unsure,
            other: tried(trial).unsure,
            change: "The light at the sides is to go dark if it is bright now, or bright if it is dark now.",
            question: "Did the light at the sides go dark, or become bright if it was dark?",
            value: "another brightness of the light at the sides",
            then: "You can now choose the brightness of the light at the sides on the page of this keyboard.",
            care: None,
            how: None,
        },
        Trial::LogoBrightness => TrialWords {
            title: "Brightness of the logo",
            unsure: tried(trial).unsure,
            other: tried(trial).unsure,
            change: "The logo is to go dark if it is bright now, or bright if it is dark now.",
            question: "Did the logo go dark, or become bright if it was dark?",
            value: "another brightness of the logo",
            then: "You can now choose the brightness of the logo on the page of this mouse.",
            care: None,
            how: None,
        },
        Trial::LogoLight => TrialWords {
            title: "Effect of the logo",
            unsure: tried(trial).unsure,
            other: tried(trial).unsure,
            change: "The logo is to shine in one colour: blue, or red if it is blue already.",
            question: "Does the logo shine in one colour, blue or red, without changing?",
            value: "one colour for the logo",
            then: "You can now choose the effect and colour of the logo on the page of this mouse.",
            care: None,
            how: None,
        },
        Trial::Profile => TrialWords {
            title: "Stored profile",
            unsure: tried(trial).unsure,
            other: tried(trial).unsure,
            change: "The mouse is to use its next stored profile. Its resolution, lights and buttons can then be others.",
            question: "Does the light for the profile on the mouse show another profile than before?",
            value: "another stored profile",
            then: "You can now choose the stored profile on the page of this mouse.",
            care: None,
            how: None,
        },
        Trial::KeyboardProfile => TrialWords {
            title: "Stored profile",
            unsure: tried(trial).unsure,
            other: tried(trial).unsure,
            change: "The keyboard is to use its next stored profile. Its light and its keys can then be others.",
            question: "Does the keyboard show another light, or do its keys do what you set in that profile?",
            value: "another stored profile",
            care: None,
            how: None,
            then: "You can now choose the stored profile on the page of this keyboard.",
        },
        Trial::Value(value) => value_words(trial, value),
        Trial::LastWins => last_wins(tried(trial).unsure),
        Trial::TapHold => tap_hold(tried(trial).unsure),
        Trial::LetGo => let_go(tried(trial).unsure),
        Trial::Top => top(tried(trial).unsure),
    }
}

fn last_wins(unsure: &'static str) -> TrialWords {
    TrialWords {
        title: "Last key wins",
        unsure,
        other: unsure,
        change: "A and D become a pair: while both are held, only the one pressed last counts. Open a place where you can type. Hold A, then hold D as \
                     well: the d comes. Let go of D and keep A: the a comes again. Let go of both when you are done.",
        question: "Did the a come again when you let go of D and still held A?",
        value: "A and D as a pair",
        then: "A and D are ordinary keys again. You can now choose pairs of your own on the page \"Second jobs\" of this keyboard.",
        care: None,
        how: None,
    }
}

fn tap_hold(unsure: &'static str) -> TrialWords {
    TrialWords {
        title: "Tap and hold",
        unsure,
        other: unsure,
        change: "F types b when it is only tapped, and f when it is held. Open a place where you can type. Tap F once, then hold it for a second.",
        question: "Did a tap of F type b, and holding it f? With another layout of the letters: two different letters?",
        value: "F with another letter when it is only tapped",
        then: "F is an ordinary key again. You can now choose this for other keys on the page \"Second jobs\" of this keyboard.",
        care: None,
        how: None,
    }
}

fn let_go(unsure: &'static str) -> TrialWords {
    TrialWords {
        title: "Number for letting go",
        unsure,
        other: unsure,
        change: "F gets 1.0 mm. No other key changes. The key may repeat or stay pressed until the old value is back.",
        question: "Did F go on typing until it was nearly all the way up?",
        value: "1.0 mm for F",
        then: "On this keyboard it seems to count from the top. F has its old value again. You can now change the number for one key at a time on the page \"Key depth\".",
        care: Some("Use the mouse for the buttons here."),
        how: Some(
            "Open a place where you can type. Hold F all the way down until it repeats, then let it up slowly. If F stays pressed, choose No with the mouse, or wait.",
        ),
    }
}

fn top(unsure: &'static str) -> TrialWords {
    TrialWords {
        title: "Dead zone at the top",
        unsure,
        other: unsure,
        change: "F is to react at 0.3 mm and to ignore the first 1.0 mm. No other key changes. The key may repeat or stay pressed until the old values are back.",
        question: "Did F type nothing at a light touch, and only further down?",
        value: "0.3 mm and a dead zone of 1.0 mm for F",
        then: "F has its old values again. You can now change this for one key at a time on the page \"Key depth\".",
        care: Some("Use the mouse for the buttons here."),
        how: Some(
            "Open a place where you can type. Press F very slowly. Without the dead zone it would type at the lightest touch. If F stays pressed, choose No with the mouse, or wait.",
        ),
    }
}

/// The old value of `before`, in words.
pub(super) fn old_value(before: &Before) -> Option<String> {
    if let Some((press, top)) = before.top() {
        return Some(both_of_f(press, top));
    }
    if let Some(number) = before.let_go() {
        return Some(for_f(number));
    }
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

/// "2.0 mm and a dead zone of 0 mm for F".
fn both_of_f(press: RapidMove, top: RapidMove) -> String {
    let (press, top) = (one_place(press), one_place(top));
    format!("{press} and a dead zone of {top} for F")
}

/// "2.0 mm", as the pages have a depth, but "0 mm".
fn one_place(number: RapidMove) -> String {
    let words = distance_words(number);
    if number.count == 0 || words.contains('.') {
        words
    } else {
        words.replace(" mm", ".0 mm")
    }
}

/// "2.8 mm for F".
fn for_f(number: RapidMove) -> String {
    format!("{} for F", one_place(number))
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
        | Trial::Value(_)
        | Trial::Top => None,
        // Only such keys are tried.
        Trial::LastWins => Some("two ordinary keys".to_owned()),
        Trial::TapHold => Some("an ordinary key".to_owned()),
        Trial::LetGo => {
            let keys = snapshot.keys.as_ref()?;
            let key = keys.offers.iter().find(|o| o.name == "F")?;
            let mut depths = keys.depths.iter();
            let ends = depths.find(|d| d.position == key.position)?.ends?;
            ends.release.map(for_f)
        }
    }
}
