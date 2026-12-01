//! What `dc` prints for Cambridge Audio readings: every value with its freshness, or a dash and
//! the reason it has none (rules A1, A2). Labels are stable so `watch` can print only what
//! changed.

use dc_api::cambridge::{
    CambridgeEq, CambridgeReadings, CambridgeSetting, EqGains, EqPreset, EqSlot, Gesture,
    NoiseControl, PowerOffMinutes, Side, Toggle, TouchAction, VoicePrompt, eq_preset_of,
};
use dc_core::{Freshness, Reading, WriteState};

use crate::render::{reading, switch, unrecognised, write_state};

/// The Cambridge lines of a status block, as (label, text). `model` is the model's name, which
/// names the equalizer preset the bands match.
pub(crate) fn lines(model: Option<&str>, c: &CambridgeReadings) -> Vec<(String, String)> {
    let setting = |label: &str, text: String| (label.to_owned(), text);
    let toggle = |r: &Reading<WriteState<bool>>| reading(r, |w| write_state(w, |v| switch(*v)));
    let mut lines = vec![
        setting(
            "Noise control",
            reading(&c.noise_control, |w| write_state(w, |v| noise_control(*v))),
        ),
        setting(
            "Equalizer",
            reading(&c.eq, |w| write_state(w, |v| eq(model, *v))),
        ),
        setting("Dynamic EQ", toggle(&c.dynamic_eq)),
        setting("Gaming mode", toggle(&c.gaming_mode)),
        setting("Wear detection", toggle(&c.wear_detection)),
        setting("Mono", toggle(&c.mono)),
        setting("Sleep mode", toggle(&c.sleep_mode)),
        setting(
            "Voice prompts",
            reading(&c.voice_prompt, |w| write_state(w, |v| voice_prompt(*v))),
        ),
        setting(
            "Auto power off",
            reading(&c.auto_power_off, |w| write_state(w, |v| power_off(*v))),
        ),
        setting("LDAC", reading(&c.ldac, |v| ldac(*v))),
    ];
    for t in &c.touch {
        lines.push((
            format!("Touch: {} {}", side(t.side), gesture(t.gesture)),
            reading(&t.action, |w| write_state(w, |v| touch_action(*v))),
        ));
    }
    lines
}

/// The last value the device confirmed for the setting asked for, as `dc set` words it, with its
/// freshness, or why the reading has none.
pub(crate) fn confirmed_value(
    model: Option<&str>,
    c: &CambridgeReadings,
    setting: CambridgeSetting,
) -> Result<(String, Freshness), String> {
    use crate::confirmed;
    match setting {
        CambridgeSetting::NoiseControl(_) => confirmed(&c.noise_control, |v| noise_control(*v)),
        CambridgeSetting::EqPreset(_) | CambridgeSetting::EqBands(_) => {
            confirmed(&c.eq, |v| eq(model, *v))
        }
        CambridgeSetting::Toggle(toggle, _) => match toggle {
            Toggle::DynamicEq => confirmed(&c.dynamic_eq, |v| switch(*v)),
            Toggle::GamingMode => confirmed(&c.gaming_mode, |v| switch(*v)),
            Toggle::WearDetection => confirmed(&c.wear_detection, |v| switch(*v)),
            Toggle::Mono => confirmed(&c.mono, |v| switch(*v)),
            Toggle::Sleep => confirmed(&c.sleep_mode, |v| switch(*v)),
        },
        CambridgeSetting::VoicePrompt(_) => confirmed(&c.voice_prompt, |v| voice_prompt(*v)),
        CambridgeSetting::AutoPowerOff(_) => confirmed(&c.auto_power_off, |v| power_off(*v)),
        CambridgeSetting::Touch {
            side: wanted_side,
            gesture: wanted_gesture,
            ..
        } => match c
            .touch
            .iter()
            .find(|t| t.side == wanted_side && t.gesture == wanted_gesture)
        {
            Some(t) => confirmed(&t.action, |v| touch_action(*v)),
            None => Err("the device reported no touch controls".to_owned()),
        },
    }
}

fn noise_control(m: NoiseControl) -> String {
    match m {
        NoiseControl::Off => "Off".to_owned(),
        NoiseControl::Anc => "Noise Cancelling".to_owned(),
        NoiseControl::Transparency => "Transparency".to_owned(),
        NoiseControl::Unknown(raw) => unrecognised(raw),
    }
}

/// A raw gain in 1/60 dB as signed dB with one decimal, rounded to the nearest tenth without
/// floats: `84` is `+1.4`, `-102` is `-1.7`.
fn gain(raw: i16) -> String {
    let scaled = i32::from(raw).saturating_mul(10);
    let half = if scaled < 0 { -30 } else { 30 };
    let tenths = scaled.saturating_add(half) / 60;
    let sign = if tenths < 0 { '-' } else { '+' };
    let magnitude = tenths.unsigned_abs();
    format!("{sign}{}.{}", magnitude / 10, magnitude % 10)
}

fn gains(g: &EqGains) -> String {
    let each: Vec<String> = g.0.iter().map(|raw| gain(*raw)).collect();
    format!("{} dB", each.join(" "))
}

fn preset_name(p: EqPreset) -> &'static str {
    match p {
        EqPreset::Flat => "Flat",
        EqPreset::Blues => "Blues",
        EqPreset::Electronic => "Electronic",
        EqPreset::Natural => "Natural",
        EqPreset::Rock => "Rock",
        EqPreset::Voice => "Voice",
    }
}

fn eq(model: Option<&str>, e: CambridgeEq) -> String {
    match e.slot {
        EqSlot::Builtin(id) => {
            format!("built-in preset 0x{id:02x}; the user bands are not in use")
        }
        EqSlot::User => {
            let name = model
                .and_then(|m| eq_preset_of(m, &e))
                .map_or("Custom", preset_name);
            format!("{name} ({})", gains(&e.gains))
        }
    }
}

fn voice_prompt(p: VoicePrompt) -> String {
    match p {
        VoicePrompt::Off => "Off".to_owned(),
        VoicePrompt::Tones => "Tones only".to_owned(),
        VoicePrompt::English => "English".to_owned(),
        VoicePrompt::German => "German".to_owned(),
        VoicePrompt::Spanish => "Spanish".to_owned(),
        VoicePrompt::Italian => "Italian".to_owned(),
        VoicePrompt::Korean => "Korean".to_owned(),
        VoicePrompt::Cantonese => "Cantonese".to_owned(),
        VoicePrompt::Mandarin => "Mandarin".to_owned(),
        VoicePrompt::French => "French".to_owned(),
        VoicePrompt::Southwark => "Southwark".to_owned(),
        VoicePrompt::Unknown(raw) => unrecognised(raw),
    }
}

fn power_off(m: PowerOffMinutes) -> String {
    match m.0 {
        0 => "Never".to_owned(),
        minutes => format!("{minutes} minutes"),
    }
}

fn ldac(on: bool) -> String {
    format!("{} (read only; change it in the maker's app)", switch(on))
}

fn side(s: Side) -> &'static str {
    match s {
        Side::Left => "left",
        Side::Right => "right",
    }
}

fn gesture(g: Gesture) -> &'static str {
    match g {
        Gesture::Single => "single",
        Gesture::Double => "double",
        Gesture::Triple => "triple",
        Gesture::Long => "long",
    }
}

fn touch_action(a: TouchAction) -> String {
    match a {
        TouchAction::None => "Nothing".to_owned(),
        TouchAction::PlayPause => "Play/pause".to_owned(),
        TouchAction::Next => "Next track".to_owned(),
        TouchAction::Previous => "Previous track".to_owned(),
        TouchAction::VolumeUp => "Volume up".to_owned(),
        TouchAction::VolumeDown => "Volume down".to_owned(),
        TouchAction::NoiseControl => "Noise control".to_owned(),
        TouchAction::VoiceAssistant => "Voice assistant".to_owned(),
        TouchAction::Custom => "Custom (set in the maker's app)".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // derived-upstream: MelomaniaA100.js :15-22 (Rock, dB x 60), c7d169b; the shown tenths are
    // the raw values over six, rounded to the nearest tenth.
    #[test]
    fn gains_show_one_decimal_without_floats() {
        assert_eq!(gain(84), "+1.4");
        assert_eq!(gain(288), "+4.8");
        assert_eq!(gain(66), "+1.1");
        assert_eq!(gain(24), "+0.4");
        assert_eq!(gain(-102), "-1.7");
        assert_eq!(gain(0), "+0.0");
        assert_eq!(gain(-360), "-6.0");
        assert_eq!(gain(i16::MIN), "-546.1");
        assert_eq!(gain(i16::MAX), "+546.1");
        // 4/60 dB is 0.07 dB: rounds to the nearest tenth, away from zero at the half
        assert_eq!(gain(3), "+0.1");
        assert_eq!(gain(2), "+0.0");
        assert_eq!(gain(-3), "-0.1");
    }

    // derived-upstream: the Rock gains (MelomaniaA100.js :15-22, c7d169b) as raw 1/60 dB; the text
    // is our own wording (plan call 5), the tenths are the raw values over six, rounded.
    #[test]
    fn a_preset_is_named_and_custom_bands_say_so() {
        let rock = CambridgeEq {
            slot: EqSlot::User,
            gains: EqGains([84, 288, 66, 24, 84, 48, -102]),
        };
        assert_eq!(
            eq(Some("Melomania A100"), rock),
            "Rock (+1.4 +4.8 +1.1 +0.4 +1.4 +0.8 -1.7 dB)"
        );
        let custom = CambridgeEq {
            slot: EqSlot::User,
            gains: EqGains([6, 0, 0, 0, 0, 0, 0]),
        };
        assert_eq!(
            eq(Some("Melomania A100"), custom),
            "Custom (+0.1 +0.0 +0.0 +0.0 +0.0 +0.0 +0.0 dB)"
        );
        assert!(eq(None, rock).starts_with("Custom ("));
    }

    // synthetic, from plan call 2 (a built-in slot's own gains are not the user bands, so none are
    // shown); slot byte 0x01 as in the built-in fixture (`a100_builtin_eq_derived.txt`). The text is
    // our own wording.
    #[test]
    fn a_builtin_slot_says_the_bands_are_not_in_use() {
        let builtin = CambridgeEq {
            slot: EqSlot::Builtin(1),
            gains: EqGains([0; 7]),
        };
        assert_eq!(
            eq(Some("Melomania A100"), builtin),
            "built-in preset 0x01; the user bands are not in use"
        );
    }
}
