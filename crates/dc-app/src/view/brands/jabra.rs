//! The settings of Jabra devices on their device page (design/mock/brands/jabra.js, approved
//! 2026-12-21 by the coordinator, under the owner's delegation; gap G146).
//!
//! What a model reports is what its readings are (`Unsupported`: no row), and what it takes is
//! `dc_api::jabra::change_refused`; no model is named here.

use dc_api::jabra::{
    Body, EqPreset, Equalizer, Extra, GAIN_STEP, HearThroughLevel, JabraFeature, JabraModel,
    JabraReadings, JabraSetting, NoiseMode, Switch, change_refused, extra_choices, extra_title_on,
    gain_words, model_of, not_tried, nothing_sent,
};
use dc_api::{DeviceSnapshot, Setting};
use dc_core::WriteState;

use crate::view::kit::{
    CONFIRMED_NOTE, Face, Field, Kit, Page, Range, SETTINGS_GROUP, Segment, has, unrecognised,
};
use crate::view::time::Now;
use crate::writes::Writes;

/// Under the presets: the equalizer's own switch has no reading.
pub const EQ_NOTE: &str = "The earbuds do not say whether their equalizer is on.";
/// The same of headphones.
pub const EQ_NOTE_ON: &str = "The headphones do not say whether their equalizer is on.";
/// The same of earbuds that say their own bands: they are never asked, and nothing turns it on.
pub const EQ_NOTE_BANDS: &str =
    "Device Center cannot tell whether the equalizer of the earbuds is on.";
/// The footnote of a model known by name only.
pub const NAME_ONLY_NOTE: &str = "Change its settings in the Jabra Sound+ app.";
/// The footnote of a device that is not the model its name says.
pub const OTHER_PRODUCT_NOTE: &str =
    "Nothing is read or changed on a model Device Center does not know.";

/// Every noise mode, in the strip's order.
const MODES: [Segment<NoiseMode>; 3] = [
    Segment::new(Face::Off, "Off", NoiseMode::Off),
    Segment::new(Face::Transparency, "HearThrough", NoiseMode::HearThrough),
    Segment::new(Face::NoiseCancelling, "Noise Cancelling", NoiseMode::Anc),
];

/// The settings of `s`, or `None` for a device this module does not draw. See [`crate::view::kit`].
pub fn page(s: &DeviceSnapshot, writes: &Writes, now: &Now) -> Option<Page> {
    let r = s.jabra.as_ref()?;
    let k = Kit::new(s, writes, now);
    Some(match model_of(s) {
        None => other_product(k, r),
        Some(model) if nothing_sent(model).is_some() => name_only(k, model),
        Some(model) => settings(k, model, r),
    })
}

/// The device answered another product id than its name's: every reading has that reason, said
/// once.
fn other_product(mut k: Kit<'_>, r: &JabraReadings) -> Page {
    k.group(SETTINGS_GROUP);
    k.value("Model", &r.noise_mode, |m| mode(*m).to_owned());
    k.values_only(OTHER_PRODUCT_NOTE);
    k.finish()
}

fn name_only(mut k: Kit<'_>, model: &JabraModel) -> Page {
    k.group(SETTINGS_GROUP);
    k.reason(format!(
        "Device Center knows the {} by name only, so it sends it nothing and shows neither its \
         battery nor its settings.",
        model.name
    ));
    k.values_only(NAME_ONLY_NOTE);
    k.finish()
}

// The settings with a few fixed values, by the group they are shown in. A model has some of them.
const NOISE: &[Extra] = &[
    Extra::NoiseModes,
    Extra::HearThroughAlone,
    Extra::OlderNoiseControl,
    Extra::NoiseCancelling,
];
const NOISE_LEVELS: &[Extra] = &[
    Extra::NoiseCancellingLevel,
    Extra::OlderHearThrough,
    Extra::SixHearThroughLevels,
    Extra::SevenHearThroughLevels,
];
const CONTROLS: &[Extra] = &[
    Extra::PauseWhenApart,
    Extra::ButtonModes,
    Extra::OneEarbudHearThrough,
    Extra::HearThroughMusic,
    Extra::Announcements,
    Extra::VoicePrompts,
    Extra::ButtonSounds,
    Extra::Vibration,
];
const CALLS: &[Extra] = &[
    Extra::Sidetone,
    Extra::OwnVoice,
    Extra::SmallSidetone,
    Extra::CallSound,
    Extra::CallVolume,
    Extra::AnswerByWearing,
    Extra::MuteByTakingOut,
    Extra::MuteReminder,
    Extra::CallerName,
    Extra::Ringtone,
    Extra::BusyLight,
];
const BATTERY: &[Extra] = &[Extra::SleepTimer, Extra::LongSleepTimer];

fn settings(mut k: Kit<'_>, model: &JabraModel, r: &JabraReadings) -> Page {
    k.group("Noise control");
    if has(&r.noise_mode) {
        let offered: Vec<_> = MODES
            .into_iter()
            .filter(|segment| model.modes().contains(&segment.value))
            .collect();
        k.modes(
            "Noise control",
            &r.noise_mode,
            &offered,
            |m| mode(*m).to_owned(),
            |m| Setting::Jabra(JabraSetting::NoiseMode(m)),
        );
    }
    // The mode comes first, whichever of the two a model has.
    extras(&mut k, model, r, NOISE);
    if has(&r.hear_through_level) {
        k.slider(
            "HearThrough level",
            Field::from(&r.hear_through_level).map(|l| i32::from(l.get())),
            Range::new(0, i32::from(HearThroughLevel::MAX)),
            |v| format!("{v} of {}", HearThroughLevel::MAX),
            |v| Setting::Jabra(JabraSetting::HearThroughLevel(level(v))),
        )
        .sub("How much outside sound HearThrough lets in")
        .read_only(change_refused(model, JabraFeature::HearThroughLevel));
    }
    extras(&mut k, model, r, NOISE_LEVELS);
    switch(&mut k, model, r, Switch::ReduceWind);
    sound(&mut k, model, r);
    k.group("Controls");
    switch(&mut k, model, r, Switch::InEarDetection);
    switch(&mut k, model, r, Switch::AutoPause);
    extras(&mut k, model, r, CONTROLS);
    if !r.extras.is_empty() {
        k.group("Calls");
        extras(&mut k, model, r, CALLS);
        k.group("Battery");
        extras(&mut k, model, r, BATTERY);
    }
    if let Some(untried) = not_tried(model) {
        k.footnote(format!("{CONFIRMED_NOTE} {untried}"));
    }
    k.finish()
}

/// The equalizer. A device whose curve this app does not know has one row that says so.
fn sound(k: &mut Kit<'_>, model: &JabraModel, r: &JabraReadings) {
    k.group("Sound");
    if !has(&r.equalizer) {
        k.value("EQ preset", &r.equalizer, curve);
        return;
    }
    let presets = k.choice(
        "EQ preset",
        preset_field(r),
        &EqPreset::ALL.map(|p| (preset(p), Equalizer::Preset(p))),
        curve,
        |c| {
            Setting::Jabra(JabraSetting::Equalizer(match c {
                Equalizer::Preset(p) => p,
                // Never an option of the row above, and never what it asked for (`preset_field`).
                Equalizer::Custom(_) => EqPreset::Neutral,
            }))
        },
    );
    // Earbuds that say their bands take the gains alone.
    let own = r.equalizer_bands.is_some();
    if !own {
        presets.sub("Choosing one also turns the equalizer on");
    }
    own_bands(k, r);
    k.group_note(match model.body {
        Body::Earbuds | Body::Neckband if own => EQ_NOTE_BANDS,
        Body::Earbuds | Body::Neckband => EQ_NOTE,
        Body::Headband => EQ_NOTE_ON,
    });
}

/// The row of an on/off setting, on a model that has it.
fn switch(k: &mut Kit<'_>, model: &JabraModel, r: &JabraReadings, which: Switch) {
    let reading = r.switch(which);
    if !has(reading) {
        return;
    }
    let worn = matches!(model.body, Body::Headband);
    let (title, sub) = match which {
        Switch::InEarDetection if worn => {
            ("Wear detection", "Notices when you take the headphones off")
        }
        Switch::AutoPause if worn => (
            "Pause when taken off",
            "Pauses the music when you take the headphones off",
        ),
        Switch::InEarDetection => ("In-ear detection", "Notices when you take an earbud out"),
        Switch::AutoPause => (
            "Pause when taken out",
            "Pauses the music when you take an earbud out. Needs in-ear detection",
        ),
        Switch::ReduceWind => ("Reduce wind", "Less wind noise outdoors"),
    };
    k.switch(title, reading, |on| {
        Setting::Jabra(JabraSetting::Switch(which, on))
    })
    .sub(sub)
    .read_only(change_refused(model, JabraFeature::Switch(which)));
}

/// The rows of the settings with a few fixed values (design/mock/brands/jabra.js `jabra-extras`).
fn extras(k: &mut Kit<'_>, model: &JabraModel, r: &JabraReadings, these: &[Extra]) {
    for extra in these {
        let Some(reading) = r.extras.get(extra) else {
            continue;
        };
        let (title, choices) = (extra_title_on(*extra, model.body), extra_choices(*extra));
        let to = |place| Setting::Jabra(JabraSetting::Extra(*extra, place));
        let row = if choices == ["Off", "On"] {
            let on = Field::from(reading).map(|place| place == 1);
            k.switch(title, on, |on| to(u8::from(on)))
        } else {
            let options: Vec<_> = choices.iter().copied().zip(0_u8..).collect();
            let words = |place: &u8| {
                choices.get(usize::from(*place)).map_or_else(
                    || unrecognised(u32::from(*place)),
                    |word| (*word).to_owned(),
                )
            };
            k.choice(title, reading, &options, words, to)
        };
        if let Some(sub) = extra_sub(*extra, model.body) {
            row.sub(sub);
        }
    }
}

const fn extra_sub(extra: Extra, body: Body) -> Option<&'static str> {
    match extra {
        Extra::ButtonModes => Some("What a press of the button goes through"),
        Extra::OneEarbudHearThrough => Some("Turns on by itself while you wear only one"),
        Extra::CallVolume => {
            Some("Follows the noise around you, so calls can get louder by themselves")
        }
        Extra::AnswerByWearing | Extra::MuteByTakingOut => Some(match body {
            Body::Earbuds | Body::Neckband => "Needs in-ear detection",
            Body::Headband => "Needs wear detection",
        }),
        Extra::NoiseCancellingLevel => Some("5 is the strongest"),
        Extra::OlderHearThrough => Some("Whether you still hear your music while it is on"),
        Extra::BusyLight => Some("Shows others that you are in a call"),
        Extra::HearThroughMusic
        | Extra::Sidetone
        | Extra::CallSound
        | Extra::MuteReminder
        | Extra::SleepTimer
        | Extra::Announcements
        | Extra::OlderNoiseControl
        | Extra::NoiseCancelling
        | Extra::SixHearThroughLevels
        | Extra::SevenHearThroughLevels
        | Extra::PauseWhenApart
        | Extra::VoicePrompts
        | Extra::SmallSidetone
        | Extra::LongSleepTimer
        | Extra::CallerName
        | Extra::Vibration
        | Extra::ButtonSounds
        | Extra::Ringtone
        | Extra::NoiseModes
        | Extra::HearThroughAlone
        | Extra::OwnVoice => None,
    }
}

/// The level of a slider step; the slider has no other.
fn level(step: i32) -> HearThroughLevel {
    let step = u8::try_from(step.clamp(0, i32::from(HearThroughLevel::MAX))).unwrap_or(0);
    HearThroughLevel::new(step).unwrap_or(HearThroughLevel::LEAST)
}

/// The last write of the equalizer was an own curve, so its line belongs to the bands and not to the presets.
fn asked_by_a_band(r: &JabraReadings) -> bool {
    let asked = r.equalizer.value().and_then(|write| match write {
        WriteState::Pending { requested, .. } | WriteState::NotConfirmed { requested, .. } => {
            Some(requested)
        }
        WriteState::Confirmed(_) => None,
    });
    matches!(asked, Some(Equalizer::Custom(_)))
}

/// The curve the earbuds have, for every row a write is not about: that row stays confirmed.
fn unchanged(r: &JabraReadings) -> Field<Equalizer> {
    let shown = r.equalizer.value().map(|write| *write.shown());
    Field::from(&r.equalizer).map(move |e| shown.unwrap_or(e))
}

fn preset_field(r: &JabraReadings) -> Field<Equalizer> {
    if asked_by_a_band(r) {
        unchanged(r)
    } else {
        Field::from(&r.equalizer)
    }
}

/// A slider for each band, as far as the earbuds allow. A change keeps the gains of the others.
fn own_bands(k: &mut Kit<'_>, r: &JabraReadings) {
    let gains = |e: Equalizer| r.gains(e);
    let now = r.equalizer.value().map(|write| gains(*write.shown()));
    let bands = r.band_names().into_iter().zip(r.gain_limits());
    for (at, (title, limit)) in bands.enumerate() {
        let range = Range::new(i32::from(limit).saturating_neg(), i32::from(limit))
            .step(i32::from(GAIN_STEP));
        let field = if asked_by_a_band(r) {
            Field::from(&r.equalizer)
        } else {
            unchanged(r)
        };
        k.slider(
            &title,
            field.map(move |e: Equalizer| gains(e).get(at).copied().unwrap_or(0)),
            range,
            |v| gain_words(*v),
            move |v| {
                let mut gains = now.unwrap_or_default();
                if let Some(own) = gains.get_mut(at) {
                    *own = i16::try_from(v).unwrap_or(0);
                }
                Setting::Jabra(JabraSetting::Curve(gains))
            },
        );
    }
}

const fn mode(m: NoiseMode) -> &'static str {
    match m {
        NoiseMode::Off => "Off",
        NoiseMode::HearThrough => "HearThrough",
        NoiseMode::Anc => "Noise Cancelling",
    }
}

const fn preset(p: EqPreset) -> &'static str {
    match p {
        EqPreset::Neutral => "Neutral",
        EqPreset::BassBoost => "Bass boost",
        EqPreset::Smooth => "Smooth",
        EqPreset::Speech => "Speech",
        EqPreset::TrebleBoost => "Treble boost",
        EqPreset::Energize => "Energize",
    }
}

fn curve(c: &Equalizer) -> String {
    match c {
        Equalizer::Preset(p) => preset(*p),
        // No preset has these gains.
        Equalizer::Custom(_) => "custom curve",
    }
    .to_owned()
}

#[cfg(test)]
mod tests;
