//! The sentences about one colour on all devices, the same in the app and in `dcx`. Without their full stop.

use super::kept::Before;
use super::line::End;
use super::plan::OWN_LIGHTS;
use crate::ApiError;
use crate::input_devices::{InputField, InputSetting, LightEffect, LightZone};
use crate::scenes::{Item, value};

pub(super) const NO_LIGHT: &str = "Has no light that Device Center can set";
/// Of one that takes a change only in a special mode.
pub(super) const BY_HAND: &str = "Is changed by hand only, on its page";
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
pub(super) const NO_PROFILE: &str =
    "Did not say which stored profile it uses, so nothing is sent. Look again";
pub(super) const CHANGED: &str = "Was changed after it was read, so that was left as it is";
/// Of a colour after the first one.
pub(super) const LOST_BEFORE: &str =
    "What it had before the first colour could not be kept, so it cannot be put back";
pub(super) const NOTHING_KEPT: &str = "Nothing is kept of it any more";
pub(super) const BUSY: &str = "Device Center or dcx is changing lights at this moment. Nothing was sent. Try again when that is done";
pub(super) const NOT_KEPT: &str =
    "What it shows now could not be kept on this computer, and without that nothing is sent";
pub(super) const NOT_TAKEN: &str = "Does not offer what it had before any more";
pub(super) const PARTLY: &str = ". Its effect can come back with another speed or direction";
pub(super) const NOT_TRIED: &str = ". As far as we know, nobody has tried this on this model yet";

/// What a keyboard gets that never says which colours it has.
pub(super) const TOLD: &str =
    "Gets this colour: all keys, until it is unplugged. It can't say whether it has it";
pub(super) const TOLD_OFF: &str =
    "Goes dark: all keys, until it is unplugged. It can't say whether it is dark";
/// After these, for a model on which the way back was not seen.
pub(super) const OWN_NOT_TRIED: &str = ". As far as we know, nobody has tried to put its own lights back on this model yet. Unplugging it does that too";
/// What it gets back.
pub(super) const OWN: &str = "Its own lights again";
/// When it is not there to be told.
pub(super) const OWN_BY_ITSELF: &str =
    "Is not plugged in. Without power it goes back to its own lights by itself";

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
pub(super) fn no_way_back(before: &Before) -> String {
    if matches!(before, Before::Moved(_)) {
        return "Shows what was set here on a device of the same model, perhaps on this one at another port or by another \
                connection. What it had \
                before could not be put back"
            .to_owned();
    }
    let what = match before.was() {
        Some(InputSetting::Light(_, light)) => match light.effect {
            LightEffect::Wave | LightEffect::WaveBack => {
                "Shows a wave now, which Device Center cannot set"
            }
            LightEffect::Reactive | LightEffect::Ripple => {
                "Lights up when pressed now, which Device Center cannot set"
            }
            LightEffect::Other
            | LightEffect::Unknown(_)
            | LightEffect::Off
            | LightEffect::Static
            | LightEffect::Breathing
            | LightEffect::BreathingTwo
            | LightEffect::BreathingRandom
            | LightEffect::Starlight
            | LightEffect::Spectrum => "Shows an effect now that Device Center cannot set",
        },
        Some(_) => "Has a brightness now that Device Center cannot set",
        None => "Does not say what its light shows now",
    };
    format!("{what}. It could not be put back")
}

/// What a device gets back: "All colours, as before". A brightness that it does not take is not called that.
pub(super) fn as_before(had: &[(&InputSetting, &Before)]) -> String {
    let (mut same, mut near) = (Vec::new(), Vec::new());
    for (gets, before) in had {
        match before.was().filter(|was| was != gets) {
            None => same.push((*gets).clone()),
            Some(was) => near.push(format!(
                "{}: the nearest to {}, which it had",
                shown(&[(*gets).clone()]),
                shown(std::slice::from_ref(was)).to_lowercase()
            )),
        }
    }
    let same = (!same.is_empty()).then(|| format!("{}, as before", shown(&same)));
    let all: Vec<String> = same.into_iter().chain(near).collect();
    all.join(". ")
}

/// What does not come back, because it could not be kept.
pub(super) fn lost(all: &[&Before]) -> String {
    let moved = |b: &&Before| matches!(b, Before::Moved(_));
    if !all.is_empty() && all.iter().all(moved) {
        return "What it had before is not known here. It may be what was kept at another port or by another connection: Put back asks about that"
            .to_owned();
    }
    let word = |was: &InputSetting| {
        let InputSetting::Light(_, light) = was else {
            return shown(std::slice::from_ref(was)).to_lowercase();
        };
        match light.effect {
            LightEffect::Wave | LightEffect::WaveBack => "a wave".to_owned(),
            LightEffect::Reactive | LightEffect::Ripple => {
                "a light that follows the keys".to_owned()
            }
            LightEffect::Other
            | LightEffect::Unknown(_)
            | LightEffect::Off
            | LightEffect::Static
            | LightEffect::Breathing
            | LightEffect::BreathingTwo
            | LightEffect::BreathingRandom
            | LightEffect::Starlight
            | LightEffect::Spectrum => "an effect that Device Center cannot set".to_owned(),
        }
    };
    let was = all.iter().filter(|b| !moved(b)).filter_map(|b| b.was());
    let mut was: Vec<String> = was.map(word).collect();
    was.dedup();
    if was.is_empty() {
        return "What its light showed before was not kept: it did not say".to_owned();
    }
    format!(
        "Does not come back, because it could not be kept: {}",
        was.join(", ")
    )
}

/// For the question whether two entries are one device.
pub(super) fn may_be_same(had: &str) -> String {
    format!(
        "May be the same device that was changed at another port or by another connection. That one had: {had}"
    )
}

/// What is kept of a device, and what could not be.
pub(super) fn kept(all: &[&Before]) -> String {
    let (back, gone): (Vec<&Before>, Vec<&Before>) = all.iter().partition(|b| b.goes_back());
    let back: Vec<InputSetting> = back.iter().filter_map(|b| b.was()).cloned().collect();
    let mut words = Vec::new();
    if !back.is_empty() {
        words.push(shown(&back));
    }
    if !gone.is_empty() {
        words.push(lost(&gone));
    }
    words.join(". ")
}

/// Another device is at the port of the one that is kept.
pub(super) fn other_model(model: &str) -> String {
    format!("Is not the device that was changed: that one is a {model}")
}

/// Why a device that something else changed keeps what it has.
pub(super) fn left_elsewhere(found: &[InputSetting]) -> String {
    format!(
        "Was changed elsewhere since: {}. Nothing was sent. Put back asks about it first",
        shown(found)
    )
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
        let one = if *setting == OWN_LIGHTS {
            "its own lights".to_owned()
        } else if let InputSetting::Brightness(_, percent) = setting {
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
        End::Sent(_) if back => return OWN.to_owned(),
        End::Sent(_) => return "It does not say whether it took it".to_owned(),
        End::Unplugged => "Is not plugged in".to_owned(),
        End::Stopped if done.is_empty() => {
            return "Stopped before its turn. Nothing was sent".to_owned();
        }
        End::Stopped => "Stopped".to_owned(),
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

pub(super) fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}
