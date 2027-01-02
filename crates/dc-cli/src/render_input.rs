//! Mice and keyboards on USB, as text.

use std::fmt::Write as _;

use dc_api::input_devices::{
    Counts, DepthLimits, Dpi, DpiStages, InputField, InputKeys, InputSetting, InputSnapshot,
    InputState, KeyAction, KeyJob, KeyJobs, KeyLight, KeyMap, KeyMemory, KeyOffer, KeyPosition,
    KeySystems, KeyWrite, LampShows, LiftOff, Light, LightEffect, Limits, LitWhile, MOST_ROTATION,
    MoreKeys, NEVER_FREED, Offer, PairRoom, PressDepth, SecondPress, SensorMode, SleepTimer,
    WheelMode, by_depth_words, colour_word, curve_word, distance_words, effect_word, function_word,
    key_action_word, key_light_words, lamp_word, lift_word, lock_name, rotation_of, rotation_words,
    sensor_word, systems_words, wheel_word, zone_word,
};
use dc_api::peripherals::{Charge, Level, PeripheralBattery};

use crate::render;

/// One line about a device.
pub(crate) fn line(s: &InputSnapshot) -> String {
    format!(
        "{}  {}  {}  {}",
        s.peripheral.id.short(),
        s.peripheral.name.as_deref().unwrap_or("Mouse or keyboard"),
        state(s),
        battery(s)
    )
}

const fn state(s: &InputSnapshot) -> &'static str {
    match &s.state {
        InputState::NotReadYet => "not read yet",
        InputState::On => "on",
        InputState::Off => "asleep, off or out of reach",
        InputState::NoAnswer => "no answer (it may be asleep)",
        InputState::NoAccess => "no access",
        InputState::Unplugged if s.by_bluetooth => "not connected",
        InputState::Unplugged => "unplugged",
        InputState::Failed(_) => "failed",
    }
}

fn battery(s: &InputSnapshot) -> String {
    if s.state == InputState::NoAccess {
        // The reason is long and is said once, on stderr.
        return "—".to_owned();
    }
    s.battery().map_or_else(
        || "no battery".to_owned(),
        |b| {
            render::reading(b, |PeripheralBattery { charge, charging }| {
                let level = match charge {
                    Charge::Percent(p) => format!("{}%", p.get()),
                    Charge::Level(level) => word(*level).to_owned(),
                };
                match charging {
                    Some(true) => format!("{level}, charging"),
                    Some(false) | None => level,
                }
            })
        },
    )
}

const fn word(level: Level) -> &'static str {
    match level {
        Level::Critical => "critical",
        Level::Low => "low",
        Level::Normal => "normal",
        Level::High => "high",
        Level::Full => "full",
    }
}

/// The light the device shows for the profile `setting` is, as " (red light)".
fn light_of(s: &InputSnapshot, setting: &InputSetting) -> String {
    let InputSetting::Profile(number) = setting else {
        return String::new();
    };
    let lights = s.settings.as_ref().map(|all| &all.profile_lights);
    let colour = lights.and_then(|lights| lights.get(number));
    colour.map_or_else(String::new, |c| format!(" ({c} light)"))
}

/// The line of one setting.
pub(crate) fn setting_line(s: &InputSnapshot, offer: &Offer) -> String {
    let reading = s
        .settings
        .as_ref()
        .and_then(|all| all.values.get(&offer.field));
    let text = reading.map_or_else(
        || "—".to_owned(),
        |r| {
            render::reading(r, |w| {
                render::write_state(w, |v| {
                    let unknown = s.settings.as_ref().is_some_and(|all| all.stage_unknown);
                    if let (InputSetting::DpiStages(stages), true) = (v, unknown) {
                        return resolutions(stages);
                    }
                    value(v) + &light_of(s, v)
                })
            })
        },
    );
    render::value_line(&label(offer.field), &text)
}

fn label(field: InputField) -> String {
    match field {
        InputField::Dpi => "DPI".to_owned(),
        InputField::DpiStages => "DPI stages".to_owned(),
        InputField::StageColours => "Colours of the stages".to_owned(),
        InputField::DpiShift => "Shift DPI".to_owned(),
        InputField::DpiStart => "DPI at the start".to_owned(),
        InputField::DpiActive => "Profile 1 DPI stage".to_owned(),
        InputField::LiftOff => "Lift-off distance".to_owned(),
        InputField::PollingRate => "Polling rate".to_owned(),
        InputField::SleepAfter => "Sleep after".to_owned(),
        InputField::Sleep(timer) => match timer {
            SleepTimer::LightsReceiver => "Lights off, receiver",
            SleepTimer::LightsBluetooth => "Lights off, Bluetooth",
            SleepTimer::DeepReceiver => "Sleep, receiver",
            SleepTimer::DeepBluetooth => "Sleep, Bluetooth",
        }
        .to_owned(),
        InputField::ArrowSwap => "WASD and arrows swapped".to_owned(),
        InputField::OnboardProfiles => "Onboard profiles".to_owned(),
        InputField::Layers => "Layers".to_owned(),
        InputField::LayoutOptions => "Layout options".to_owned(),
        InputField::Debounce => "Debounce".to_owned(),
        InputField::Wheel => "Wheel".to_owned(),
        InputField::WheelAcceleration => "Wheel acceleration".to_owned(),
        InputField::SmartReel => "Smart reel".to_owned(),
        InputField::StraightLines => "Straight lines".to_owned(),
        InputField::MotionSync => "Motion sync".to_owned(),
        InputField::RippleControl => "Ripple control".to_owned(),
        InputField::SensorMode => "Performance mode of the sensor".to_owned(),
        InputField::WheelRelease => "Wheel freed by a turn of".to_owned(),
        InputField::WheelStage => "Wheel stage".to_owned(),
        InputField::WheelForce => "Wheel force".to_owned(),
        // What it costs is said wherever it is shown.
        InputField::PerformanceMode => "Performance mode (uses more battery)".to_owned(),
        InputField::KeyLight | InputField::KeysLit => "Light of the keys".to_owned(),
        InputField::ScrollReversed => "Scroll direction reversed".to_owned(),
        InputField::ThumbWheelReversed => "Thumb wheel reversed".to_owned(),
        InputField::PointerSpeed => "Pointer speed".to_owned(),
        InputField::FnKeysFirst => "F1 to F12 without Fn".to_owned(),
        InputField::KeyOff(key) => format!("Switch off {}", lock_name(key)),
        InputField::KeySystem => "The keys are for".to_owned(),
        InputField::LitFor(state) => match state {
            LitWhile::HandsAway => "Light stays on, hands away",
            LitWhile::HandsNear => "Light stays on, hands near",
            LitWhile::Charging => "Light stays on, on the cable",
        }
        .to_owned(),
        InputField::Haptics => "Vibration".to_owned(),
        InputField::RapidAllTheWay => "Rapid trigger all the way".to_owned(),
        InputField::Rotation => "Rotation of the sensor".to_owned(),
        InputField::DynamicSensitivity => "Dynamic sensitivity".to_owned(),
        InputField::SensitivityCurve => "Curve of dynamic sensitivity".to_owned(),
        InputField::ReceiverLamp => "Lamp of the receiver".to_owned(),
        InputField::ReceiverLamps => "Lamps of the receiver".to_owned(),
        InputField::ScreenBrightness => "Brightness of the screen".to_owned(),
        InputField::More(more) => more.title().to_owned(),
        InputField::CrownSmooth => "Crown turns smoothly".to_owned(),
        InputField::Profile => "Profile".to_owned(),
        InputField::Light(zone) => format!("Light, {}", zone_word(zone)),
        InputField::Brightness(zone) => format!("Brightness, {}", zone_word(zone)),
    }
}

fn dpi(d: Dpi) -> String {
    if d.x == d.y {
        d.x.to_string()
    } else {
        format!("{}x{}", d.x, d.y)
    }
}

/// A number of a setting, as people say it.
fn number(field: InputField, v: u16) -> String {
    match field {
        InputField::PollingRate => format!("{v} Hz"),
        InputField::SleepAfter | InputField::Sleep(_) | InputField::LitFor(_) => {
            match (v, v.checked_rem(60)) {
                (0, _) => "never".to_owned(),
                (60, _) => "1 minute".to_owned(),
                (7200.., _) if v.is_multiple_of(3600) => {
                    format!("{} hours", v.div_euclid(3600))
                }
                (_, Some(0)) => format!("{} minutes", v.checked_div(60).unwrap_or(v)),
                (_, Some(_) | None) => format!("{v} seconds"),
            }
        }
        InputField::Debounce => format!("{v} ms"),
        InputField::More(more) => more.value_word(v),
        InputField::Profile => v.saturating_add(1).to_string(),
        InputField::LiftOff => LiftOff::of_number(v).map_or_else(|| v.to_string(), lift_word),
        InputField::Rotation => rotation_of(v).map_or_else(|| v.to_string(), rotation_words),
        InputField::SensorMode => {
            SensorMode::of_number(v).map_or_else(|| v.to_string(), |m| sensor_word(m).to_owned())
        }
        InputField::DpiShift | InputField::DpiStart | InputField::DpiActive => {
            format!("stage {}", v.saturating_add(1))
        }
        InputField::Brightness(_)
        | InputField::ScreenBrightness
        | InputField::PointerSpeed
        | InputField::WheelForce
        | InputField::Haptics => format!("{v}%"),
        InputField::KeySystem => systems_words(KeySystems(v)),
        InputField::Wheel => {
            let mode = WheelMode::ALL.into_iter().find(|m| m.number() == v);
            mode.map_or_else(|| v.to_string(), |m| wheel_word(m).to_owned())
        }
        InputField::ReceiverLamp | InputField::ReceiverLamps => {
            let lamp = LampShows::ALL.into_iter().find(|l| l.number() == v);
            lamp.map_or_else(|| v.to_string(), |l| lamp_word(l).to_owned())
        }
        InputField::KeyLight => match KeyLight::of_number(v) {
            Some(KeyLight::Level(level)) => level.to_string(),
            Some(light) => key_light_words(light),
            None => v.to_string(),
        },
        InputField::WheelRelease if v == u16::from(NEVER_FREED) => "never".to_owned(),
        InputField::WheelRelease
        | InputField::WheelStage
        | InputField::Dpi
        | InputField::DpiStages
        | InputField::StageColours
        | InputField::StraightLines
        | InputField::MotionSync
        | InputField::RippleControl
        | InputField::ArrowSwap
        | InputField::OnboardProfiles
        | InputField::Layers
        | InputField::LayoutOptions
        | InputField::DynamicSensitivity
        | InputField::SensitivityCurve
        | InputField::CrownSmooth
        | InputField::WheelAcceleration
        | InputField::SmartReel
        | InputField::ScrollReversed
        | InputField::KeysLit
        | InputField::KeyOff(_)
        | InputField::PerformanceMode
        | InputField::ThumbWheelReversed
        | InputField::RapidAllTheWay
        | InputField::FnKeysFirst
        | InputField::Light(_) => v.to_string(),
    }
}

/// The resolutions of the stages, without which one is in use.
fn resolutions(stages: &DpiStages) -> String {
    let all: Vec<String> = stages.stages.iter().copied().map(dpi).collect();
    all.join(", ")
}

fn value(setting: &InputSetting) -> String {
    let field = setting.field();
    let on_off = |on: bool| if on { "on" } else { "off" }.to_owned();
    match setting {
        InputSetting::Dpi(d) => dpi(*d),
        InputSetting::DpiStages(s) => {
            let active = u16::from(s.active).saturating_add(1);
            format!("{}, stage {active} in use", resolutions(s))
        }
        InputSetting::PollingRate(v)
        | InputSetting::PointerSpeed(v)
        | InputSetting::LitFor(_, v)
        | InputSetting::SleepAfter(v)
        | InputSetting::Sleep(_, v) => number(field, *v),
        InputSetting::Debounce(v)
        | InputSetting::Haptics(v)
        | InputSetting::ScreenBrightness(v)
        | InputSetting::WheelForce(v)
        | InputSetting::WheelRelease(v)
        | InputSetting::WheelStage(v)
        | InputSetting::DpiShift(v)
        | InputSetting::DpiStart(v)
        | InputSetting::DpiActive(v)
        | InputSetting::Profile(v)
        | InputSetting::Brightness(_, v) => number(field, u16::from(*v)),
        InputSetting::KeySystem(systems) => systems_words(*systems),
        InputSetting::Rotation(degrees) => rotation_words(*degrees),
        InputSetting::SensitivityCurve(curve) => curve_word(*curve).to_owned(),
        InputSetting::ReceiverLamp(shows) => lamp_word(*shows).to_owned(),
        InputSetting::ReceiverLamps(all) => all.map(lamp_word).join(", "),
        InputSetting::LiftOff(height) => lift_word(*height),
        InputSetting::SensorMode(mode) => sensor_word(*mode).to_owned(),
        InputSetting::StageColours(all) => {
            let all: Vec<String> = all.iter().map(|c| colour_word(*c)).collect();
            all.join(" ")
        }
        InputSetting::Layers(v) => v.to_string(),
        // The firmware's own number: what a bit means differs per model.
        InputSetting::LayoutOptions(v) => format!("number {v}"),
        InputSetting::More(more, v) => more.value_word(*v),
        InputSetting::Wheel(mode) => wheel_word(*mode).to_owned(),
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
        | InputSetting::OnboardProfiles(on) => on_off(*on),
        InputSetting::Light(_, l) => light(*l),
        InputSetting::KeyLight(l) => key_light_words(*l),
    }
}

fn light(l: Light) -> String {
    let mut text = match l.effect {
        LightEffect::Unknown(number) => format!("unknown effect {number}"),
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
        | LightEffect::Other => effect_word(l.effect).to_owned(),
    };
    if let Some(c) = l.colour {
        let _ = write!(text, ", {:02x}{:02x}{:02x}", c.r, c.g, c.b);
    }
    if let Some(c) = l.second {
        let _ = write!(text, " and {:02x}{:02x}{:02x}", c.r, c.g, c.b);
    }
    if let Some(speed) = l.speed {
        let _ = write!(text, ", speed {speed}");
    }
    text
}

/// The values an offer takes, or why it takes none.
pub(crate) fn allowed(offer: &Offer) -> String {
    if let Some(why) = &offer.read_only {
        return format!("read only: {why}");
    }
    let takes = takes(offer);
    if offer.kept {
        takes
    } else {
        format!("{takes}; {FORGETS}")
    }
}

/// What is said of a change that the device does not keep.
const FORGETS: &str = "a change can be lost when it is switched off or unplugged";

/// How fast a turn can be that frees the wheel.
fn release_words(all: &[u16]) -> String {
    let speeds = || all.iter().filter(|v| **v != u16::from(NEVER_FREED));
    let ends = speeds().min().zip(speeds().max());
    let ends = ends.map_or_else(String::new, |(low, high)| format!("{low} to {high}, or "));
    format!("{ends}never, in quarter turns a second")
}

/// How many DPI stages there can be, in front of what each can be.
fn several(field: InputField, fewest: u8, stages: u8) -> String {
    match field {
        InputField::DpiStages if fewest == stages => format!("{stages} stages, each "),
        InputField::DpiStages => format!("1 to {stages} stages, each "),
        InputField::Dpi
        | InputField::StageColours
        | InputField::DpiShift
        | InputField::DpiStart
        | InputField::DpiActive
        | InputField::LiftOff
        | InputField::PollingRate
        | InputField::LitFor(_)
        | InputField::SleepAfter
        | InputField::Sleep(_)
        | InputField::StraightLines
        | InputField::MotionSync
        | InputField::RippleControl
        | InputField::SensorMode
        | InputField::ArrowSwap
        | InputField::OnboardProfiles
        | InputField::Layers
        | InputField::KeySystem
        | InputField::LayoutOptions
        | InputField::Debounce
        | InputField::Wheel
        | InputField::WheelAcceleration
        | InputField::SmartReel
        | InputField::Haptics
        | InputField::WheelForce
        | InputField::WheelRelease
        | InputField::WheelStage
        | InputField::KeyLight
        | InputField::Rotation
        | InputField::DynamicSensitivity
        | InputField::SensitivityCurve
        | InputField::ReceiverLamp
        | InputField::ReceiverLamps
        | InputField::ScreenBrightness
        | InputField::More(_)
        | InputField::CrownSmooth
        | InputField::PointerSpeed
        | InputField::ScrollReversed
        | InputField::KeysLit
        | InputField::KeyOff(_)
        | InputField::PerformanceMode
        | InputField::ThumbWheelReversed
        | InputField::RapidAllTheWay
        | InputField::FnKeysFirst
        | InputField::Profile
        | InputField::Light(_)
        | InputField::Brightness(_) => String::new(),
    }
}

/// The values a setting takes.
fn takes(offer: &Offer) -> String {
    let shown = |v: u16| number(offer.field, v);
    match &offer.limits {
        Limits::Fixed if offer.field == InputField::Wheel => "steps or free".to_owned(),
        Limits::Fixed if offer.field == InputField::LiftOff => "low, medium or high".to_owned(),
        Limits::Fixed if offer.field == InputField::StageColours => {
            "one for each stage, such as ff8000".to_owned()
        }
        Limits::Fixed if offer.field == InputField::SensitivityCurve => {
            "classic, natural or jump".to_owned()
        }
        Limits::Fixed if offer.field == InputField::Rotation => {
            format!("-{MOST_ROTATION} to {MOST_ROTATION} degrees")
        }
        Limits::Fixed => "on or off".to_owned(),
        // 2 to 49, and never: too many to name each.
        Limits::Choices(all) if offer.field == InputField::WheelRelease => release_words(all),
        // Each can be several systems, with a comma between them.
        Limits::Choices(all) if offer.field == InputField::KeySystem => {
            all.iter().map(|v| shown(*v)).collect::<Vec<_>>().join("; ")
        }
        Limits::Choices(all) => all.iter().map(|v| shown(*v)).collect::<Vec<_>>().join(", "),
        Limits::Range { min, max, step } => {
            let steps = steps(offer.field, *step);
            format!("{} to {}{steps}", shown(*min), shown(*max))
        }
        Limits::Dpi {
            min,
            max,
            step,
            stages,
            fewest,
        } => {
            let steps = steps(offer.field, *step);
            let several = several(offer.field, *fewest, *stages);
            format!("{several}{min} to {max}{steps}")
        }
        Limits::Light {
            effects,
            speeds,
            timed,
            colours,
        } => light_takes(effects, (*speeds, timed), *colours),
    }
}

/// What a light can do.
fn light_takes(
    effects: &[LightEffect],
    (speeds, timed): (u8, &[LightEffect]),
    colours: bool,
) -> String {
    let effects: Vec<&str> = effects.iter().map(|e| effect_word(*e)).collect();
    let effects = effects.join(", ");
    let speeds = match speeds {
        0 => String::new(),
        speeds if timed.is_empty() => format!("; speed 0 to {speeds}"),
        speeds => {
            let timed: Vec<&str> = timed.iter().map(|e| effect_word(*e)).collect();
            format!("; speed 0 to {speeds} for {}", timed.join(", "))
        }
    };
    let colours = if colours { "" } else { "; no choice of colour" };
    format!("{effects}{speeds}{colours}")
}

fn steps(field: InputField, step: u16) -> String {
    match step {
        1 => String::new(),
        // A distance between numbers, not a profile's number.
        step if field == InputField::Profile => format!(", in steps of {step}"),
        step => format!(", in steps of {}", number(field, step)),
    }
}

/// What a key does, in the word that asks for it, or in brackets when nobody can.
fn does(offer: &KeyOffer, map: &KeyMap) -> String {
    map.action(offer.position).map_or_else(
        || "—".to_owned(),
        |action| {
            let word = key_action_word(action);
            match action {
                KeyAction::Other(_) => format!("({word})"),
                KeyAction::Key(_)
                | KeyAction::Mouse(_)
                | KeyAction::Media(_)
                | KeyAction::Function(_)
                | KeyAction::Off => word,
            }
        },
    )
}

fn mm(PressDepth(depth): PressDepth) -> String {
    let whole = depth.checked_div(100).unwrap_or(0);
    let rest = depth.checked_rem(100).unwrap_or(0);
    format!("{whole}.{rest:02}")
}

/// The depths a device takes.
pub(crate) fn depth_limits(limits: DepthLimits) -> String {
    format!("{} to {} mm", mm(limits.min), mm(limits.max))
}

/// The dead zones a key takes, or every one of several.
pub(crate) fn zone_limit(most: PressDepth) -> String {
    format!(
        "Here the dead zone at the bottom can be 0 to {} mm: with the number for letting go, it is never more than the whole way of a key.",
        mm(most)
    )
}

/// Each field can inherit independently, even when an override happens to equal the default.
fn follows(keys: &InputKeys, key: KeyPosition) -> String {
    let Some(inherited) = keys.inherited(key) else {
        return String::new();
    };
    let fields = ["depth", "rapid trigger", "down", "up"];
    let fields: Vec<_> = fields
        .into_iter()
        .zip(inherited)
        .filter_map(|(field, follows)| follows.then_some(field))
        .collect();
    match fields.len() {
        0 => ", all settings set for this key".to_owned(),
        4 => ", all settings follow the profile".to_owned(),
        _ => format!(", follows the profile for {}", fields.join(", ")),
    }
}

/// What a key does now, and how far it is pressed.
fn now(keys: &InputKeys, offer: &KeyOffer, map: &KeyMap) -> String {
    let depth = keys.depths.iter().find(|d| d.position == offer.position);
    let at = depth.map_or_else(String::new, |d| {
        let moves = d.moves.map(|m| {
            let (press, release) = (distance_words(m.press), distance_words(m.release));
            (m.are_known(), format!("{press} down and {release} up"))
        });
        let rapid = match (d.rapid, moves) {
            (true, Some((_, moves))) => format!(", rapid trigger, {moves}"),
            (true, None) => ", rapid trigger".to_owned(),
            (false, Some((_, moves))) if keys.inherited(d.position).is_some() => {
                format!(", rapid trigger off, {moves}")
            }
            // Of a key without it only what stands in its way is said.
            (false, Some((false, moves))) => format!(", for rapid trigger {moves}"),
            (false, Some((true, _)) | None) => String::new(),
        };
        let zone = d
            .ends
            .map_or_else(String::new, |ends| match ends.bottom.count {
                0 => ", no dead zone at the bottom".to_owned(),
                _ => format!(", dead zone {} at the bottom", distance_words(ends.bottom)),
            });
        let top = d.ends.and_then(|e| e.top).filter(|top| top.count > 0);
        let top = top.map_or_else(String::new, |top| {
            format!(", dead zone {} at the top", distance_words(top))
        });
        format!(
            ", at {} mm{rapid}{top}{zone}{}",
            mm(d.press),
            follows(keys, d.position)
        )
    });
    let job = keys.job(offer.position);
    let job = job.and_then(|job| job_word(keys, job));
    let job = job.map_or_else(String::new, |j| format!(", second job: {j}"));
    does(offer, map) + &at + &job + &deeper(keys, offer)
}

/// The second press of a key and its guard, where they are not as the keyboard comes.
fn deeper(keys: &InputKeys, offer: &KeyOffer) -> String {
    let key = keys.deeper.as_ref().and_then(|d| d.of(offer.position));
    let Some(key) = key else {
        return String::new();
    };
    let second = match key.second {
        SecondPress::Bottom => String::new(),
        SecondPress::At(depth) => format!(", second press at {} mm", mm(depth)),
        SecondPress::Other => ", second press at another depth".to_owned(),
    };
    let guard = match (key.guarded, key.by) {
        (false, _) => String::new(),
        (true, Some(by)) => format!(", guarded, {} mm deeper", mm(by)),
        (true, None) => ", guarded".to_owned(),
    };
    second + &guard
}

fn name_of(keys: &InputKeys, position: KeyPosition) -> String {
    let mut offers = keys.offers.iter();
    let name = offers.find(|o| o.position == position).map(|o| &o.name);
    name.map_or_else(|| format!("#{}", position.0), Clone::clone)
}

/// The second job of a key; `None` when it has none.
fn job_word(keys: &InputKeys, job: KeyJob) -> Option<String> {
    Some(match job {
        KeyJob::None => return None,
        KeyJob::LastWins { with } => format!("last key wins, with {}", name_of(keys, with)),
        KeyJob::OneOf { with, counts } => {
            let name = name_of(keys, with);
            match counts {
                Counts::This => format!("this key wins, with {name}"),
                Counts::Other => format!("the other key wins, with {name}"),
                Counts::Deeper => format!("the deeper key wins, with {name}"),
                Counts::Neither => format!("neither key while both are held, with {name}"),
            }
        }
        KeyJob::TapHold { tap, within } => {
            let tap = key_action_word(KeyAction::Key(tap));
            if within == 0 {
                format!("{tap} when it is only tapped")
            } else {
                format!("{tap} when it is let go within {within} ms")
            }
        }
        KeyJob::Stays { repeats: false } => "stays on until the next press".to_owned(),
        KeyJob::Stays { repeats: true } => {
            "pressed again and again until the next press".to_owned()
        }
        KeyJob::ByDepth(job) => {
            let points = job.points.map_or_else(String::new, |p| {
                format!(" at {} and {} mm", mm(p.first), mm(p.second))
            });
            format!("by depth{points}: {}", by_depth_words(&job).join("; "))
        }
        KeyJob::Other => "one that is only shown".to_owned(),
    })
}

/// What a key can do with the layers and while it is held, and what a change of a key that leads to one can cost.
fn layer_lines(more: MoreKeys) -> Vec<String> {
    let Some(layers) = more.layers else {
        return Vec::new();
    };
    let mut lines = vec![render::value_line("Tap and hold", "such as a/hold-ctrl")];
    if layers.count > 1 {
        lines.insert(
            0,
            render::value_line(
                "Layers",
                &format!(
                    "{}; a key can be hold-layer-2, toggle-layer-2, a/hold-layer-2 and so on, and above the first \
                     layer-below. If no other key leads to a layer, you can't get there after a change of the one \
                     that does; original brings it again",
                    layers.count
                ),
            ),
        );
    }
    lines
}

/// The second jobs that a key can get.
fn job_lines(jobs: KeyJobs) -> Vec<String> {
    if !jobs.any() {
        return Vec::new();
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
        not_tried: _,
    } = jobs;
    let all = [
        (last_wins, "last-wins"),
        (tap_hold, "tap-hold"),
        (stays, "stays"),
        (repeats, "stays --repeat"),
        (one_of.is_some(), "one-of"),
        (by_depth.is_some(), "by-depth"),
    ];
    let words: Vec<&str> = all.iter().filter(|j| j.0).map(|j| j.1).collect();
    let mut lines = vec![render::value_line("Second jobs", &words.join(", "))];
    if by_depth.is_some_and(|can| can.points.is_none()) {
        lines.push(render::value_line(
            "By depth",
            "leave out --at. The first point is the depth of the key and the second is all the way down.",
        ));
    }
    lines.extend(by_letter.map(letters_line));
    lines
}

/// How pairs count on a keyboard that keeps them by letter, and what is not known of them.
fn letters_line(room: PairRoom) -> String {
    let text = format!(
        "every key that types one of the two belongs to the pair, on every layer; {} of {} are free. The keyboard confirms a pair, and does \
         not say whether it keeps it when it is unplugged",
        room.free, room.all
    );
    render::value_line("Pairs by letter", &text)
}

/// What a key can do besides: hold others with another one, and lead to a layer.
fn more_lines(more: MoreKeys) -> Vec<String> {
    let text = format!(
        "with up to {} of ctrl, shift, alt and win held, such as ctrl+shift+esc",
        more.held
    );
    let held = (more.held > 0).then(|| render::value_line("A key", &text));
    held.into_iter().chain(layer_lines(more)).collect()
}

/// How many keys react otherwise than the keyboard has stored, and how to store it.
fn not_kept_line(keys: &InputKeys) -> Option<String> {
    let not_kept = keys.to_keep.as_ref().filter(|k| !k.is_empty())?;
    let keys = match not_kept.len() {
        1 => "1 key reacts".to_owned(),
        n => format!("{n} keys react"),
    };
    let text = format!(
        "{keys} otherwise than the keyboard has stored. `dcx input keys <device> keep` stores it."
    );
    Some(render::value_line("", &text))
}

/// The default may be in thousandths while individual keys still have exact settings.
fn profile_lines(keys: &InputKeys) -> Vec<String> {
    if !keys.uses_profile_defaults() {
        return Vec::new();
    }
    let title = "Profile default actuation";
    let mut lines = if let Some((depth, limits)) = keys.profile_depth {
        vec![
            render::value_line(
                title,
                &format!("{} mm ({})", mm(depth), depth_limits(limits)),
            ),
            render::value_line(
                "",
                "Read from the profile. Use depth with all to change or restore the default, then reselect the profile.",
            ),
        ]
    } else {
        vec![render::value_line(
            title,
            "Unavailable. Name individual keys instead of all.",
        )]
    };
    if keys.limits.is_some() {
        lines.push(render::value_line("", "Name keys for individual settings in 0.01 mm steps. Use original to restore their settings and inheritance."));
    }
    lines
}

/// The lines about the keys: how current they are, then one for each.
pub(crate) fn key_lines(keys: &InputKeys) -> Vec<String> {
    let copy = if keys.has_backup {
        "there is a copy to put back"
    } else if !keys.older.is_empty() {
        "there is an older copy; choose first"
    } else {
        "never changed from here"
    };
    let mut lines = vec![render::value_line(
        "Keys",
        &render::reading(&keys.map, |_| copy.to_owned()),
    )];
    if let Some(why) = keys.other_keys {
        lines.push(render::value_line("", &format!("Not changed: {why}.")));
    }
    lines.extend(not_kept_line(keys));
    for older in &keys.older {
        let made = older.made.map_or_else(
            || "of a day not known".to_owned(),
            |t| format!("of {}", render::day_time(t)),
        );
        let names: Vec<&str> = keys
            .offers
            .iter()
            .filter(|o| older.differing.contains(&o.position))
            .map(|o| o.name.as_str())
            .collect();
        let text = format!(
            "{}, {made}; different now: {}",
            older.id.short(),
            names.join(", ")
        );
        lines.push(render::value_line("Older copy", &text));
    }
    if let Some(why) = keys.fixed {
        lines.push(render::value_line(
            "What they do",
            &format!("read only: {why}"),
        ));
    }
    if keys.memory == KeyMemory::Working && keys.offers.iter().any(|o| o.read_only.is_none()) {
        lines.push(render::value_line("", FORGETS));
    }
    if !keys.functions.is_empty() {
        let words: Vec<String> = keys.functions.iter().map(|f| function_word(*f)).collect();
        lines.push(render::value_line("Of the mouse itself", &words.join(", ")));
    }
    lines.extend(more_lines(keys.more));
    lines.extend(profile_lines(keys));
    if let Some(limits) = keys.limits {
        lines.push(render::value_line("Depth", &depth_limits(limits)));
    }
    lines.extend(job_lines(keys.jobs));
    if let Some(deeper) = &keys.deeper {
        let text = format!(
            "below the first one, or at the bottom; a guard against slips lasts {} ms",
            deeper.lasts
        );
        lines.push(render::value_line("Second press", &text));
    }
    let Some(map) = keys.map.value() else {
        return lines;
    };
    for offer in &keys.offers {
        let mut text = now(keys, offer, map);
        if let Some(why) = &offer.read_only {
            let _ = write!(text, "  (read only: {why})");
        }
        lines.push(render::value_line(&offer.name, &text));
    }
    lines
}

/// After a change of the keys the device did not confirm.
pub(crate) fn keys_not_confirmed(s: &InputSnapshot) -> String {
    let mut start = "Not confirmed by the device.";
    let keys = s.keys.as_ref();
    let differing = keys.and_then(|k| match &k.change {
        Some(KeyWrite::NotConfirmed { differing, .. }) if !differing.is_empty() => {
            Some((k, differing))
        }
        Some(KeyWrite::OtherChanged { changed, .. }) => {
            start = "Another key was changed than the one that was asked for, and nothing more was sent.";
            Some((k, changed))
        }
        Some(
            KeyWrite::NotConfirmed { .. }
            | KeyWrite::Pending { .. }
            | KeyWrite::NotStored { .. },
        )
        | None => None,
    });
    let Some((keys, differing)) = differing else {
        let why = s.read_by_another().map_or_default(crate::input::sentence);
        let text =
            format!("{start} What its keys do now is not known; see `dcx input keys`. {why}");
        return text.trim_end().to_owned();
    };
    let told: Vec<String> = keys
        .offers
        .iter()
        .filter(|o| differing.contains(&o.position))
        .map(|o| {
            let now = keys
                .map
                .value()
                .map_or_else(|| "—".to_owned(), |m| now(keys, o, m));
            format!("{} does {now}", o.name)
        })
        .collect();
    format!("{start} {}.", told.join("; "))
}

#[cfg(test)]
mod tests {
    use dc_api::input_devices::{InputSettings, KeyLayers};
    use dc_core::{Freshness, Reading, Timestamp, WriteState};

    use super::*;

    #[test]
    fn a_keyboard_with_layers_says_how_and_what_it_can_cost() {
        assert_eq!(more_lines(MoreKeys::default()), [""; 0]);
        let more = |count| MoreKeys {
            layers: Some(KeyLayers { count, places: 90 }),
            ..MoreKeys::default()
        };
        let lines = more_lines(more(4));
        assert_eq!(lines.len(), 2);
        assert!(
            lines[0].contains("4; a key can be hold-layer-2"),
            "{lines:?}"
        );
        assert!(lines[0].contains("original brings it again"), "{lines:?}");
        // With one there is none to lead to.
        let lines = more_lines(more(1));
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains("a/hold-ctrl"), "{lines:?}");
    }

    #[test]
    fn a_mouse_that_does_not_tell_its_stage_is_listed_without_one() {
        let clock = dc_core::Clock::fixed(Timestamp::from_millis(0));
        let service = dc_api::input_devices::InputDevices::replay(
            "device 1532 00ab\n",
            [0; 32],
            clock,
            std::sync::Arc::new(|| {}),
        )
        .unwrap();
        service.listed().wait().unwrap();
        let mut mouse = service.snapshots().remove(0);
        let stages = DpiStages {
            stages: [400, 800]
                .map(|d| dc_api::input_devices::Dpi { x: d, y: d })
                .to_vec(),
            active: 1,
        };
        let offer = Offer {
            field: InputField::DpiStages,
            limits: dc_api::input_devices::Limits::Fixed,
            read_only: None,
            kept: true,
        };
        let value = Reading::Value {
            value: WriteState::Confirmed(InputSetting::DpiStages(stages)),
            freshness: Freshness::Snapshot {
                read_at: Timestamp::from_millis(0),
            },
        };
        let settings = InputSettings {
            offers: vec![offer.clone()],
            values: [(InputField::DpiStages, value)].into(),
            profile_lights: std::collections::BTreeMap::new(),
            not_tried: Vec::new(),
            new_effects: Vec::new(),
            unstored: Vec::new(),
            unstored_tried: Vec::new(),
            light_traits: dc_api::input_devices::LightTraits::default(),
            left_out: None,
            stage_unknown: false,
            by_hand_only: false,
            kept_copy: None,
        };
        mouse.settings = Some(settings);
        let line = |s: &InputSnapshot| setting_line(s, &offer);
        assert!(line(&mouse).contains("800"), "{}", line(&mouse));
        assert!(line(&mouse).contains("in use"), "{}", line(&mouse));
        mouse.settings.as_mut().unwrap().stage_unknown = true;
        assert!(line(&mouse).contains("400, 800"), "{}", line(&mouse));
        assert!(!line(&mouse).contains("in use"), "{}", line(&mouse));
    }
}
