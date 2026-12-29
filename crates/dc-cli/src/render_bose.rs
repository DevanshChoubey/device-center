//! What `dcx` prints for Bose readings: every value with its freshness, or a dash and the reason
//! it has none (rules A1, A2). Labels are stable so `watch` can print only what changed. A
//! reading the model does not have is left out, as the model's own page would.

use dc_api::bose::{
    AnrMode, AudioMode, BoseReadings, BoseSetting, Cnc, EqBand, Language, Sidetone, SpatialMode,
    VoicePrompts, bose_action, bose_button, bose_change_off, bose_own_shown, bose_own_title,
};
use dc_core::{Freshness, Part, PartReading, Reading, WriteState};

use crate::render::{freshness, reading, switch, unrecognised, write_state};

/// The start of the reason a reading has when the model does not have the feature.
const NOT_ON_MODEL: &str = "not available on";

/// The Bose lines of a status block, as (label, text), in a stable order. `model` is the name of
/// the model, which decides whether the noise cancelling level is its own setting.
pub(crate) fn lines(b: &BoseReadings, model: Option<&str>) -> Vec<(String, String)> {
    // Only read where the mode sets it (the wire guard says so).
    let level = BoseSetting::NoiseCancelling {
        level: None,
        enabled: None,
    };
    let by_mode = model.is_some_and(|m| bose_change_off(m, level).is_some());
    let mut lines = Vec::new();
    let mut add = |label: &str, text: Option<String>| {
        if let Some(text) = text {
            lines.push((label.to_owned(), text));
        }
    };
    add("In ear", in_ear(&b.in_ear));
    add("Noise cancelling", setting(&b.anr, |v| anr(*v)));
    add(
        "Noise cancelling level",
        setting(&b.noise_cancelling, |v| {
            if by_mode {
                format!("{}, set by the mode", cnc(*v))
            } else {
                cnc(*v)
            }
        }),
    );
    add("Mode", setting(&b.audio_mode, |v| audio_mode(*v)));
    add("Equalizer", setting(&b.eq, |v| eq(v)));
    add("Spatial audio", setting(&b.spatial, |v| spatial(*v)));
    add("Sidetone", setting(&b.sidetone, |v| sidetone(*v)));
    add("Auto answer", setting(&b.auto_answer, |v| switch(*v)));
    add("Auto pause", setting(&b.auto_pause, |v| switch(*v)));
    add(
        "Auto transparency",
        setting(&b.auto_transparency, |v| switch(*v)),
    );
    add("Multipoint", setting(&b.multipoint, |v| switch(*v)));
    add(
        "Voice prompts",
        setting(&b.voice_prompts, |v| voice_prompts(*v)),
    );
    add(
        "Auto power off",
        setting(&b.auto_power_off, |v| auto_power_off(*v)),
    );
    for own in bose_own_shown(b) {
        let text = b.own.get(&own).and_then(|r| setting(r, |v| switch(*v)));
        add(bose_own_title(own), text);
    }
    for shortcut in &b.shortcuts {
        let text = setting(&shortcut.action, |a| action(*a));
        add(bose_button(shortcut.button), text);
    }
    lines
}

/// The line of a setting, or `None` when the model does not have it.
fn setting<T>(r: &Reading<WriteState<T>>, show: impl Fn(&T) -> String) -> Option<String> {
    if not_on_model(r) {
        None
    } else {
        Some(reading(r, |w| write_state(w, &show)))
    }
}

fn not_on_model<T>(r: &Reading<T>) -> bool {
    matches!(r, Reading::Unsupported { reason } if reason.starts_with(NOT_ON_MODEL))
}

/// The last value the device confirmed for the setting asked for, as `dcx set` words it, with its
/// freshness, or why the reading has none.
pub(crate) fn confirmed_value(
    b: &BoseReadings,
    setting: BoseSetting,
) -> Result<(String, Freshness), String> {
    use crate::confirmed;
    match setting {
        BoseSetting::Anr(_) => confirmed(&b.anr, |v| anr(*v)),
        BoseSetting::NoiseCancelling { .. } => confirmed(&b.noise_cancelling, |v| cnc(*v)),
        BoseSetting::AudioMode(_) => confirmed(&b.audio_mode, |v| audio_mode(*v)),
        BoseSetting::Eq(_) => confirmed(&b.eq, |v| eq(v)),
        BoseSetting::Spatial(_) => confirmed(&b.spatial, |v| spatial(*v)),
        BoseSetting::Multipoint(_) => confirmed(&b.multipoint, |v| switch(*v)),
        BoseSetting::Sidetone(_) => confirmed(&b.sidetone, |v| sidetone(*v)),
        BoseSetting::AutoAnswer(_) => confirmed(&b.auto_answer, |v| switch(*v)),
        BoseSetting::AutoPause(_) => confirmed(&b.auto_pause, |v| switch(*v)),
        BoseSetting::AutoTransparency(_) => confirmed(&b.auto_transparency, |v| switch(*v)),
        BoseSetting::VoicePrompts { .. } => confirmed(&b.voice_prompts, |v| voice_prompts(*v)),
        BoseSetting::AutoPowerOff(_) => confirmed(&b.auto_power_off, |v| auto_power_off(*v)),
        BoseSetting::Own(own, _) => match b.own.get(&own) {
            Some(r) => confirmed(r, |v| switch(*v)),
            None => Err("not reported".to_owned()),
        },
        BoseSetting::Shortcut(button, _) => match b.shortcuts.iter().find(|s| s.button == button) {
            Some(s) => confirmed(&s.action, |a| action(*a)),
            None => Err("not reported".to_owned()),
        },
    }
}

fn action(raw: u8) -> String {
    bose_action(raw).map_or_else(|| unrecognised(raw), ToOwned::to_owned)
}

fn anr(m: AnrMode) -> String {
    match m {
        AnrMode::Off => "Off".to_owned(),
        AnrMode::Low => "Low".to_owned(),
        AnrMode::High => "High".to_owned(),
        AnrMode::Unknown(raw) => unrecognised(raw),
    }
}

fn cnc(c: Cnc) -> String {
    format!("{} ({})", c.level, if c.enabled { "on" } else { "off" })
}

fn audio_mode(m: AudioMode) -> String {
    match m.name {
        Some(name) => format!("{name} (mode {})", m.index),
        None if m.index == AudioMode::NONE_ACTIVE => "no saved mode active".to_owned(),
        None => format!("mode {} (name not read)", m.index),
    }
}

fn gain(g: i8) -> String {
    if g == 0 {
        "0".to_owned()
    } else {
        format!("{g:+}")
    }
}

fn eq(bands: &[EqBand]) -> String {
    const NAMES: [&str; 3] = ["bass", "mid", "treble"];
    if bands.len() != NAMES.len() {
        return format!("{} bands, not the expected three", bands.len());
    }
    bands
        .iter()
        .zip(NAMES)
        .map(|(band, name)| format!("{name} {}", gain(band.gain)))
        .collect::<Vec<_>>()
        .join(", ")
}

fn spatial(m: SpatialMode) -> String {
    match m {
        SpatialMode::Off => "Off".to_owned(),
        SpatialMode::Still => "Still".to_owned(),
        SpatialMode::Motion => "Motion".to_owned(),
        SpatialMode::Unknown(raw) => unrecognised(raw),
    }
}

fn sidetone(s: Sidetone) -> String {
    match s {
        Sidetone::Off => "Off".to_owned(),
        Sidetone::Low => "Low".to_owned(),
        Sidetone::Medium => "Medium".to_owned(),
        Sidetone::High => "High".to_owned(),
        Sidetone::Unknown(raw) => unrecognised(raw),
    }
}

fn language(l: Language) -> String {
    match l {
        Language::EnglishUk => "English (UK)".to_owned(),
        Language::EnglishUs => "English (US)".to_owned(),
        Language::French => "French".to_owned(),
        Language::Italian => "Italian".to_owned(),
        Language::German => "German".to_owned(),
        Language::SpanishEu => "Spanish (Spain)".to_owned(),
        Language::SpanishMx => "Spanish (Mexico)".to_owned(),
        Language::Portuguese => "Portuguese".to_owned(),
        Language::Mandarin => "Mandarin".to_owned(),
        Language::Korean => "Korean".to_owned(),
        Language::Russian => "Russian".to_owned(),
        Language::Polish => "Polish".to_owned(),
        Language::Hebrew => "Hebrew".to_owned(),
        Language::Turkish => "Turkish".to_owned(),
        Language::Dutch => "Dutch".to_owned(),
        Language::Japanese => "Japanese".to_owned(),
        Language::Cantonese => "Cantonese".to_owned(),
        Language::Arabic => "Arabic".to_owned(),
        Language::Swedish => "Swedish".to_owned(),
        Language::Danish => "Danish".to_owned(),
        Language::Norwegian => "Norwegian".to_owned(),
        Language::Finnish => "Finnish".to_owned(),
        Language::Hindi => "Hindi".to_owned(),
        Language::Unknown(raw) => unrecognised(raw),
    }
}

fn voice_prompts(v: VoicePrompts) -> String {
    let battery = match v.battery_announce {
        Some(true) => "battery announce on",
        Some(false) => "battery announce off",
        None => "battery announce not reported",
    };
    format!(
        "{}, {}, {battery}",
        if v.enabled { "on" } else { "off" },
        language(v.language)
    )
}

fn auto_power_off(minutes: u8) -> String {
    match minutes {
        0 => "never".to_owned(),
        60 => "after 1 hour".to_owned(),
        180 => "after 3 hours".to_owned(),
        1 => "after 1 minute".to_owned(),
        m => format!("after {m} minutes"),
    }
}

fn in_ear_state(v: bool) -> &'static str {
    if v { "in ear" } else { "out" }
}

/// Why an earbud has no in-ear reading, or `None` if it has one.
fn missing(r: &Reading<bool>) -> Option<String> {
    match r {
        Reading::Value { .. } => None,
        Reading::Unsupported { reason } => Some(reason.clone()),
        Reading::Error(e) => Some(e.to_string()),
    }
}

/// "Left in ear, right out  read 12:00:00" when both earbuds were read together; otherwise each
/// earbud with its own freshness or reason. `None` for a model with no earbuds to report.
fn in_ear(parts: &[PartReading<bool>]) -> Option<String> {
    if parts.is_empty() {
        return None;
    }
    let side = |part: Part| parts.iter().find(|p| p.part == part).map(|p| &p.reading);
    let (Some(left), Some(right)) = (side(Part::Left), side(Part::Right)) else {
        return Some("—  not read yet".to_owned());
    };
    if let (
        Reading::Value {
            value: l,
            freshness: l_at,
        },
        Reading::Value {
            value: r,
            freshness: r_at,
        },
    ) = (left, right)
        && l_at == r_at
    {
        return Some(format!(
            "Left {}, right {}  {}",
            in_ear_state(*l),
            in_ear_state(*r),
            freshness(*l_at)
        ));
    }
    if let (Some(l), Some(r)) = (missing(left), missing(right))
        && l == r
    {
        return Some(format!("—  {l}"));
    }
    let one = |name: &str, r: &Reading<bool>| match r {
        Reading::Value {
            value,
            freshness: f,
        } => format!("{name} {}  {}", in_ear_state(*value), freshness(*f)),
        Reading::Unsupported { .. } | Reading::Error(_) => {
            format!("{name}: —  {}", missing(r).unwrap_or_default())
        }
    };
    Some(format!("{}; {}", one("Left", left), one("Right", right)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_ff_is_no_mode_and_not_mode_255() {
        // provenance: observed (two device owners' published notes, read 2026-12-21):
        // QuietComfort Ultra Earbuds (2nd Gen), firmware 8.4.8, `[31.3]` = ff with the buds in the
        // case (depau/bosectl-android 1ece0cd docs/PROTOCOL.md section 9); QuietComfort Ultra
        // Headphones, firmware 1.6.7, `[31.3]` = ff after a spatial audio write, 2026-12-17
        // (narendran-kannan/quietcontrol 0030dd9 docs/hardware-notes.md). The wording is ours.
        let none = AudioMode {
            index: 0xFF,
            name: None,
        };
        assert_eq!(audio_mode(none), "no saved mode active");
        // a user mode still says its name was not read
        let user = AudioMode {
            index: 4,
            name: None,
        };
        assert_eq!(audio_mode(user), "mode 4 (name not read)");
    }
}
