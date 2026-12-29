//! The settings of Sony protocol v2 devices on their device page (WH-1000XM5, WF-1000XM4,
//! WF-1000XM5 and the others; gap G141, approved 2026-12-21 by the coordinator, under the owner's
//! delegation).
//!
//! The words are the approved WH-1000XM4 pages' (`view::labels`, `view::sub`, `screens::sub`)
//! where a setting is the same thing. The rows a model has come from its table entry
//! ([`dc_api::sony::settings_of`]); one it has and the device or this app does not give keeps its
//! row with dc-api's reason (a ten-band equalizer that is only read, voice notifications). The touch
//! controls stay on their own page (`view::sony_touch`, G124) and the hosts on the Connection page
//! (G123). A model that is only read shows values and one footnote.

use dc_api::sony::{
    SonySettings, is_v2, listed_choices, listed_title, listed_word, refuses_auto_power_off,
    refuses_listening, refuses_pause, refuses_ten_band_presets, refuses_ten_bands, settings_of,
};
use dc_api::{
    AutoPowerOff, DeviceSnapshot, Equalizer, Listed, ListeningMode, NcAsmSetting, Setting,
    SettingsSupport, Speak2ChatSensitivity, Speak2ChatTimeout, SpeakToChatConfig, TenBandEqualizer,
    TenBandPreset,
};
use dc_core::{DeviceClass, Reading, WriteState};

use crate::view::headphones::eq_preset_label;
use crate::view::kit::{Face, Field, Kit, Page, Range, Segment, signed, unrecognised};
use crate::view::labels::mode_label;
use crate::view::sub::{
    BAND_RANGE, CLEAR_BASS, PAUSE_SUB, PAUSE_TITLE, PRESET_SEGMENTS, power_off_words,
};
use crate::view::time::Now;
use crate::writes::Writes;

// The approved page's words (design/mock/index.html `modesBlock`, `pageSound`, `pageSub`).
const LISTENING: &str = "Listening mode";
const LEVEL: &str = "Ambient level";
const VOICE: &str = "Focus on voice";
const VOICE_SUB: &str = "Lets voices through, keeps other noise down";
const EQUALIZER: &str = "Equalizer";
const PRESET: &str = "Preset";
const CLEAR_BASS_ROW: &str = "Clear Bass";
const ENHANCEMENTS: &str = "Enhancements";
const DSEE: &str = "DSEE";
const DSEE_SUB: &str = "Upscales compressed music";
const SPEAK_TO_CHAT: &str = "Speak-to-Chat";
const SPEAK_TO_CHAT_SUB: &str = "Pauses music and lets sound in when you talk";
const WEARING: &str = "Wearing";
const BATTERY: &str = "Battery";
const POWER_OFF: &str = "Auto power off";
// The settings the device lists itself (design/mock/brands/sonyv2.js `sonyv2-own`).
const MUSIC: &str = "Music";
const WAYS: &str = "Ways of listening";
const WAYS_NOTE: &str =
    "Only one of them can be on. The equalizer and DSEE can be off while one is.";
const TOUCH: &str = "Touch and gestures";
const CALLS: &str = "Calls";
const WAYS_OF_LISTENING: [Listed; 5] = [
    Listed::BackgroundMusic,
    Listed::RoomSize,
    Listed::Cinema,
    Listed::VoiceBoost,
    Listed::LessLeakage,
];
const TOUCH_AND_GESTURES: [Listed; 4] = [
    Listed::TouchPanel,
    Listed::TapSensitivity,
    Listed::HeadGestures,
    Listed::Vibration,
];
// New with G141.
const SENSITIVITY: &str = "Sensitivity";
const DURATION: &str = "Duration";
const DURATION_SUB: &str = "How long it waits after you stop talking";
const VOICE_NOTIFICATIONS: &str = "Voice notifications";
const PAUSE_SUB_EARBUDS: &str = "The earbuds pause the music themselves.";
const POWER_OFF_SUB: &str = "Powers off when you take the headphones off. No timer.";
const POWER_OFF_SUB_EARBUDS: &str = "Powers off when you take the earbuds out. No timer.";
/// The approved page writes the bands' frequencies under vertical sliders ("400", "1k"); here each
/// is a row's title, so it has its unit. In the order of the gains from index 1.
const BANDS: [&str; 5] = ["400 Hz", "1 kHz", "2.5 kHz", "6.3 kHz", "16 kHz"];
/// The ten bands of the WH-1000XM6 and WF-1000XM6, in the order of the gains.
// derived-upstream: BudsLink configureWindow.js L234 (tenBandFreqs), a7fce99; derived-doc: mos9527
// HeadphonesV2T1.cpp L1118 (6d6296ad), the frequencies a WH-1000XM6 reported.
const TEN_BANDS: [&str; 10] = [
    "31 Hz", "63 Hz", "125 Hz", "250 Hz", "500 Hz", "1 kHz", "2 kHz", "4 kHz", "8 kHz", "16 kHz",
];
/// A gain of the ten-band equalizer goes from -6 to 6.
const TEN_BAND_RANGE: Range = Range::new(-6, 6);
const TEN_BANDS_ROW: &str = "Bands";
const TEN_BANDS_NOTE: &str = "A change to a band selects the Custom preset.";
/// The footnote of a model that is only read. The app is "Sony | Sound Connect" in its stores
/// (Headphones Connect until October 2024).
const READS_ONLY: &str = "Device Center only shows the settings of this model. Change them in the Sony Sound Connect app.";
/// `<input type="range" min="1" max="20">` (`modesBlock`).
const LEVEL_MIN: u8 = 1;
const LEVEL_MAX: u8 = 20;

/// The strip while the modes are not known yet: only the number of its placeholders matters.
const USUAL_MODES: [ListeningMode; 3] = [
    ListeningMode::NoiseCancelling,
    ListeningMode::Ambient,
    ListeningMode::Off,
];

/// The settings of a protocol v2 device `s`, or `None` for any other. See [`crate::view::kit`].
pub fn page(s: &DeviceSnapshot, writes: &Writes, now: &Now) -> Option<Page> {
    let model = s.model.filter(|_| is_v2(s))?;
    let has = settings_of(model)?;
    let mut k = Kit::new(s, writes, now);
    // On such a model no setting changes, for one reason: the footnote says it once.
    let reads_only = s.settings == SettingsSupport::ReadingsOnly;
    if reads_only {
        k.values_only(READS_ONLY);
    }
    if has.listening {
        listening(&mut k, s, refuses_listening(s).filter(|_| !reads_only));
    }
    if let Some(ten) = &s.ten_band_equalizer {
        let refused = refuses_ten_bands(model).or_else(|| reads_only.then_some(READS_ONLY));
        ten_band_equalizer(&mut k, s, ten, refused, reads_only);
    } else if has.equalizer {
        equalizer(&mut k, s);
    }
    if has.dsee {
        k.group(ENHANCEMENTS);
        k.switch(DSEE, &s.dsee, Setting::Dsee).sub(DSEE_SUB);
    }
    listed_group(&mut k, s, MUSIC, &[Listed::Codec, Listed::AdaptiveVolume]);
    listed_group(&mut k, s, WAYS, &WAYS_OF_LISTENING);
    if s.listed.keys().any(|l| WAYS_OF_LISTENING.contains(l)) {
        k.group_note(WAYS_NOTE);
    }
    speak_to_chat(&mut k, s, has);
    if has.pause_when_taken_off {
        k.group(WEARING);
        let sub = by_class(s, PAUSE_SUB, PAUSE_SUB_EARBUDS);
        k.switch(
            PAUSE_TITLE,
            &s.pause_when_taken_off,
            Setting::PauseWhenTakenOff,
        )
        .sub(sub)
        .read_only(refuses_pause(model).filter(|_| !reads_only));
    }
    listed_group(&mut k, s, TOUCH, &TOUCH_AND_GESTURES);
    listed_group(&mut k, s, CALLS, &[Listed::VoiceInCalls]);
    if has.auto_power_off {
        power_off(&mut k, s, reads_only);
    }
    listed_group(
        &mut k,
        s,
        BATTERY,
        &[Listed::BatteryCare, Listed::PowerSaving],
    );
    if has.voice_notifications {
        k.group(VOICE_NOTIFICATIONS);
        k.switch(
            VOICE_NOTIFICATIONS,
            &s.voice_notifications,
            Setting::VoiceNotifications,
        );
    }
    Some(k.finish())
}

/// The settings of `these` that the device lists itself, under `title`; nothing when it lists none of them.
fn listed_group(k: &mut Kit<'_>, s: &DeviceSnapshot, title: &str, these: &[Listed]) {
    let mut started = title == BATTERY
        && s.model
            .and_then(settings_of)
            .is_some_and(|h| h.auto_power_off);
    for setting in these {
        let Some(reading) = s.listed.get(setting) else {
            continue;
        };
        if !started {
            k.group(title);
            started = true;
        }
        listed_row(k, *setting, reading);
    }
}

fn listed_row(k: &mut Kit<'_>, setting: Listed, reading: &Reading<WriteState<u8>>) {
    let title = listed_title(setting);
    let words = |v: &u8| {
        listed_word(setting, *v).map_or_else(|| unrecognised(u32::from(*v)), str::to_owned)
    };
    match listed_choices(setting) {
        [] => {
            k.value(title, reading, words);
        }
        [("Off", _), ..] => {
            let on = Field::from(reading).map(|v| v == 1);
            let row = k.switch(title, on, |on| Setting::Listed(setting, u8::from(on)));
            if let Some(sub) = listed_sub(setting) {
                row.sub(sub);
            }
        }
        choices => {
            k.choice(title, reading, choices, words, |v| {
                Setting::Listed(setting, v)
            });
        }
    }
}

/// The line under a setting whose name does not say it all.
const fn listed_sub(setting: Listed) -> Option<&'static str> {
    match setting {
        Listed::TouchPanel => Some("When this is off, touching does nothing."),
        Listed::HeadGestures => Some("Nod to answer a call, shake your head to refuse it."),
        Listed::AdaptiveVolume => {
            Some("The volume follows the noise around you, so it can get louder by itself.")
        }
        Listed::BatteryCare => Some("Stops charging before the battery is full."),
        Listed::BackgroundMusic => Some("The music sounds as if it came from the room."),
        Listed::VoiceBoost => Some("Voices stand out."),
        Listed::LessLeakage => Some("People near you hear less of it."),
        Listed::Codec
        | Listed::VoiceInCalls
        | Listed::TapSensitivity
        | Listed::Vibration
        | Listed::PowerSaving
        | Listed::RoomSize
        | Listed::Cinema => None,
    }
}

/// Whether `s` is a device this module draws. The model alone answers it.
pub fn has_page(s: &DeviceSnapshot) -> bool {
    is_v2(s) && s.model.is_some_and(|m| settings_of(m).is_some())
}

/// The words for headphones, or for anything else (every other Sony class is earbuds).
fn by_class(s: &DeviceSnapshot, headphones: &'static str, earbuds: &'static str) -> &'static str {
    match s.class {
        Some(DeviceClass::Headphones) => headphones,
        Some(
            DeviceClass::Earbuds
            | DeviceClass::Watch
            | DeviceClass::Band
            | DeviceClass::Ring
            | DeviceClass::Mic
            | DeviceClass::Other,
        )
        | None => earbuds,
    }
}

fn segment(mode: ListeningMode) -> Segment<ListeningMode> {
    let face = match mode {
        ListeningMode::NoiseCancelling => Face::NoiseCancelling,
        ListeningMode::Wind => Face::Wind,
        ListeningMode::Ambient => Face::Transparency,
        ListeningMode::Off => Face::Off,
    };
    let segment = Segment::new(face, mode_label(mode), mode);
    // The approved short labels of a four-mode strip (`widgets::modes`).
    match mode {
        ListeningMode::Wind => segment.short("Wind"),
        ListeningMode::Ambient => segment.short("Ambient"),
        ListeningMode::NoiseCancelling | ListeningMode::Off => segment,
    }
}

/// The modes this device takes, and in Ambient Sound the level and the voice switch, as on the
/// approved page. A type this app does not write shows its values and why.
fn listening(k: &mut Kit<'_>, s: &DeviceSnapshot, refused: Option<&'static str>) {
    let field = Field::from(&s.listening);
    let shown = field.shown().copied();
    // One message carries all three, so a change keeps the other two as last confirmed. Without
    // a value no control is drawn, so the fallback is never sent.
    let from = shown.unwrap_or(NcAsmSetting {
        mode: ListeningMode::Off,
        focus_on_voice: false,
        ambient_level: LEVEL_MIN,
    });
    // No modes and no refusal: this link has not said yet, so the value (if any) is an earlier
    // one and the strip is off.
    let modes = if refused.is_none() && s.listening_modes.is_empty() {
        &USUAL_MODES[..]
    } else {
        s.listening_modes
    };
    let segments: Vec<_> = modes.iter().map(|m| segment(*m)).collect();
    k.group(LISTENING);
    k.modes(
        LISTENING,
        field.clone().map(|v| v.mode),
        &segments,
        |m| mode_label(*m).to_owned(),
        |mode| Setting::Listening(NcAsmSetting { mode, ..from }),
    )
    .read_only(refused);
    if from.mode != ListeningMode::Ambient {
        return;
    }
    let level = field.clone().map(|v| v.ambient_level);
    let voice = field.map(|v| v.focus_on_voice);
    if refused.is_some() {
        // The reason is said once, on the mode.
        k.value(LEVEL, level, u8::to_string);
        k.value(VOICE, voice, |on| crate::view::kit::on_off(*on));
        return;
    }
    // A device can report 0, which is below the approved slider: it is then the slider's end.
    let lowest = from.ambient_level.min(LEVEL_MIN);
    k.slider(
        LEVEL,
        level,
        Range::new(i32::from(lowest), i32::from(LEVEL_MAX)),
        i32::to_string,
        |level| {
            Setting::Listening(NcAsmSetting {
                ambient_level: u8::try_from(level).unwrap_or(from.ambient_level),
                ..from
            })
        },
    );
    k.switch(VOICE, voice, |focus_on_voice| {
        Setting::Listening(NcAsmSetting {
            focus_on_voice,
            ..from
        })
    })
    .sub(VOICE_SUB);
}

/// The preset, the five bands and Clear Bass; one row with the reason where it is not read.
fn equalizer(k: &mut Kit<'_>, s: &DeviceSnapshot) {
    let field = Field::from(&s.equalizer);
    let shown = field.shown().copied();
    k.group(EQUALIZER);
    let title = match s.equalizer {
        dc_core::Reading::Value { .. } => PRESET,
        dc_core::Reading::Unsupported { .. } | dc_core::Reading::Error(_) => EQUALIZER,
    };
    k.choice(
        title,
        field.clone().map(|e| e.preset),
        &PRESET_SEGMENTS,
        |p| eq_preset_label(*p),
        Setting::EqPreset,
    );
    let Some(shown) = shown else {
        return;
    };
    for (i, title) in BANDS.iter().enumerate() {
        band(k, &field, shown, title, i.saturating_add(1));
    }
    band(k, &field, shown, CLEAR_BASS_ROW, CLEAR_BASS);
}

/// One gain. The six go out together, the other five as last confirmed.
fn band(k: &mut Kit<'_>, field: &Field<Equalizer>, shown: Equalizer, title: &str, index: usize) {
    let Some(confirmed) = shown.bands.get(index).copied() else {
        return;
    };
    k.slider(
        title,
        field
            .clone()
            .map(|e| e.bands.get(index).copied().unwrap_or(confirmed)),
        Range::new(i32::from(*BAND_RANGE.start()), i32::from(*BAND_RANGE.end())),
        signed,
        |level| {
            let mut bands = shown.bands;
            if let (Some(gain), Ok(level)) = (bands.get_mut(index), i8::try_from(level)) {
                *gain = level;
            }
            Setting::EqBands(bands)
        },
    );
}

/// The ten-band equalizer: its preset, which is only shown where dc-api refuses it, and the bands as sliders where they
/// can be changed or as one row with dc-api's reason where they cannot.
fn ten_band_equalizer(
    k: &mut Kit<'_>,
    s: &DeviceSnapshot,
    reading: &Reading<WriteState<TenBandEqualizer>>,
    refused: Option<&'static str>,
    reads_only: bool,
) {
    let field = Field::from(reading);
    let shown = field.shown().copied();
    k.group(EQUALIZER);
    let Some(shown) = shown else {
        k.value(EQUALIZER, field, |e| ten_band_preset(e.preset));
        return;
    };
    let chosen = field.clone().map(|e| e.preset);
    if s.model.and_then(refuses_ten_band_presets).is_none() {
        k.choice(
            PRESET,
            chosen,
            &[
                ("Off", TenBandPreset::Off),
                ("Heavy", TenBandPreset::Heavy),
                ("Clear", TenBandPreset::Clear),
                ("Hard", TenBandPreset::Hard),
                ("Soft", TenBandPreset::Soft),
            ],
            |p| ten_band_preset(*p),
            Setting::TenBandEqPreset,
        );
    } else {
        let preset = k.value(PRESET, chosen, |p| ten_band_preset(*p));
        // dc-api gives the six-band reading of these models the reason a preset cannot be chosen.
        if let Reading::Unsupported { reason } = &s.equalizer
            && !reads_only
        {
            preset.read_only(Some(reason.clone()));
        }
    }
    if let Some(reason) = refused {
        k.value(TEN_BANDS_ROW, field.map(|e| e.bands), |bands| {
            let gains: Vec<_> = bands.iter().map(|b| signed(&i32::from(*b))).collect();
            gains.join(", ")
        })
        .read_only((!reads_only).then_some(reason));
        return;
    }
    for (i, title) in TEN_BANDS.iter().enumerate() {
        ten_band(k, &field, &shown, title, i);
    }
    k.group_note(TEN_BANDS_NOTE);
}

/// One gain of the ten. All go out together, the other nine as last confirmed.
fn ten_band(
    k: &mut Kit<'_>,
    field: &Field<TenBandEqualizer>,
    shown: &TenBandEqualizer,
    title: &str,
    index: usize,
) {
    let Some(confirmed) = shown.bands.get(index).copied() else {
        return;
    };
    k.slider(
        title,
        field
            .clone()
            .map(|e| e.bands.get(index).copied().unwrap_or(confirmed)),
        TEN_BAND_RANGE,
        signed,
        |level| {
            let mut bands = shown.bands;
            if let (Some(gain), Ok(level)) = (bands.get_mut(index), i8::try_from(level)) {
                *gain = level;
            }
            Setting::TenBandEqBands(bands)
        },
    );
}

fn ten_band_preset(preset: TenBandPreset) -> String {
    match preset {
        TenBandPreset::Off => "Off".to_owned(),
        TenBandPreset::Heavy => "Heavy".to_owned(),
        TenBandPreset::Clear => "Clear".to_owned(),
        TenBandPreset::Hard => "Hard".to_owned(),
        TenBandPreset::Soft => "Soft".to_owned(),
        TenBandPreset::Custom => "Custom".to_owned(),
        TenBandPreset::User1 => "User 1".to_owned(),
        TenBandPreset::User2 => "User 2".to_owned(),
        TenBandPreset::Unknown(code) => unrecognised(u32::from(code)),
    }
}

fn speak_to_chat(k: &mut Kit<'_>, s: &DeviceSnapshot, has: SonySettings) {
    k.group(SPEAK_TO_CHAT);
    if has.speak_to_chat {
        k.switch(SPEAK_TO_CHAT, &s.speak_to_chat, Setting::SpeakToChat)
            .sub(SPEAK_TO_CHAT_SUB);
    }
    if !has.speak_to_chat_config {
        return;
    }
    let field = Field::from(&s.speak_to_chat_config);
    // As the listening mode: one message carries both, and without a value nothing is sent.
    let from = field.shown().copied().unwrap_or(SpeakToChatConfig {
        sensitivity: Speak2ChatSensitivity::Auto,
        timeout: Speak2ChatTimeout::Standard,
    });
    // dc-api sends no code it does not know, so while one of the two is unknown the other cannot
    // change either: the message holds both.
    let unknown_sensitivity = matches!(from.sensitivity, Speak2ChatSensitivity::Unknown(_));
    let unknown_timeout = matches!(from.timeout, Speak2ChatTimeout::Unknown(_));
    k.choice(
        SENSITIVITY,
        field.clone().map(|c| c.sensitivity),
        &[
            ("Auto", Speak2ChatSensitivity::Auto),
            ("High", Speak2ChatSensitivity::High),
            ("Low", Speak2ChatSensitivity::Low),
        ],
        |v| sensitivity_words(*v),
        |sensitivity| {
            Setting::SpeakToChatConfig(SpeakToChatConfig {
                sensitivity,
                ..from
            })
        },
    )
    .locked(unknown_timeout.then(|| both_lock(SENSITIVITY, DURATION)));
    k.choice(
        DURATION,
        field.map(|c| c.timeout),
        &[
            ("Short", Speak2ChatTimeout::Short),
            ("Standard", Speak2ChatTimeout::Standard),
            ("Long", Speak2ChatTimeout::Long),
            ("Off", Speak2ChatTimeout::Off),
        ],
        |v| duration_words(*v),
        |timeout| Setting::SpeakToChatConfig(SpeakToChatConfig { timeout, ..from }),
    )
    .sub(DURATION_SUB)
    .locked(unknown_sensitivity.then(|| both_lock(DURATION, SENSITIVITY)));
}

/// The words of the approved Touch Controls lock, for the two halves of this setting.
fn both_lock(this: &str, other: &str) -> String {
    format!(
        "Device Center sets both in one change, so {} cannot change until {} has a value Device Center knows.",
        this.to_lowercase(),
        other.to_lowercase()
    )
}

fn sensitivity_words(v: Speak2ChatSensitivity) -> String {
    match v {
        Speak2ChatSensitivity::Auto => "Auto".to_owned(),
        Speak2ChatSensitivity::High => "High".to_owned(),
        Speak2ChatSensitivity::Low => "Low".to_owned(),
        Speak2ChatSensitivity::Unknown(code) => unrecognised(u32::from(code)),
    }
}

fn duration_words(v: Speak2ChatTimeout) -> String {
    match v {
        Speak2ChatTimeout::Short => "Short".to_owned(),
        Speak2ChatTimeout::Standard => "Standard".to_owned(),
        Speak2ChatTimeout::Long => "Long".to_owned(),
        Speak2ChatTimeout::Off => "Off".to_owned(),
        Speak2ChatTimeout::Unknown(code) => unrecognised(u32::from(code)),
    }
}

/// A switch on a model that powers off when taken off; the time with dc-api's reason on one with a
/// timer, which is only read. A model that is only read has the setting in words, and the page's
/// footnote says why.
fn power_off(k: &mut Kit<'_>, s: &DeviceSnapshot, reads_only: bool) {
    k.group(BATTERY);
    if let Some(reason) = refuses_auto_power_off(s) {
        k.value(POWER_OFF, &s.auto_power_off, |v| power_off_words(*v))
            .read_only(Some(reason));
        return;
    }
    if reads_only {
        k.value(POWER_OFF, &s.auto_power_off, |v| power_off_words(*v));
        return;
    }
    let sub = by_class(s, POWER_OFF_SUB, POWER_OFF_SUB_EARBUDS);
    let on = Field::from(&s.auto_power_off).map(|v| v != AutoPowerOff::Off);
    k.switch(POWER_OFF, on, |on| {
        Setting::AutoPowerOff(if on {
            AutoPowerOff::WhenTakenOff
        } else {
            AutoPowerOff::Off
        })
    })
    .sub(sub);
}

#[cfg(test)]
mod tests;
