//! The sentences about one colour on all devices, the same in the app and in `dcx`. Without their full stop.

use super::run::End;
use crate::ApiError;
use crate::input_devices::{InputField, InputSetting, LightEffect, LightZone};
use crate::scenes::{Item, value};

pub(super) const NO_LIGHT: &str = "Has no light that Device Center can set";
pub(super) const HAS_IT: &str = "Has this colour already. Nothing is sent";
pub(super) const IS_DARK: &str = "Is dark already. Nothing is sent";
pub(super) const NO_COLOUR: &str = "Has only brightness, no colour from here";
pub(super) const UNCERTAIN: &str = "Which value means one colour is not certain on this model";
/// After [`UNCERTAIN`], when it can be made dark.
pub(super) const OFF_WORKS: &str = ". Off works";
/// After that: the report of such a keyboard says how its owner can show the value.
pub(super) const CAN_HELP: &str =
    ". \"Check my device\" on its page says how you can help to find out";
pub(super) const ALWAYS_ON: &str = "Its light cannot be switched off from here";
pub(super) const OTHER_PROFILE: &str =
    "Uses another stored profile now. Choose the one it had, then put it back";
pub(super) const NOT_KEPT: &str =
    "What it shows now could not be kept on this computer, so nothing was sent";
pub(super) const NOT_TAKEN: &str = "Does not offer what it had before any more";
pub(super) const PARTLY: &str = ". Its effect can come back with another speed or direction";
pub(super) const NOT_TRIED: &str = ". As far as we know, nobody has tried this on this model yet";

/// Why a device whose settings could not be read is left out, without a full stop.
#[must_use]
pub fn not_read(error: &ApiError) -> String {
    if matches!(error, ApiError::NotSupported { .. }) {
        return NO_LIGHT.to_owned();
    }
    if *error == ApiError::NotConnected {
        return "Asleep, off or out of reach. Move it, then look again".to_owned();
    }
    capitalised(error.to_string().trim_end_matches('.'))
}

/// For a light that was at 0.
pub(super) fn raised(percent: u8) -> String {
    format!(". Its brightness goes from 0% to {percent}%, or it would stay dark")
}

/// The parts of a device in a sentence: "wheel, logo and strip". `None` is the light of an office keyboard.
pub(super) fn zones(all: &[Option<LightZone>]) -> String {
    let word = |zone: &Option<LightZone>| match zone {
        Some(LightZone::Whole) => "all of it",
        Some(LightZone::Logo) => "logo",
        Some(LightZone::Wheel) => "wheel",
        Some(LightZone::Strip) => "strip",
        Some(LightZone::Keys) | None => "keys",
        Some(LightZone::Sides) => "sides",
        Some(LightZone::Below) => "below the keys",
        Some(LightZone::Stages) => "DPI lights",
    };
    let words: Vec<&str> = all.iter().map(word).collect();
    match words.as_slice() {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// Why what a light shows could not be put back.
pub(super) fn no_way_back(now: Option<&InputSetting>) -> String {
    let what = match now {
        Some(InputSetting::Light(_, light)) => match light.effect {
            LightEffect::Wave => "Shows a wave now, which Device Center cannot set",
            LightEffect::Reactive => "Lights up when pressed now, which Device Center cannot set",
            LightEffect::Other
            | LightEffect::Unknown(_)
            | LightEffect::Off
            | LightEffect::Static
            | LightEffect::Breathing
            | LightEffect::Spectrum => "Shows an effect now that Device Center cannot set",
        },
        Some(_) => "Has a brightness now that Device Center cannot set",
        None => "Does not say what its light shows now",
    };
    format!("{what}. It could not be put back")
}

/// What a device gets back: "All colours, as before".
pub(super) fn as_before(had: &[InputSetting]) -> String {
    format!("{}, as before", shown(had))
}

/// What something else set in between.
pub(super) fn elsewhere(found: &[InputSetting]) -> String {
    format!(
        "Was changed elsewhere since: {}. Put back goes to what it had before that",
        shown(found)
    )
}

/// The values of these settings: "All colours, brightness 80%".
fn shown(had: &[InputSetting]) -> String {
    let mut words: Vec<String> = Vec::new();
    for setting in had {
        let one = if let InputSetting::Brightness(_, percent) = setting {
            format!("brightness {percent}%")
        } else {
            value(&Item::Input(setting.clone()))
        };
        if !words.contains(&one) {
            words.push(one);
        }
    }
    capitalised(&words.join(", "))
}

/// The parts among `fields`: "wheel, logo and brightness".
fn parts(fields: &[InputField]) -> String {
    let mut lights = Vec::new();
    let mut dims = false;
    for field in fields {
        if let InputField::Light(zone) = field {
            lights.push(Some(*zone));
        } else if *field == InputField::KeyLight {
            lights.push(None);
        } else {
            dims = true;
        }
    }
    lights.sort_unstable();
    match (zones(&lights), dims) {
        (lights, false) => lights,
        (lights, true) if lights.is_empty() => "brightness".to_owned(),
        (lights, true) => format!("{lights}, and brightness"),
    }
}

/// How a device ended, as a sentence: `line` is what it was to do, `done` what it has now, of all `targets`.
pub(super) fn outcome(
    end: &End,
    back: bool,
    line: Option<&str>,
    done: &[InputField],
    targets: &[InputField],
) -> String {
    let why = match end {
        End::Confirmed if back => return capitalised(line.unwrap_or_default()),
        End::Confirmed => return capitalised(&parts(done)),
        End::Already => return line.unwrap_or_default().to_owned(),
        End::Refused(why) | End::LeftOut(why) => capitalised(why.trim_end_matches('.')),
        End::NoAnswer => "It gave no answer and may be asleep or out of reach".to_owned(),
        End::NotConfirmed => "Sent, and it did not say that it has it".to_owned(),
        End::Unplugged => "Is not plugged in".to_owned(),
        End::Stopped => return "Stopped before its turn. Nothing was sent".to_owned(),
    };
    let left: Vec<InputField> = targets
        .iter()
        .filter(|t| !done.contains(t))
        .copied()
        .collect();
    if done.is_empty() || left.is_empty() {
        return why;
    }
    // Said for each, so that nobody takes half of it for all.
    let verb = if back { "Came back" } else { "Has it" };
    format!("{why}. {verb}: {}. Not: {}", parts(done), parts(&left))
}

fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}
