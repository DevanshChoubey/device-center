//! The settings of Nothing and CMF devices on their device page (gap G133; `design/mock/brands/nothing.js`,
//! approved 2026-12-21 by the coordinator, under the owner's delegation).
//!
//! What a model has, what can be chosen and why something cannot be changed all come from
//! [`NothingReadings`]: its choices, [`NothingReadings::off_reason`] and
//! [`NothingReadings::change_refusal`]. No model is named here. A feature the model lacks has no
//! row; one that is turned off on it has a dash and the reason, as in `dcx status`. Multipoint on a
//! model that restarts when it changes shows its value and that reason, and no switch.

use dc_api::nothing::{
    EnhancedBass, NothingEq, NothingFeature, NothingNoise, NothingReadings, NothingSetting,
};
use dc_api::{DeviceSnapshot, Setting};
use dc_core::{DeviceClass, Reading, WriteState};

use crate::view::kit::{Face, Field, Kit, Page, Range, Segment};
use crate::view::time::Now;
use crate::writes::Writes;

const NOISE: &str = "Noise control";
const LEVEL: &str = "Noise cancelling level";
const PERSONALIZED: &str = "Personalised noise cancelling";
const EQ: &str = "EQ preset";
const BASS: &str = "Enhanced bass";
const BASS_LEVEL: &str = "Bass level";
const SPATIAL: &str = "Spatial audio";
const IN_EAR: &str = "In-ear detection";
const LATENCY: &str = "Low latency";
const MULTIPOINT: &str = "Multipoint";

/// The line under a bass level that cannot move now.
const BASS_LOCKED: &str = "Turn on Enhanced bass to change the level.";
const IN_EAR_SUB: &str = "The earbuds pause music when one comes out";
const LATENCY_SUB: &str = "Less audio delay, for games";
/// Under multipoint while it is on: what turning it off does.
const MULTIPOINT_ON: &str = "Turning it off disconnects the other device.";

/// The settings of `s`, or `None` for a device this module does not draw: another brand's, or one
/// whose model is not known yet. See [`crate::view::kit`].
pub fn page(s: &DeviceSnapshot, writes: &Writes, now: &Now) -> Option<Page> {
    let n = s.nothing.as_ref()?;
    s.model?;
    let mut k = Kit::new(s, writes, now);

    k.group(NOISE);
    noise(&mut k, n);
    toggle(
        &mut k,
        n,
        NothingFeature::PersonalizedAnc,
        PERSONALIZED,
        &n.personalized_anc,
        None,
        NothingSetting::PersonalizedAnc,
    );

    k.group("Sound");
    equalizer(&mut k, n);
    bass(&mut k, n);
    toggle(
        &mut k,
        n,
        NothingFeature::Spatial,
        SPATIAL,
        &n.spatial_audio,
        None,
        NothingSetting::SpatialAudio,
    );

    let headphones = s.class == Some(DeviceClass::Headphones);
    k.group("Controls");
    toggle(
        &mut k,
        n,
        NothingFeature::InEar,
        IN_EAR,
        &n.in_ear_detection,
        (!headphones).then_some(IN_EAR_SUB),
        NothingSetting::InEarDetection,
    );
    toggle(
        &mut k,
        n,
        NothingFeature::Latency,
        LATENCY,
        &n.low_latency,
        Some(LATENCY_SUB),
        NothingSetting::LowLatency,
    );
    let on = Field::from(&n.multipoint).shown().copied();
    toggle(
        &mut k,
        n,
        NothingFeature::Multipoint,
        MULTIPOINT,
        &n.multipoint,
        Some(match (on, headphones) {
            (Some(false), true) => "The headphones keep one connection at a time.",
            (Some(false), false) => "The earbuds keep one connection at a time.",
            (Some(true) | None, _) => MULTIPOINT_ON,
        }),
        NothingSetting::Multipoint,
    );
    Some(k.finish())
}

fn set(setting: NothingSetting) -> Setting {
    Setting::Nothing(setting)
}

/// Whether `feature` has no control and no value here: nothing is drawn for one the model lacks,
/// a dash with the reason for one that is turned off on it.
fn missing<T: Clone>(
    k: &mut Kit<'_>,
    n: &NothingReadings,
    feature: NothingFeature,
    title: &str,
    reading: &Reading<WriteState<T>>,
) -> bool {
    if let Some(reason) = n.off_reason(feature) {
        let off = Reading::<WriteState<T>>::Unsupported {
            reason: sentence(reason),
        };
        k.value(title, &off, |_| String::new());
        return true;
    }
    matches!(reading, Reading::Unsupported { .. })
}

/// Why `feature` is only read on this model, as a line of the page.
fn read_only(n: &NothingReadings, feature: NothingFeature) -> Option<String> {
    n.change_refusal(feature).map(sentence)
}

/// A reason of dc-api, which sits inside a sentence there, as a sentence.
fn sentence(reason: &str) -> String {
    let mut chars = reason.chars();
    let first = chars.next().map(|c| c.to_uppercase().to_string());
    format!("{}{}.", first.unwrap_or_default(), chars.as_str())
}

/// A switch row.
fn toggle(
    k: &mut Kit<'_>,
    n: &NothingReadings,
    feature: NothingFeature,
    title: &str,
    reading: &Reading<WriteState<bool>>,
    sub: Option<&str>,
    to: impl Fn(bool) -> NothingSetting,
) {
    if missing(k, n, feature, title, reading) {
        return;
    }
    let row = k.switch(title, reading, |on| set(to(on)));
    if let Some(sub) = sub {
        row.sub(sub);
    }
    row.read_only(read_only(n, feature));
}

/// A mode as the strip sees it: two levels of noise cancelling are the same segment, so a change of
/// the level alone belongs to the level row and leaves the strip confirmed.
#[derive(Debug, Clone, Copy)]
struct Strip(NothingNoise);

impl PartialEq for Strip {
    fn eq(&self, other: &Self) -> bool {
        face(self.0) == face(other.0)
    }
}

fn face(mode: NothingNoise) -> Face {
    match mode {
        NothingNoise::Off => Face::Off,
        NothingNoise::Transparency => Face::Transparency,
        NothingNoise::NoiseCancelling
        | NothingNoise::AncLow
        | NothingNoise::AncMid
        | NothingNoise::AncHigh => Face::NoiseCancelling,
        NothingNoise::AncAdaptive => Face::Adaptive,
    }
}

/// Noise cancelling from the lowest level up; a model has some of them, or the one without levels.
const LEVELS: [(&str, NothingNoise); 3] = [
    ("Low", NothingNoise::AncLow),
    ("Mid", NothingNoise::AncMid),
    ("High", NothingNoise::AncHigh),
];

/// The strip, and the level row while noise cancelling is on.
fn noise(k: &mut Kit<'_>, n: &NothingReadings) {
    if missing(k, n, NothingFeature::Noise, NOISE, &n.noise_control) {
        return;
    }
    let offered = |mode: &NothingNoise| n.choices.noise.contains(mode);
    // Choosing noise cancelling from another mode asks for the strongest the model has: the
    // device does not report the level it would go back to.
    let cancelling = [
        NothingNoise::AncHigh,
        NothingNoise::AncMid,
        NothingNoise::AncLow,
        NothingNoise::NoiseCancelling,
    ]
    .into_iter()
    .find(offered);
    let segments: Vec<Segment<Strip>> = [
        Some(("Off", NothingNoise::Off)),
        Some(("Transparency", NothingNoise::Transparency)),
        cancelling.map(|mode| ("Noise Cancelling", mode)),
        Some(("Adaptive", NothingNoise::AncAdaptive)),
    ]
    .into_iter()
    .flatten()
    .filter(|(_, mode)| offered(mode))
    .map(|(label, mode)| Segment::new(face(mode), label, Strip(mode)))
    .collect();
    k.modes(
        NOISE,
        Field::from(&n.noise_control).map(Strip),
        &segments,
        |mode| noise_words(mode.0).to_owned(),
        |mode| set(NothingSetting::NoiseControl(mode.0)),
    )
    .read_only(read_only(n, NothingFeature::Noise));

    let levels: Vec<(&str, NothingNoise)> = LEVELS
        .into_iter()
        .filter(|(_, mode)| offered(mode))
        .collect();
    let field = Field::from(&n.noise_control);
    let Some(current) = field.shown().copied() else {
        return;
    };
    let is_level = |mode: NothingNoise| levels.iter().any(|(_, level)| *level == mode);
    if levels.len() > 1 && is_level(current) {
        k.choice(
            LEVEL,
            // A change to another mode is the strip's.
            field.map(|mode| if is_level(mode) { mode } else { current }),
            &levels,
            |mode| level_words(*mode).to_owned(),
            |mode| set(NothingSetting::NoiseControl(mode)),
        )
        .read_only(read_only(n, NothingFeature::Noise));
    }
}

fn noise_words(mode: NothingNoise) -> &'static str {
    match mode {
        NothingNoise::Off => "Off",
        NothingNoise::Transparency => "Transparency",
        NothingNoise::NoiseCancelling => "Noise cancelling",
        NothingNoise::AncLow => "Noise cancelling, low",
        NothingNoise::AncMid => "Noise cancelling, mid",
        NothingNoise::AncHigh => "Noise cancelling, high",
        NothingNoise::AncAdaptive => "Adaptive",
    }
}

/// The level alone, under the level row's title.
fn level_words(mode: NothingNoise) -> &'static str {
    LEVELS
        .iter()
        .find(|(_, level)| *level == mode)
        .map_or(noise_words(mode), |(label, _)| label)
}

/// The presets, and which of the model's are turned off.
fn equalizer(k: &mut Kit<'_>, n: &NothingReadings) {
    if missing(k, n, NothingFeature::Eq, EQ, &n.eq_preset) {
        return;
    }
    let presets: Vec<(&str, NothingEq)> =
        n.choices.eq.iter().map(|p| (eq_label(*p), *p)).collect();
    k.choice(
        EQ,
        &n.eq_preset,
        &presets,
        |preset| eq_label(*preset).to_owned(),
        |preset| set(NothingSetting::EqPreset(preset)),
    )
    .read_only(read_only(n, NothingFeature::Eq));
    // Empty where the equalizer is only read.
    if let Some(line) = presets_off(&n.choices.eq_off) {
        k.reason(line);
    }
}

/// "Voice and More bass are turned off for this model until …".
fn presets_off(presets: &[NothingEq]) -> Option<String> {
    let names: Vec<&str> = presets.iter().map(|p| eq_label(*p)).collect();
    let (last, rest) = names.split_last()?;
    Some(if rest.is_empty() {
        format!("{last} is turned off for this model until it is checked on a real device.")
    } else {
        format!(
            "{} and {last} are turned off for this model until they are checked on a real device.",
            rest.join(", ")
        )
    })
}

fn eq_label(preset: NothingEq) -> &'static str {
    match preset {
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
}

/// The switch and the level. The device keeps one setting with both, so the switch sends the
/// level it last reported.
fn bass(k: &mut Kit<'_>, n: &NothingReadings) {
    let feature = NothingFeature::Bass;
    if missing(k, n, feature, BASS, &n.enhanced_bass) {
        return;
    }
    let field = Field::from(&n.enhanced_bass);
    let max = n.choices.bass_max.unwrap_or(1).max(1);
    let shown = field.shown().copied();
    let keep = shown.map_or(1, |b| b.level).clamp(1, max);
    k.switch(BASS, field.clone().map(|b| b.enabled), |enabled| {
        set(NothingSetting::EnhancedBass(EnhancedBass {
            enabled,
            level: keep,
        }))
    })
    .read_only(read_only(n, feature));
    // Without a value the switch row says why.
    let Some(shown) = shown else {
        return;
    };
    k.slider(
        BASS_LEVEL,
        // Turning it on is the switch's change, whatever level goes with it.
        field.map(|b| if shown.enabled { b.level } else { shown.level }),
        Range::new(1, i32::from(max)),
        i32::to_string,
        |level| {
            set(NothingSetting::EnhancedBass(EnhancedBass {
                enabled: true,
                // The slider's range is 1 to `max`, a `u8`.
                level: u8::try_from(level).unwrap_or(max),
            }))
        },
    )
    .locked((!shown.enabled).then_some(BASS_LOCKED))
    .read_only(read_only(n, feature));
}

#[cfg(test)]
mod tests;
