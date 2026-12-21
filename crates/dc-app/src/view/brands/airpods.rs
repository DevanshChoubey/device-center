//! The settings of AirPods and Beats devices on their device page: the noise control strip, and
//! what else the model reports (design/mock/brands/airpods.js, scenes `airpods`…; gap G135).
//!
//! Which modes a model has, which of them can be asked for and why not the others comes from
//! `dc_api::airpods::mode_choices`. A mode that cannot be asked for has no segment: a line under
//! the strip says why, as on the Galaxy page, and while the device is in it none is selected. A
//! model whose settings this app cannot read or change has its battery and one footnote.

use dc_api::airpods::{
    AirpodsReadings, AirpodsSetting, ModeRefusal, NoiseMode, Placement, mode_choices, model_of,
};
use dc_api::{DeviceSnapshot, Setting};
use dc_core::{DeviceClass, ReadError, Reading};

use crate::view::kit::{Face, Field, Kit, Page, Segment, on_off};
use crate::view::time::Now;
use crate::writes::Writes;

/// The noise control group's title and its row's.
const NOISE: &str = "Noise control";
/// The group of what the earbuds only report.
const CONTROLS: &str = "Controls";
/// The ear detection row.
const EAR_DETECTION: &str = "Ear detection";
/// The conversational awareness row.
const CONVERSATIONAL_AWARENESS: &str = "Conversational awareness";

/// Why off has no segment: this app cannot know whether the earbuds accept it.
const NO_OFF: &str = "Off works only while Off Listening Mode is on in the earbuds' settings, which Device Center cannot read. Turn noise control off on an iPhone, iPad or Mac.";
/// Why adaptive has no segment.
const NO_ADAPTIVE: &str = "Device Center shows Adaptive but cannot turn it on yet. Turn it on with an iPhone, iPad or Mac.";
/// The footnote of a model that has readings and nothing to change.
const VALUES_ONLY: &str = "Device Center only shows what this model reports. Change its settings on an iPhone, iPad or Mac.";
/// The footnote of a model that reports only its battery to this app.
const BATTERY_ONLY: &str = "Device Center only shows the battery of this model. Change its settings on an iPhone, iPad or Mac.";
/// The ear detection row before the first report of this link: the earbuds owe none until one
/// moves, so this is not "did not answer".
const EAR_NOT_YET: &str = "The earbuds report this when one is put in or taken out";

/// The settings of `s`, or `None` for a device this module does not draw. See [`crate::view::kit`].
pub fn page(s: &DeviceSnapshot, writes: &Writes, now: &Now) -> Option<Page> {
    let (model, r) = (model_of(s)?, s.airpods.as_ref()?);
    let choices = mode_choices(model);
    let mut k = Kit::new(s, writes, now);
    if choices.is_empty() {
        k.values_only(if model.ear_detection {
            VALUES_ONLY
        } else {
            BATTERY_ONLY
        });
        // It has noise control and does not report it to this app: dc-api's reason, not silence.
        if model.unread_noise_control() {
            k.value(NOISE, &sentence(s, &r.noise_control), |m| {
                words(*m).to_owned()
            });
        }
    } else {
        k.group(NOISE);
        let segments: Vec<_> = choices
            .iter()
            .filter(|c| c.refused.is_none())
            .map(|c| segment(c.mode))
            .collect();
        k.modes(
            NOISE,
            &r.noise_control,
            &segments,
            |m| words(*m).to_owned(),
            |m| Setting::Airpods(AirpodsSetting::NoiseControl(m)),
        );
        // Without a mode the row says why there is none, and nothing about choosing one.
        let answered = matches!(
            r.noise_control,
            Reading::Value { .. } | Reading::Error(ReadError::InvalidValue { .. })
        );
        for refused in choices
            .iter()
            .filter_map(|c| c.refused)
            .filter(|_| answered)
        {
            k.reason(match refused {
                ModeRefusal::OffNeedsListeningMode => NO_OFF,
                ModeRefusal::AdaptiveNotSent => NO_ADAPTIVE,
            });
        }
    }
    k.group(CONTROLS);
    if model.ear_detection {
        k.value(EAR_DETECTION, Field::reported(&ear_detection(r)), |v| {
            worn(*v)
        });
    }
    if model.conversational_awareness {
        let shown = Field::reported(&sentence(s, &r.conversational_awareness));
        k.value(CONVERSATIONAL_AWARENESS, shown, |on| on_off(*on));
    }
    Some(k.finish())
}

fn segment(mode: NoiseMode) -> Segment<NoiseMode> {
    let (face, label) = match mode {
        NoiseMode::Off => (Face::Off, "Off"),
        NoiseMode::Transparency => (Face::Transparency, "Transparency"),
        NoiseMode::NoiseCancelling => (Face::NoiseCancelling, "Noise Cancelling"),
        NoiseMode::Adaptive => (Face::Adaptive, "Adaptive"),
    };
    Segment::new(face, label, mode)
}

/// A mode inside a sentence.
const fn words(mode: NoiseMode) -> &'static str {
    match mode {
        NoiseMode::Off => "Off",
        NoiseMode::Transparency => "Transparency",
        NoiseMode::NoiseCancelling => "Noise cancelling",
        NoiseMode::Adaptive => "Adaptive",
    }
}

/// Where the earbuds are, without saying which is which: the device does not.
fn worn([first, second]: [Placement; 2]) -> String {
    if first == second {
        format!("Both {}", place(first))
    } else {
        format!("One {}, one {}", place(first), place(second))
    }
}

const fn place(placement: Placement) -> &'static str {
    match placement {
        Placement::InEar => "in the ear",
        Placement::OutOfEar => "out of the ear",
        Placement::InCase => "in the case",
        Placement::NotConnected => "not connected",
    }
}

/// The ear detection reading; before the first report, [`EAR_NOT_YET`] in place of a value.
fn ear_detection(r: &AirpodsReadings) -> Reading<[Placement; 2]> {
    match &r.ear_detection {
        Reading::Error(ReadError::NotReadYet) => Reading::Unsupported {
            reason: EAR_NOT_YET.to_owned(),
        },
        Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_) => {
            r.ear_detection.clone()
        }
    }
}

/// dc-api's reasons start in lower case (`dcx` prints them after a colon) and say "the earbuds"; a
/// row's line starts in upper case and names headphones as such.
fn sentence<T: Clone>(s: &DeviceSnapshot, reading: &Reading<T>) -> Reading<T> {
    match reading {
        Reading::Unsupported { reason } => {
            let reason = if s.class == Some(DeviceClass::Headphones) {
                reason.replace("the earbuds", "the headphones")
            } else {
                reason.clone()
            };
            let mut rest = reason.chars();
            let first = rest.next().map(|c| c.to_uppercase().to_string());
            Reading::Unsupported {
                reason: format!("{}{}", first.unwrap_or_default(), rest.as_str()),
            }
        }
        Reading::Value { .. } | Reading::Error(_) => reading.clone(),
    }
}

#[cfg(test)]
mod tests;
