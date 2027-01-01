//! The settings of the earbuds that `dc_api::earbuds` lists on their device page: noise control, sound, touch and what is
//! left, each a row of the page kit, made from the list that the model has (`dc_api::earbuds`).
//!
//! Which settings and values a model has, their names and why something cannot be changed are dc-api's. A model with no
//! settings, and one that reports another model than its name says, have no page here: the device page shows the batteries.
//! The mock is `design/mock/brands/earbuds.js`.

use dc_api::earbuds::{
    Choice, EarbudsReadings, EarbudsSetting, Model, Offer, Side, What, change_refused, model_of,
    settings_not_tried,
};
use dc_api::{DeviceSnapshot, Setting, SettingsSupport};
use dc_core::{DeviceClass, ReadError, Reading};

use crate::view::kit::{
    CONFIRMED_NOTE, CONFIRMED_NOTE_HEADPHONES, Face, Field, Kit, Page, Segment, unrecognised,
};
use crate::view::time::Now;
use crate::writes::Writes;

/// The line under the game mode switch (the approved one of the OPPO page).
const GAME_LINE: &str = "Less audio delay, for games";

/// The settings of `s`, or `None` for a device this module does not draw. See [`crate::view::kit`].
pub fn page(s: &DeviceSnapshot, writes: &Writes, now: &Now) -> Option<Page> {
    let readings = s.earbuds.as_ref()?;
    if s.settings != SettingsSupport::CliOnly {
        return None;
    }
    let model = model_of(s)?;
    let mut k = Kit::new(s, writes, now);
    if let Some(not_tried) = settings_not_tried(model) {
        let confirmed = if s.class == Some(DeviceClass::Headphones) {
            CONFIRMED_NOTE_HEADPHONES
        } else {
            CONFIRMED_NOTE
        };
        k.footnote(format!("{confirmed} {not_tried}"));
    }
    for group in [
        Group::Noise,
        Group::Sound,
        Group::Controls,
        Group::Alerts,
        Group::Left,
        Group::Right,
        Group::Device,
    ] {
        rows(&mut k, model, readings, group);
    }
    Some(k.finish())
}

/// The line under a switch.
const fn line(what: What) -> Option<&'static str> {
    match what {
        What::GameMode => Some(GAME_LINE),
        What::AdaptiveSound => Some("The volume follows the noise around you"),
        What::Sharing => {
            Some("Each earbud keeps its own volume while two people listen. Needs in-ear detection")
        }
        What::Alerts => Some("The earbuds listen for the sounds below"),
        What::VoiceAware => Some("You hear your own voice in a call"),
        // Google's app sends the two together.
        What::AlertBaby | What::AlertDog | What::AlertSiren => {
            Some("Changing it also turns attention alerts on")
        }
        What::Noise
        | What::Cancelling
        | What::Ambient
        | What::MovieMode
        | What::SpatialAudio
        | What::DynamicEq
        | What::Bass
        | What::TwoDevices
        | What::InEar
        | What::Touch
        | What::Microphone
        | What::AutoOff
        | What::Equalizer
        | What::Connection
        | What::TakenOut
        | What::AdaptiveCancelling
        | What::Delay
        | What::WindNoise
        | What::Loudness
        | What::BassLevel
        | What::OneEarbud
        | What::CaseTones
        | What::Prompts
        | What::CallNoise
        | What::Mistouch
        | What::HoldVolume
        | What::SwapSides
        | What::DropAlert
        | What::OneEarStereo
        | What::ButtonSounds
        | What::BusyLight
        | What::RefuseCalls
        | What::MuteReminder
        | What::LiftToMute
        | What::Key(_) => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Group {
    Noise,
    Sound,
    Controls,
    Alerts,
    Left,
    Right,
    Device,
}

impl Group {
    const fn of(what: What) -> Self {
        match what {
            What::Noise
            | What::AdaptiveCancelling
            | What::Cancelling
            | What::Ambient
            | What::WindNoise
            | What::OneEarbud => Self::Noise,
            What::GameMode
            | What::MovieMode
            | What::SpatialAudio
            | What::DynamicEq
            | What::Bass
            | What::Equalizer
            | What::Connection
            | What::Delay
            | What::Microphone
            | What::AdaptiveSound
            | What::Loudness
            | What::BassLevel
            | What::VoiceAware
            | What::CallNoise
            | What::OneEarStereo => Self::Sound,
            What::Touch
            | What::InEar
            | What::TakenOut
            | What::Sharing
            | What::Mistouch
            | What::HoldVolume
            | What::SwapSides => Self::Controls,
            What::Alerts | What::AlertBaby | What::AlertDog | What::AlertSiren => Self::Alerts,
            What::Key(key) => match key.side {
                Side::Left => Self::Left,
                Side::Right => Self::Right,
            },
            What::TwoDevices
            | What::AutoOff
            | What::CaseTones
            | What::Prompts
            | What::DropAlert
            | What::ButtonSounds
            | What::BusyLight
            | What::RefuseCalls
            | What::MuteReminder
            | What::LiftToMute => Self::Device,
        }
    }

    const fn title(self) -> &'static str {
        match self {
            Self::Noise => "Noise control",
            Self::Sound => "Sound",
            Self::Controls => "Controls",
            Self::Alerts => "Sounds around you",
            Self::Left => "Left earbud",
            Self::Right => "Right earbud",
            Self::Device => "Device",
        }
    }
}

fn rows(k: &mut Kit<'_>, model: &Model, readings: &EarbudsReadings, group: Group) {
    let drawn: Vec<_> = model
        .offers()
        .filter(|offer| Group::of(offer.what) == group)
        .filter_map(|offer| Some((offer, readings.get(offer.what)?)))
        // A gesture that the earbuds leave out of their list is one they do not have.
        .filter(|(offer, reading)| {
            !(matches!(offer.what, What::Key(_))
                && matches!(reading, Reading::Error(ReadError::NotReported)))
        })
        .collect();
    if drawn.is_empty() {
        return;
    }
    k.group(group.title());
    for (offer, reading) in drawn {
        row(k, offer, Field::from(reading));
    }
}

fn row(k: &mut Kit<'_>, offer: &'static Offer, field: Field<Choice>) {
    let what = offer.what;
    let title = what.label();
    let shown = field.shown().copied();
    let lock = shown.and_then(|current| change_refused(offer, current));
    let to = |choice| Setting::Earbuds(EarbudsSetting { what, choice });
    let switch = offer
        .values
        .iter()
        .all(|(c, _)| matches!(c, Choice::On | Choice::Off))
        && !matches!(shown, Some(Choice::Unknown(_)));
    // A strip has room for five.
    let strip = segments(offer);
    if what == What::Noise && strip.len() == offer.values.len() && strip.len() <= 5 {
        k.modes(&title, field, &strip, |c| words(*c), to)
            .locked(lock);
        return;
    }
    if switch {
        let row = k.switch(&title, field.map(|c| c == Choice::On), |on| {
            to(if on { Choice::On } else { Choice::Off })
        });
        if let Some(line) = line(what) {
            row.sub(line);
        }
        row.read_only(lock);
        return;
    }
    let options: Vec<(String, Choice)> =
        offer.values.iter().map(|(c, _)| (words(*c), *c)).collect();
    let row = k.choice(&title, field, &options, |c| words(*c), to);
    if offer.only_shown.is_some() {
        row.read_only(lock);
    } else {
        row.locked(lock);
    }
}

/// Every noise control mode, in the order of the page.
const MODES: [(Choice, Face, &str, &str); 9] = [
    (Choice::Off, Face::Off, "Off", "Off"),
    (
        Choice::Transparency,
        Face::Transparency,
        "Transparency",
        "Transparency",
    ),
    // The words of JBL's app, as on the page of the other JBL models.
    (Choice::TalkThru, Face::Transparency, "TalkThru", "TalkThru"),
    (
        Choice::AmbientAware,
        Face::Transparency,
        "Ambient Aware",
        "Ambient",
    ),
    (
        Choice::NoiseCancelling,
        Face::NoiseCancelling,
        "Noise Cancelling",
        "Noise Canc.",
    ),
    (
        Choice::Level(1),
        Face::NoiseCancelling,
        "Level 1",
        "Level 1",
    ),
    (
        Choice::Level(2),
        Face::NoiseCancelling,
        "Level 2",
        "Level 2",
    ),
    (Choice::Adaptive, Face::Adaptive, "Adaptive", "Adaptive"),
    (Choice::Wind, Face::Wind, "Against wind", "Wind"),
];

/// A fifth of the strip is too narrow for the whole word.
const TRANSPARENCY_OF_FIVE: &str = "Transp.";

fn segments(offer: &Offer) -> Vec<Segment<Choice>> {
    let modes: Vec<_> = MODES
        .iter()
        .filter(|(choice, ..)| offer.byte(*choice).is_some())
        .collect();
    let narrow = modes.len() == 5;
    modes
        .into_iter()
        .map(|(choice, face, label, short)| {
            let short = if narrow && *choice == Choice::Transparency {
                TRANSPARENCY_OF_FIVE
            } else {
                short
            };
            Segment::new(*face, label, *choice).short(short)
        })
        .collect()
}

fn words(choice: Choice) -> String {
    if let Choice::Unknown(raw) = choice {
        unrecognised(u32::from(raw))
    } else {
        choice.label()
    }
}

#[cfg(test)]
mod tests;
