//! What `dcx` prints for Nothing and CMF readings: every value with its freshness, or a dash and
//! the reason it has none (rules A1, A2). Battery and firmware are the generic lines.

use dc_api::nothing::{
    EnhancedBass, NothingAction, NothingControl, NothingCurve, NothingEq, NothingFeature,
    NothingGesture, NothingHosts, NothingNoise, NothingPress, NothingReadings, NothingSetting,
};
use dc_core::{Freshness, ReadError, Reading, WriteState};

use crate::render::{printable, reading, switch, write_state};

/// The Nothing lines of a status block, as (label, text): one per reading the model has.
pub(crate) fn lines(n: &NothingReadings) -> Vec<(String, String)> {
    let switch_line =
        |r: &Reading<WriteState<bool>>| reading(r, |w| write_state(w, |v| switch(*v)));
    let all = [
        ("Model id", Some(reading(&n.model_id, |id| printable(id)))),
        (
            "Noise control",
            shown(n, NothingFeature::Noise, &n.noise_control, |w| {
                reading(w, |w| write_state(w, |v| noise(*v)))
            }),
        ),
        (
            "Personalised ANC",
            shown(
                n,
                NothingFeature::PersonalizedAnc,
                &n.personalized_anc,
                switch_line,
            ),
        ),
        (
            "Equalizer",
            shown(n, NothingFeature::Eq, &n.eq_preset, |r| equalizer(n, r)),
        ),
        (
            "Enhanced bass",
            shown(n, NothingFeature::Bass, &n.enhanced_bass, |w| match w {
                // Not the device's mistake: its levels are not settled on this model.
                Reading::Error(ReadError::InvalidValue { raw, .. })
                    if n.read_only_reason(NothingFeature::Bass).is_some() =>
                {
                    format!("—  unrecognised value (0x{raw:02X})")
                }
                Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_) => {
                    reading(w, |w| write_state(w, |v| bass(*v)))
                }
            }),
        ),
        (
            "Low latency mode",
            shown(n, NothingFeature::Latency, &n.low_latency, switch_line),
        ),
        (
            "In-ear detection",
            shown(n, NothingFeature::InEar, &n.in_ear_detection, switch_line),
        ),
        (
            "Spatial audio",
            shown(n, NothingFeature::Spatial, &n.spatial_audio, switch_line),
        ),
        (
            "Multipoint",
            shown(n, NothingFeature::Multipoint, &n.multipoint, switch_line).map(|text| {
                if n.choices.multipoint_settable || !matches!(n.multipoint, Reading::Value { .. }) {
                    text
                } else {
                    format!("{text}  (read only: this model restarts when it changes)")
                }
            }),
        ),
        (
            "Custom equalizer",
            shown(n, NothingFeature::CustomEq, &n.custom_eq, |r| {
                reading(r, |w| write_state(w, |v| curve(*v)))
            }),
        ),
        (
            "Gestures",
            shown(n, NothingFeature::Gestures, &n.gestures, |r| {
                reading(r, |w| write_state(w, |v| gestures(v)))
            }),
        ),
        (
            "Paired devices",
            shown(n, NothingFeature::PairedDevices, &n.paired_devices, |r| {
                reading(r, hosts)
            }),
        ),
    ];
    all.into_iter()
        .filter_map(|(label, text)| text.map(|t| (label.to_owned(), t)))
        .collect()
}

/// The equalizer preset, or why it has no name.
fn equalizer(n: &NothingReadings, r: &Reading<WriteState<NothingEq>>) -> String {
    match r {
        // Not the device's mistake: some preset numbers have no settled name here.
        Reading::Error(ReadError::InvalidValue { raw, .. }) if !n.choices.eq_off.is_empty() => {
            format!("—  preset number {raw} has no confirmed name on this model yet")
        }
        Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_) => {
            reading(r, |w| write_state(w, |v| eq(*v)))
        }
    }
}

/// The line of a reading, or `None` when the model does not have it (it is `Unsupported`). One that
/// is turned off on this model has a line: it says why.
fn shown<T>(
    n: &NothingReadings,
    feature: NothingFeature,
    r: &Reading<T>,
    show: impl Fn(&Reading<T>) -> String,
) -> Option<String> {
    let missing = matches!(r, Reading::Unsupported { .. }) && n.off_reason(feature).is_none();
    (!missing).then(|| match (r, n.read_only_reason(feature)) {
        (Reading::Value { .. }, Some(why)) => format!("{}  (read only: {why})", show(r)),
        (Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_), _) => show(r),
    })
}

/// The last value the device confirmed for the setting asked for, as `dcx set` words it, with its
/// freshness, or why the reading has none.
pub(crate) fn confirmed_value(
    n: &NothingReadings,
    setting: NothingSetting,
) -> Result<(String, Freshness), String> {
    use crate::confirmed;
    match setting {
        NothingSetting::NoiseControl(_) => confirmed(&n.noise_control, |v| noise(*v)),
        NothingSetting::PersonalizedAnc(_) => confirmed(&n.personalized_anc, |v| switch(*v)),
        NothingSetting::EqPreset(_) => confirmed(&n.eq_preset, |v| eq(*v)),
        NothingSetting::EnhancedBass(_) => confirmed(&n.enhanced_bass, |v| bass(*v)),
        NothingSetting::LowLatency(_) => confirmed(&n.low_latency, |v| switch(*v)),
        NothingSetting::InEarDetection(_) => confirmed(&n.in_ear_detection, |v| switch(*v)),
        NothingSetting::SpatialAudio(_) => confirmed(&n.spatial_audio, |v| switch(*v)),
        NothingSetting::Multipoint(_) => confirmed(&n.multipoint, |v| switch(*v)),
        NothingSetting::CustomEq(_) => confirmed(&n.custom_eq, |v| curve(*v)),
        // Only the press asked for, not the whole table.
        NothingSetting::Gesture(asked) => confirmed(&n.gestures, |table| {
            table
                .iter()
                .find(|g| g.same_press(&asked))
                .map_or_else(|| "not reported".to_owned(), |g| action(g.action))
        }),
    }
}

/// A noise control mode as `dcx set … nothing noise` spells it.
pub(crate) fn noise_word(m: NothingNoise) -> &'static str {
    match m {
        NothingNoise::Off => "off",
        NothingNoise::Transparency => "transparency",
        NothingNoise::NoiseCancelling => "anc",
        NothingNoise::AncLow => "anc-low",
        NothingNoise::AncMid => "anc-mid",
        NothingNoise::AncHigh => "anc-high",
        NothingNoise::AncAdaptive => "adaptive",
    }
}

/// An equalizer preset as `dcx set … nothing eq` spells it.
pub(crate) fn eq_word(p: NothingEq) -> &'static str {
    match p {
        NothingEq::Balanced => "balanced",
        NothingEq::Voice => "voice",
        NothingEq::MoreTreble => "more-treble",
        NothingEq::MoreBass => "more-bass",
        NothingEq::Custom => "custom",
        NothingEq::Advanced => "advanced",
        NothingEq::Dirac => "dirac",
        NothingEq::Pop => "pop",
        NothingEq::Rock => "rock",
        NothingEq::Electronic => "electronic",
        NothingEq::EnhanceVocals => "enhance-vocals",
        NothingEq::Classical => "classical",
    }
}

fn noise(m: NothingNoise) -> String {
    match m {
        NothingNoise::Off => "Off",
        NothingNoise::Transparency => "Transparency",
        NothingNoise::NoiseCancelling => "Noise cancelling",
        NothingNoise::AncLow => "Noise cancelling, low",
        NothingNoise::AncMid => "Noise cancelling, mid",
        NothingNoise::AncHigh => "Noise cancelling, high",
        NothingNoise::AncAdaptive => "Adaptive noise cancelling",
    }
    .to_owned()
}

fn eq(p: NothingEq) -> String {
    match p {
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
    .to_owned()
}

/// "bass +3, mid 0, treble -2 dB".
fn curve(c: NothingCurve) -> String {
    let gain = |db: i8| {
        if db > 0 {
            format!("+{db}")
        } else {
            db.to_string()
        }
    };
    format!(
        "bass {}, mid {}, treble {} dB",
        gain(c.bass),
        gain(c.mid),
        gain(c.treble)
    )
}

/// What is pressed, as `dcx set … nothing gesture` spells it.
pub(crate) fn control(c: NothingControl) -> &'static str {
    match c {
        NothingControl::Left => "left",
        NothingControl::Right => "right",
        NothingControl::CaseDial => "case-dial",
        NothingControl::CaseDialInCall => "case-dial-in-call",
        NothingControl::Wheel => "wheel",
        NothingControl::Button => "button",
    }
}

/// How it is pressed, as `dcx set … nothing gesture` spells it.
pub(crate) fn press(p: NothingPress) -> &'static str {
    match p {
        NothingPress::Single => "single",
        NothingPress::Double => "double",
        NothingPress::Triple => "triple",
        NothingPress::Hold => "hold",
        NothingPress::DoubleHold => "double-hold",
        NothingPress::Rotate => "rotate",
    }
}

/// What a press does, as `dcx set … nothing gesture` spells it.
pub(crate) fn action(a: NothingAction) -> String {
    match a {
        NothingAction::None => "none",
        NothingAction::PlayPause => "play-pause",
        NothingAction::Previous => "previous-track",
        NothingAction::Next => "next-track",
        NothingAction::NoiseCycle => "noise-control-cycle",
        NothingAction::NoiseAncOff => "noise-cancelling-off",
        NothingAction::NoiseTransparencyOff => "transparency-off",
        NothingAction::NoiseAncTransparency => "noise-cancelling-transparency",
        NothingAction::Assistant => "voice-assistant",
        NothingAction::LowLatency => "low-latency",
        NothingAction::VolumeUp => "volume-up",
        NothingAction::VolumeDown => "volume-down",
        NothingAction::Volume => "volume",
        NothingAction::MuteMic | NothingAction::MuteMicButton => "mute-microphone",
        NothingAction::HangUp => "hang-up",
        NothingAction::Spatial => "spatial-audio",
        NothingAction::News => "news",
        NothingAction::ChannelHop => "channel-hop",
        NothingAction::EssentialSpace => "essential-space",
        NothingAction::NextEqPreset => "next-equalizer-preset",
        NothingAction::Unknown(raw) => return format!("unknown ({raw})"),
    }
    .to_owned()
}

/// "left double: next-track, left hold: none".
fn gestures(table: &[NothingGesture]) -> String {
    let list: Vec<String> = table
        .iter()
        .map(|g| {
            format!(
                "{} {}: {}",
                control(g.control),
                press(g.press),
                action(g.action)
            )
        })
        .collect();
    list.join(", ")
}

/// The paired devices by name, each with what is known of its link.
fn hosts(hosts: &NothingHosts) -> String {
    let mut list: Vec<String> = hosts
        .list
        .iter()
        .map(|h| {
            let name = printable(&h.name);
            match (h.this_computer, h.connected) {
                (true, _) => format!("{name} (this computer)"),
                (false, Some(true)) => format!("{name} (connected)"),
                (false, Some(false)) => format!("{name} (not connected)"),
                (false, None) => name,
            }
        })
        .collect();
    if hosts.more {
        list.push("more not listed".to_owned());
    }
    if list.is_empty() {
        "none".to_owned()
    } else {
        list.join(", ")
    }
}

/// "Off", or "On, level 3".
fn bass(b: EnhancedBass) -> String {
    if b.enabled {
        format!("On, level {}", b.level)
    } else {
        "Off".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use dc_api::nothing::NothingHost;

    use super::*;

    // Rule D5: a paired device's name comes from the headset and is untrusted. The input is made
    // up; U+FFFD is `printable`'s own replacement (its doc comment).
    #[test]
    fn a_paired_device_name_cannot_control_the_terminal() {
        let host = |name: &str, this_computer, connected| NothingHost {
            name: name.to_owned(),
            this_computer,
            connected,
        };
        let list = NothingHosts {
            list: vec![
                host("Desk\u{1b}[2J", true, Some(true)),
                host("Phone", false, None),
            ],
            more: true,
        };
        assert_eq!(
            hosts(&list),
            "Desk\u{fffd}[2J (this computer), Phone, more not listed"
        );
    }

    // The byte 05 is a level in one client and none in two others (docs/nothing-id-audit.md).
    #[test]
    fn a_bass_level_without_a_settled_meaning_is_unrecognised() {
        let mut s = dc_api::testing::nothing_snapshot("Pocket Buds", 0xB185).unwrap();
        let n = s.nothing.as_mut().unwrap();
        n.enhanced_bass = Reading::Error(ReadError::InvalidValue {
            what: "enhanced bass",
            raw: 5,
        });
        let lines = lines(n);
        let bass = lines.iter().find(|(label, _)| label == "Enhanced bass");
        assert_eq!(bass.unwrap().1, "\u{2014}  unrecognised value (0x05)");
    }

    #[test]
    fn a_curve_shows_its_signs() {
        assert_eq!(
            curve(NothingCurve {
                bass: 3,
                mid: 0,
                treble: -2
            }),
            "bass +3, mid 0, treble -2 dB"
        );
    }
}
