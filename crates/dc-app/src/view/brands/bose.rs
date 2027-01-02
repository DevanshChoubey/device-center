//! The settings of Bose devices on their device page (G132). The mock is
//! design/mock/brands/bose.js, approved 2026-12-21 by the coordinator, under the owner's
//! delegation. What each model has and may change is `dc_api::bose`'s to say; a setting that is not
//! changed there shows its value and the reason.

use dc_api::bose::{
    AnrMode, AudioMode, BoseEqPreset, BoseFeature, BoseReadings, BoseSetting, BoseSupport, Cnc,
    EqBand, Language, NOT_CONFIRMED, Own, Sidetone, SpatialMode, VoicePrompts, bose_action,
    bose_auto_power_off_minutes, bose_button, bose_eq_preset_gains, bose_eq_read_at,
    bose_highest_noise_cancelling_level, bose_languages, bose_offered_modes, bose_own_shown,
    bose_own_title, bose_press, bose_prompt_switch_off, bose_reports_in_ear, bose_shortcut_changes,
    bose_support,
};
use dc_api::{DeviceSnapshot, Setting, SettingsSupport};
use dc_core::{DeviceClass, Part, ReadError, Reading, WriteState};

use crate::view::device::NO_SETTINGS_YET;
use crate::view::kit::{Field, Kit, Page, Range, Row, on_off, sentence, signed, unrecognised};
use crate::view::time::{Now, day_time};
use crate::writes::Writes;

const EQ_PRESETS: [(&str, BoseEqPreset); 5] = [
    ("Flat", BoseEqPreset::Flat),
    ("Bass boost", BoseEqPreset::BassBoost),
    ("Bass reducer", BoseEqPreset::BassReducer),
    ("Treble boost", BoseEqPreset::TrebleBoost),
    ("Treble reducer", BoseEqPreset::TrebleReducer),
];

/// The page's footnote where most settings are only shown for lack of proof, in place of the reason
/// on every row.
const ONLY_SHOWN: &str = "Device Center only shows the settings without a control on this model. \
    Change them in the Bose app.";

/// The bands' titles, in the device's order.
const BANDS: [&str; 3] = ["Bass", "Mid", "Treble"];

/// The settings of `s`, or `None` for a device this module does not draw. See [`crate::view::kit`].
pub fn page(s: &DeviceSnapshot, writes: &Writes, now: &Now) -> Option<Page> {
    let r = s.bose.as_ref()?;
    if s.settings == SettingsSupport::NotSupported {
        // Nothing is read from it either: the page says so in place of settings.
        return None;
    }
    let mut k = Kit::new(s, writes, now);
    let supports = BoseFeature::ALL.map(|f| bose_support(s, f));
    let mostly_not_confirmed = mostly_not_confirmed(s);
    if !supports.contains(&BoseSupport::Changeable) {
        k.values_only(if mostly_not_confirmed {
            ONLY_SHOWN.to_owned()
        } else {
            format!("{NO_SETTINGS_YET}.")
        });
    } else if mostly_not_confirmed {
        k.footnote(ONLY_SHOWN);
    }
    if supports.iter().all(|f| *f == BoseSupport::Absent) {
        k.group("Readings");
        in_ear(&mut k, s, r);
        k.value("Firmware", Field::reported(&s.firmware), Clone::clone);
        return Some(k.finish());
    }
    noise(&mut k, s, r);
    sound(&mut k, s, r);
    own(&mut k, r, &[Own::AutoVolume]);
    if let Some(at) = bose_eq_read_at(s) {
        k.group_note(format!(
            "Equalizer read at {}. A change made in another app shows here only after the next read.",
            day_time(at, now)
        ));
    }
    calls(&mut k, s, r);
    wearing(&mut k, s, r);
    controls(&mut k, r);
    prompts(&mut k, s, r);
    device(&mut k, s, r);
    let mut page = k.finish();
    say_once(&mut page);
    Some(page)
}

/// Whether [`NOT_CONFIRMED`] is why most settings of the model are only shown.
fn mostly_not_confirmed(s: &DeviceSnapshot) -> bool {
    let level = bose_support(s, BoseFeature::NoiseCancelling);
    let (not_confirmed, other): (Vec<_>, Vec<_>) = BoseFeature::ALL
        .into_iter()
        // The switch has a row only over a level that can be changed.
        .filter(|f| *f != BoseFeature::NoiseCancellingSwitch || level == BoseSupport::Changeable)
        .map(|f| bose_support(s, f))
        .filter(|support| *support != BoseSupport::Absent)
        .partition(|support| *support == BoseSupport::ReadOnly(NOT_CONFIRMED));
    not_confirmed.len() > other.len()
}

/// Takes the reason off the rows where the footnote has it. Old values and a lost link have a
/// footnote of their own: the rows keep the reason then.
fn say_once(page: &mut Page) {
    let Page::Groups {
        groups,
        footnote: Some(note),
    } = page
    else {
        return;
    };
    if !note.ends_with(ONLY_SHOWN) {
        return;
    }
    let reason = sentence(NOT_CONFIRMED);
    for row in groups.iter_mut().flat_map(|g| &mut g.rows) {
        if let Row::Value(value) = row
            && let Some(rest) = value.sub.as_deref().and_then(|s| s.strip_prefix(&reason))
        {
            // What is left is when an old value is from.
            let rest = rest.trim();
            value.sub = (!rest.is_empty()).then(|| rest.to_owned());
        }
    }
}

/// What the page calls the device.
fn word(s: &DeviceSnapshot) -> &'static str {
    if s.class == Some(DeviceClass::Headphones) {
        "headphones"
    } else {
        "earbuds"
    }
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
        let modes: Vec<(String, AudioMode)> = bose_offered_modes(s)
            .into_iter()
            .map(|m| {
                let label = m
                    .name
                    .map_or_else(|| format!("Mode {}", m.index), str::to_owned);
                (label, m)
            })
            .collect();
        let unnamed = modes.iter().any(|(_, m)| m.name.is_none());
        let row = k.choice(
            "Mode",
            &r.audio_mode,
            &modes,
            |m| mode_words(*m),
            |m| Setting::Bose(BoseSetting::AudioMode(m.index)),
        );
        if unnamed {
            row.sub("This app does not know the names of this model's modes.");
        }
        row.read_only(never(s, BoseFeature::AudioMode));
    }
    level(k, s, &r.noise_cancelling);
    own(k, r, &[Own::KeepLevel]);
}

/// The noise cancelling level: a slider where the model takes one, with the switch over it, which
/// a model may only report. Elsewhere one value, because the mode sets it.
fn level(k: &mut Kit<'_>, s: &DeviceSnapshot, cnc: &Reading<WriteState<Cnc>>) {
    const LEVEL: &str = "Noise cancelling level";
    match bose_support(s, BoseFeature::NoiseCancelling) {
        BoseSupport::Absent => {}
        BoseSupport::ReadOnly(reason) => {
            k.value(LEVEL, cnc, |c| {
                if c.enabled {
                    c.level.to_string()
                } else {
                    format!("Off (level {})", c.level)
                }
            })
            .sub(sentence(reason));
        }
        BoseSupport::Changeable => {
            k.switch(
                "Noise cancelling",
                Field::from(cnc).map(|c| c.enabled),
                |on| {
                    Setting::Bose(BoseSetting::NoiseCancelling {
                        level: None,
                        enabled: Some(on),
                    })
                },
            )
            .read_only(never(s, BoseFeature::NoiseCancellingSwitch));
            let off = cnc
                .value()
                .is_some_and(|c| !c.shown().enabled)
                .then_some("The level changes only while noise cancelling is on.");
            let highest = bose_highest_noise_cancelling_level(s).unwrap_or(0);
            k.slider(
                LEVEL,
                Field::from(cnc).map(|c| c.level),
                Range::new(0, i32::from(highest)),
                i32::to_string,
                |v| {
                    Setting::Bose(BoseSetting::NoiseCancelling {
                        level: u8::try_from(v).ok(),
                        enabled: None,
                    })
                },
            )
            .locked(off);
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
    let read_only = never(s, BoseFeature::Eq).is_some();
    for (at, title) in BANDS.into_iter().enumerate() {
        let gain = Field::from(&bands).map(|b| b.get(at).map_or(0, |b| b.gain));
        if read_only {
            // The preset row says why.
            k.value(title, gain, |g| signed(&i32::from(*g)));
            continue;
        }
        // A reading without a value draws no slider, so its range is never seen.
        let range = eq
            .value()
            .and_then(|w| w.shown().get(at))
            .map_or(Range::new(0, 0), |b| {
                Range::new(i32::from(b.min), i32::from(b.max))
            });
        k.slider(title, gain, range, signed, |v| {
            let mut asked = [None; 3];
            if let Some(band) = asked.get_mut(at) {
                *band = i8::try_from(v).ok();
            }
            Setting::Bose(BoseSetting::Eq(asked))
        });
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
        .sub(format!("Answers calls while you wear the {}", word(s)))
        .read_only(never(s, BoseFeature::AutoAnswer));
    }
    own(k, r, &[Own::Ringtone, Own::Vibration]);
}

fn wearing(k: &mut Kit<'_>, s: &DeviceSnapshot, r: &BoseReadings) {
    k.group("Wearing");
    in_ear(k, s, r);
    if has(s, BoseFeature::AutoPause) {
        k.switch("Auto pause", &r.auto_pause, |on| {
            Setting::Bose(BoseSetting::AutoPause(on))
        })
        .sub(if s.class == Some(DeviceClass::Headphones) {
            "The headphones pause music when you take them off"
        } else {
            "The earbuds pause music when one comes out"
        })
        .read_only(never(s, BoseFeature::AutoPause));
    }
    if has(s, BoseFeature::AutoTransparency) {
        k.switch("Auto transparency", &r.auto_transparency, |on| {
            Setting::Bose(BoseSetting::AutoTransparency(on))
        })
        .sub("The earbuds switch to transparency when one comes out")
        .read_only(never(s, BoseFeature::AutoTransparency));
    }
    let wearing = [
        Own::Wearing,
        Own::WearPause,
        Own::WearAnswer,
        Own::WearTransparency,
    ];
    own(k, r, &wearing);
}

/// The switches of `these` that the device answered for (design/mock/brands/bose.js, `bose-own`).
fn own(k: &mut Kit<'_>, r: &BoseReadings, these: &[Own]) {
    for one in bose_own_shown(r) {
        let Some(reading) = r.own.get(&one).filter(|_| these.contains(&one)) else {
            continue;
        };
        let row = k.switch(bose_own_title(one), reading, |on| {
            Setting::Bose(BoseSetting::Own(one, on))
        });
        if let Some(sub) = own_sub(one) {
            row.sub(sub);
        }
    }
}

/// The line under a switch whose name does not say it all.
const fn own_sub(own: Own) -> Option<&'static str> {
    match own {
        Own::AutoVolume => {
            Some("The volume follows the noise around you, so it can get louder by itself.")
        }
        Own::TouchControls => Some("When this is off, touching does nothing."),
        Own::Wearing => Some("The next settings need this."),
        Own::KeepLevel
        | Own::Ringtone
        | Own::Vibration
        | Own::WearPause
        | Own::WearAnswer
        | Own::WearTransparency
        | Own::FlipToOff
        | Own::OffWhenStill => None,
    }
}

/// The touch surface, and what the buttons do: only what the device itself lists can be chosen.
fn controls(k: &mut Kit<'_>, r: &BoseReadings) {
    k.group("Controls");
    own(k, r, &[Own::TouchControls]);
    for shortcut in &r.shortcuts {
        let title = bose_button(shortcut.button);
        let words =
            |a: &u8| bose_action(*a).map_or_else(|| unrecognised(u32::from(*a)), ToOwned::to_owned);
        let row = if bose_shortcut_changes(shortcut) {
            let options: Vec<_> = shortcut
                .offered
                .iter()
                .filter_map(|a| Some((bose_action(*a)?, *a)))
                .collect();
            k.choice(title, &shortcut.action, &options, words, |a| {
                Setting::Bose(BoseSetting::Shortcut(shortcut.button, a))
            })
        } else {
            k.value(title, &shortcut.action, words)
        };
        if let Some(press) = bose_press(shortcut.press) {
            row.sub(press);
        }
    }
}

/// Each earbud, on a model that reports it.
fn in_ear(k: &mut Kit<'_>, s: &DeviceSnapshot, r: &BoseReadings) {
    if !bose_reports_in_ear(s) {
        return;
    }
    for p in &r.in_ear {
        let title = match p.part {
            Part::Left => "Left earbud",
            Part::Right => "Right earbud",
            // dc-api lists the two earbuds only.
            Part::Case | Part::Single | Part::FirstEarbud | Part::SecondEarbud => continue,
        };
        // dc-api gives no state for an earbud whose report cannot be relied on.
        let reading = match &p.reading {
            Reading::Error(ReadError::NotReported) => Reading::Unsupported {
                reason: "The earbuds do not reliably report when this one is out.".to_owned(),
            },
            known @ (Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_)) => {
                known.clone()
            }
        };
        k.value(title, Field::reported(&reading), |inside| {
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
    .read_only(
        refusal
            .clone()
            .or_else(|| bose_prompt_switch_off(s).map(sentence)),
    );
    if refusal.is_some() {
        // The row above says why.
        k.value(
            "Prompt language",
            Field::from(&r.voice_prompts).map(|v| v.language),
            |l| language_words(*l),
        );
        if shown.is_some_and(|v| v.battery_announce.is_some()) {
            k.value(
                "Announce battery level",
                Field::from(&r.voice_prompts).map(|v| v.battery_announce == Some(true)),
                |on| on_off(*on),
            );
        }
        return;
    }
    let languages: Vec<(String, Language)> = shown
        .map_or_else(Vec::new, bose_languages)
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
    );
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
        );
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
            "Turning it off disconnects the other device.".to_owned()
        } else {
            format!("The {} keep one connection at a time.", word(s))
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
    own(k, r, &[Own::FlipToOff, Own::OffWhenStill]);
}

fn mode_words(m: AudioMode) -> String {
    match m.name {
        Some(name) => name.to_owned(),
        None if m.index == AudioMode::NONE_ACTIVE => "no saved mode active".to_owned(),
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
