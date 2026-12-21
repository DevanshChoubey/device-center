//! The settings of Bose devices on their device page (G132). The mock is
//! design/mock/brands/bose.js, approved 2026-12-21 by the coordinator, under the owner's
//! delegation. What each model has and may change is `dc_api::bose`'s to say; a model with nothing
//! to change shows what it reports.

use dc_api::bose::{
    AnrMode, AudioMode, BoseEqPreset, BoseFeature, BoseReadings, BoseSetting, BoseSupport, EqBand,
    Language, Sidetone, SpatialMode, VoicePrompts, bose_auto_power_off_minutes,
    bose_eq_preset_gains, bose_languages, bose_named_modes, bose_support,
};
use dc_api::{DeviceSnapshot, Setting};
use dc_core::{Part, PartReading, Reading, WriteState};

use crate::view::device::NO_SETTINGS_YET;
use crate::view::kit::{Field, Kit, Page, Range, signed, unrecognised};
use crate::view::time::Now;
use crate::writes::Writes;

const FEATURES: [BoseFeature; 12] = [
    BoseFeature::Anr,
    BoseFeature::NoiseCancelling,
    BoseFeature::AudioMode,
    BoseFeature::Eq,
    BoseFeature::Spatial,
    BoseFeature::Multipoint,
    BoseFeature::Sidetone,
    BoseFeature::AutoAnswer,
    BoseFeature::AutoPause,
    BoseFeature::AutoTransparency,
    BoseFeature::VoicePrompts,
    BoseFeature::AutoPowerOff,
];

const EQ_PRESETS: [(&str, BoseEqPreset); 5] = [
    ("Flat", BoseEqPreset::Flat),
    ("Bass boost", BoseEqPreset::BassBoost),
    ("Bass reducer", BoseEqPreset::BassReducer),
    ("Treble boost", BoseEqPreset::TrebleBoost),
    ("Treble reducer", BoseEqPreset::TrebleReducer),
];

/// The bands' titles, in the device's order.
const BANDS: [&str; 3] = ["Bass", "Mid", "Treble"];

/// The settings of `s`, or `None` for a device this module does not draw. See [`crate::view::kit`].
pub fn page(s: &DeviceSnapshot, writes: &Writes, now: &Now) -> Option<Page> {
    let r = s.bose.as_ref()?;
    let mut k = Kit::new(s, writes, now);
    if FEATURES
        .iter()
        .all(|f| bose_support(s, *f) == BoseSupport::Absent)
    {
        k.group("Readings");
        in_ear(&mut k, &r.in_ear);
        k.value("Firmware", Field::reported(&s.firmware), Clone::clone);
        k.values_only(format!("{NO_SETTINGS_YET}."));
        return Some(k.finish());
    }
    noise(&mut k, s, r);
    sound(&mut k, s, r);
    calls(&mut k, s, r);
    wearing(&mut k, s, r);
    prompts(&mut k, s, r);
    device(&mut k, s, r);
    Some(k.finish())
}

fn has(s: &DeviceSnapshot, feature: BoseFeature) -> bool {
    bose_support(s, feature) != BoseSupport::Absent
}

/// Why `feature` is never changed on this model, as a sentence.
fn never(s: &DeviceSnapshot, feature: BoseFeature) -> Option<String> {
    match bose_support(s, feature) {
        BoseSupport::ReadOnly(reason) => Some(sentence(reason)),
        BoseSupport::Absent | BoseSupport::Changeable => None,
    }
}

/// dc-api's reasons are clauses: "the mode sets …" becomes "The mode sets ….".
fn sentence(reason: &str) -> String {
    let mut letters = reason.chars();
    letters.next().map_or_else(String::new, |first| {
        format!("{}{}.", first.to_uppercase(), letters.as_str())
    })
}

fn noise(k: &mut Kit<'_>, s: &DeviceSnapshot, r: &BoseReadings) {
    k.group("Noise control");
    if has(s, BoseFeature::Anr) {
        k.choice(
            "Noise cancelling",
            &r.anr,
            &[
                ("Off", AnrMode::Off),
                ("Low", AnrMode::Low),
                ("High", AnrMode::High),
            ],
            |m| anr_words(*m),
            |m| Setting::Bose(BoseSetting::Anr(m)),
        )
        .read_only(never(s, BoseFeature::Anr));
    }
    if has(s, BoseFeature::AudioMode) {
        let modes: Vec<(&str, AudioMode)> = bose_named_modes(s)
            .into_iter()
            .filter_map(|m| Some((m.name?, m)))
            .collect();
        k.choice(
            "Mode",
            &r.audio_mode,
            &modes,
            |m| mode_words(*m),
            |m| Setting::Bose(BoseSetting::AudioMode(m.index)),
        )
        .read_only(never(s, BoseFeature::AudioMode));
    }
    if has(s, BoseFeature::NoiseCancelling) {
        // No model can change it: the mode sets it.
        let row = k.value("Noise cancelling level", &r.noise_cancelling, |c| {
            if c.enabled {
                c.level.to_string()
            } else {
                format!("Off (level {})", c.level)
            }
        });
        if let Some(reason) = never(s, BoseFeature::NoiseCancelling) {
            row.sub(reason);
        }
    }
}

fn sound(k: &mut Kit<'_>, s: &DeviceSnapshot, r: &BoseReadings) {
    k.group("Sound");
    if has(s, BoseFeature::Eq) {
        equalizer(k, s, &r.eq);
    }
    if has(s, BoseFeature::Spatial) {
        k.choice(
            "Spatial audio",
            &r.spatial,
            &[
                ("Off", SpatialMode::Off),
                ("Still", SpatialMode::Still),
                ("Motion", SpatialMode::Motion),
            ],
            |m| spatial_words(*m),
            |m| Setting::Bose(BoseSetting::Spatial(m)),
        )
        .read_only(never(s, BoseFeature::Spatial));
    }
}

/// The bands the device reports, with the presets over them. A preset is three gains, never a
/// value of its own, so one write is behind all four rows: the preset row speaks of a write that
/// asks for a preset, the bands of any other.
fn equalizer(k: &mut Kit<'_>, s: &DeviceSnapshot, eq: &Reading<WriteState<Vec<EqBand>>>) {
    if let Some(bands) = eq.value().map(WriteState::shown)
        && bands.len() != BANDS.len()
    {
        k.value("Equalizer", eq, |b| {
            format!("{} bands, not the expected three", b.len())
        });
        return;
    }
    let presets: Vec<(&str, [i8; 3])> = EQ_PRESETS
        .iter()
        .filter_map(|(label, p)| Some((*label, bose_eq_preset_gains(*p)?)))
        .collect();
    let preset_asked = match eq.value() {
        Some(
            WriteState::Pending { requested, .. } | WriteState::NotConfirmed { requested, .. },
        ) => presets.iter().any(|(_, g)| *g == gains(requested)),
        Some(WriteState::Confirmed(_)) | None => false,
    };
    k.choice(
        "EQ preset",
        Field::from(&said_if(preset_asked, eq)).map(|b| gains(&b)),
        &presets,
        |g| {
            presets
                .iter()
                .find(|(_, p)| p == g)
                .map_or_else(|| "Custom".to_owned(), |(label, _)| (*label).to_owned())
        },
        |g| Setting::Bose(BoseSetting::Eq(g.map(Some))),
    )
    .read_only(never(s, BoseFeature::Eq));
    let bands = said_if(!preset_asked, eq);
    for (at, title) in BANDS.into_iter().enumerate() {
        // A reading without a value draws no slider, so its range is never seen.
        let range = eq
            .value()
            .and_then(|w| w.shown().get(at))
            .map_or(Range::new(0, 0), |b| {
                Range::new(i32::from(b.min), i32::from(b.max))
            });
        k.slider(
            title,
            Field::from(&bands).map(|b| b.get(at).map_or(0, |b| b.gain)),
            range,
            signed,
            |v| {
                let mut asked = [None; 3];
                if let Some(band) = asked.get_mut(at) {
                    *band = i8::try_from(v).ok();
                }
                Setting::Bose(BoseSetting::Eq(asked))
            },
        )
        .read_only(never(s, BoseFeature::Eq));
    }
}

/// `eq` as it is, or without what its write asks for. The page still waits for it: the other rows
/// of the same reading say so.
fn said_if(
    speaks: bool,
    eq: &Reading<WriteState<Vec<EqBand>>>,
) -> Reading<WriteState<Vec<EqBand>>> {
    match eq {
        Reading::Value { value, freshness } if !speaks => Reading::Value {
            value: WriteState::Confirmed(value.shown().clone()),
            freshness: *freshness,
        },
        Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_) => eq.clone(),
    }
}

/// The gains of the three bands (bass, mid, treble).
fn gains(bands: &[EqBand]) -> [i8; 3] {
    let mut out = [0; 3];
    for (gain, band) in out.iter_mut().zip(bands) {
        *gain = band.gain;
    }
    out
}

fn calls(k: &mut Kit<'_>, s: &DeviceSnapshot, r: &BoseReadings) {
    k.group("On calls");
    if has(s, BoseFeature::Sidetone) {
        k.choice(
            "Sidetone",
            &r.sidetone,
            &[
                ("Off", Sidetone::Off),
                ("Low", Sidetone::Low),
                ("Medium", Sidetone::Medium),
                ("High", Sidetone::High),
            ],
            |v| sidetone_words(*v),
            |v| Setting::Bose(BoseSetting::Sidetone(v)),
        )
        .sub("Hear yourself on calls")
        .read_only(never(s, BoseFeature::Sidetone));
    }
    if has(s, BoseFeature::AutoAnswer) {
        k.switch("Auto answer", &r.auto_answer, |on| {
            Setting::Bose(BoseSetting::AutoAnswer(on))
        })
        .sub("Answers calls while you wear the earbuds")
        .read_only(never(s, BoseFeature::AutoAnswer));
    }
}

fn wearing(k: &mut Kit<'_>, s: &DeviceSnapshot, r: &BoseReadings) {
    k.group("Wearing");
    in_ear(k, &r.in_ear);
    if has(s, BoseFeature::AutoPause) {
        k.switch("Auto pause", &r.auto_pause, |on| {
            Setting::Bose(BoseSetting::AutoPause(on))
        })
        .sub("The earbuds pause music when one comes out")
        .read_only(never(s, BoseFeature::AutoPause));
    }
    if has(s, BoseFeature::AutoTransparency) {
        k.switch("Auto transparency", &r.auto_transparency, |on| {
            Setting::Bose(BoseSetting::AutoTransparency(on))
        })
        .sub("The earbuds switch to transparency when one comes out")
        .read_only(never(s, BoseFeature::AutoTransparency));
    }
}

fn in_ear(k: &mut Kit<'_>, parts: &[PartReading<bool>]) {
    for p in parts {
        let title = match p.part {
            Part::Left => "Left earbud",
            Part::Right => "Right earbud",
            // dc-api lists the two earbuds only.
            Part::Case | Part::Single => continue,
        };
        k.value(title, Field::reported(&p.reading), |inside| {
            if *inside { "In ear" } else { "Not in ear" }.to_owned()
        });
    }
}

/// One reading: on or off, the language, and on some devices the battery announcement.
fn prompts(k: &mut Kit<'_>, s: &DeviceSnapshot, r: &BoseReadings) {
    if !has(s, BoseFeature::VoicePrompts) {
        return;
    }
    let shown: Option<&VoicePrompts> = r.voice_prompts.value().map(WriteState::shown);
    let refusal = never(s, BoseFeature::VoicePrompts);
    k.group("Voice prompts");
    k.switch(
        "Voice prompts",
        Field::from(&r.voice_prompts).map(|v| v.enabled),
        |on| {
            Setting::Bose(BoseSetting::VoicePrompts {
                enabled: Some(on),
                language: None,
                battery_announce: None,
            })
        },
    )
    .read_only(refusal.clone());
    let languages: Vec<(String, Language)> = shown
        .map(bose_languages)
        .unwrap_or_default()
        .into_iter()
        .map(|l| (language_words(l), l))
        .collect();
    k.choice(
        "Prompt language",
        Field::from(&r.voice_prompts).map(|v| v.language),
        &languages,
        |l| language_words(*l),
        |l| {
            Setting::Bose(BoseSetting::VoicePrompts {
                enabled: None,
                language: Some(l),
                battery_announce: None,
            })
        },
    )
    .read_only(refusal.clone());
    // Only a device that reports the announcement has it.
    if shown.is_some_and(|v| v.battery_announce.is_some()) {
        k.switch(
            "Announce battery level",
            Field::from(&r.voice_prompts).map(|v| v.battery_announce == Some(true)),
            |on| {
                Setting::Bose(BoseSetting::VoicePrompts {
                    enabled: None,
                    language: None,
                    battery_announce: Some(on),
                })
            },
        )
        .read_only(refusal);
    }
}

fn device(k: &mut Kit<'_>, s: &DeviceSnapshot, r: &BoseReadings) {
    k.group("Connected devices");
    if has(s, BoseFeature::Multipoint) {
        let two = r.multipoint.value().map(WriteState::shown) == Some(&true);
        k.switch("Connect to two devices", &r.multipoint, |on| {
            Setting::Bose(BoseSetting::Multipoint(on))
        })
        .sub(if two {
            "Turning it off disconnects the other device."
        } else {
            "The earbuds keep one connection at a time."
        })
        .read_only(never(s, BoseFeature::Multipoint));
    }
    k.group("Power");
    if has(s, BoseFeature::AutoPowerOff) {
        let times: Vec<(String, u8)> = bose_auto_power_off_minutes(s)
            .iter()
            .map(|m| (time_words(*m), *m))
            .collect();
        k.choice(
            "Auto power off",
            &r.auto_power_off,
            &times,
            |m| time_words(*m),
            |m| Setting::Bose(BoseSetting::AutoPowerOff(m)),
        )
        .read_only(never(s, BoseFeature::AutoPowerOff));
    }
}

fn mode_words(m: AudioMode) -> String {
    match m.name {
        Some(name) => name.to_owned(),
        None => format!("mode {} (name not read)", m.index),
    }
}

fn anr_words(m: AnrMode) -> String {
    match m {
        AnrMode::Off => "Off".to_owned(),
        AnrMode::Low => "Low".to_owned(),
        AnrMode::High => "High".to_owned(),
        AnrMode::Unknown(code) => unrecognised(u32::from(code)),
    }
}

fn spatial_words(m: SpatialMode) -> String {
    match m {
        SpatialMode::Off => "Off".to_owned(),
        SpatialMode::Still => "Still".to_owned(),
        SpatialMode::Motion => "Motion".to_owned(),
        SpatialMode::Unknown(code) => unrecognised(u32::from(code)),
    }
}

fn sidetone_words(v: Sidetone) -> String {
    match v {
        Sidetone::Off => "Off".to_owned(),
        Sidetone::Low => "Low".to_owned(),
        Sidetone::Medium => "Medium".to_owned(),
        Sidetone::High => "High".to_owned(),
        Sidetone::Unknown(code) => unrecognised(u32::from(code)),
    }
}

fn time_words(minutes: u8) -> String {
    match minutes {
        0 => "Never".to_owned(),
        60 => "1 hour".to_owned(),
        180 => "3 hours".to_owned(),
        m => format!("{m} min"),
    }
}

fn language_words(l: Language) -> String {
    match l {
        Language::EnglishUk => "English (UK)",
        Language::EnglishUs => "English (US)",
        Language::French => "French",
        Language::Italian => "Italian",
        Language::German => "German",
        Language::SpanishEu => "Spanish (Spain)",
        Language::SpanishMx => "Spanish (Mexico)",
        Language::Portuguese => "Portuguese",
        Language::Mandarin => "Mandarin",
        Language::Korean => "Korean",
        Language::Russian => "Russian",
        Language::Polish => "Polish",
        Language::Hebrew => "Hebrew",
        Language::Turkish => "Turkish",
        Language::Dutch => "Dutch",
        Language::Japanese => "Japanese",
        Language::Cantonese => "Cantonese",
        Language::Arabic => "Arabic",
        Language::Swedish => "Swedish",
        Language::Danish => "Danish",
        Language::Norwegian => "Norwegian",
        Language::Finnish => "Finnish",
        Language::Hindi => "Hindi",
        Language::Unknown(code) => return unrecognised(u32::from(code)),
    }
    .to_owned()
}

#[cfg(test)]
#[path = "bose/tests.rs"]
mod tests;
