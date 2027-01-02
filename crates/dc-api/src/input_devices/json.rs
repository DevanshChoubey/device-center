//! Mice and keyboards with their settings, as `dcx input --json` prints them (`docs/json.md`).
//!
//! Profiles and DPI stages are counted from 1 here, as `dcx` takes them and as people count them.

use serde_json::{Map, Value, json};

use super::{
    Counts, Dpi, InputField, InputKeys, InputMacros, InputSetting, InputSettings, InputSnapshot,
    InputState, KeptCopy, KeyAction, KeyBinding, KeyDeeper, KeyDepth, KeyJob, KeyJobs, KeyLight,
    KeyMemory, KeyPosition, KeySystems, KeyWrite, LampShows, LiftOff, Light, LightEffect, Limits,
    MOST_ROTATION, MacroEnd, MacroPlay, MacroThere, More, MoreForm, MoreKeys, NEVER_FREED, Offer,
    SecondPress, SensitivityCurve, SensorMode, WheelMode, colour_word, curve_word, depth_does_word,
    effect_word, field_word, function_word, key_action_word, lamp_word, lift_word, lit_word,
    lock_word, rotation_of, sensor_word, timer_word, wheel_word, zone_word,
};
use crate::WriteOutcome;
use crate::json::{FORMAT, peripheral_batteries, reading, written};

/// Every device, without its settings.
#[must_use]
pub fn devices(list: &[InputSnapshot]) -> String {
    let devices: Vec<Value> = list.iter().map(|s| Value::Object(entry(s))).collect();
    json!({ "format": FORMAT, "devices": devices }).to_string()
}

/// One device with its settings.
#[must_use]
pub fn device(s: &InputSnapshot) -> String {
    json!({ "format": FORMAT, "device": whole(s) }).to_string()
}

/// How a change ended, and the device after it.
#[must_use]
pub fn outcome(s: &InputSnapshot, outcome: WriteOutcome) -> String {
    let word = match outcome {
        WriteOutcome::Confirmed => "confirmed",
        WriteOutcome::NotStored => "not-stored",
        WriteOutcome::NotConfirmed => "not-confirmed",
    };
    json!({ "format": FORMAT, "outcome": word, "device": whole(s) }).to_string()
}

fn entry(s: &InputSnapshot) -> Map<String, Value> {
    let mut o = match peripheral_batteries(&s.peripheral) {
        Value::Object(o) => o,
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) => {
            Map::new()
        }
    };
    let state = match &s.state {
        InputState::NotReadYet => "not-read-yet",
        InputState::On => "on",
        InputState::Off => "off",
        InputState::NoAnswer => "no-answer",
        InputState::NoAccess => "no-access",
        InputState::Unplugged => "unplugged",
        InputState::Failed(_) => "failed",
    };
    o.insert("state".to_owned(), json!(state));
    let by = match (s.by_cable, s.by_bluetooth) {
        (true, _) => "cable",
        (false, true) => "bluetooth",
        (false, false) => "receiver",
    };
    o.insert("by".to_owned(), json!(by));
    o
}

/// One setting, when it was read or tried to.
fn setting(settings: &InputSettings, offer: &Offer) -> Option<Value> {
    let r = settings.values.get(&offer.field)?;
    let mut one = Map::new();
    one.insert("setting".to_owned(), json!(field_word(offer.field)));
    if let InputField::Light(zone) | InputField::Brightness(zone) = offer.field {
        one.insert("zone".to_owned(), json!(zone_word(zone)));
    }
    if let InputField::Sleep(timer) = offer.field {
        one.insert("timer".to_owned(), json!(timer_word(timer)));
    }
    if let InputField::KeyOff(key) = offer.field {
        one.insert("key".to_owned(), json!(lock_word(key)));
    }
    if let InputField::LitFor(state) = offer.field {
        one.insert("while".to_owned(), json!(lit_word(state)));
    }
    let value = if settings.stage_unknown {
        without_stage
    } else {
        value
    };
    one.insert("reading".to_owned(), reading(r, |w| written(w, value)));
    one.insert("takes".to_owned(), takes(offer));
    if offer.field == InputField::Profile && !settings.profile_lights.is_empty() {
        let lights = settings.profile_lights.iter();
        let lights = lights.map(|(n, colour)| (counted(*n).to_string(), json!(colour)));
        one.insert("lights".to_owned(), Value::Object(lights.collect()));
    }
    if let Some(why) = &offer.read_only {
        one.insert("read_only".to_owned(), json!(why));
    } else if settings.not_tried.contains(&offer.field) {
        one.insert("not_tried".to_owned(), json!(true));
    } else if matches!(offer.field, InputField::Light(_)) && !settings.new_effects.is_empty() {
        let words = settings.new_effects.iter().map(|e| effect_word(*e));
        one.insert("effects_not_tried".to_owned(), words.collect());
    }
    if offer.read_only.is_none() && !offer.kept {
        one.insert("kept".to_owned(), json!(false));
    }
    Some(Value::Object(one))
}

fn whole(s: &InputSnapshot) -> Value {
    let mut o = entry(s);
    if let Some(settings) = &s.settings {
        let list = settings.offers.iter().filter_map(|o| setting(settings, o));
        let list: Vec<Value> = list.collect();
        o.insert("settings".to_owned(), Value::Array(list));
        if let Some(notice) = s.settings_change_notice() {
            o.insert("settings_change_notice".to_owned(), json!(notice));
        }
        if let Some(kept) = settings.kept_copy {
            let word = match kept {
                KeptCopy::PutBack => "put-back",
                KeptCopy::CutOff => "cut-off",
                KeptCopy::CutOffUnknown => "cut-off-unknown",
                KeptCopy::Damaged => "damaged",
                KeptCopy::OthersChanged => "others-changed",
            };
            o.insert("kept_settings".to_owned(), json!(word));
        }
        if let Some(why) = settings.left_out {
            o.insert("left_out".to_owned(), json!(why));
        }
    }
    if let Some(k) = &s.keys {
        let mut all = keys(k);
        if s.keys_not_tried().is_some() {
            all.insert("not_tried".to_owned(), json!(true));
        }
        if s.media_not_tried().is_some() {
            all.insert("media_not_tried".to_owned(), json!(true));
        }
        if s.layer_unsure().is_some() {
            all.insert("layer_unsure".to_owned(), json!(true));
        }
        if let Some(why) = k.other_keys {
            all.insert("other_keys".to_owned(), json!(why));
        }
        if s.depths_not_tried().is_some() {
            all.insert("depths_not_tried".to_owned(), json!(true));
        }
        if s.cut_off().is_some() {
            all.insert("cut_off".to_owned(), json!(true));
        }
        if s.deeper_not_tried().is_some() {
            // `true`: none of it; else what of it.
            let all_of_it = k.deeper.as_ref().is_some_and(|d| d.not_tried);
            let what = if all_of_it {
                json!(true)
            } else {
                json!(["guard_deeper", "guard_ms"])
            };
            all.insert("deeper_not_tried".to_owned(), what);
        }
        second_jobs(k.jobs, &mut all);
        if k.jobs.by_letter.is_some() {
            let one = |(at, job): &(KeyPosition, KeyJob)| json!({ "position": at.0, "job": second_job(*job) });
            let jobs: Vec<Value> = k.letter_jobs.iter().map(one).collect();
            all.insert("key_jobs".to_owned(), json!(jobs));
        }
        if s.rapid_not_tried().is_some() {
            all.insert("rapid_not_tried".to_owned(), json!(true));
        }
        o.insert("keys".to_owned(), Value::Object(all));
    }
    if let Some(m) = &s.macros {
        let mut all = Map::new();
        all.insert("reading".to_owned(), reading(m, |m| (macros(m), None)));
        if s.macros_not_tried().is_some() {
            all.insert("not_tried".to_owned(), json!(true));
        }
        o.insert("macros".to_owned(), Value::Object(all));
    }
    Value::Object(o)
}

/// How a change of the macros ended, and the device after it.
#[must_use]
pub fn macro_outcome(s: &InputSnapshot, end: &MacroEnd) -> String {
    let word = match end {
        MacroEnd::Done => "confirmed",
        MacroEnd::NotKept => "not-kept",
        MacroEnd::CutOff => "cut-off",
        MacroEnd::ButtonNotConfirmed => "button-not-confirmed",
        MacroEnd::ButtonRefused(_) => "button-refused",
    };
    let mut all = json!({ "format": FORMAT, "outcome": word, "device": whole(s) });
    if let (MacroEnd::ButtonRefused(why), Some(all)) = (end, all.as_object_mut()) {
        all.insert("reason".to_owned(), json!(why.to_string()));
    }
    all.to_string()
}

/// The macros of a mouse. What one presses is the person's own: only how many steps it has is here.
fn macros(m: &InputMacros) -> Value {
    let stored: Vec<Value> = m
        .stored
        .iter()
        .map(|one| {
            let there = match one.there {
                MacroThere::Whole => "whole",
                MacroThere::Part => "part",
                MacroThere::Other => "other",
                MacroThere::Gone => "gone",
                MacroThere::Unsure => "unsure",
                MacroThere::Damaged => "damaged",
            };
            let plays = match one.made_of.play() {
                MacroPlay::Times(times) => json!({ "times": times }),
                MacroPlay::WhileHeld => json!("while-held"),
            };
            let on: Vec<Value> = one
                .on
                .iter()
                .map(|u| json!({ "profile": u.profile, "position": u.position.0 }))
                .collect();
            json!({
                "id": one.id.to_string(),
                "name": one.name,
                "steps": one.made_of.steps().len(),
                "plays": plays,
                "there": there,
                "on": on,
                "can_delete": one.can_delete,
            })
        })
        .collect();
    json!({
        "most": m.most,
        "free": m.free,
        "unread": m.unread,
        "others": m.others,
        "stored": stored,
    })
}

/// An index as people count it.
fn counted(index: u8) -> u16 {
    u16::from(index).saturating_add(1)
}

fn dpi(d: Dpi) -> Value {
    json!({ "x": d.x, "y": d.y })
}

/// One without a name has the firmware's own number.
fn effect(e: LightEffect) -> Value {
    match e {
        LightEffect::Unknown(number) => json!({ "unknown": number }),
        LightEffect::Off
        | LightEffect::Static
        | LightEffect::Breathing
        | LightEffect::Spectrum
        | LightEffect::Wave
        | LightEffect::Reactive
        | LightEffect::BreathingTwo
        | LightEffect::BreathingRandom
        | LightEffect::WaveBack
        | LightEffect::Starlight
        | LightEffect::Ripple
        | LightEffect::Other => json!(effect_word(e)),
    }
}

fn light(l: Light) -> Value {
    let mut o = Map::new();
    o.insert("effect".to_owned(), effect(l.effect));
    if let Some(c) = l.colour {
        let text = format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b);
        o.insert("colour".to_owned(), json!(text));
    }
    if let Some(c) = l.second {
        let text = format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b);
        o.insert("second_colour".to_owned(), json!(text));
    }
    if let Some(speed) = l.speed {
        o.insert("speed".to_owned(), json!(speed));
    }
    Value::Object(o)
}

fn more_value(more: More, value: u16) -> Value {
    match more.form() {
        MoreForm::Switch => json!(value != 0),
        MoreForm::Seconds if value != 0 => json!(value),
        MoreForm::Seconds | MoreForm::OneOf(_) => json!(more.value_word(value)),
    }
}

/// [`value`] on a mouse that does not tell which stage is in use: none is named.
fn without_stage(setting: &InputSetting) -> Value {
    let mut said = value(setting);
    if let (InputSetting::DpiStages(_), Value::Object(said)) = (setting, &mut said) {
        said.remove("active");
    }
    said
}

fn value(setting: &InputSetting) -> Value {
    match setting {
        InputSetting::Dpi(d) => dpi(*d),
        InputSetting::DpiStages(s) => {
            let stages: Vec<Value> = s.stages.iter().copied().map(dpi).collect();
            json!({ "stages": stages, "active": counted(s.active) })
        }
        InputSetting::PollingRate(v) | InputSetting::SleepAfter(v) | InputSetting::Sleep(_, v) => {
            json!(v)
        }
        InputSetting::WheelRelease(NEVER_FREED) => json!("never"),
        InputSetting::Rotation(degrees) => json!(degrees),
        InputSetting::SensitivityCurve(curve) => json!(curve_word(*curve)),
        InputSetting::ReceiverLamp(shows) => json!(lamp_word(*shows)),
        InputSetting::ReceiverLamps(all) => json!(all.map(lamp_word)),
        InputSetting::WheelRelease(v)
        | InputSetting::Haptics(v)
        | InputSetting::ScreenBrightness(v)
        | InputSetting::WheelForce(v)
        | InputSetting::WheelStage(v) => json!(v),
        InputSetting::PointerSpeed(v) | InputSetting::LitFor(_, v) => json!(v),
        InputSetting::KeySystem(systems) => json!(systems.names().collect::<Vec<_>>()),
        InputSetting::Debounce(v) | InputSetting::Brightness(_, v) | InputSetting::Layers(v) => {
            json!(v)
        }
        InputSetting::LayoutOptions(v) => json!(v),
        InputSetting::More(more, v) => more_value(*more, *v),
        InputSetting::Wheel(mode) => json!(wheel_word(*mode)),
        InputSetting::WheelAcceleration(on)
        | InputSetting::SmartReel(on)
        | InputSetting::StraightLines(on)
        | InputSetting::MotionSync(on)
        | InputSetting::RippleControl(on)
        | InputSetting::DynamicSensitivity(on)
        | InputSetting::CrownSmooth(on)
        | InputSetting::ScrollReversed(on)
        | InputSetting::KeysLit(on)
        | InputSetting::KeyOff(_, on)
        | InputSetting::PerformanceMode(on)
        | InputSetting::ThumbWheelReversed(on)
        | InputSetting::RapidAllTheWay(on)
        | InputSetting::FnKeysFirst(on)
        | InputSetting::ArrowSwap(on)
        | InputSetting::OnboardProfiles(on) => json!(on),
        InputSetting::Profile(p)
        | InputSetting::DpiShift(p)
        | InputSetting::DpiStart(p)
        | InputSetting::DpiActive(p) => json!(counted(*p)),
        // On a scale it is a number, in millimetres.
        InputSetting::LiftOff(LiftOff::Height(tenths)) => json!(millimetres((*tenths).into())),
        InputSetting::LiftOff(height) => json!(lift_word(*height)),
        // In degrees.
        InputSetting::SensorMode(mode) => json!(sensor_word(*mode)),
        InputSetting::StageColours(all) => {
            let all = all.iter().map(|c| format!("#{}", colour_word(*c)));
            json!(all.collect::<Vec<_>>())
        }
        InputSetting::Light(_, l) => light(*l),
        InputSetting::KeyLight(light) => match light {
            KeyLight::Automatic => json!("automatic"),
            KeyLight::Level(level) => json!(level),
            KeyLight::ByHand(level) => json!({ "by_hand": level }),
            KeyLight::SwitchedOff => json!("switched-off"),
        },
    }
}

/// The second jobs that a key can get, when there are any.
fn second_jobs(jobs: KeyJobs, all: &mut Map<String, Value>) {
    if !jobs.any() {
        return;
    }
    let KeyJobs {
        last_wins,
        one_of,
        by_letter,
        by_depth,
        tap_hold,
        own_tap_time: _,
        stays,
        lets_go: _,
        repeats,
        not_tried,
    } = jobs;
    let offered = [
        (last_wins, "last-wins"),
        (tap_hold, "tap-hold"),
        (stays, "stays"),
        (repeats, "repeats"),
        (one_of.is_some(), "one-of"),
        (by_depth.is_some(), "by-depth"),
    ];
    let words = offered.into_iter().filter(|o| o.0).map(|o| o.1);
    all.insert("jobs".to_owned(), words.collect());
    if let Some(room) = by_letter {
        let room = json!({ "all": room.all, "free": room.free });
        all.insert("pairs_by_letter".to_owned(), room);
    }
    if not_tried {
        all.insert("jobs_not_tried".to_owned(), json!(true));
    }
}

/// How far one key is pressed, and its second job where that is known.
fn depth(k: &InputKeys, d: &KeyDepth) -> Value {
    let mut one =
        json!({ "position": d.position.0, "press": d.press.0, "rapid": d.rapid, "moves": d.moves });
    if let (Some(inherited), Some(one)) = (k.inherited(d.position), one.as_object_mut()) {
        let fields = |[actuation, mode, down, up]: [bool; 4]| json!({"press": actuation, "rapid": mode, "down": down, "up": up});
        one.insert("inherited".to_owned(), fields(inherited));
        if let Some(original) = k.original_inherited(d.position) {
            one.insert("original_inherited".to_owned(), fields(original));
            one.insert(
                "override_changed".to_owned(),
                json!(k.slot_changed(d.position)),
            );
        }
    }
    if let (Some(job), Some(one)) = (d.job, one.as_object_mut()) {
        one.insert("job".to_owned(), second_job(job));
    }
    if let (Some(ends), Some(one)) = (d.ends, one.as_object_mut()) {
        if let Some(release) = ends.release {
            one.insert("letting_go".to_owned(), json!(release));
        }
        one.insert("dead_zone".to_owned(), json!(ends.bottom));
        if let Some(top) = ends.top {
            one.insert("dead_zone_top".to_owned(), json!(top));
        }
        one.insert("dead_zone_most".to_owned(), json!(ends.most()));
    }
    one
}

/// The second job of a key: `null` for none, `"other"` for one that is only shown.
fn second_job(job: KeyJob) -> Value {
    match job {
        KeyJob::None => Value::Null,
        KeyJob::LastWins { with } => json!({ "kind": "last-wins", "with": with.0 }),
        KeyJob::OneOf { with, counts } => {
            json!({ "kind": "one-of", "with": with.0, "counts": counts_word(counts) })
        }
        KeyJob::TapHold { tap, within } => {
            json!({ "kind": "tap-hold", "tap": key_action_word(KeyAction::Key(tap)), "within_ms": within })
        }
        KeyJob::Stays { repeats: false } => json!({ "kind": "stays" }),
        KeyJob::Stays { repeats: true } => json!({ "kind": "repeats" }),
        KeyJob::ByDepth(job) => {
            let typed = job.typed().map(|typed| {
                let key = key_action_word(KeyAction::Key(typed.key));
                json!({ "key": key, "does": typed.does.map(depth_does_word) })
            });
            let points = job.points.map(|p| json!([p.first.0, p.second.0]));
            json!({ "kind": "by-depth", "points": points, "typed": typed.collect::<Vec<_>>() })
        }
        KeyJob::Other => json!("other"),
    }
}

/// Which key of a pair counts, as `dcx input job` takes it.
#[must_use]
pub fn counts_word(counts: Counts) -> &'static str {
    match counts {
        Counts::This => "this",
        Counts::Other => "other",
        Counts::Deeper => "deeper",
        Counts::Neither => "neither",
    }
}

/// What a key can do besides, where that is something.
fn more(more: MoreKeys, all: &mut Map<String, Value>) {
    if more.mouse {
        all.insert("mouse_buttons".to_owned(), json!(true));
    }
    if let Some(layers) = more.layers {
        // Their keys are counted through all of them: this many are one layer.
        let layers = json!({ "count": layers.count, "places": layers.places });
        all.insert("layers".to_owned(), layers);
    }
    if more.held > 0 {
        all.insert("held_with_a_key".to_owned(), json!(more.held));
    }
}

/// What one key does. A thing that cannot be chosen is told apart from the words `dcx input key` takes.
fn binding(b: KeyBinding) -> Value {
    let word = key_action_word(b.action);
    let does = match b.action {
        KeyAction::Other(_) => json!({ "other": word }),
        KeyAction::Key(_)
        | KeyAction::Mouse(_)
        | KeyAction::Media(_)
        | KeyAction::Function(_)
        | KeyAction::Off => {
            json!(word)
        }
    };
    json!({ "position": b.position.0, "does": does })
}

/// What the keys do. A thing that cannot be chosen is told apart from the words `dcx input key` takes.
fn keys(k: &InputKeys) -> Map<String, Value> {
    let map = reading(&k.map, |m| {
        let keys: Vec<Value> = m.keys.iter().copied().map(binding).collect();
        (json!({ "profile": m.profile, "keys": keys }), None)
    });
    let places: Vec<Value> = k
        .offers
        .iter()
        .map(|o| {
            let mut one = json!({ "position": o.position.0, "name": o.name });
            let why = o.read_only.as_deref().or(k.fixed);
            if let (Some(why), Some(one)) = (why, one.as_object_mut()) {
                one.insert("read_only".to_owned(), json!(why));
            }
            one
        })
        .collect();
    let mut all = Map::new();
    all.insert("map".to_owned(), map);
    all.insert("places".to_owned(), Value::Array(places));
    if !k.functions.is_empty() {
        let words = k.functions.iter().map(|f| function_word(*f));
        all.insert("functions".to_owned(), words.collect());
    }
    more(k.more, &mut all);
    all.insert("has_copy".to_owned(), json!(k.has_backup));
    if let Some(keys) = &k.to_keep {
        let keys: Vec<u16> = keys.iter().map(|p| p.0).collect();
        all.insert("not_kept".to_owned(), json!(keys));
    }
    if k.memory == KeyMemory::Working {
        all.insert("kept".to_owned(), json!(false));
    }
    if !k.changed_settings.is_empty() {
        let settings = k.changed_settings.iter().map(|f| field_word(*f));
        all.insert("changed_settings".to_owned(), settings.collect());
    }
    if !k.older.is_empty() {
        let older: Vec<Value> = k
            .older
            .iter()
            .map(|o| {
                let differing: Vec<u16> = o.differing.iter().map(|p| p.0).collect();
                let mut one = json!({ "id": o.id.to_string(), "differing": differing });
                if let (Some(made), Some(one)) = (o.made, one.as_object_mut()) {
                    one.insert("made_ms".to_owned(), json!(made.as_millis()));
                }
                one
            })
            .collect();
        all.insert("older_copies".to_owned(), Value::Array(older));
    }
    if let Some((depth, limits)) = k.profile_depth {
        let mut profile = Map::from_iter([
            ("at".to_owned(), json!(depth.0)),
            ("min".to_owned(), json!(limits.min.0)),
            ("max".to_owned(), json!(limits.max.0)),
        ]);
        if let Some(original) = k.original_profile_depth {
            profile.insert("original".to_owned(), json!(original.0));
        }
        all.insert("profile_depth".to_owned(), Value::Object(profile));
    }
    if let Some(limits) = k.limits {
        let limits = json!({ "min": limits.min.0, "max": limits.max.0 });
        all.insert("depth_limits".to_owned(), limits);
    }
    for (open, word) in [(k.let_go, "letting_go_open"), (k.top, "dead_zone_top_open")] {
        if open {
            all.insert(word.to_owned(), json!(true));
        }
    }
    if !k.depths.is_empty() {
        let depths: Vec<Value> = k.depths.iter().map(|d| depth(k, d)).collect();
        all.insert("depths".to_owned(), Value::Array(depths));
    }
    deeper(k, &mut all);
    if let Some(change) = k.change.as_ref().map(key_write) {
        all.insert("change".to_owned(), change);
    }
    all
}

/// The second press of each key, and its guard against slips.
fn deeper(k: &InputKeys, all: &mut Map<String, Value>) {
    if let Some(all_deeper) = &k.deeper {
        let one = |d: &KeyDeeper| {
            let second = match d.second {
                SecondPress::Bottom => json!("bottom"),
                SecondPress::At(depth) => json!(depth.0),
                SecondPress::Other => json!("other"),
            };
            let by = d.by.map(|by| by.0);
            json!({ "position": d.position.0, "second_press": second, "guarded": d.guarded, "guard_deeper": by })
        };
        let list: Vec<Value> = all_deeper.keys.iter().map(one).collect();
        all.insert("deeper".to_owned(), Value::Array(list));
        all.insert("guard_ms".to_owned(), json!(all_deeper.lasts));
    }
}

/// The last change of the keys, unless it was confirmed.
fn key_write(change: &KeyWrite) -> Value {
    let numbers = |all: &[KeyPosition]| all.iter().map(|p| p.0).collect::<Vec<u16>>();
    match change {
        KeyWrite::Pending { .. } => json!({ "state": "pending" }),
        KeyWrite::NotStored { .. } => json!({ "state": "not-stored" }),
        KeyWrite::NotConfirmed { differing, .. } => {
            json!({ "state": "not-confirmed", "differing": numbers(differing) })
        }
        KeyWrite::OtherChanged { changed, .. } => {
            json!({ "state": "other-changed", "changed": numbers(changed) })
        }
    }
}

/// A height that is kept in tenths.
#[expect(
    clippy::float_arithmetic,
    reason = "a number to show, not to reckon with"
)]
fn millimetres(tenths: u16) -> f64 {
    f64::from(tenths) / 10.0
}

/// The values of a setting that takes the same ones wherever it is.
fn fixed(field: InputField) -> Value {
    if field == InputField::Wheel {
        json!({ "one_of": ["steps", "free"] })
    } else if field == InputField::LiftOff {
        json!({ "one_of": ["low", "medium", "high"] })
    } else if field == InputField::StageColours {
        json!({ "colours": true })
    } else if field == InputField::SensitivityCurve {
        json!({ "one_of": SensitivityCurve::ALL.map(curve_word) })
    } else if field == InputField::Rotation {
        json!({ "min": -MOST_ROTATION, "max": MOST_ROTATION, "step": 1 })
    } else {
        json!({ "one_of": [true, false] })
    }
}

fn light_takes(effects: &[LightEffect], speeds: u8, timed: &[LightEffect], colours: bool) -> Value {
    let words = |all: &[LightEffect]| all.iter().map(|e| effect(*e)).collect::<Vec<_>>();
    let mut can = Map::new();
    can.insert("effects".to_owned(), json!(words(effects)));
    can.insert("speeds".to_owned(), json!(speeds));
    if speeds > 0 && !timed.is_empty() {
        can.insert("with_speed".to_owned(), json!(words(timed)));
    }
    can.insert("colours".to_owned(), json!(colours));
    Value::Object(can)
}

/// The values an offer takes.
fn takes(offer: &Offer) -> Value {
    // A profile and a stage are counted from 1.
    let first = u16::from(matches!(
        offer.field,
        InputField::Profile | InputField::DpiShift | InputField::DpiStart | InputField::DpiActive
    ));
    let shown = |v: u16| v.saturating_add(first);
    match &offer.limits {
        Limits::Fixed => fixed(offer.field),
        Limits::Choices(all) if offer.field == InputField::Wheel => {
            let modes = WheelMode::ALL.into_iter();
            let modes = modes.filter(|m| all.contains(&m.number()));
            json!({ "one_of": modes.map(wheel_word).collect::<Vec<_>>() })
        }
        Limits::Choices(all)
            if matches!(
                offer.field,
                InputField::ReceiverLamp | InputField::ReceiverLamps
            ) =>
        {
            let lamps = LampShows::ALL.into_iter();
            let lamps = lamps.filter(|l| all.contains(&l.number()));
            json!({ "one_of": lamps.map(lamp_word).collect::<Vec<_>>() })
        }
        Limits::Range { min, max, step } if offer.field == InputField::LiftOff => {
            json!({ "min": millimetres(*min), "max": millimetres(*max), "step": millimetres(*step) })
        }
        Limits::Range { min, max, step } if offer.field == InputField::Rotation => {
            json!({ "min": rotation_of(*min), "max": rotation_of(*max), "step": step })
        }
        Limits::Choices(all) if offer.field == InputField::SensorMode => {
            let modes = all.iter().filter_map(|v| SensorMode::of_number(*v));
            json!({ "one_of": modes.map(sensor_word).collect::<Vec<_>>() })
        }
        Limits::Choices(all) if offer.field == InputField::LiftOff => {
            let heights = all.iter().filter_map(|v| LiftOff::of_number(*v));
            json!({ "one_of": heights.map(lift_word).collect::<Vec<_>>() })
        }
        // As the values are, with a word for "never".
        Limits::Choices(all) if offer.field == InputField::WheelRelease => {
            let all = all.iter().filter_map(|v| u8::try_from(*v).ok());
            let all = all.map(|v| value(&InputSetting::WheelRelease(v)));
            json!({ "one_of": all.collect::<Vec<_>>() })
        }
        Limits::Choices(all) if let InputField::More(more) = offer.field => {
            json!({ "one_of": all.iter().map(|v| more_value(more, *v)).collect::<Vec<_>>() })
        }
        Limits::Choices(all) if offer.field == InputField::KeyLight => {
            let all = all.iter().filter_map(|v| KeyLight::of_number(*v));
            let all = all.map(|v| value(&InputSetting::KeyLight(v)));
            json!({ "one_of": all.collect::<Vec<_>>() })
        }
        Limits::Choices(all) if offer.field == InputField::KeySystem => {
            let all = all.iter().map(|v| InputSetting::KeySystem(KeySystems(*v)));
            json!({ "one_of": all.map(|s| value(&s)).collect::<Vec<_>>() })
        }
        Limits::Choices(all) => {
            json!({ "one_of": all.iter().map(|v| shown(*v)).collect::<Vec<_>>() })
        }
        Limits::Range { min, max, step } => {
            json!({ "min": shown(*min), "max": shown(*max), "step": step })
        }
        Limits::Dpi {
            min,
            max,
            step,
            stages,
            fewest,
        } => {
            json!({ "min": min, "max": max, "step": step, "stages": stages, "fewest_stages": fewest })
        }
        Limits::Light {
            effects,
            speeds,
            timed,
            colours,
        } => light_takes(effects, *speeds, timed, *colours),
    }
}

#[cfg(test)]
mod tests {
    use super::super::Colour;
    use super::*;
    use crate::input_devices::rotation_number;

    // docs/json.md, "Settings of mice and keyboards".
    #[test]
    fn what_a_setting_takes_is_what_its_value_can_be() {
        let offer = |field, limits| Offer {
            field,
            limits,
            read_only: None,
            kept: true,
        };
        let never = u16::from(NEVER_FREED);
        let release = offer(
            InputField::WheelRelease,
            Limits::Choices(vec![2, 49, never]),
        );
        assert_eq!(takes(&release), json!({ "one_of": [2, 49, "never"] }));
        let (min, max) = (rotation_number(-30), rotation_number(30));
        let turned = offer(InputField::Rotation, Limits::Range { min, max, step: 1 });
        assert_eq!(takes(&turned), json!({ "min": -30, "max": 30, "step": 1 }));
        let works = offer(InputField::SensorMode, Limits::Choices(vec![0, 2]));
        assert_eq!(takes(&works), json!({ "one_of": ["performance", "ultra"] }));
        let systems = offer(InputField::KeySystem, Limits::Choices(vec![0x0500, 0x2000]));
        assert_eq!(
            takes(&systems),
            json!({ "one_of": [["Windows", "Linux"], ["macOS"]] })
        );
        let wheel = offer(InputField::Wheel, Limits::Choices(vec![0, 1, 2]));
        let modes = json!({ "one_of": ["steps", "free", "fine-steps"] });
        assert_eq!(takes(&wheel), modes);
        let lamps = offer(InputField::ReceiverLamps, Limits::Choices(vec![0, 1, 5]));
        let shows = json!({ "one_of": ["nothing", "battery", "dpi-stage"] });
        assert_eq!(takes(&lamps), shows);
        let turned = offer(InputField::Rotation, Limits::Fixed);
        let degrees = json!({ "min": -44, "max": 44, "step": 1 });
        assert_eq!(takes(&turned), degrees);
        let now = InputSetting::KeySystem(KeySystems(0x0500));
        assert_eq!(value(&now), json!(["Windows", "Linux"]));
        for (setting, shown) in [
            (InputSetting::LiftOff(LiftOff::High), json!("high")),
            (InputSetting::LiftOff(LiftOff::Height(12)), json!(1.2)),
            (
                InputSetting::StageColours(vec![Colour {
                    r: 255,
                    g: 128,
                    b: 0,
                }]),
                json!(["#ff8000"]),
            ),
            (InputSetting::WheelRelease(16), json!(16)),
            (InputSetting::WheelRelease(NEVER_FREED), json!("never")),
            (InputSetting::WheelStage(3), json!(3)),
            (
                InputSetting::SensorMode(SensorMode::Esports),
                json!("esports"),
            ),
            (
                InputSetting::KeyLight(KeyLight::Automatic),
                json!("automatic"),
            ),
            (InputSetting::KeyLight(KeyLight::Level(0)), json!(0)),
            (
                InputSetting::KeyLight(KeyLight::ByHand(5)),
                json!({ "by_hand": 5 }),
            ),
            (InputSetting::PointerSpeed(105), json!(105)),
            (InputSetting::Rotation(-10), json!(-10)),
            (
                InputSetting::SensitivityCurve(SensitivityCurve::Natural),
                json!("natural"),
            ),
            (
                InputSetting::ReceiverLamps([
                    LampShows::Battery,
                    LampShows::Nothing,
                    LampShows::DpiStage,
                ]),
                json!(["battery", "nothing", "dpi-stage"]),
            ),
            (InputSetting::ScrollReversed(true), json!(true)),
            (InputSetting::FnKeysFirst(false), json!(false)),
        ] {
            assert_eq!(value(&setting), shown);
        }
    }
}
