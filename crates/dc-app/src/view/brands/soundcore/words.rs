//! The words of the Soundcore page: those `dcx` prints (`render_soundcore.rs`), where it has them.

#![allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "the kit asks for words of a reference, whatever the type"
)]

use dc_api::soundcore::{
    AmbientMode, Button, CycleSet, EqPreset, Flag, GestureAction, NcMode, Press, Side,
    SoundcoreAutoPowerOff, SoundcoreHost, TransparencyMode, TransportMode, VolumeLimit,
};

use crate::view::kit::unrecognised;

/// Every preset the page can name, to ask which of them the app leaves out.
pub(super) const PRESETS: [EqPreset; 22] = [
    EqPreset::SoundcoreSignature,
    EqPreset::Acoustic,
    EqPreset::BassBooster,
    EqPreset::BassReducer,
    EqPreset::Classical,
    EqPreset::Podcast,
    EqPreset::Dance,
    EqPreset::Deep,
    EqPreset::Electronic,
    EqPreset::Flat,
    EqPreset::HipHop,
    EqPreset::Jazz,
    EqPreset::Latin,
    EqPreset::Lounge,
    EqPreset::Piano,
    EqPreset::Pop,
    EqPreset::RnB,
    EqPreset::Rock,
    EqPreset::SmallSpeakers,
    EqPreset::SpokenWord,
    EqPreset::TrebleBooster,
    EqPreset::TrebleReducer,
];

/// Every touch action, for the same question.
pub(super) const ACTIONS: [GestureAction; 9] = [
    GestureAction::PlayPause,
    GestureAction::Previous,
    GestureAction::Next,
    GestureAction::VolumeUp,
    GestureAction::VolumeDown,
    GestureAction::NoiseControl,
    GestureAction::VoiceAssistant,
    GestureAction::GamingMode,
    GestureAction::NoAction,
];

/// Every power off time a model of the table has.
pub(super) const POWER_OFF: [SoundcoreAutoPowerOff; 9] = [
    SoundcoreAutoPowerOff::Off,
    SoundcoreAutoPowerOff::Minutes(10),
    SoundcoreAutoPowerOff::Minutes(20),
    SoundcoreAutoPowerOff::Minutes(30),
    SoundcoreAutoPowerOff::Minutes(60),
    SoundcoreAutoPowerOff::Minutes(90),
    SoundcoreAutoPowerOff::Minutes(120),
    SoundcoreAutoPowerOff::Minutes(180),
    SoundcoreAutoPowerOff::Minutes(300),
];

/// A reason of dc-api, a sentence fragment, as a sentence.
pub(super) fn sentence(reason: &str) -> String {
    let mut chars = reason.chars();
    match chars.next() {
        Some(first) => first
            .to_uppercase()
            .chain(chars)
            .chain(std::iter::once('.'))
            .collect(),
        None => String::new(),
    }
}

fn unknown(raw: u8) -> String {
    unrecognised(u32::from(raw))
}

pub(super) fn ambient(m: &AmbientMode) -> String {
    match m {
        AmbientMode::NoiseCancelling => "Noise Cancelling".to_owned(),
        AmbientMode::Transparency => "Transparency".to_owned(),
        AmbientMode::Normal => "Normal".to_owned(),
        AmbientMode::Unknown(raw) => unknown(*raw),
    }
}

pub(super) fn nc_mode(m: &NcMode) -> String {
    match m {
        NcMode::Manual => "Manual".to_owned(),
        NcMode::Adaptive => "Adaptive".to_owned(),
        NcMode::Transportation => "Transportation".to_owned(),
        NcMode::MultiScene => "Multi scene".to_owned(),
        NcMode::Outdoor => "Outdoor".to_owned(),
        NcMode::Indoor => "Indoor".to_owned(),
        NcMode::Unknown(raw) => unknown(*raw),
    }
}

pub(super) fn transparency(m: &TransparencyMode) -> String {
    match m {
        TransparencyMode::Fully => "Fully transparent".to_owned(),
        TransparencyMode::Vocal => "Vocal".to_owned(),
        TransparencyMode::Unknown(raw) => unknown(*raw),
    }
}

pub(super) fn transport(m: &TransportMode) -> String {
    match m {
        TransportMode::Plane => "Plane".to_owned(),
        TransportMode::Train => "Train".to_owned(),
        TransportMode::Bus => "Bus".to_owned(),
        TransportMode::Car => "Car".to_owned(),
        TransportMode::Transport => "Public transport".to_owned(),
        TransportMode::Outdoor => "Outdoor".to_owned(),
        TransportMode::Indoor => "Indoor".to_owned(),
        TransportMode::Unknown(raw) => unknown(*raw),
    }
}

/// A preset's name; the page words an unknown one with its id.
pub(super) fn preset(p: EqPreset) -> &'static str {
    match p {
        EqPreset::SoundcoreSignature => "Soundcore Signature",
        EqPreset::Acoustic => "Acoustic",
        EqPreset::BassBooster => "Bass Booster",
        EqPreset::BassReducer => "Bass Reducer",
        EqPreset::Classical => "Classical",
        EqPreset::Podcast => "Podcast",
        EqPreset::Dance => "Dance",
        EqPreset::Deep => "Deep",
        EqPreset::Electronic => "Electronic",
        EqPreset::Flat => "Flat",
        EqPreset::HipHop => "Hip-Hop",
        EqPreset::Jazz => "Jazz",
        EqPreset::Latin => "Latin",
        EqPreset::Lounge => "Lounge",
        EqPreset::Piano => "Piano",
        EqPreset::Pop => "Pop",
        EqPreset::RnB => "R&B",
        EqPreset::Rock => "Rock",
        EqPreset::SmallSpeakers => "Small Speakers",
        EqPreset::SpokenWord => "Spoken Word",
        EqPreset::TrebleBooster => "Treble Booster",
        EqPreset::TrebleReducer => "Treble Reducer",
        EqPreset::Unknown(_) => "unrecognised preset",
    }
}

/// "100 Hz", "1.6 kHz".
pub(super) fn hertz(hz: u16) -> String {
    if hz < 1000 {
        format!("{hz} Hz")
    } else {
        format!("{}.{} kHz", hz / 1000, hz % 1000 / 100)
    }
}

/// "+1.7 dB", "0 dB", "-6 dB", from tenths.
pub(super) fn decibels(tenths: i16) -> String {
    let sign = match tenths.signum() {
        1 => "+",
        -1 => "-",
        _ => "",
    };
    let size = tenths.unsigned_abs();
    match size % 10 {
        0 => format!("{sign}{} dB", size / 10),
        rest => format!("{sign}{}.{rest} dB", size / 10),
    }
}

pub(super) fn gesture(button: Button) -> String {
    let press = match button.press {
        Press::Single => "Single press",
        Press::Double => "Double press",
        Press::Long => "Long press",
        Press::Triple => "Triple press",
    };
    let side = match button.side {
        Side::Left => "left",
        Side::Right => "right",
    };
    format!("{press}, {side}")
}

pub(super) fn action(a: &GestureAction) -> String {
    match a {
        GestureAction::VolumeUp => "Volume up".to_owned(),
        GestureAction::VolumeDown => "Volume down".to_owned(),
        GestureAction::Previous => "Previous track".to_owned(),
        GestureAction::Next => "Next track".to_owned(),
        GestureAction::NoiseControl => "Noise control".to_owned(),
        GestureAction::VoiceAssistant => "Voice assistant".to_owned(),
        GestureAction::PlayPause => "Play or pause".to_owned(),
        GestureAction::GamingMode => "Gaming mode".to_owned(),
        GestureAction::NoAction => "Nothing".to_owned(),
        GestureAction::Unknown(raw) => unknown(*raw),
    }
}

pub(super) fn cycle(c: &CycleSet) -> String {
    let modes: Vec<&str> = [
        (c.noise_cancelling, "Noise Cancelling"),
        (c.transparency, "Transparency"),
        (c.normal, "Normal"),
    ]
    .into_iter()
    .filter_map(|(on, name)| on.then_some(name))
    .collect();
    if modes.is_empty() {
        "None".to_owned()
    } else {
        modes.join(", ")
    }
}

pub(super) fn flag(f: Flag) -> &'static str {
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

pub(super) fn power_off(p: &SoundcoreAutoPowerOff) -> String {
    match p {
        SoundcoreAutoPowerOff::Off => "Off".to_owned(),
        SoundcoreAutoPowerOff::Minutes(m) if m % 60 == 0 && *m > 0 => format!("{} h", m / 60),
        SoundcoreAutoPowerOff::Minutes(m) => format!("{m} min"),
        SoundcoreAutoPowerOff::Unknown { enabled, index } => {
            unrecognised(u32::from(u16::from_be_bytes([*enabled, *index])))
        }
    }
}

pub(super) fn volume_limit(v: &VolumeLimit) -> String {
    if v.enabled {
        format!("{} dB", v.db)
    } else {
        "Off".to_owned()
    }
}

/// The connected devices by name, or how many are remembered.
pub(super) fn hosts(hosts: &[SoundcoreHost]) -> String {
    let connected: Vec<&str> = hosts
        .iter()
        .filter(|h| h.connected)
        .map(|h| h.name.as_str())
        .collect();
    if connected.is_empty() {
        format!("None ({} remembered)", hosts.len())
    } else {
        connected.join(", ")
    }
}
