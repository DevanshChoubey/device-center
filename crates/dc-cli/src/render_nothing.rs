//! What `dcx` prints for Nothing and CMF readings: every value with its freshness, or a dash and
//! the reason it has none (rules A1, A2). Battery and firmware are the generic lines.

use dc_api::nothing::{
    EnhancedBass, NothingEq, NothingFeature, NothingNoise, NothingReadings, NothingSetting,
};
use dc_core::{Freshness, ReadError, Reading, WriteState};

use crate::render::{printable, reading, switch, write_state};

/// The Nothing lines of a status block, as (label, text): one per reading the model has.
pub(crate) fn lines(n: &NothingReadings) -> Vec<(String, String)> {
    let switch_line =
        |r: &Reading<WriteState<bool>>| reading(r, |w| write_state(w, |v| switch(*v)));
    let all = [
        ("Model id", Some(reading(&n.model_id, |id| printable(id)))),
        (
            "Noise control",
            shown(n, NothingFeature::Noise, &n.noise_control, |w| {
                reading(w, |w| write_state(w, |v| noise(*v)))
            }),
        ),
        (
            "Personalised ANC",
            shown(
                n,
                NothingFeature::PersonalizedAnc,
                &n.personalized_anc,
                switch_line,
            ),
        ),
        (
            "Equalizer",
            shown(n, NothingFeature::Eq, &n.eq_preset, |w| match w {
                // Not the device's mistake: some preset numbers have no settled name here.
                Reading::Error(ReadError::InvalidValue { raw, .. })
                    if !n.choices.eq_off.is_empty() =>
                {
                    format!("—  preset number {raw} has no confirmed name on this model yet")
                }
                Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_) => {
                    reading(w, |w| write_state(w, |v| eq(*v)))
                }
            }),
        ),
        (
            "Enhanced bass",
            shown(n, NothingFeature::Bass, &n.enhanced_bass, |w| {
                reading(w, |w| write_state(w, |v| bass(*v)))
            }),
        ),
        (
            "Low latency mode",
            shown(n, NothingFeature::Latency, &n.low_latency, switch_line),
        ),
        (
            "In-ear detection",
            shown(n, NothingFeature::InEar, &n.in_ear_detection, switch_line),
        ),
        (
            "Spatial audio",
            shown(n, NothingFeature::Spatial, &n.spatial_audio, switch_line),
        ),
        (
            "Multipoint",
            shown(n, NothingFeature::Multipoint, &n.multipoint, switch_line).map(|text| {
                if n.choices.multipoint_settable || !matches!(n.multipoint, Reading::Value { .. }) {
                    text
                } else {
                    format!("{text}  (read only: this model restarts when it changes)")
                }
            }),
        ),
    ];
    all.into_iter()
        .filter_map(|(label, text)| text.map(|t| (label.to_owned(), t)))
        .collect()
}

/// The line of a reading, or `None` when the model does not have it (it is `Unsupported`). One that
/// is turned off on this model has a line: it says why.
fn shown<T>(
    n: &NothingReadings,
    feature: NothingFeature,
    r: &Reading<T>,
    show: impl Fn(&Reading<T>) -> String,
) -> Option<String> {
    let missing = matches!(r, Reading::Unsupported { .. }) && n.off_reason(feature).is_none();
    (!missing).then(|| match (r, n.read_only_reason(feature)) {
        (Reading::Value { .. }, Some(why)) => format!("{}  (read only: {why})", show(r)),
        (Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_), _) => show(r),
    })
}

/// The last value the device confirmed for the setting asked for, as `dcx set` words it, with its
/// freshness, or why the reading has none.
pub(crate) fn confirmed_value(
    n: &NothingReadings,
    setting: NothingSetting,
) -> Result<(String, Freshness), String> {
    use crate::confirmed;
    match setting {
        NothingSetting::NoiseControl(_) => confirmed(&n.noise_control, |v| noise(*v)),
        NothingSetting::PersonalizedAnc(_) => confirmed(&n.personalized_anc, |v| switch(*v)),
        NothingSetting::EqPreset(_) => confirmed(&n.eq_preset, |v| eq(*v)),
        NothingSetting::EnhancedBass(_) => confirmed(&n.enhanced_bass, |v| bass(*v)),
        NothingSetting::LowLatency(_) => confirmed(&n.low_latency, |v| switch(*v)),
        NothingSetting::InEarDetection(_) => confirmed(&n.in_ear_detection, |v| switch(*v)),
        NothingSetting::SpatialAudio(_) => confirmed(&n.spatial_audio, |v| switch(*v)),
        NothingSetting::Multipoint(_) => confirmed(&n.multipoint, |v| switch(*v)),
    }
}

/// A noise control mode as `dcx set … nothing noise` spells it.
pub(crate) fn noise_word(m: NothingNoise) -> &'static str {
    match m {
        NothingNoise::Off => "off",
        NothingNoise::Transparency => "transparency",
        NothingNoise::NoiseCancelling => "anc",
        NothingNoise::AncLow => "anc-low",
        NothingNoise::AncMid => "anc-mid",
        NothingNoise::AncHigh => "anc-high",
        NothingNoise::AncAdaptive => "adaptive",
    }
}

/// An equalizer preset as `dcx set … nothing eq` spells it.
pub(crate) fn eq_word(p: NothingEq) -> &'static str {
    match p {
        NothingEq::Balanced => "balanced",
        NothingEq::Voice => "voice",
        NothingEq::MoreTreble => "more-treble",
        NothingEq::MoreBass => "more-bass",
        NothingEq::Custom => "custom",
        NothingEq::Advanced => "advanced",
        NothingEq::Dirac => "dirac",
        NothingEq::Pop => "pop",
        NothingEq::Rock => "rock",
        NothingEq::Electronic => "electronic",
        NothingEq::EnhanceVocals => "enhance-vocals",
        NothingEq::Classical => "classical",
    }
}

fn noise(m: NothingNoise) -> String {
    match m {
        NothingNoise::Off => "Off",
        NothingNoise::Transparency => "Transparency",
        NothingNoise::NoiseCancelling => "Noise cancelling",
        NothingNoise::AncLow => "Noise cancelling, low",
        NothingNoise::AncMid => "Noise cancelling, mid",
        NothingNoise::AncHigh => "Noise cancelling, high",
        NothingNoise::AncAdaptive => "Adaptive noise cancelling",
    }
    .to_owned()
}

fn eq(p: NothingEq) -> String {
    match p {
        NothingEq::Balanced => "Balanced",
        NothingEq::Voice => "Voice",
        NothingEq::MoreTreble => "More treble",
        NothingEq::MoreBass => "More bass",
        NothingEq::Custom => "Custom",
        NothingEq::Advanced => "Advanced",
        NothingEq::Dirac => "Dirac",
        NothingEq::Pop => "Pop",
        NothingEq::Rock => "Rock",
        NothingEq::Electronic => "Electronic",
        NothingEq::EnhanceVocals => "Enhance vocals",
        NothingEq::Classical => "Classical",
    }
    .to_owned()
}

/// "Off", or "On, level 3".
fn bass(b: EnhancedBass) -> String {
    if b.enabled {
        format!("On, level {}", b.level)
    } else {
        "Off".to_owned()
    }
}
