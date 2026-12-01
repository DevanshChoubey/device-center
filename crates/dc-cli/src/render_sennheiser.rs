//! What `dc` prints for Sennheiser readings: every value with its freshness, or a dash and the
//! reason it has none (rules A1, A2). Labels are stable so `watch` can print only what changed.

use dc_api::DeviceSnapshot;
use dc_api::sennheiser::{
    AntiWind, AudioMode, AutoPowerOff, Codec, Crossfeed, SennheiserReadings, SennheiserSetting,
    Wear, eq_band_centres, eq_preset_name,
};
use dc_core::{Freshness, Part, PartReading, Reading, WriteState};

use crate::render::{reading, switch, unrecognised, write_state};

/// The Sennheiser lines of a status block, as (label, text).
pub(crate) fn lines(s: &DeviceSnapshot, r: &SennheiserReadings) -> Vec<(String, String)> {
    let setting = |label: &str, text: String| (label.to_owned(), text);
    let switch_line =
        |r: &Reading<WriteState<bool>>| reading(r, |w| write_state(w, |v| switch(*v)));
    vec![
        setting("Wear", wear(&r.wear)),
        setting("Noise cancelling", switch_line(&r.anc)),
        setting("Adaptive noise cancelling", switch_line(&r.adaptive)),
        setting(
            "Anti-wind",
            reading(&r.anti_wind, |w| write_state(w, |v| anti_wind(*v))),
        ),
        setting(
            "Noise level",
            reading(&r.noise_level, |w| {
                write_state(w, |v| format!("{v} of 100"))
            }),
        ),
        setting(
            "Audio mode",
            reading(&r.audio_mode, |w| write_state(w, |v| audio_mode(*v))),
        ),
        setting(
            "Equalizer",
            reading(&r.eq, |w| write_state(w, |v| eq(s.model, *v))),
        ),
        setting("Bass boost", switch_line(&r.bass_boost)),
        setting(
            "Crossfeed",
            reading(&r.crossfeed, |w| write_state(w, |v| crossfeed(*v))),
        ),
        setting(
            "Sidetone",
            reading(&r.sidetone, |w| write_state(w, |v| format!("level {v}"))),
        ),
        setting("Comfort calls", switch_line(&r.comfort_call)),
        setting(
            "Pause on transparency",
            switch_line(&r.pause_on_transparency),
        ),
        setting("On-head detection", switch_line(&r.on_head_detection)),
        setting("Smart pause", switch_line(&r.smart_pause)),
        setting("Auto answer", switch_line(&r.auto_answer)),
        setting(
            "Auto power off",
            reading(&r.auto_power_off, |w| {
                write_state(w, |v| auto_power_off(*v))
            }),
        ),
        setting("Codec", reading(&r.codec, |v| codec(*v))),
    ]
}

/// The last value the device confirmed for the setting asked for, as `dc set` words it, with its
/// freshness, or why the reading has none.
pub(crate) fn confirmed_value(
    s: &DeviceSnapshot,
    r: &SennheiserReadings,
    setting: SennheiserSetting,
) -> Result<(String, Freshness), String> {
    use crate::confirmed;
    match setting {
        SennheiserSetting::Anc(_) => confirmed(&r.anc, |v| switch(*v)),
        SennheiserSetting::Adaptive(_) => confirmed(&r.adaptive, |v| switch(*v)),
        SennheiserSetting::AntiWind(_) => confirmed(&r.anti_wind, |v| anti_wind(*v)),
        SennheiserSetting::NoiseLevel(_) => confirmed(&r.noise_level, |v| format!("{v} of 100")),
        SennheiserSetting::AudioMode(_) => confirmed(&r.audio_mode, |v| audio_mode(*v)),
        SennheiserSetting::EqBand { .. } => confirmed(&r.eq, |v| eq(s.model, *v)),
        SennheiserSetting::BassBoost(_) => confirmed(&r.bass_boost, |v| switch(*v)),
        SennheiserSetting::Crossfeed(_) => confirmed(&r.crossfeed, |v| crossfeed(*v)),
        SennheiserSetting::Sidetone(_) => confirmed(&r.sidetone, |v| format!("level {v}")),
        SennheiserSetting::ComfortCall(_) => confirmed(&r.comfort_call, |v| switch(*v)),
        SennheiserSetting::PauseOnTransparency(_) => {
            confirmed(&r.pause_on_transparency, |v| switch(*v))
        }
        SennheiserSetting::OnHeadDetection(_) => confirmed(&r.on_head_detection, |v| switch(*v)),
        SennheiserSetting::SmartPause(_) => confirmed(&r.smart_pause, |v| switch(*v)),
        SennheiserSetting::AutoAnswer(_) => confirmed(&r.auto_answer, |v| switch(*v)),
        SennheiserSetting::AutoPowerOff(_) => confirmed(&r.auto_power_off, |v| auto_power_off(*v)),
    }
}

fn anti_wind(a: AntiWind) -> String {
    match a {
        AntiWind::Off => "Off".to_owned(),
        AntiWind::Max => "Max".to_owned(),
        AntiWind::Auto => "Auto".to_owned(),
        AntiWind::Unknown(raw) => unrecognised(raw),
    }
}

fn audio_mode(m: AudioMode) -> String {
    match m {
        AudioMode::Off => "Off".to_owned(),
        AudioMode::Eq => "Equalizer".to_owned(),
        AudioMode::Podcast => "Podcast".to_owned(),
        AudioMode::Personalized => "Personalized".to_owned(),
        AudioMode::Peq => "Parametric equalizer".to_owned(),
        AudioMode::Unknown(raw) => unrecognised(raw),
    }
}

fn crossfeed(c: Crossfeed) -> String {
    match c {
        Crossfeed::Off => "Off".to_owned(),
        Crossfeed::Low => "Low".to_owned(),
        Crossfeed::High => "High".to_owned(),
        Crossfeed::Unknown(raw) => unrecognised(raw),
    }
}

fn auto_power_off(a: AutoPowerOff) -> String {
    match a {
        AutoPowerOff::Never => "Never".to_owned(),
        AutoPowerOff::Min15 => "15 minutes".to_owned(),
        AutoPowerOff::Min30 => "30 minutes".to_owned(),
        AutoPowerOff::Min60 => "60 minutes".to_owned(),
    }
}

fn codec(c: Codec) -> String {
    match c {
        Codec::Sbc => "SBC".to_owned(),
        Codec::Aac => "AAC".to_owned(),
        Codec::AptX => "aptX".to_owned(),
        Codec::AptXLowLatency => "aptX Low Latency".to_owned(),
        Codec::Mp3 => "MP3".to_owned(),
        Codec::AptXHd => "aptX HD".to_owned(),
        Codec::Faststream => "FastStream".to_owned(),
        Codec::Lhdc => "LHDC".to_owned(),
        Codec::AptXAdaptive => "aptX Adaptive".to_owned(),
        Codec::AptXLossless => "aptX Lossless".to_owned(),
        Codec::Lc3 => "LC3".to_owned(),
        Codec::None => "none active".to_owned(),
        Codec::Unknown(raw) => unrecognised(raw),
    }
}

/// A gain in tenths of a dB as `+2.5` or `-2.0`, without floating point.
fn gain(tenths: i8) -> String {
    let magnitude = i16::from(tenths).unsigned_abs();
    let sign = if tenths < 0 { '-' } else { '+' };
    format!("{sign}{}.{}", magnitude / 10, magnitude % 10)
}

/// The five gains in dB at the model's band centres, and the preset they are, if they are one.
fn eq(model: Option<&str>, bands: [i8; 5]) -> String {
    let gains: Vec<String> = bands.iter().map(|b| gain(*b)).collect();
    let at = model
        .and_then(eq_band_centres)
        .map_or_else(String::new, |centres| {
            let hz: Vec<String> = centres.iter().map(ToString::to_string).collect();
            format!(" at {} Hz", hz.join(", "))
        });
    let preset = model
        .and_then(|m| eq_preset_name(m, bands))
        .unwrap_or("no preset");
    format!("{} dB{at} ({preset})", gains.join(" "))
}

fn wear_state(w: Wear) -> String {
    match w {
        Wear::Unknown => "unknown".to_owned(),
        Wear::InCase => "in case".to_owned(),
        Wear::NotOnHead => "not on head".to_owned(),
        Wear::OnHead => "on head".to_owned(),
        Wear::Other(raw) => unrecognised(raw),
    }
}

/// Each part's state with its freshness, or why it has none: "Left on head  read 12:00:00; Right
/// not on head  read 12:00:00". A headband has one part and no side.
fn wear(parts: &[PartReading<Wear>]) -> String {
    if parts.is_empty() {
        return "—  not read yet".to_owned();
    }
    let side = |part: Part| match part {
        Part::Left => "Left ",
        Part::Right => "Right ",
        Part::Single | Part::Case => "",
    };
    let shown: Vec<String> = parts
        .iter()
        .map(|p| {
            format!(
                "{}{}",
                side(p.part),
                reading(&p.reading, |w| wear_state(*w))
            )
        })
        .collect();
    shown.join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gains_are_shown_with_a_sign_and_one_decimal() {
        assert_eq!(gain(25), "+2.5");
        assert_eq!(gain(-20), "-2.0");
        assert_eq!(gain(0), "+0.0");
        assert_eq!(gain(-128), "-12.8");
        assert_eq!(gain(5), "+0.5");
    }

    #[test]
    fn an_equalizer_that_matches_no_preset_says_so() {
        let text = eq(Some("Momentum Wireless 4"), [0, 20, 25, 15, -25]);
        assert!(text.ends_with("(no preset)"), "{text}");
        let text = eq(Some("Momentum Wireless 4"), [0, 20, 25, 15, -20]);
        assert!(text.ends_with("(rock)"), "{text}");
        assert!(
            text.contains("+2.0 +2.5 +1.5 -2.0 dB at 63, 250, 1000, 4000, 8000 Hz"),
            "{text}"
        );
    }
}
