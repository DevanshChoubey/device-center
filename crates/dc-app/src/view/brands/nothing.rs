//! The settings of Nothing and CMF devices on their device page (gap G133; `design/mock/brands/nothing.js`,
//! approved 2026-12-21 by the coordinator, under the owner's delegation).
//!
//! What a model has, what can be chosen and why something cannot be changed all come from
//! [`NothingReadings`]: its choices, [`NothingReadings::off_reason`] and
//! [`NothingReadings::change_refusal`]. No model is named here. A feature the model lacks has no
//! row, as in `dcx status`, and neither has one dc-api does not support there yet; one that is turned
//! off on it has a dash and the reason. Multipoint on a model that restarts when it changes shows
//! its value and that reason, and no switch. A model that is only recognised has no row at all, and
//! a footnote that says so.

use dc_api::nothing::{
    BASS_LEVEL_UNKNOWN, EnhancedBass, NOTHING_MAX_GAIN, NothingAction, NothingControl,
    NothingCurve, NothingEq, NothingFeature, NothingGesture, NothingHosts, NothingNoise,
    NothingPress, NothingReadings, NothingSetting, POWER_OFF_MINUTES,
};
use dc_api::{DeviceSnapshot, POWER_OFF_WHILE_PLAYING, Setting};
use dc_core::{DeviceClass, Reading, WriteState};

use crate::view::connection::devices::{CONNECTED, HOST_NOT_CONNECTED, UNNAMED};
use crate::view::kit::{Face, Field, Kit, Page, Range, Segment, sentence, signed, unrecognised};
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
const POWER_OFF: &str = "Turn off after";
const MULTIPOINT: &str = "Multipoint";
const CURVE: &str = "Custom EQ";
const GESTURES: &str = "Gestures";
const PAIRED: &str = "Paired devices";

/// The line under a bass level that cannot move now.
const BASS_LOCKED: &str = "Turn on Enhanced bass to change the level.";
const IN_EAR_SUB: &str = "The earbuds pause music when one comes out";
const LATENCY_SUB: &str = "Less audio delay, for games";
/// Under multipoint while it is on: what turning it off does.
const MULTIPOINT_ON: &str = "Turning it off disconnects the other device.";

/// Under the curve: the device keeps it beside the presets.
const CURVE_NOTE: &str = "You hear it only while the EQ preset is Custom.";
/// Press and hold is one setting on the device.
const HOLD_SUB: &str = "One setting for both earbuds";
/// A press the device reports and dc-api offers no action for.
const PRESS_ONLY_SHOWN: &str = "Device Center only shows this one.";

/// The footnote of a model whose settings are all only shown.
const ONLY_SHOWN: &str =
    "Device Center only shows the settings of this model. Change them in the Nothing X app.";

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
    curve(&mut k, n);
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
    power_off(&mut k, n);
    gestures(&mut k, n);
    paired(&mut k, n, headphones);
    if let Some(reason) = no_settings(n) {
        k.values_only(reason);
    } else if only_shown(n) {
        k.values_only(ONLY_SHOWN);
    }
    Some(k.finish())
}

/// After how long the headphones turn themselves off. The maker's app has these five and no "never".
fn power_off(k: &mut Kit<'_>, n: &NothingReadings) {
    if missing(k, n, NothingFeature::PowerOff, POWER_OFF, &n.power_off) {
        return;
    }
    let said = |minutes: &u16| format!("{minutes} minutes");
    let options: Vec<_> = POWER_OFF_MINUTES.iter().map(|m| (said(m), *m)).collect();
    k.choice(POWER_OFF, &n.power_off, &options, said, |m| {
        set(NothingSetting::PowerOffTime(m))
    })
    .sub(POWER_OFF_WHILE_PLAYING);
    if let Some(before) = n.power_off_before {
        let label = format!("Put back: {}", said(&before));
        k.choice(
            "Turn off after, before the first change",
            &n.power_off,
            &[(label.as_str(), before)],
            said,
            |_| set(NothingSetting::PutBackPowerOffTime),
        )
        .offer();
    }
}

fn set(setting: NothingSetting) -> Setting {
    Setting::Nothing(setting)
}

/// Why the model has no setting here, if it has none: dc-api recognises it and supports nothing of
/// it yet, so every reading says the same.
fn no_settings(n: &NothingReadings) -> Option<&str> {
    fn why<T>(reading: &Reading<T>) -> Option<&str> {
        match reading {
            Reading::Unsupported { reason } => Some(reason),
            Reading::Value { .. } | Reading::Error(_) => None,
        }
    }
    let all = [
        why(&n.noise_control),
        why(&n.personalized_anc),
        why(&n.eq_preset),
        why(&n.enhanced_bass),
        why(&n.low_latency),
        why(&n.power_off),
        why(&n.in_ear_detection),
        why(&n.spatial_audio),
        why(&n.multipoint),
        why(&n.custom_eq),
        why(&n.gestures),
        why(&n.paired_devices),
    ];
    let (first, rest) = all.split_first()?;
    rest.iter()
        .all(|reason| reason == first)
        .then_some(*first)
        .flatten()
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
            reason: reason.to_owned(),
        };
        k.value(title, &off, |_| String::new());
        return true;
    }
    matches!(reading, Reading::Unsupported { .. })
}

/// Whether every setting with a value here is only read: the footnote says so once.
fn only_shown(n: &NothingReadings) -> bool {
    use NothingFeature as F;
    fn has<T>(reading: &Reading<T>) -> bool {
        !matches!(reading, Reading::Unsupported { .. })
    }
    let mut readable = [
        (F::Noise, has(&n.noise_control)),
        (F::PersonalizedAnc, has(&n.personalized_anc)),
        (F::Eq, has(&n.eq_preset)),
        (F::Bass, has(&n.enhanced_bass)),
        (F::Latency, has(&n.low_latency)),
        (F::PowerOff, has(&n.power_off)),
        (F::InEar, has(&n.in_ear_detection)),
        (F::Spatial, has(&n.spatial_audio)),
        (F::Multipoint, has(&n.multipoint)),
        (F::CustomEq, has(&n.custom_eq)),
        (F::Gestures, has(&n.gestures)),
        (F::PairedDevices, has(&n.paired_devices)),
    ]
    .into_iter()
    .filter_map(|(feature, readable)| readable.then_some(feature))
    .peekable();
    readable.peek().is_some() && readable.all(|f| n.read_only_reason(f).is_some())
}

/// Why `feature` is only read on this model, as a line of the page. None where the footnote says it
/// for every row.
fn read_only(n: &NothingReadings, feature: NothingFeature) -> Option<String> {
    if only_shown(n) {
        return None;
    }
    n.change_refusal(feature).map(sentence)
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
    let presets: Vec<(&str, NothingEq)> = n.choices.eq.iter().map(|p| (eq_label(*p), *p)).collect();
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
    let keep = shown.and_then(|b| b.level).unwrap_or(1).clamp(1, max);
    k.switch(BASS, field.clone().map(|b| b.enabled), |enabled| {
        set(NothingSetting::EnhancedBass(EnhancedBass {
            enabled,
            level: Some(keep),
        }))
    })
    .read_only(read_only(n, feature));
    // Without a value the switch row says why.
    let Some(shown) = shown else {
        return;
    };
    let Some(level) = shown.level else {
        let unknown = Reading::<WriteState<u8>>::Unsupported {
            reason: BASS_LEVEL_UNKNOWN.to_owned(),
        };
        k.value(BASS_LEVEL, &unknown, |_| String::new());
        return;
    };
    k.slider(
        BASS_LEVEL,
        // Turning it on is the switch's change, whatever level goes with it.
        field.map(|b| {
            if shown.enabled {
                b.level.unwrap_or(level)
            } else {
                level
            }
        }),
        Range::new(1, i32::from(max)),
        i32::to_string,
        |level| {
            set(NothingSetting::EnhancedBass(EnhancedBass {
                enabled: true,
                // The slider's range is 1 to `max`, a `u8`.
                level: Some(u8::try_from(level).unwrap_or(max)),
            }))
        },
    )
    .locked((!shown.enabled).then_some(BASS_LOCKED))
    .read_only(read_only(n, feature));
}

/// One band of the curve.
struct Band {
    title: &'static str,
    of: fn(NothingCurve) -> i8,
    with: fn(NothingCurve, i8) -> NothingCurve,
}

const BANDS: [Band; 3] = [
    Band {
        title: "Bass",
        of: |c| c.bass,
        with: |c, bass| NothingCurve { bass, ..c },
    },
    Band {
        title: "Mid",
        of: |c| c.mid,
        with: |c, mid| NothingCurve { mid, ..c },
    },
    Band {
        title: "Treble",
        of: |c| c.treble,
        with: |c, treble| NothingCurve { treble, ..c },
    },
];

/// "+3 dB".
fn gain_words(gain: i32) -> String {
    format!("{} dB", signed(&gain))
}

/// The custom curve: a slider per band. Each sends the whole curve with its own band changed.
fn curve(k: &mut Kit<'_>, n: &NothingReadings) {
    if matches!(n.custom_eq, Reading::Unsupported { .. }) {
        return;
    }
    k.group(CURVE);
    let field = Field::from(&n.custom_eq);
    let shown = field.shown().copied();
    let (Some(shown), true) = (shown, n.choices.custom_eq) else {
        // Only read here, or no value: one row says it all.
        k.value(CURVE, field, |c| {
            BANDS
                .iter()
                .map(|b| format!("{} {}", b.title, gain_words(i32::from((b.of)(*c)))))
                .collect::<Vec<_>>()
                .join(", ")
        })
        .read_only(read_only(n, NothingFeature::CustomEq));
        return;
    };
    let max = i32::from(NOTHING_MAX_GAIN);
    for band in &BANDS {
        k.slider(
            band.title,
            field.clone().map(band.of),
            Range::new(max.saturating_neg(), max),
            |gain| gain_words(*gain),
            |gain| {
                // The slider's range is dc-api's, so the gain fits.
                let gain = i8::try_from(gain).unwrap_or((band.of)(shown));
                set(NothingSetting::CustomEq((band.with)(shown, gain)))
            },
        );
    }
    k.group_note(CURVE_NOTE);
}

/// What each press does, in the device's order: the actions the model takes for it, or the
/// current one where it is only read.
fn gestures(k: &mut Kit<'_>, n: &NothingReadings) {
    if matches!(n.gestures, Reading::Unsupported { .. }) {
        return;
    }
    k.group(GESTURES);
    let field = Field::from(&n.gestures);
    let Some(table) = field.shown().cloned() else {
        k.value(GESTURES, field, |_| String::new());
        return;
    };
    let reason = read_only(n, NothingFeature::Gestures);
    for gesture in table {
        let title = press_title(gesture);
        let action = field.clone().map(|table: Vec<NothingGesture>| {
            table
                .iter()
                .find(|g| g.same_press(&gesture))
                .map_or(gesture.action, |g| g.action)
        });
        let offered = n
            .choices
            .gestures
            .iter()
            .find(|c| c.control == gesture.control && c.press == gesture.press);
        let Some(offered) = offered else {
            let row = k.value(&title, action, |a| action_words(*a));
            if reason.is_none() {
                row.sub(PRESS_ONLY_SHOWN);
            }
            continue;
        };
        let options: Vec<(String, NothingAction)> = offered
            .actions
            .iter()
            .map(|a| (action_words(*a), *a))
            .collect();
        let row = k.choice(
            &title,
            action,
            &options,
            |a| action_words(*a),
            |action| {
                set(NothingSetting::Gesture(NothingGesture {
                    action,
                    ..gesture
                }))
            },
        );
        if offered.both_earbuds {
            row.sub(HOLD_SUB);
        }
    }
    // The reason is the whole table's, so it is said once.
    if let Some(reason) = reason {
        k.group_note(reason);
    }
}

/// "Left: double press".
fn press_title(g: NothingGesture) -> String {
    let control = match g.control {
        NothingControl::Left => "Left",
        NothingControl::Right => "Right",
        NothingControl::CaseDial => "Case dial",
        NothingControl::CaseDialInCall => "Case dial in a call",
        NothingControl::Wheel => "Wheel",
        NothingControl::Button => "Button",
    };
    let press = match g.press {
        NothingPress::Single => "single press",
        NothingPress::Double => "double press",
        NothingPress::Triple => "triple press",
        NothingPress::Hold => "press and hold",
        NothingPress::DoubleHold => "double press and hold",
        NothingPress::Rotate => "turn",
    };
    format!("{control}: {press}")
}

/// The approved words of the taps page (design/mock/index.html `TAP_ACTS`), and the actions it
/// does not have.
fn action_words(action: NothingAction) -> String {
    match action {
        NothingAction::None => "Nothing",
        NothingAction::PlayPause => "Play or pause",
        NothingAction::Previous => "Previous track",
        NothingAction::Next => "Next track",
        NothingAction::NoiseCycle => "Noise control",
        NothingAction::NoiseAncOff => "Noise cancelling or off",
        NothingAction::NoiseTransparencyOff => "Transparency or off",
        NothingAction::NoiseAncTransparency => "Noise cancelling or transparency",
        NothingAction::Assistant => "Voice assistant",
        NothingAction::LowLatency => "Low latency",
        NothingAction::VolumeUp => "Volume up",
        NothingAction::VolumeDown => "Volume down",
        NothingAction::Volume => "Volume",
        NothingAction::MuteMic | NothingAction::MuteMicButton => "Mute microphone",
        NothingAction::HangUp => "Hang up",
        NothingAction::Spatial => "Spatial audio",
        NothingAction::News => "News",
        NothingAction::ChannelHop => "Channel hop",
        NothingAction::EssentialSpace => "Essential Space",
        NothingAction::NextEqPreset => "Next EQ preset",
        NothingAction::Unknown(raw) => return unrecognised(u32::from(raw)),
    }
    .to_owned()
}

/// The devices it is paired with, as it lists them. Read-only.
fn paired(k: &mut Kit<'_>, n: &NothingReadings, headphones: bool) {
    if matches!(n.paired_devices, Reading::Unsupported { .. }) {
        return;
    }
    k.group(PAIRED);
    let field = Field::reported(&n.paired_devices);
    let hosts = match field.shown() {
        Some(hosts) if !hosts.list.is_empty() => hosts.clone(),
        Some(_) | None => {
            k.value(PAIRED, field, |_| "None".to_owned());
            return;
        }
    };
    for (i, host) in hosts.list.iter().enumerate() {
        let name = host.name.trim();
        let name = if name.is_empty() { UNNAMED } else { name };
        k.value(name, field.clone(), |hosts| host_words(hosts, i).to_owned());
    }
    let word = if headphones { "headphones" } else { "earbuds" };
    let more = if hosts.more {
        " There are more than are listed here."
    } else {
        ""
    };
    k.group_note(format!(
        "The list comes from the {word}. Device Center only reads it.{more}"
    ));
}

/// What the device says of host `i`. Where it does not say whether the host is connected, only
/// that it is paired is known.
fn host_words(hosts: &NothingHosts, i: usize) -> &'static str {
    match hosts.list.get(i).map(|h| (h.this_computer, h.connected)) {
        Some((true, _)) => "This computer",
        Some((false, Some(true))) => CONNECTED,
        Some((false, Some(false))) => HOST_NOT_CONNECTED,
        Some((false, None)) | None => "Paired",
    }
}

#[cfg(test)]
mod tests;
