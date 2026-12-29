//! The settings of Xiaomi and Redmi earbuds on their device page (gap G136): noise control, the
//! equalizer preset, low latency and the touch gestures of each earbud.
//!
//! What a model reads, what it takes changes to and why not are dc-api's (`dc_api::xiaomi`). A
//! setting the model only reads is a value with dc-api's reason, and a setting the model table does
//! not list has no row: these earbuds answer 0 for a setting they do not have. A model that reads
//! no setting, and earbuds that have not said their model, have no page here.
//! The mock is `design/mock/brands/xiaomi.js`, approved 2026-12-21 by the coordinator, under the
//! owner's delegation.

use dc_api::xiaomi::{
    EqPreset, Gesture, GestureAction, GestureKind, NoiseControl, NoiseLevel, STRENGTH_IS_AUTOMATIC,
    Side, XiaomiFeature, XiaomiModel, XiaomiReadings, XiaomiSetting, gesture_actions, model_of,
    no_way_back, noise_modes, presets, read_only_reason, reads_only, settings_not_tried,
    strength_note, strengths, transparency_types,
};
use dc_api::{DeviceSnapshot, Setting};
use dc_core::{ReadError, Reading, WriteState};

use crate::view::kit::{CONFIRMED_NOTE, Face, Field, Kit, Page, Range, Segment, has, unrecognised};
use crate::view::time::Now;
use crate::writes::Writes;

/// The line under the low latency switch (the approved one of the OPPO page's game mode).
const LATENCY_LINE: &str = "Less audio delay, for games";

/// The line under automatic noise cancelling.
const AUTO_NOISE_LINE: &str = "The earbuds set the level by the noise around you";
/// The line under auto answer: a call answered by accident lets others hear the room.
const ANSWER_LINE: &str =
    "The earbuds answer calls without a press. The caller can hear you at once.";
/// The row of the level of noise cancelling, and the one of the type of transparency.
const LEVEL_ROW: &str = "Noise cancelling level";
const TYPE_ROW: &str = "Transparency type";

/// The page's footnote where every gesture, most of its rows, is only shown for lack of proof.
const ONLY_SHOWN: &str = "Device Center only shows the settings without a control on this model. \
    Change them in the Xiaomi Earbuds app.";

/// The settings of `s`, or `None` for a device this module does not draw. See [`crate::view::kit`].
pub fn page(s: &DeviceSnapshot, writes: &Writes, now: &Now) -> Option<Page> {
    let readings = s.xiaomi.as_ref()?;
    let model = model_of(s).filter(|m| m.caps.reads_settings())?;
    if has(&readings.gestures) && gestures_fixed(model) && !reads_only(model) {
        let page = settings(Kit::new(s, writes, now), model, readings, true);
        // Old values and a lost link have a footnote of their own: the cards keep the reason then.
        if matches!(&page, Page::Groups { footnote: Some(note), .. } if note == ONLY_SHOWN) {
            return Some(page);
        }
    }
    Some(settings(Kit::new(s, writes, now), model, readings, false))
}

/// `said_once`: the footnote, not each earbud's card, says why no gesture is changed.
fn settings(
    mut k: Kit<'_>,
    model: &XiaomiModel,
    readings: &XiaomiReadings,
    said_once: bool,
) -> Page {
    if said_once {
        k.footnote(ONLY_SHOWN);
    } else if let Some(not_tried) = settings_not_tried(model) {
        k.footnote(format!("{CONFIRMED_NOTE} {not_tried}"));
    }
    // On such a model every setting has the same reason.
    let any = XiaomiFeature::NoiseControl;
    if let Some(reason) = read_only_reason(model, any).filter(|_| reads_only(model)) {
        k.values_only(format!(
            "{} Change them in the Xiaomi Earbuds app.",
            sentence(reason)
        ));
    }
    noise(&mut k, model, readings);
    sound(&mut k, model, readings);
    calls(&mut k, readings);
    gestures(&mut k, model, readings, said_once);
    k.finish()
}

/// Whether no gesture of `model` is changed.
fn gestures_fixed(model: &XiaomiModel) -> bool {
    GestureKind::ALL
        .into_iter()
        .all(|kind| read_only_reason(model, XiaomiFeature::Gesture(kind)).is_some())
}

/// Why `feature` is only shown, under its own row. On a model that takes no change at all the
/// footnote says it once for every row.
fn row_reason(model: &XiaomiModel, feature: XiaomiFeature) -> Option<String> {
    if reads_only(model) {
        return None;
    }
    read_only_reason(model, feature).map(sentence)
}

fn noise(k: &mut Kit<'_>, model: &XiaomiModel, r: &XiaomiReadings) {
    if !has(&r.noise_control) {
        return;
    }
    k.group("Noise control");
    let mut segments = vec![Segment::new(Face::Off, "Off", NoiseControl::Off)];
    if noise_modes(model).contains(&NoiseControl::Transparency) {
        segments.push(Segment::new(
            Face::Transparency,
            "Transparency",
            NoiseControl::Transparency,
        ));
    }
    segments.push(Segment::new(
        Face::NoiseCancelling,
        "Noise Cancelling",
        NoiseControl::NoiseCancelling,
    ));
    k.modes(
        "Noise control",
        answered(&r.noise_control),
        &segments,
        |m| noise_words(*m),
        |m| Setting::Xiaomi(XiaomiSetting::NoiseControl(m)),
    )
    .locked(no_way_back(model, XiaomiFeature::NoiseControl, Side::Left, r).map(sentence))
    .read_only(row_reason(model, XiaomiFeature::NoiseControl));
    if has(&r.auto_noise) {
        k.switch(
            "Automatic noise cancelling",
            answered(&r.auto_noise),
            |on| Setting::Xiaomi(XiaomiSetting::AutoNoise(on)),
        )
        .sub(AUTO_NOISE_LINE);
    }
    level(k, model, r);
}

/// How strong noise cancelling is, or the type of transparency as a value. The level belongs to the mode in use; one without levels has
/// no row.
fn level(k: &mut Kit<'_>, model: &XiaomiModel, r: &XiaomiReadings) {
    let mode = r.noise_control.value().map(WriteState::shown);
    let Some(now) = r.noise_level.value().map(WriteState::shown).copied() else {
        return;
    };
    if mode == Some(&NoiseControl::Transparency) {
        let all = transparency_types(model);
        let options: Vec<(String, NoiseLevel)> =
            all.iter().map(|l| (level_words(*l), *l)).collect();
        let row = k.choice(
            TYPE_ROW,
            answered(&r.noise_level),
            &options,
            |l| level_words(*l),
            |l| Setting::Xiaomi(XiaomiSetting::Strength(l)),
        );
        if !all.contains(&now) {
            row.locked(Some(sentence(
                "The current transparency type cannot be restored",
            )));
        }
        row.sub("Not yet tested on a device with Device Center.");
        return;
    }
    let set = |l| Setting::Xiaomi(XiaomiSetting::Strength(l));
    let all = strengths(model);
    let steps = all.iter().find_map(|l| match l {
        NoiseLevel::Step { of, .. } => Some(*of),
        NoiseLevel::Light
        | NoiseLevel::Balanced
        | NoiseLevel::Deep
        | NoiseLevel::Regular
        | NoiseLevel::Voices
        | NoiseLevel::Surroundings
        | NoiseLevel::Unknown(_) => None,
    });
    let row = if let (Some(of), NoiseLevel::Step { .. }) = (steps, now) {
        k.slider(
            LEVEL_ROW,
            answered(&r.noise_level)
                .map(|l| l.wire().map_or(0, |raw| i32::from(raw).saturating_add(1))),
            Range::new(1, i32::from(of)),
            |step| format!("{step} of {of}"),
            // The slider stays between 1 and `of`.
            |step| {
                let step = u8::try_from(step).unwrap_or(1);
                set(NoiseLevel::Step { step, of })
            },
        )
    } else if steps.is_some() {
        // A value past the steps: shown, and not replaced.
        k.value(LEVEL_ROW, answered(&r.noise_level), |l| level_words(*l))
    } else {
        let options: Vec<(String, NoiseLevel)> =
            all.iter().map(|l| (level_words(*l), *l)).collect();
        k.choice(
            LEVEL_ROW,
            answered(&r.noise_level),
            &options,
            |l| level_words(*l),
            set,
        )
    };
    if let Some(note) = strength_note(model) {
        row.sub(note);
    }
    let automatic = r.auto_noise.value().is_some_and(|on| *on.shown());
    let why = if automatic {
        Some(sentence(STRENGTH_IS_AUTOMATIC))
    } else {
        no_way_back(model, XiaomiFeature::Strength, Side::Left, r).map(sentence)
    };
    row.locked(why);
}

/// Auto answer, in a group of its own with what it means in its line.
fn calls(k: &mut Kit<'_>, r: &XiaomiReadings) {
    if !has(&r.auto_answer) {
        return;
    }
    k.group("On calls");
    k.switch("Auto answer", answered(&r.auto_answer), |on| {
        Setting::Xiaomi(XiaomiSetting::AutoAnswer(on))
    })
    .sub(ANSWER_LINE);
}

fn sound(k: &mut Kit<'_>, model: &XiaomiModel, r: &XiaomiReadings) {
    k.group("Sound");
    if has(&r.eq_preset) {
        let options: Vec<(String, EqPreset)> = presets(model)
            .into_iter()
            .map(|p| (eq_words(p), p))
            .collect();
        k.choice(
            "EQ preset",
            answered(&r.eq_preset),
            &options,
            |p| eq_words(*p),
            |p| Setting::Xiaomi(XiaomiSetting::EqPreset(p)),
        )
        .locked(no_way_back(model, XiaomiFeature::EqPreset, Side::Left, r).map(sentence))
        .read_only(row_reason(model, XiaomiFeature::EqPreset));
    }
    if has(&r.low_latency) {
        k.switch("Low latency", answered(&r.low_latency), |on| {
            Setting::Xiaomi(XiaomiSetting::LowLatency(on))
        })
        .sub(LATENCY_LINE)
        .read_only(row_reason(model, XiaomiFeature::LowLatency));
    }
}

/// One row per gesture of each earbud. All of them are parts of one reading.
fn gestures(k: &mut Kit<'_>, model: &XiaomiModel, r: &XiaomiReadings, said_once: bool) {
    if !has(&r.gestures) {
        return;
    }
    let reason = |kind| read_only_reason(model, XiaomiFeature::Gesture(kind)).map(sentence);
    let fixed = gestures_fixed(model);
    for side in [Side::Left, Side::Right] {
        k.group(side_title(side));
        for kind in GestureKind::ALL {
            let title = gesture_title(side, kind);
            let field = answered(&r.gestures).map(|g: Vec<Gesture>| action_of(&g, kind, side));
            if field.shown() == Some(&None) {
                // The earbuds sent their gestures without this one: nothing to change it from.
                k.value(title, &not_listed(), |a| action_words(*a));
                continue;
            }
            let words = |a: &Option<GestureAction>| a.map_or_else(String::new, action_words);
            if let Some(why) = reason(kind) {
                let row = k.value(title, field, words);
                // With no gesture to change, the reason is said once, not on every row.
                if !fixed {
                    row.sub(why);
                }
                continue;
            }
            let options: Vec<(String, Option<GestureAction>)> = gesture_actions(model, kind)
                .into_iter()
                .map(|a| (action_words(a), Some(a)))
                .collect();
            k.choice(title, field, &options, words, |a| {
                Setting::Xiaomi(XiaomiSetting::Gesture {
                    kind,
                    side,
                    // Every option and every value asked for is an action; dc-api refuses
                    // `Unknown` before anything is sent.
                    action: a.unwrap_or(GestureAction::Unknown(0)),
                })
            })
            .locked(no_way_back(model, XiaomiFeature::Gesture(kind), side, r).map(sentence));
        }
        // On a model that takes no change at all, the page's footnote is the reason too.
        if fixed
            && !said_once
            && !reads_only(model)
            && let Some(why) = reason(GestureKind::Single)
        {
            k.group_note(why);
        }
    }
}

fn action_of(gestures: &[Gesture], kind: GestureKind, side: Side) -> Option<GestureAction> {
    gestures.iter().find(|g| g.kind == kind).map(|g| g.on(side))
}

/// "… did not report this setting.", for a gesture missing from the earbuds' list.
fn not_listed() -> Reading<WriteState<GestureAction>> {
    Reading::Error(ReadError::FeatureNotOnModel)
}

/// The reading, with the raw number of an invalid value dropped. These sessions put a reply's
/// status or a list's length there, not a code of the setting, so the page must not show it as
/// the setting's value; a code dc-api could not name is a value (`Unknown`).
fn answered<T: Clone>(reading: &Reading<WriteState<T>>) -> Field<T> {
    Field::from(reading).codeless()
}

/// dc-api's sentence fragment as a sentence, with the app's name as the app writes it.
fn sentence(reason: &str) -> String {
    let text = reason.replace("device-center", "Device Center");
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first
            .to_uppercase()
            .chain(chars)
            .chain(std::iter::once('.'))
            .collect(),
        None => text,
    }
}

const fn side_title(side: Side) -> &'static str {
    match side {
        Side::Left => "Left earbud",
        Side::Right => "Right earbud",
    }
}

/// A gesture row's title. It names the earbud: the title also stands without its group (a page
/// with no value has one group, and the chips are read aloud with it).
const fn gesture_title(side: Side, kind: GestureKind) -> &'static str {
    match (side, kind) {
        (Side::Left, GestureKind::Single) => "Left single tap",
        (Side::Left, GestureKind::Double) => "Left double tap",
        (Side::Left, GestureKind::Triple) => "Left triple tap",
        (Side::Left, GestureKind::Hold) => "Left touch and hold",
        (Side::Right, GestureKind::Single) => "Right single tap",
        (Side::Right, GestureKind::Double) => "Right double tap",
        (Side::Right, GestureKind::Triple) => "Right triple tap",
        (Side::Right, GestureKind::Hold) => "Right touch and hold",
    }
}

fn action_words(action: GestureAction) -> String {
    match action {
        GestureAction::PlayPause => "Play or pause".to_owned(),
        GestureAction::Previous => "Previous track".to_owned(),
        GestureAction::Next => "Next track".to_owned(),
        GestureAction::VolumeUp => "Volume up".to_owned(),
        GestureAction::VolumeDown => "Volume down".to_owned(),
        GestureAction::NoAction => "Nothing".to_owned(),
        GestureAction::VoiceAssistant => "Voice assistant".to_owned(),
        GestureAction::NoiseControl => "Noise control".to_owned(),
        GestureAction::Unknown(raw) => unrecognised(u32::from(raw)),
    }
}

fn noise_words(mode: NoiseControl) -> String {
    match mode {
        NoiseControl::Off => "Off".to_owned(),
        NoiseControl::NoiseCancelling => "Noise cancelling".to_owned(),
        NoiseControl::Transparency => "Transparency".to_owned(),
        NoiseControl::Unknown(raw) => unrecognised(u32::from(raw)),
    }
}

fn level_words(level: NoiseLevel) -> String {
    match level {
        NoiseLevel::Light => "Light".to_owned(),
        NoiseLevel::Balanced => "Balanced".to_owned(),
        NoiseLevel::Deep => "Deep".to_owned(),
        NoiseLevel::Step { step, of } => format!("{step} of {of}"),
        NoiseLevel::Regular => "Regular".to_owned(),
        NoiseLevel::Voices => "Voices".to_owned(),
        NoiseLevel::Surroundings => "Surroundings".to_owned(),
        NoiseLevel::Unknown(raw) => unrecognised(u32::from(raw)),
    }
}

fn eq_words(preset: EqPreset) -> String {
    match preset {
        EqPreset::Standard => "Standard".to_owned(),
        EqPreset::Voice => "Voice".to_owned(),
        EqPreset::Bass => "Bass".to_owned(),
        EqPreset::Treble => "Treble".to_owned(),
        EqPreset::BoostVolume => "Boost volume".to_owned(),
        EqPreset::Custom => "Custom".to_owned(),
        EqPreset::Harman => "Harman".to_owned(),
        EqPreset::HarmanMaster => "Harman Master".to_owned(),
        EqPreset::Balanced => "Balanced".to_owned(),
        EqPreset::Classic => "Classic".to_owned(),
        EqPreset::Audiophile => "Audiophile".to_owned(),
        EqPreset::LessBass => "Less bass".to_owned(),
        EqPreset::Unknown(raw) => unrecognised(u32::from(raw)),
    }
}

#[cfg(test)]
mod tests;
