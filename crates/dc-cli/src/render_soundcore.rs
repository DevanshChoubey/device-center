//! What `dcx` prints for Soundcore readings: every value with its freshness, or a dash and the
//! reason it has none (rules A1, A2). Labels are stable so `watch` can print only what changed.
//! Battery and firmware are the generic lines; a battery level the earbuds report as 0 is "not
//! reported" there, never 0%.

use dc_api::soundcore::{
    AmbientMode, CycleSet, EqPreset, EqState, Flag, Gesture, GestureAction, HearIdKind, Immersive,
    NcMode, Press, RefreshRate, Side, SoundcoreAutoPowerOff, SoundcoreHost, SoundcoreReadings,
    SoundcoreSetting, TransparencyMode, TransportMode, VolumeLimit,
};
use dc_core::{Freshness, Reading, WriteState};

use crate::render::{printable, reading, switch, unrecognised, write_state};

/// The Soundcore lines of a status block, as (label, text). A reading the model lacks (LDAC,
/// dual connection) has no line.
pub(crate) fn lines(r: &SoundcoreReadings) -> Vec<(String, String)> {
    let mut lines = Vec::new();
    let mut add = |label: &str, text: String| lines.push((label.to_owned(), text));
    let write = |r: &Reading<WriteState<bool>>| reading(r, |w| write_state(w, |v| switch(*v)));
    add(
        "Noise control",
        reading(&r.ambient, |w| write_state(w, |v| ambient(*v))),
    );
    add(
        "Noise cancelling type",
        reading(&r.nc_mode, |w| write_state(w, |v| nc_mode(*v))),
    );
    add(
        "Noise cancelling level",
        reading(&r.manual_level, |w| {
            write_state(w, |v| level(*v, r.manual_level_max))
        }),
    );
    add(
        "Adaptive level",
        reading(&r.adaptive_level, |w| write_state(w, u8::to_string)),
    );
    add(
        "Transparency",
        reading(&r.transparency, |w| write_state(w, |v| transparency(*v))),
    );
    add(
        "Transport",
        reading(&r.transport, |w| write_state(w, |v| transport(*v))),
    );
    add("Wind noise reduction", write(&r.wind_noise));
    add("Environment detection", write(&r.environment_detection));
    add(
        "Equalizer",
        reading(&r.equalizer, |w| write_state(w, |v| eq(*v))),
    );
    for g in &r.gestures {
        add(
            &gesture_label(g.button.press, g.button.side),
            reading(&g.reading, |w| write_state(w, |v| gesture(*v))),
        );
    }
    add(
        "Noise control cycle",
        reading(&r.cycle, |w| write_state(w, |v| cycle(*v))),
    );
    for f in &r.flags {
        add(flag_label(f.flag), write(&f.reading));
    }
    add(
        "Immersive experience",
        reading(&r.immersive, |w| write_state(w, |v| immersive(*v))),
    );
    add(
        "Auto power off",
        reading(&r.auto_power_off, |w| write_state(w, |v| power_off(*v))),
    );
    add(
        "Volume limit",
        reading(&r.volume_limit, |v| volume_limit(*v)),
    );
    if !matches!(r.ldac, Reading::Unsupported { .. }) {
        add("LDAC", reading(&r.ldac, |v| switch(*v)));
    }
    if !matches!(r.multipoint, Reading::Unsupported { .. }) {
        add("Dual connection", reading(&r.multipoint, |v| switch(*v)));
    }
    if !matches!(r.hosts, Reading::Unsupported { .. }) {
        add("Paired devices", reading(&r.hosts, |h| hosts(h)));
    }
    lines
}

/// The last value the device confirmed for the setting asked for, as `dcx set` words it, with its
/// freshness, or why the reading has none.
pub(crate) fn confirmed_value(
    r: &SoundcoreReadings,
    setting: SoundcoreSetting,
) -> Result<(String, Freshness), String> {
    use crate::confirmed;
    let flag = |flag: Flag| {
        r.flags.iter().find(|f| f.flag == flag).map_or_else(
            || Err("this model has no such setting".to_owned()),
            |f| confirmed(&f.reading, |v| switch(*v)),
        )
    };
    match setting {
        SoundcoreSetting::Ambient(_) => confirmed(&r.ambient, |v| ambient(*v)),
        SoundcoreSetting::NcMode(_) => confirmed(&r.nc_mode, |v| nc_mode(*v)),
        SoundcoreSetting::ManualLevel(_) => {
            confirmed(&r.manual_level, |v| level(*v, r.manual_level_max))
        }
        SoundcoreSetting::Transparency(_) => confirmed(&r.transparency, |v| transparency(*v)),
        SoundcoreSetting::Transport(_) => confirmed(&r.transport, |v| transport(*v)),
        SoundcoreSetting::WindNoise(_) => confirmed(&r.wind_noise, |v| switch(*v)),
        SoundcoreSetting::EnvironmentDetection(_) => {
            confirmed(&r.environment_detection, |v| switch(*v))
        }
        SoundcoreSetting::EqPreset(_) | SoundcoreSetting::EqCustom(_) => {
            confirmed(&r.equalizer, |v| eq(*v))
        }
        SoundcoreSetting::Gesture { button, .. } => {
            r.gestures.iter().find(|g| g.button == button).map_or_else(
                || Err("this model has no such gesture".to_owned()),
                |g| confirmed(&g.reading, |v| gesture(*v)),
            )
        }
        SoundcoreSetting::NoiseCycle(_) => confirmed(&r.cycle, |v| cycle(*v)),
        SoundcoreSetting::Flag(which, _) => flag(which),
        SoundcoreSetting::AutoPowerOff(_) => confirmed(&r.auto_power_off, |v| power_off(*v)),
        SoundcoreSetting::Immersive(_) => confirmed(&r.immersive, |v| immersive(*v)),
    }
}

fn ambient(m: AmbientMode) -> String {
    match m {
        AmbientMode::NoiseCancelling => "Noise Cancelling".to_owned(),
        AmbientMode::Transparency => "Transparency".to_owned(),
        AmbientMode::Normal => "Normal".to_owned(),
        AmbientMode::Unknown(raw) => unrecognised(raw),
    }
}

/// A noise cancelling level, with the highest one the model has.
fn level(level: u8, max: Option<u8>) -> String {
    max.map_or_else(|| level.to_string(), |max| format!("{level} of {max}"))
}

fn nc_mode(m: NcMode) -> String {
    match m {
        NcMode::Manual => "Manual".to_owned(),
        NcMode::Adaptive => "Adaptive".to_owned(),
        NcMode::Transportation => "Transportation".to_owned(),
        NcMode::MultiScene => "Multi scene".to_owned(),
        NcMode::Outdoor => "Outdoor".to_owned(),
        NcMode::Indoor => "Indoor".to_owned(),
        NcMode::Unknown(raw) => unrecognised(raw),
    }
}

fn transparency(m: TransparencyMode) -> String {
    match m {
        TransparencyMode::Fully => "Fully transparent".to_owned(),
        TransparencyMode::Vocal => "Vocal".to_owned(),
        TransparencyMode::Unknown(raw) => unrecognised(raw),
    }
}

fn transport(m: TransportMode) -> String {
    match m {
        TransportMode::Plane => "Plane".to_owned(),
        TransportMode::Train => "Train".to_owned(),
        TransportMode::Bus => "Bus".to_owned(),
        TransportMode::Car => "Car".to_owned(),
        TransportMode::Transport => "Public transport".to_owned(),
        TransportMode::Outdoor => "Outdoor".to_owned(),
        TransportMode::Indoor => "Indoor".to_owned(),
        TransportMode::Unknown(raw) => unrecognised(raw),
    }
}

fn preset(p: EqPreset) -> String {
    match p {
        EqPreset::SoundcoreSignature => "Soundcore Signature".to_owned(),
        EqPreset::Acoustic => "Acoustic".to_owned(),
        EqPreset::BassBooster => "Bass Booster".to_owned(),
        EqPreset::BassReducer => "Bass Reducer".to_owned(),
        EqPreset::Classical => "Classical".to_owned(),
        EqPreset::Podcast => "Podcast".to_owned(),
        EqPreset::Dance => "Dance".to_owned(),
        EqPreset::Deep => "Deep".to_owned(),
        EqPreset::Electronic => "Electronic".to_owned(),
        EqPreset::Flat => "Flat".to_owned(),
        EqPreset::HipHop => "Hip-Hop".to_owned(),
        EqPreset::Jazz => "Jazz".to_owned(),
        EqPreset::Latin => "Latin".to_owned(),
        EqPreset::Lounge => "Lounge".to_owned(),
        EqPreset::Piano => "Piano".to_owned(),
        EqPreset::Pop => "Pop".to_owned(),
        EqPreset::RnB => "R&B".to_owned(),
        EqPreset::Rock => "Rock".to_owned(),
        EqPreset::SmallSpeakers => "Small Speakers".to_owned(),
        EqPreset::SpokenWord => "Spoken Word".to_owned(),
        EqPreset::TrebleBooster => "Treble Booster".to_owned(),
        EqPreset::TrebleReducer => "Treble Reducer".to_owned(),
        EqPreset::Unknown(id) => format!("unrecognised preset {id}"),
    }
}

/// A custom curve in dB: the protocol keeps tenths.
fn tenths(t: i16) -> String {
    let sign = if t < 0 { "-" } else { "" };
    let whole = t.unsigned_abs() / 10;
    match t.unsigned_abs() % 10 {
        0 => format!("{sign}{whole}"),
        frac => format!("{sign}{whole}.{frac}"),
    }
}

fn eq(e: EqState) -> String {
    match e {
        EqState::Preset(p) => preset(p),
        EqState::Custom(bands) => format!(
            "Custom ({} dB)",
            bands
                .iter()
                .map(|b| tenths(*b))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        EqState::HearId { kind, .. } => format!(
            "HearID ({}; set in the Soundcore app)",
            match kind {
                HearIdKind::Initial => "test result".to_owned(),
                HearIdKind::Custom => "custom curve".to_owned(),
                HearIdKind::Genre => "genre curve".to_owned(),
                HearIdKind::Unknown(raw) => unrecognised(raw),
            }
        ),
    }
}

fn gesture_label(press: Press, side: Side) -> String {
    let press = match press {
        Press::Single => "Single press",
        Press::Double => "Double press",
        Press::Long => "Long press",
        Press::Triple => "Triple press",
    };
    let side = match side {
        Side::Left => "left",
        Side::Right => "right",
    };
    format!("{press}, {side}")
}

fn action(a: GestureAction) -> String {
    match a {
        GestureAction::VolumeUp => "volume up".to_owned(),
        GestureAction::VolumeDown => "volume down".to_owned(),
        GestureAction::Previous => "previous track".to_owned(),
        GestureAction::Next => "next track".to_owned(),
        GestureAction::NoiseControl => "noise control".to_owned(),
        GestureAction::VoiceAssistant => "voice assistant".to_owned(),
        GestureAction::PlayPause => "play or pause".to_owned(),
        GestureAction::GamingMode => "gaming mode".to_owned(),
        GestureAction::NoAction => "nothing".to_owned(),
        GestureAction::Unknown(raw) => unrecognised(raw),
    }
}

fn gesture(g: Gesture) -> String {
    action(g.action)
}

fn cycle(c: CycleSet) -> String {
    let modes: Vec<&str> = [
        (c.noise_cancelling, "Noise Cancelling"),
        (c.transparency, "Transparency"),
        (c.normal, "Normal"),
    ]
    .into_iter()
    .filter_map(|(on, name)| on.then_some(name))
    .collect();
    if modes.is_empty() {
        "none".to_owned()
    } else {
        modes.join(", ")
    }
}

fn flag_label(f: Flag) -> &'static str {
    match f {
        Flag::SoundLeakCompensation => "Sound leak compensation",
        Flag::GamingMode => "Gaming mode",
        Flag::TouchTone => "Touch tone",
        Flag::SurroundSound => "Surround sound",
        Flag::AutoPlayPause => "Auto play and pause",
        Flag::WearingTone => "Wearing tone",
        Flag::TouchLock => "Touch lock",
        Flag::LowBatteryPrompt => "Low battery prompt",
    }
}

fn immersive(v: Immersive) -> String {
    match v {
        Immersive::Off => "Off".to_owned(),
        Immersive::Game => "Game mode".to_owned(),
        Immersive::Movie => "Movie mode".to_owned(),
        Immersive::Unknown(raw) => format!("Unrecognised value ({raw})"),
    }
}

fn power_off(p: SoundcoreAutoPowerOff) -> String {
    match p {
        SoundcoreAutoPowerOff::Off => "Off".to_owned(),
        SoundcoreAutoPowerOff::Minutes(m) if m % 60 == 0 && m > 0 => {
            format!("After {} h", m / 60)
        }
        SoundcoreAutoPowerOff::Minutes(m) => format!("After {m} min"),
        SoundcoreAutoPowerOff::Unknown { enabled, index } => {
            format!("unrecognised value 0x{enabled:02x} 0x{index:02x}")
        }
    }
}

/// The limiter as the earbuds report it; it cannot be changed from here.
fn volume_limit(v: VolumeLimit) -> String {
    if !v.enabled {
        return "Off (read-only here)".to_owned();
    }
    let rate = match v.refresh {
        RefreshRate::RealTime => "real time".to_owned(),
        RefreshRate::Seconds10 => "every 10 s".to_owned(),
        RefreshRate::Minute1 => "every minute".to_owned(),
        RefreshRate::Unknown(raw) => unrecognised(raw),
    };
    format!("On, {} dB, {rate} (read-only here)", v.db)
}

/// The devices the earbuds remember: the connected ones by name, or how many are remembered.
fn hosts(hosts: &[SoundcoreHost]) -> String {
    let connected: Vec<String> = hosts
        .iter()
        .filter(|h| h.connected)
        .map(|h| printable(&h.name))
        .collect();
    if connected.is_empty() {
        format!("none connected ({} remembered)", hosts.len())
    } else {
        connected.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Rule D5: a host name from the earbuds is untrusted. The input is made up; U+FFFD is
    // `printable`'s own replacement (its doc comment).
    #[test]
    fn a_host_name_cannot_control_the_terminal() {
        let evil = SoundcoreHost {
            name: "Desk\u{1b}[2J\nLaptop".to_owned(),
            connected: true,
        };
        assert_eq!(hosts(&[evil]), "Desk\u{fffd}[2J\u{fffd}Laptop");
    }
}
