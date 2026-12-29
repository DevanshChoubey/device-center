//! The settings of Sennheiser devices on their device page (design/mock/brands/sennheiser.js,
//! approved 2026-12-21 by the coordinator, under the owner's delegation; gap G137).
//!
//! What a model reports is what its readings are (`Unsupported`: no row), and what it takes is
//! `dc_api::sennheiser::refused`; no model is named here. A device is listed before it says which
//! model it is: its page has one "Model" row until then.

use dc_api::sennheiser::{
    AntiWind, Body, EQ_LIMIT, Gains, LEVEL_STEPS, NoiseMode, Pick, PowerOff, Prompts,
    SennheiserHost, SennheiserModel, SennheiserReadings, SennheiserSetting, SoundMode, Switch,
    TapSensitivity, has_settings, model_of, noise_cancelling_covered, pick_choices, pick_kept,
    pick_title, refused, sound_mode_kept, tap_kept, tap_title, tap_words,
    transparency_level_ignored,
};
use dc_api::{DeviceSnapshot, Setting};
use dc_core::Reading;

use crate::view::connection::devices::{CONNECTED, GROUP, HOST_NOT_CONNECTED, NOTE, UNNAMED};
use crate::view::device::link_is_connected;
use crate::view::kit::{Field, Kit, Page, Range, SETTINGS_GROUP, has, on_off, unrecognised};
use crate::view::time::Now;
use crate::writes::Writes;

/// The footnote until the device has said which model it is.
pub const MODEL_NOTE: &str =
    "The settings depend on the model, which the device names after it connects.";
/// The footnote of a device that named a model this app does not know.
pub const UNKNOWN_NOTE: &str = "Nothing is read or changed on a model Device Center does not know.";
/// The footnote of a model without settings.
pub const NONE_NOTE: &str = "Change them in the Sennheiser app.";
/// Why the transparency level cannot be moved now.
pub const LEVEL_LOCK: &str = "Turn off Adaptive noise cancelling to change this";
/// Under the noise cancelling switch while it is on and transparency wins over it.
pub const NOT_HEARD: &str = "Not heard: Transparency is on";
/// Why noise cancelling cannot be turned on now.
pub const COVERED_LOCK: &str = "Turn off Transparency to change this";
/// Why a setting of the director's sound cannot be changed now.
pub const DIRECTOR_LOCK: &str = "Choose the sound preset Director to change this";
/// The equalizer is one of the headphones' sound modes.
pub const EQ_NOTE: &str = "The equalizer and bass boost are heard only while the headphones' sound mode is the equalizer.";

/// The settings of `s`, or `None` for a device this module does not draw. See [`crate::view::kit`].
pub fn page(s: &DeviceSnapshot, writes: &Writes, now: &Now) -> Option<Page> {
    let h = s.sennheiser.as_ref()?;
    let k = Kit::new(s, writes, now);
    Some(match model_of(s) {
        None => unnamed(k, s, h),
        Some(model) if !has_settings(model) => battery_only(k, model),
        Some(model) => settings(k, model, h),
    })
}

/// A device that has not said which model it is, or named one this app does not know: every
/// reading has the same reason, said once.
fn unnamed(mut k: Kit<'_>, s: &DeviceSnapshot, h: &SennheiserReadings) -> Page {
    k.group(SETTINGS_GROUP);
    k.value("Model", &h.noise_cancelling, |on| on_off(*on));
    if link_is_connected(s) {
        k.values_only(if has(&h.noise_cancelling) {
            MODEL_NOTE
        } else {
            UNKNOWN_NOTE
        });
    }
    match k.finish() {
        // No setting waits for the answer here: only the model does.
        Page::Loading { groups, .. } => Page::Loading {
            groups,
            note: MODEL_NOTE.to_owned(),
        },
        page @ (Page::Groups { .. } | Page::Notice(_)) => page,
    }
}

fn battery_only(mut k: Kit<'_>, model: &SennheiserModel) -> Page {
    k.group(SETTINGS_GROUP);
    k.reason(format!(
        "Settings are not confirmed on the {} yet, so Device Center only shows its battery.",
        model.name
    ));
    k.values_only(NONE_NOTE);
    k.finish()
}

fn settings(mut k: Kit<'_>, model: &SennheiserModel, h: &SennheiserReadings) -> Page {
    noise_control(&mut k, model, h);
    sound(&mut k, model, h);
    controls(&mut k, model, h);
    taps(&mut k, model, h);
    hosts(&mut k, h);
    k.finish()
}

fn noise_control(k: &mut Kit<'_>, model: &SennheiserModel, h: &SennheiserReadings) {
    k.group("Noise control");
    // Where transparency wins over a noise cancelling switch that stays on, what is heard first.
    let mode = h.noise_mode(model);
    if let Some(mode) = &mode {
        k.value("Noise mode", Field::reported(mode), |m| {
            noise_mode(*m).to_owned()
        });
    }
    let on = h.noise_cancelling.value().is_some_and(|w| *w.shown());
    let unproven = mode.filter(|m| on && m.value().is_none());
    if let Some(mode) = &unproven {
        // Rule A1: a switch that is on does not say that it is heard while transparency is not
        // known, so the row has that reason and no value.
        k.value("Noise cancelling", Field::reported(mode), |m| {
            noise_mode(*m).to_owned()
        });
    } else if has(&h.noise_cancelling) {
        let covered = noise_cancelling_covered(model, h);
        let row = k.switch("Noise cancelling", &h.noise_cancelling, |on| {
            Setting::Sennheiser(SennheiserSetting::NoiseCancelling(on))
        });
        if covered && on {
            row.sub(NOT_HEARD);
        }
        row.locked((covered && !on).then_some(COVERED_LOCK))
            .read_only(refused(model, SennheiserSetting::NoiseCancelling(true)));
    }
    if has(&h.adaptive) {
        k.switch("Adaptive noise cancelling", &h.adaptive, |on| {
            Setting::Sennheiser(SennheiserSetting::Adaptive(on))
        })
        .read_only(refused(model, SennheiserSetting::Adaptive(true)));
    }
    let transparency = if model.transparency_wins() {
        "Outside sound comes through. While on, it wins over noise cancelling"
    } else {
        "Outside sound comes through"
    };
    switch(
        k,
        model,
        h,
        Switch::Transparency,
        "Transparency",
        transparency,
    );
    level(k, model, h);
    switch(
        k,
        model,
        h,
        Switch::PauseInTransparency,
        "Pause in transparency",
        "Playback pauses while transparency is on",
    );
    anti_wind(k, model, h);
    picks(k, h, &[Pick::NoisePlace, Pick::NoiseMode]);
}

/// The rows of the settings with a few fixed values that the headphones have, of `these`.
fn picks(k: &mut Kit<'_>, h: &SennheiserReadings, these: &[Pick]) {
    for pick in these {
        let Some(reading) = h.picks.get(pick) else {
            continue;
        };
        let (title, choices) = (pick_title(*pick), pick_choices(*pick));
        let to = |place| Setting::Sennheiser(SennheiserSetting::Pick(*pick, place));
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
        if let Some(sub) = pick_sub(*pick) {
            row.sub(sub);
        }
        row.locked(pick_kept(h, *pick).map(|_| DIRECTOR_LOCK));
    }
}

const fn pick_sub(pick: Pick) -> Option<&'static str> {
    match pick {
        Pick::NoisePlace => Some(
            "What it is made for. It can be changed only while the switch on the headphones is on",
        ),
        Pick::CallEnhancement => Some("Makes voices on calls clearer"),
        Pick::Sound => Some("Director has settings of its own"),
        Pick::Distance => Some("How far away the sound seems"),
        Pick::Loudness => Some("Evens out loud and quiet parts"),
        Pick::NoiseMode | Pick::Boost | Pick::Reverb | Pick::Language => None,
    }
}

fn anti_wind(k: &mut Kit<'_>, model: &SennheiserModel, h: &SennheiserReadings) {
    if has(&h.anti_wind) {
        let options: Vec<(&str, AntiWind)> = [AntiWind::Off, AntiWind::Max, AntiWind::Auto]
            .into_iter()
            .filter(|w| refused(model, SennheiserSetting::AntiWind(*w)).is_none())
            .map(|w| (wind(w), w))
            .collect();
        k.choice(
            "Anti-wind",
            &h.anti_wind,
            &options,
            |w| wind(*w).to_owned(),
            |w| Setting::Sennheiser(SennheiserSetting::AntiWind(w)),
        )
        .read_only(refused(model, SennheiserSetting::AntiWind(AntiWind::Off)));
    }
}

/// On the headphones the level is one dial from noise cancelling to transparency; on the earbuds
/// it is transparency's own.
fn level(k: &mut Kit<'_>, model: &SennheiserModel, h: &SennheiserReadings) {
    if !has(&h.transparency_level) {
        return;
    }
    if model.level_steps() {
        k.choice(
            "Transparency level",
            &h.transparency_level,
            &LEVEL_STEPS.map(|l| (level_step(l), l)),
            |l| level_step(*l),
            |l| Setting::Sennheiser(SennheiserSetting::TransparencyLevel(l)),
        )
        .read_only(refused(model, SennheiserSetting::TransparencyLevel(1)));
        return;
    }
    let row = k.slider(
        "Transparency level",
        &h.transparency_level,
        Range::new(0, 100),
        |v| format!("{v}%"),
        |v| {
            let level = u8::try_from(v.clamp(0, 100)).unwrap_or(0);
            Setting::Sennheiser(SennheiserSetting::TransparencyLevel(level))
        },
    );
    if model.body == Body::Headband {
        row.sub(if model.neutral_middle() {
            "0% is full noise cancelling, 50% is neutral, 100% is full transparency"
        } else {
            "0% is full noise cancelling, 100% is full transparency"
        });
    }
    row.locked(transparency_level_ignored(h).then_some(LEVEL_LOCK))
        .read_only(refused(model, SennheiserSetting::TransparencyLevel(0)));
}

fn sound(k: &mut Kit<'_>, model: &SennheiserModel, h: &SennheiserReadings) {
    k.group("Sound");
    let director = [Pick::Boost, Pick::Distance, Pick::Reverb, Pick::Loudness];
    picks(k, h, &[Pick::Sound]);
    picks(k, h, &director);
    sound_mode(k, model, h);
    switch(k, model, h, Switch::BassBoost, "Bass boost", "");
    equalizer(k, model, h);
    let sub = "Sound comes from around you";
    switch(k, model, h, Switch::Immersive, "Immersive audio", sub);
    let sub = "Immersive audio stays in its place when you turn your head";
    switch(k, model, h, Switch::HeadTracking, "Head tracking", sub);
    let sub = "Less delay between picture and sound";
    switch(k, model, h, Switch::LowLatency, "Low latency", sub);
    if has(&h.codec) {
        k.value("Codec", Field::reported(&h.codec), |c| c.name().to_owned());
    }
}

fn equalizer(k: &mut Kit<'_>, model: &SennheiserModel, h: &SennheiserReadings) {
    if !has(&h.equalizer) {
        return;
    }
    let Some(gains) = h.equalizer.value().map(dc_core::WriteState::shown) else {
        // One reading, one reason: not one row per band.
        k.value("Equalizer", &h.equalizer, |_| String::new());
        return;
    };
    let last = gains.len().saturating_sub(1);
    for band in 0..gains.len() {
        let number = band.saturating_add(1);
        let title = if band == 0 {
            format!("Equalizer band {number} (lowest)")
        } else if band == last {
            format!("Equalizer band {number} (highest)")
        } else {
            format!("Equalizer band {number}")
        };
        let gain = move |g: Gains| g.get(band).copied().unwrap_or(0);
        let to = move |v: i32| {
            let limit = i32::from(EQ_LIMIT);
            Setting::Sennheiser(SennheiserSetting::EqualizerBand {
                band: u8::try_from(band).unwrap_or(u8::MAX),
                gain: i8::try_from(v.clamp(limit.saturating_neg(), limit)).unwrap_or(0),
            })
        };
        let range = Range::new(i32::from(EQ_LIMIT).saturating_neg(), i32::from(EQ_LIMIT));
        k.slider(
            &title,
            Field::from(&h.equalizer).map(gain),
            range,
            |v| decibels(*v),
            to,
        )
        .read_only(refused(
            model,
            SennheiserSetting::EqualizerBand { band: 0, gain: 0 },
        ));
    }
    k.group_note(EQ_NOTE);
}

fn sound_mode(k: &mut Kit<'_>, model: &SennheiserModel, h: &SennheiserReadings) {
    if has(&h.sound_mode) {
        k.choice(
            "Sound mode",
            &h.sound_mode,
            &[SoundMode::Equalizer, SoundMode::SpeechClarity].map(|m| (sound_mode_name(m), m)),
            |m| sound_mode_name(*m).to_owned(),
            |m| Setting::Sennheiser(SennheiserSetting::SoundMode(m)),
        )
        .sub("Speech clarity makes voices clearer; the equalizer is not heard then")
        .locked(sound_mode_kept(h))
        .read_only(refused(
            model,
            SennheiserSetting::SoundMode(SoundMode::Equalizer),
        ));
    }
}

fn sidetone(k: &mut Kit<'_>, model: &SennheiserModel, h: &SennheiserReadings) {
    if has(&h.sidetone) {
        let options: Vec<(String, u8)> = (0..=model.sidetone_max)
            .map(|level| (sidetone_name(level), level))
            .collect();
        k.choice(
            "Sidetone",
            &h.sidetone,
            &options,
            |level| sidetone_name(*level),
            |level| Setting::Sennheiser(SennheiserSetting::Sidetone(level)),
        )
        .sub("Hear yourself on calls")
        .read_only(refused(model, SennheiserSetting::Sidetone(0)));
    }
}

fn prompts_and_taps(k: &mut Kit<'_>, model: &SennheiserModel, h: &SennheiserReadings) {
    if has(&h.voice_prompts) {
        k.choice(
            "Voice prompts",
            &h.voice_prompts,
            &Prompts::ALL.map(|p| (prompts(p), p)),
            |p| prompts(*p).to_owned(),
            |p| Setting::Sennheiser(SennheiserSetting::Prompts(p)),
        )
        .sub("What you hear when something changes")
        .read_only(refused(model, SennheiserSetting::Prompts(Prompts::Off)));
    }
    picks(k, h, &[Pick::Language]);
    let sub = "Off, taps do nothing";
    switch(k, model, h, Switch::Touch, "Touch controls", sub);
    if has(&h.tap_sensitivity) {
        k.choice(
            "Tap sensitivity",
            &h.tap_sensitivity,
            &TapSensitivity::ALL.map(|t| (tap(t), t)),
            |t| tap(*t).to_owned(),
            |t| Setting::Sennheiser(SennheiserSetting::TapSensitivity(t)),
        )
        .sub("High takes a light tap")
        .read_only(refused(
            model,
            SennheiserSetting::TapSensitivity(TapSensitivity::High),
        ));
    }
}

fn controls(k: &mut Kit<'_>, model: &SennheiserModel, h: &SennheiserReadings) {
    let (worn, them) = match model.body {
        Body::Headband => ("On-head detection", "the headphones"),
        Body::Earbuds => ("In-ear detection", "the earbuds"),
    };
    k.group("Controls");
    switch(
        k,
        model,
        h,
        Switch::OnHead,
        worn,
        "Without it, smart pause, auto answer and auto power off may stop working",
    );
    let sub = format!("Playback pauses when you take {them} off");
    switch(k, model, h, Switch::SmartPause, "Smart pause", &sub);
    let sub = format!("Calls are answered when you put {them} on");
    switch(k, model, h, Switch::AutoAnswer, "Auto answer", &sub);
    switch(
        k,
        model,
        h,
        Switch::ComfortCall,
        "Comfort call",
        "Some outside sound comes through during calls",
    );
    sidetone(k, model, h);
    picks(k, h, &[Pick::CallEnhancement]);
    prompts_and_taps(k, model, h);
    if has(&h.auto_power_off) {
        k.choice(
            "Auto power off",
            &h.auto_power_off,
            &[
                PowerOff::Never,
                PowerOff::Minutes15,
                PowerOff::Minutes30,
                PowerOff::Minutes60,
            ]
            .map(|after| (power_off(after), after)),
            |after| power_off(*after).to_owned(),
            |after| Setting::Sennheiser(SennheiserSetting::AutoPowerOff(after)),
        )
        .sub("Turns off after this long without use")
        .read_only(refused(
            model,
            SennheiserSetting::AutoPowerOff(PowerOff::Never),
        ));
    }
    let sub = "The battery charges more slowly and not to the full, so that it lasts longer";
    switch(
        k,
        model,
        h,
        Switch::BatteryProtection,
        "Battery protection",
        sub,
    );
}

/// What each tap does, on earbuds that have it: a group of its own, the left earbud first.
fn taps(k: &mut Kit<'_>, model: &SennheiserModel, h: &SennheiserReadings) {
    if h.taps.is_empty() {
        return;
    }
    k.group("What each tap does");
    for (press, reading) in &h.taps {
        let options: Vec<_> = model
            .tap_choices(*press)
            .map(|a| (tap_words(a), a))
            .collect();
        k.choice(
            tap_title(*press),
            reading,
            &options,
            |a| tap_words(*a).to_owned(),
            |a| Setting::Sennheiser(SennheiserSetting::Tap(*press, a)),
        )
        .locked(tap_kept(model, h, *press));
    }
}

/// The phones and computers the device lists, in the words of the approved Connection page.
fn hosts(k: &mut Kit<'_>, h: &SennheiserReadings) {
    if !has(&h.paired_devices) {
        return;
    }
    k.group(GROUP);
    match h.paired_devices.value() {
        Some(hosts) if !hosts.is_empty() => {
            for (i, host) in hosts.iter().enumerate() {
                let name = match host.name.trim() {
                    "" => UNNAMED,
                    name => name,
                };
                let connected = move |hosts: Vec<SennheiserHost>| -> bool {
                    hosts.get(i).is_some_and(|h| h.connected)
                };
                k.value(
                    name,
                    Field::reported(&h.paired_devices).map(connected),
                    |on| if *on { CONNECTED } else { HOST_NOT_CONNECTED }.to_owned(),
                );
            }
        }
        Some(_) | None => {
            k.value(GROUP, Field::reported(&h.paired_devices), |_| {
                "None".to_owned()
            });
        }
    }
    k.group_note(NOTE);
}

/// The row of one switch, if the model has it. An empty `sub` draws no line.
fn switch(
    k: &mut Kit<'_>,
    model: &SennheiserModel,
    h: &SennheiserReadings,
    which: Switch,
    title: &str,
    sub: &str,
) {
    let reading: &Reading<_> = h.switch(which);
    if !has(reading) {
        return;
    }
    let row = k.switch(title, reading, |on| {
        Setting::Sennheiser(SennheiserSetting::Switch(which, on))
    });
    if !sub.is_empty() {
        row.sub(sub);
    }
    row.read_only(refused(model, SennheiserSetting::Switch(which, true)));
}

const fn noise_mode(m: NoiseMode) -> &'static str {
    match m {
        NoiseMode::NoiseCancelling => "Noise cancelling",
        NoiseMode::Transparency => "Transparency",
        NoiseMode::Off => "Off",
    }
}

/// The maker's app calls the steps low, middle and high; another level is a number.
fn level_step(level: u8) -> String {
    let [low, middle, high] = LEVEL_STEPS;
    match level {
        l if l == low => "Low".to_owned(),
        l if l == middle => "Medium".to_owned(),
        l if l == high => "High".to_owned(),
        l => format!("{l}%"),
    }
}

const fn prompts(p: Prompts) -> &'static str {
    match p {
        Prompts::Off => "Off",
        Prompts::Tones => "Tones",
        Prompts::Voice => "Voice and tones",
    }
}

const fn tap(t: TapSensitivity) -> &'static str {
    match t {
        TapSensitivity::High => "High",
        TapSensitivity::Medium => "Medium",
        TapSensitivity::Low => "Low",
    }
}

const fn wind(w: AntiWind) -> &'static str {
    match w {
        AntiWind::Off => "Off",
        AntiWind::Max => "Max",
        AntiWind::Auto => "Auto",
    }
}

const fn sound_mode_name(m: SoundMode) -> &'static str {
    match m {
        SoundMode::Off => "Off",
        SoundMode::Equalizer => "Equalizer",
        SoundMode::SpeechClarity => "Speech clarity",
        SoundMode::Personal => "A mode of the Sennheiser app",
    }
}

fn sidetone_name(level: u8) -> String {
    match level {
        0 => "Off".to_owned(),
        level => level.to_string(),
    }
}

const fn power_off(after: PowerOff) -> &'static str {
    match after {
        PowerOff::Never => "Never",
        PowerOff::Minutes15 => "15 minutes",
        PowerOff::Minutes30 => "30 minutes",
        PowerOff::Minutes60 => "1 hour",
    }
}

/// A gain in tenths of a decibel: "+2.0 dB", "0.0 dB", "-0.5 dB".
fn decibels(tenths: i32) -> String {
    let sign = match tenths {
        ..0 => "-",
        0 => "",
        1.. => "+",
    };
    let size = tenths.unsigned_abs();
    format!("{sign}{}.{} dB", size / 10, size % 10)
}

#[cfg(test)]
mod tests;
