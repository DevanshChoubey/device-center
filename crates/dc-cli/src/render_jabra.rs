//! What `dcx` prints for the readings of Jabra headphones and earbuds.

use dc_api::DeviceSnapshot;
use dc_api::jabra::{
    Body, EqPreset, Equalizer, Extra, HearThroughLevel, JabraReadings, JabraSetting, NoiseMode,
    extra_choices, extra_title_on, gain_words, model_of, not_tried,
};
use dc_core::Freshness;

use crate::render::{reading, switch, unrecognised, write_state};

/// The lines of a status block, as (label, text).
pub(crate) fn lines(s: &DeviceSnapshot, j: &JabraReadings) -> Vec<(String, String)> {
    let model = model_of(s);
    let body = model.map_or(Body::Earbuds, |m| m.body);
    let mut lines = vec![
        (
            "Noise control".to_owned(),
            reading(&j.noise_mode, |w| write_state(w, |v| mode(*v).to_owned())),
        ),
        (
            "HearThrough level".to_owned(),
            reading(&j.hear_through_level, |w| write_state(w, |v| level(*v))),
        ),
        (
            "Equalizer".to_owned(),
            reading(&j.equalizer, |w| write_state(w, curve)),
        ),
        (
            "In-ear detection".to_owned(),
            reading(&j.in_ear_detection, |w| write_state(w, |v| switch(*v))),
        ),
        (
            "Pause when taken out".to_owned(),
            reading(&j.auto_pause, |w| write_state(w, |v| switch(*v))),
        ),
        (
            "Wind noise reduction".to_owned(),
            reading(&j.reduce_wind, |w| write_state(w, |v| switch(*v))),
        ),
    ];
    if let Some(bands) = j.equalizer_bands {
        let ends = j.band_names().into_iter().zip(bands.limits());
        let words: Vec<_> = ends
            .map(|(name, limit)| format!("{name} (up to {})", gain_words(limit.into())))
            .collect();
        lines.push(("Equalizer bands".to_owned(), words.join(", ")));
    }
    for (extra, r) in &j.extras {
        let value = reading(r, |w| write_state(w, |v| choice(*extra, *v)));
        lines.push((extra_title_on(*extra, body).to_owned(), value));
    }
    let untried = model.and_then(not_tried);
    lines.extend(untried.map(|text| ("Note".to_owned(), text)));
    lines
}

fn choice(extra: Extra, place: u8) -> String {
    extra_choices(extra)
        .get(usize::from(place))
        .map_or_else(|| unrecognised(place), |word| (*word).to_owned())
}

/// The last value the device reported for the setting asked for, or why there is none.
pub(crate) fn confirmed_value(
    j: &JabraReadings,
    setting: JabraSetting,
) -> Result<(String, Freshness), String> {
    match setting {
        JabraSetting::NoiseMode(_) => crate::confirmed(&j.noise_mode, |v| mode(*v).to_owned()),
        JabraSetting::HearThroughLevel(_) => crate::confirmed(&j.hear_through_level, |v| level(*v)),
        JabraSetting::Equalizer(_) | JabraSetting::Curve(_) => {
            crate::confirmed(&j.equalizer, curve)
        }
        JabraSetting::Switch(which, _) => crate::confirmed(j.switch(which), |v| switch(*v)),
        JabraSetting::Extra(extra, _) => match j.extras.get(&extra) {
            Some(r) => crate::confirmed(r, |v| choice(extra, *v)),
            None => Err("this model does not have this setting".to_owned()),
        },
    }
}

const fn mode(v: NoiseMode) -> &'static str {
    match v {
        NoiseMode::Off => "Off",
        NoiseMode::HearThrough => "HearThrough",
        NoiseMode::Anc => "Noise cancelling",
    }
}

fn level(v: HearThroughLevel) -> String {
    format!("{} of 4", v.get())
}

fn curve(v: &Equalizer) -> String {
    let name = match v {
        Equalizer::Preset(EqPreset::Neutral) => "Neutral",
        Equalizer::Preset(EqPreset::BassBoost) => "Bass boost",
        Equalizer::Preset(EqPreset::Smooth) => "Smooth",
        Equalizer::Preset(EqPreset::Speech) => "Speech",
        Equalizer::Preset(EqPreset::TrebleBoost) => "Treble boost",
        Equalizer::Preset(EqPreset::Energize) => "Energize",
        Equalizer::Custom(gains) => {
            let words = gains.map(|g| gain_words(g.into()));
            return format!("Custom ({})", words.join(", "));
        }
    };
    name.to_owned()
}
