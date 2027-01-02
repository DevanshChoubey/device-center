//! What `dcx` prints for OPPO-family readings: every value with its freshness, or a dash and the
//! reason it has none (rules A1, A2). Labels are stable so `watch` can print only what changed.

use dc_api::DeviceSnapshot;
use dc_api::oppo::{
    AncLevel, CUSTOM_EQ_UNTRIED, CustomPreset, Host, HostState, NoiseMode, OppoEqPreset,
    OppoReadings, OppoSetting, Side, Tones,
};
use dc_core::{Freshness, Reading, WriteState};

use crate::render::{printable, reading, switch, write_state};

/// The line of earbuds that have not said which model they are and are recognised by their name: the
/// model, and what can be changed. None for every other device.
pub(crate) fn by_name(s: &DeviceSnapshot) -> Vec<(String, String)> {
    dc_api::oppo::recognised_by_name(s)
        .map(|model| {
            let what = if dc_api::oppo::changed_by_name(s).is_some() {
                "only settings the earbuds have reported can be changed"
            } else {
                "changes are off until the earbuds say which model they are"
            };
            (
                "Recognised by name".to_owned(),
                format!("{}; {what}", model.label()),
            )
        })
        .into_iter()
        .collect()
}

/// That nobody is known to have tried a change the app and `dcx` offer on this model. None for every
/// other device.
pub(crate) fn not_tried(s: &DeviceSnapshot) -> Vec<(String, String)> {
    let Some(model) = dc_api::oppo::model(s) else {
        return Vec::new();
    };
    let settings = dc_api::oppo::settings_not_tried(model);
    let gestures = dc_api::oppo::gestures_not_tried(model);
    [("Settings", settings), ("Gestures", gestures)]
        .into_iter()
        .filter_map(|(label, text)| Some((label.to_owned(), text?)))
        .collect()
}

/// The one bass level and the three, of which a model has one form.
fn bass_lines(o: &OppoReadings) -> [(String, String); 2] {
    let three = |w: &WriteState<Tones>| {
        write_state(w, |t| {
            format!("low {}, middle {}, high {}", t.low, t.middle, t.high)
        })
    };
    [
        (
            "Bass level".to_owned(),
            reading(&o.bass_level, |w| write_state(w, ToString::to_string)),
        ),
        (
            "Dynamic bass levels".to_owned(),
            reading(&o.bass_tones, three),
        ),
    ]
}

/// The OPPO lines of a status block, as (label, text).
pub(crate) fn lines(o: &OppoReadings) -> Vec<(String, String)> {
    let setting = |label: &str, text: String| (label.to_owned(), text);
    let switch_line =
        |r: &Reading<WriteState<bool>>| reading(r, |w| write_state(w, |v| switch(*v)));
    let [level, tones] = bass_lines(o);
    let mut lines = vec![
        setting(
            "Noise control",
            reading(&o.noise_control, |w| write_state(w, |v| noise_mode(*v))),
        ),
        setting(
            "EQ preset",
            reading(&o.eq_preset, |w| write_state(w, |v| eq_preset(*v))),
        ),
        level,
        tones,
        setting("In-ear detection", switch_line(&o.in_ear_detection)),
        setting("Game mode", switch_line(&o.game_mode)),
        setting("Dual connection", switch_line(&o.dual_connection)),
        setting("Wind noise reduction", switch_line(&o.wind_noise)),
        setting("Vocal enhancement", switch_line(&o.vocal_enhancement)),
        setting("Spatial audio", switch_line(&o.spatial_audio)),
        setting("High-res audio", switch_line(&o.high_res)),
        setting("Dynamic bass", switch_line(&o.dynamic_bass)),
        setting("Auto answer", switch_line(&o.auto_answer)),
        setting("Hearing profile", switch_line(&o.hearing_profile)),
        setting(
            "Custom EQ",
            reading(&o.custom_eq, |presets| custom_count(presets.len())),
        ),
    ];
    // What a person has to send us so that the mode can be added.
    if !o.noise_unread.is_empty() {
        let bytes: Vec<String> = o.noise_unread.iter().map(|b| format!("{b:02x}")).collect();
        lines.insert(
            1,
            setting(
                "Noise control, as sent",
                format!("{} (hex)", bytes.join(" ")),
            ),
        );
    }
    lines.extend(curve_lines(o));
    lines.push(setting(
        "Dual connection devices",
        reading(&o.hosts, |hosts| host_count(hosts.len())),
    ));
    // One line per device the earbuds listed, in their order, with the list's freshness.
    if let Reading::Value { value, freshness } = &o.hosts {
        for (n, host) in (1_usize..).zip(value) {
            lines.push((
                format!("Dual connection device {n}"),
                format!(
                    "{}  {}",
                    host_line(host),
                    crate::render::freshness(*freshness)
                ),
            ));
        }
    }
    for (side, gesture, r) in o.gestures.all() {
        let side = match side {
            Side::Left => "Left",
            Side::Right => "Right",
        };
        let label = format!("{side} {}", gesture.name());
        lines.push((label, reading(r, |w| write_state(w, |v| v.name()))));
    }
    lines
}

/// The last value the device confirmed for the setting asked for, as `dcx set` words it, with its
/// freshness, or why the reading has none.
pub(crate) fn confirmed_value(
    o: &OppoReadings,
    setting: OppoSetting,
) -> Result<(String, Freshness), String> {
    use crate::confirmed;
    match setting {
        OppoSetting::NoiseControl(_) => confirmed(&o.noise_control, |v| noise_mode(*v)),
        OppoSetting::EqPreset(_) => confirmed(&o.eq_preset, |v| eq_preset(*v)),
        OppoSetting::BassLevel(_) => confirmed(&o.bass_level, ToString::to_string),
        OppoSetting::BassTone(tone, _) => confirmed(&o.bass_tones, |t| t.of(tone).to_string()),
        OppoSetting::Switch(feature, _) => confirmed(o.switch(feature), |v| switch(*v)),
        OppoSetting::Gesture(side, gesture, _) => {
            confirmed(o.gestures.get(side, gesture), |v| v.name())
        }
        // No reading: only the acknowledgement says it was taken.
        OppoSetting::Find(_) => Err(FIND_NO_READING.to_owned()),
        // What the list says now.
        OppoSetting::CustomEq(curve) => match &o.custom_eq {
            Reading::Value { value, freshness } => value
                .iter()
                .find(|p| p.id == curve.preset())
                .map(|p| (custom_preset(p), *freshness))
                .ok_or_else(|| format!("no custom preset {}", curve.preset())),
            Reading::Unsupported { reason } => Err(reason.clone()),
            Reading::Error(_) => Err(reading(&o.custom_eq, |_| String::new())),
        },
    }
}

/// Why `dcx set` cannot show a value of find my earbuds after no acknowledgement.
const FIND_NO_READING: &str =
    "the earbuds did not acknowledge it and report no state for it; it is not sent again";

fn host_count(n: usize) -> String {
    match n {
        0 => "no device".to_owned(),
        1 => "1 device".to_owned(),
        n => format!("{n} devices"),
    }
}

/// A device of the dual connection list as the earbuds reported it: its name (the device's text,
/// rule D5), its state, and the flags that are set.
fn host_line(h: &Host) -> String {
    let state = match h.state {
        HostState::Connected => "connected".to_owned(),
        HostState::NotConnected => "not connected".to_owned(),
        HostState::Unknown(raw) => format!("state {raw:#04x}"),
    };
    let mut parts = vec![format!("\"{}\"", printable(&h.name)), state];
    if h.this_device {
        parts.push("this computer".to_owned());
    }
    if h.main_audio {
        parts.push("main audio".to_owned());
    }
    if h.playing {
        parts.push("playing".to_owned());
    }
    parts.join(", ")
}

fn custom_count(n: usize) -> String {
    match n {
        0 => "no custom preset".to_owned(),
        1 => "1 custom preset".to_owned(),
        n => format!("{n} custom presets"),
    }
}

/// One line per preset the earbuds reported, with the list's freshness, each followed by the curve
/// kept from before the first change; then that nobody has tried a change.
fn curve_lines(o: &OppoReadings) -> Vec<(String, String)> {
    let mut lines = Vec::new();
    let Reading::Value { value, freshness } = &o.custom_eq else {
        return lines;
    };
    for preset in value {
        lines.push((
            format!("Custom EQ {}", preset.id),
            format!(
                "{}  {}",
                custom_preset(preset),
                crate::render::freshness(*freshness)
            ),
        ));
        if let Some(line) = before_line(o, preset) {
            lines.push((format!("Custom EQ {} before", preset.id), line));
        }
    }
    if !value.is_empty() {
        lines.push(("Custom EQ changes".to_owned(), CUSTOM_EQ_UNTRIED.to_owned()));
    }
    lines
}

/// The curve `preset` had before this app first changed it, with the command that puts it back;
/// `None` where nothing is kept for it or it has those gains now.
fn before_line(o: &OppoReadings, preset: &CustomPreset) -> Option<String> {
    let old = o.custom_before.iter().find(|c| c.preset() == preset.id)?;
    let now = preset.bands.iter().map(|b| b.gain);
    if old.gains().len() != preset.bands.len() || now.eq(old.gains().iter().copied()) {
        return None;
    }
    let gains: Vec<String> = old.gains().iter().map(ToString::to_string).collect();
    let gains = gains.join(" ");
    Some(format!(
        "{gains}  (put back: dcx set <device> oppo eq-custom {} {gains} --back)",
        preset.id
    ))
}

/// A custom preset as the earbuds reported it: name, whether it is selected, the range of a gain in
/// the earbuds' own steps (not decibels: no source says one step is one decibel), and each band.
fn custom_preset(p: &CustomPreset) -> String {
    let bands: Vec<String> = p
        .bands
        .iter()
        .map(|b| format!("{} Hz {:+}", b.hz, b.gain))
        .collect();
    let selected = if p.selected { ", selected" } else { "" };
    // The name is the device's text (rule D5).
    format!(
        "\"{}\"{selected}, steps {} to {}: {}",
        printable(&p.name),
        p.min,
        p.max,
        bands.join(", ")
    )
}

fn noise_mode(m: NoiseMode) -> String {
    match m {
        NoiseMode::Off => "off".to_owned(),
        NoiseMode::Transparency => "transparency".to_owned(),
        NoiseMode::Adaptive => "adaptive".to_owned(),
        NoiseMode::NoiseCancelling { level: None } => "noise cancelling".to_owned(),
        NoiseMode::NoiseCancelling { level: Some(l) } => {
            let level = match l {
                AncLevel::Auto => "auto",
                AncLevel::Low => "low",
                AncLevel::Mid => "mid",
                AncLevel::High => "high",
            };
            format!("noise cancelling, {level}")
        }
    }
}

fn eq_preset(p: OppoEqPreset) -> String {
    match p {
        OppoEqPreset::Balanced => "balanced".to_owned(),
        OppoEqPreset::DeepBass => "deep bass".to_owned(),
        OppoEqPreset::Vocal => "vocal".to_owned(),
        OppoEqPreset::ClearBass => "clear bass".to_owned(),
        OppoEqPreset::Bass => "bass".to_owned(),
        OppoEqPreset::Bold => "bold".to_owned(),
        OppoEqPreset::UltimateSound => "ultimate sound".to_owned(),
        OppoEqPreset::HdClarity => "HD clarity".to_owned(),
        OppoEqPreset::ThunderingBass => "thundering bass".to_owned(),
        OppoEqPreset::Dynaudio => "Dynaudio featured".to_owned(),
        OppoEqPreset::BassBoost => "bass boost".to_owned(),
        OppoEqPreset::NaturalInspiration => "Natural Inspiration".to_owned(),
        OppoEqPreset::Classic => "classic".to_owned(),
        OppoEqPreset::DynamicBass => "dynamic bass".to_owned(),
        OppoEqPreset::Clear => "clear".to_owned(),
        OppoEqPreset::Vibrant => "vibrant".to_owned(),
        OppoEqPreset::CrispHighs => "crisp highs".to_owned(),
        OppoEqPreset::DynaudioOriginal => "Dynaudio original sound".to_owned(),
        OppoEqPreset::DynaudioHighRes => "Dynaudio high-resolution".to_owned(),
        OppoEqPreset::Default => "default".to_owned(),
        OppoEqPreset::DynaudioSimpleClear => "Dynaudio Simple & Clear".to_owned(),
        OppoEqPreset::DynaudioWarmSoft => "Dynaudio Warm & Soft".to_owned(),
        OppoEqPreset::Gentle => "gentle".to_owned(),
        OppoEqPreset::RenoDawn => "Reno Featured (Dawn)".to_owned(),
        OppoEqPreset::RenoSunriseGlow => "Reno Featured (Sunrise Glow)".to_owned(),
        OppoEqPreset::RenoPurpleGalaxy => "Reno Featured (Purple Galaxy)".to_owned(),
        OppoEqPreset::GalacticMonologue => "Galactic Monologue".to_owned(),
        OppoEqPreset::Unknown(id) => format!("preset {id} (no name known)"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unsupported<T>() -> Reading<T> {
        Reading::Unsupported {
            reason: "not in the model table".to_owned(),
        }
    }

    fn all_not_connected() -> OppoReadings {
        fn e<T>() -> Reading<T> {
            Reading::Error(dc_core::ReadError::NotConnected)
        }
        OppoReadings {
            noise_control: e(),
            eq_preset: e(),
            bass_level: e(),
            bass_tones: e(),
            bass_range: None,
            in_ear_detection: e(),
            game_mode: e(),
            dual_connection: e(),
            wind_noise: e(),
            vocal_enhancement: e(),
            spatial_audio: e(),
            high_res: e(),
            dynamic_bass: e(),
            auto_answer: e(),
            hearing_profile: e(),
            custom_eq: e(),
            custom_before: Vec::new(),
            hosts: e(),
            gestures: dc_api::oppo::OppoGestures::each(|_, _| e()),
            product_id: None,
            by_name: None,
            silent_link: false,
            noise_unread: Vec::new(),
            link_switches: Vec::new(),
            find: dc_api::FindSound::Quiet,
        }
    }

    #[test]
    fn oppo_status_lines() {
        let mut o = all_not_connected();
        o.noise_control = Reading::Value {
            value: WriteState::Confirmed(NoiseMode::Adaptive),
            freshness: Freshness::Snapshot {
                read_at: dc_core::Timestamp::from_millis(1),
            },
        };
        let lines = lines(&o);
        let labels: Vec<&str> = lines.iter().map(|(l, _)| l.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Noise control",
                "EQ preset",
                "Bass level",
                "Dynamic bass levels",
                "In-ear detection",
                "Game mode",
                "Dual connection",
                "Wind noise reduction",
                "Vocal enhancement",
                "Spatial audio",
                "High-res audio",
                "Dynamic bass",
                "Auto answer",
                "Hearing profile",
                "Custom EQ",
                "Dual connection devices",
                "Left single tap",
                "Left double tap",
                "Left triple tap",
                "Left long press",
                "Right single tap",
                "Right double tap",
                "Right triple tap",
                "Right long press",
            ]
        );
        assert!(lines[0].1.starts_with("adaptive"), "{:?}", lines[0]);
        // an unread value is a dash and a reason, never a default
        assert!(lines[1].1.starts_with("—  "), "{:?}", lines[1]);
    }

    // The Custom1 list of derived-private: PN-OPPO-376 (one preset, id 4, `FA 06`, six bands), and
    // A curve kept from before the first change is listed with the command that puts it back, and only while it differs.
    #[test]
    fn the_curve_from_before_is_listed_with_its_way_back() {
        use dc_api::oppo::{CustomBand, CustomCurve};
        let preset = CustomPreset {
            id: 4,
            name: "Gym".to_owned(),
            selected: true,
            min: -6,
            max: 6,
            bands: vec![CustomBand { hz: 62, gain: 3 }],
        };
        let mut o = all_not_connected();
        o.custom_before = vec![CustomCurve::new(4, &[-2]).unwrap()];
        assert_eq!(
            before_line(&o, &preset).unwrap(),
            "-2  (put back: dcx set <device> oppo eq-custom 4 -2 --back)"
        );
        o.custom_before = vec![CustomCurve::new(4, &[3]).unwrap()];
        assert_eq!(before_line(&o, &preset), None);
        o.custom_before.clear();
        assert_eq!(before_line(&o, &preset), None);
    }

    // a hearing profile reported off.
    #[test]
    fn custom_eq_and_hearing_lines_show_what_the_earbuds_reported() {
        use dc_api::oppo::{CustomBand, CustomCurve};
        let at = Freshness::Snapshot {
            read_at: dc_core::Timestamp::from_millis(1),
        };
        let mut o = all_not_connected();
        let band = |hz, gain| CustomBand { hz, gain };
        o.custom_eq = Reading::Value {
            value: vec![CustomPreset {
                id: 4,
                name: "Custom1".to_owned(),
                selected: false,
                min: -6,
                max: 6,
                bands: vec![
                    band(62, -6),
                    band(250, 0),
                    band(1000, 2),
                    band(4000, 0),
                    band(8000, 0),
                    band(16000, 6),
                ],
            }],
            freshness: at,
        };
        o.hearing_profile = Reading::Value {
            value: WriteState::Confirmed(false),
            freshness: at,
        };
        let lines = lines(&o);
        let line = |label: &str| lines.iter().find(|(l, _)| l == label).unwrap().1.clone();
        assert!(line("Hearing profile").starts_with("Off  "), "{lines:?}");
        assert!(
            line("Custom EQ").starts_with("1 custom preset  "),
            "{lines:?}"
        );
        assert!(
            line("Custom EQ 4").starts_with(
                "\"Custom1\", steps -6 to 6: 62 Hz -6, 250 Hz +0, 1000 Hz +2, 4000 Hz +0, \
                 8000 Hz +0, 16000 Hz +6  read "
            ),
            "{lines:?}"
        );
        // `dcx set` of a curve shows the list as it is: nothing was written.
        let curve = CustomCurve::new(4, &[0; 6]).unwrap();
        let got = confirmed_value(&o, OppoSetting::CustomEq(curve));
        assert!(
            matches!(got, Ok((ref v, _)) if v.starts_with("\"Custom1\"")),
            "{got:?}"
        );
        // Not read: a dash and the reason, never an empty list.
        o.custom_eq = unsupported();
        assert_eq!(
            lines_of(&o, "Custom EQ"),
            ["—  not in the model table".to_owned()]
        );
    }

    // Rule D5: a preset name is the device's text; an escape or a line break in it never reaches the
    // terminal (synthetic name).
    #[test]
    fn a_custom_preset_name_is_printed_without_control_characters() {
        use dc_api::oppo::{CustomBand, CustomCurve};
        let mut o = all_not_connected();
        o.custom_eq = Reading::Value {
            value: vec![CustomPreset {
                id: 4,
                name: "A\u{1b}[31m\nB".to_owned(),
                selected: false,
                min: -6,
                max: 6,
                bands: vec![CustomBand { hz: 62, gain: 0 }],
            }],
            freshness: Freshness::Snapshot {
                read_at: dc_core::Timestamp::from_millis(1),
            },
        };
        let shown = lines_of(&o, "Custom EQ 4");
        assert_eq!(shown.len(), 1);
        assert!(
            shown[0].starts_with("\"A\u{fffd}[31m\u{fffd}B\""),
            "{shown:?}"
        );
        let curve = CustomCurve::new(4, &[0]).unwrap();
        let Ok((v, _)) = confirmed_value(&o, OppoSetting::CustomEq(curve)) else {
            panic!("no value");
        };
        assert!(!v.chars().any(char::is_control), "{v:?}");
    }

    // The dual connection list as the earbuds report it (layout derived-private: PN-OPPO-415 to
    // PN-OPPO-417; synthetic names): a count, then one line per device with its state and flags.
    // A name is the device's text (rule D5): an escape or a line break never reaches the terminal.
    #[test]
    fn dual_connection_devices_are_shown_as_reported() {
        use dc_api::oppo::{Host, HostState};
        let host = |name: &str, state, this_device, main_audio, playing| Host {
            name: name.to_owned(),
            state,
            this_device,
            main_audio,
            playing,
        };
        let mut o = all_not_connected();
        o.hosts = Reading::Value {
            value: vec![
                host("Desk Laptop", HostState::Connected, true, true, true),
                host(
                    "Pocket\u{1b}[31m\nPhone",
                    HostState::NotConnected,
                    false,
                    false,
                    false,
                ),
                host("Studio Cans", HostState::Unknown(0x01), false, false, false),
            ],
            freshness: Freshness::Snapshot {
                read_at: dc_core::Timestamp::from_millis(1),
            },
        };
        let shown = lines_of(&o, "Dual connection device");
        assert_eq!(shown.len(), 4, "{shown:?}");
        assert!(shown[0].starts_with("3 devices  read "), "{shown:?}");
        assert!(
            shown[1].starts_with(
                "\"Desk Laptop\", connected, this computer, main audio, playing  read "
            ),
            "{shown:?}"
        );
        assert!(
            shown[2].starts_with("\"Pocket\u{fffd}[31m\u{fffd}Phone\", not connected  read "),
            "{shown:?}"
        );
        assert!(
            shown[3].starts_with("\"Studio Cans\", state 0x01  read "),
            "{shown:?}"
        );
        assert!(!shown.iter().any(|l| l.chars().any(char::is_control)));
        // Not read: a dash and the reason, never an empty list.
        o.hosts = unsupported();
        assert_eq!(
            lines_of(&o, "Dual connection device"),
            ["—  not in the model table".to_owned()]
        );
    }

    fn lines_of(o: &OppoReadings, prefix: &str) -> Vec<String> {
        lines(o)
            .into_iter()
            .filter(|(l, _)| l.starts_with(prefix))
            .map(|(_, t)| t)
            .collect()
    }

    // derived-private: PN-OPPO-249 (`11` is game mode; `04` has no known name outside the OnePlus
    // Buds and Buds Z).
    #[test]
    fn gesture_lines_show_what_the_earbuds_reported() {
        use dc_api::oppo::{Gesture, GestureAction, Side};
        let mut o = all_not_connected();
        let read = |action| Reading::Value {
            value: WriteState::Confirmed(action),
            freshness: Freshness::Snapshot {
                read_at: dc_core::Timestamp::from_millis(1),
            },
        };
        o.gestures.left.double_tap = read(GestureAction::GameMode);
        o.gestures.right.long_press = read(GestureAction::Unknown(0x04));
        o.gestures.right.single_tap = unsupported();
        let lines = lines(&o);
        let line = |label: &str| lines.iter().find(|(l, _)| l == label).unwrap().1.clone();
        assert!(
            line("Left double tap").starts_with("game mode"),
            "{lines:?}"
        );
        assert!(
            line("Right long press").starts_with("function 0x04"),
            "{lines:?}"
        );
        assert_eq!(line("Right single tap"), "—  not in the model table");
        assert!(line("Left single tap").starts_with("—  "), "{lines:?}");
        let got = confirmed_value(
            &o,
            dc_api::oppo::OppoSetting::Gesture(Side::Left, Gesture::DoubleTap, GestureAction::None),
        );
        assert!(matches!(got, Ok((ref v, _)) if v == "game mode"), "{got:?}");
    }

    #[test]
    fn not_confirmed_names_oppo_setting() {
        let o = all_not_connected();
        let got = confirmed_value(&o, OppoSetting::BassLevel(2));
        assert!(got.is_err(), "{got:?}");
    }

    // our rule A1: a speaker is named, is not called earbuds, and says once why it has no battery
    // and no settings. The name is derived-private: PN-OPPO-153.
    #[test]
    fn a_realme_speaker_is_recognised_and_not_supported() {
        use dc_core::{Brand, DeviceClass, DeviceId, LinkState, Timestamp};
        let why = dc_api::oppo::SPEAKER_NOT_SUPPORTED;
        let mut s = dc_api::DeviceSnapshot::not_connected(
            DeviceId::from_bytes([0xab; 16]),
            Some("Studio Cans".to_owned()),
            Some("Cobble Speaker"),
            Some(DeviceClass::Other),
        );
        s.link = LinkState::Connected {
            since: Timestamp::from_millis(0),
        };
        s.brand = Some(Brand::Realme);
        s.settings = dc_api::SettingsSupport::NotSupported;
        // Every reading of a speaker has this reason; one line stands for them all.
        s.oppo = Some(Box::new(OppoReadings {
            noise_control: Reading::Unsupported {
                reason: why.to_owned(),
            },
            ..all_not_connected()
        }));
        assert_eq!(
            crate::render::device(&s),
            "Studio Cans (Realme Cobble Speaker)"
        );
        let lines = crate::render::status_lines(&s);
        for label in ["Battery", "Settings"] {
            let found: Vec<&str> = lines
                .iter()
                .filter(|(l, _)| l == label)
                .map(|(_, text)| text.as_str())
                .collect();
            assert_eq!(found, [format!("\u{2014}  {why}")], "{label}");
        }
        assert!(!lines.iter().any(|(l, _)| l == "Noise control"));
        assert!(
            crate::render::busy(&s)
                .starts_with("Another app is using the device's control channel")
        );
    }

    #[test]
    fn a_recognised_oppo_family_model_shows_its_brand() {
        use dc_core::{Brand, DeviceId};
        let mut s = dc_api::DeviceSnapshot::not_connected(
            DeviceId::from_bytes([0xab; 16]),
            Some("Studio Cans".to_owned()),
            Some("Buds Air 7"),
            None,
        );
        s.brand = Some(Brand::Realme);
        s.oppo = Some(Box::new(all_not_connected()));
        assert_eq!(crate::render::device(&s), "Studio Cans (Realme Buds Air 7)");
        assert!(crate::render::busy(&s).starts_with("Another app is using the earbuds"));
    }

    // derived-private: PN-OPPO-48 (the brand is written `OPPO`) and PN-OPPO-71 (`OPPO Enco X`).
    #[test]
    fn an_oppo_brand_model_shows_its_brand() {
        use dc_core::{Brand, DeviceId};
        let mut s = dc_api::DeviceSnapshot::not_connected(
            DeviceId::from_bytes([0xab; 16]),
            Some("Studio Cans".to_owned()),
            Some("Enco X"),
            None,
        );
        s.brand = Some(Brand::Oppo);
        s.oppo = Some(Box::new(all_not_connected()));
        assert_eq!(crate::render::device(&s), "Studio Cans (OPPO Enco X)");
    }

    // derived-private: PN-OPPO-155 (the brand word is written `DIZO`, as in `DIZO GoPods`).
    #[test]
    fn a_dizo_brand_model_shows_its_brand() {
        use dc_core::{Brand, DeviceId};
        let mut s = dc_api::DeviceSnapshot::not_connected(
            DeviceId::from_bytes([0xab; 16]),
            Some("Studio Cans".to_owned()),
            Some("GoPods"),
            None,
        );
        s.brand = Some(Brand::Dizo);
        s.oppo = Some(Box::new(all_not_connected()));
        assert_eq!(crate::render::device(&s), "Studio Cans (DIZO GoPods)");
    }

    // The earbuds name their model a moment after they connect. Until then nothing says it is not recognised.
    #[test]
    fn a_model_still_being_read_is_not_called_unrecognised() {
        use dc_core::{DeviceId, LinkState, ReadError, Timestamp};
        let mut s = dc_api::DeviceSnapshot::not_connected(
            DeviceId::from_bytes([0xab; 16]),
            Some("Studio Cans".to_owned()),
            Some(dc_api::oppo::FAMILY_LABEL),
            None,
        );
        s.link = LinkState::Connected {
            since: Timestamp::from_millis(1),
        };
        let mut o = all_not_connected();
        for (reading, text) in [
            (Reading::Error(ReadError::NotReadYet), ReadError::NotReadYet),
            (Reading::Error(ReadError::NoReply), ReadError::NoReply),
            (unsupported(), ReadError::ModelNotRecognised),
        ] {
            o.noise_control = reading;
            s.oppo = Some(Box::new(o.clone()));
            let lines = crate::render::status_lines(&s);
            assert_eq!(lines[0], ("Battery".to_owned(), format!("—  {text}")));
        }
    }

    // An OPPO-family device whose model is not known (not in the table, or the product id was
    // never answered) has no battery parts to wait for: `status` must settle on it.
    #[test]
    fn a_connected_oppo_device_with_no_model_settles() {
        use dc_core::{DeviceId, LinkState, Timestamp};
        let mut s = dc_api::DeviceSnapshot::not_connected(
            DeviceId::from_bytes([0xab; 16]),
            Some("Studio Cans".to_owned()),
            Some(dc_api::oppo::FAMILY_LABEL),
            None,
        );
        s.link = LinkState::Connected {
            since: Timestamp::from_millis(1),
        };
        // as the session leaves them: the Sony readings unsupported, the firmware answered
        s.listening = unsupported();
        s.equalizer = unsupported();
        s.firmware = Reading::Error(dc_core::ReadError::NoReply);
        s.oppo = Some(Box::new(OppoReadings {
            noise_control: unsupported(),
            eq_preset: unsupported(),
            bass_level: unsupported(),
            bass_tones: unsupported(),
            bass_range: None,
            in_ear_detection: unsupported(),
            game_mode: unsupported(),
            dual_connection: unsupported(),
            wind_noise: unsupported(),
            vocal_enhancement: unsupported(),
            spatial_audio: unsupported(),
            high_res: unsupported(),
            dynamic_bass: unsupported(),
            auto_answer: unsupported(),
            hearing_profile: unsupported(),
            custom_eq: unsupported(),
            custom_before: Vec::new(),
            hosts: unsupported(),
            gestures: dc_api::oppo::OppoGestures::each(|_, _| unsupported()),
            product_id: None,
            by_name: None,
            silent_link: false,
            noise_unread: Vec::new(),
            link_switches: Vec::new(),
            find: dc_api::FindSound::Quiet,
        }));
        assert!(crate::select::settled(&s));
        let lines = crate::render::status_lines(&s);
        assert_eq!(
            lines.first(),
            Some(&(
                "Battery".to_owned(),
                "—  this device's model is not recognised".to_owned()
            ))
        );
    }

    // Issue 207: the CLI says what the app's page says, once, and only while it is so.
    #[test]
    fn earbuds_known_by_name_say_what_can_be_changed() {
        use dc_core::DeviceId;
        let mut s = dc_api::DeviceSnapshot::not_connected(
            DeviceId::from_bytes([0xab; 16]),
            Some("OnePlus Nord Buds 4".to_owned()),
            Some(dc_api::oppo::FAMILY_LABEL),
            None,
        );
        let mut o = all_not_connected();
        s.oppo = Some(Box::new(o.clone()));
        let label = "Recognised by name";
        let line = |s: &dc_api::DeviceSnapshot| {
            crate::render::status_lines(s)
                .into_iter()
                .find(|(l, _)| l == label)
                .map(|(_, text)| text)
        };
        assert_eq!(line(&s), None);
        o.by_name = Some(0x06_7014);
        s.oppo = Some(Box::new(o));
        assert_eq!(
            line(&s).as_deref(),
            Some("OnePlus Nord Buds 4; only settings the earbuds have reported can be changed")
        );
        // A model no owner has confirmed (docs/oppo-id-audit.md: OnePlus Buds Ace 3, 066414).
        s.oppo.as_mut().unwrap().by_name = Some(0x06_6414);
        assert_eq!(
            line(&s).as_deref(),
            Some("OnePlus Buds Ace 3; changes are off until the earbuds say which model they are")
        );
        s.oppo.as_mut().unwrap().by_name = Some(0x06_7014);
        s.brand = Some(dc_core::Brand::OnePlus);
        s.model = Some("Nord Buds 4");
        assert_eq!(line(&s), None);
    }

    // A mode this app does not know: the bytes as they came, for the person to send us.
    #[test]
    fn a_noise_report_that_cannot_be_read_is_shown_as_sent() {
        let mut o = all_not_connected();
        let label = "Noise control, as sent";
        assert!(lines(&o).iter().all(|(l, _)| l != label));
        o.noise_unread = vec![0x00, 0x01, 0x01, 0x01];
        assert_eq!(
            lines(&o)[1],
            (label.to_owned(), "00 01 01 01 (hex)".to_owned())
        );
    }

    #[test]
    fn noise_words() {
        assert_eq!(
            noise_mode(NoiseMode::NoiseCancelling {
                level: Some(AncLevel::Mid)
            }),
            "noise cancelling, mid"
        );
        assert_eq!(
            eq_preset(OppoEqPreset::Unknown(9)),
            // Local wording: a model's list can hold a preset without a name (Nord Buds 3 Pro, T01).
            "preset 9 (no name known)"
        );
    }

    // Two public sources open the gestures of the OPPO Enco Air, and neither says that somebody tried one there; an
    // owner did on the OnePlus Buds 4.
    #[test]
    fn status_says_what_nobody_is_known_to_have_tried() {
        let of = |brand, model| {
            let mut s = DeviceSnapshot::not_connected(
                dc_core::DeviceId::from_bytes([1; 16]),
                Some("Studio Cans".to_owned()),
                Some(model),
                None,
            );
            s.brand = Some(brand);
            s.oppo = Some(Box::new(all_not_connected()));
            s
        };
        let said = not_tried(&of(dc_core::Brand::Oppo, "Enco Air"));
        assert_eq!(
            said,
            [(
                "Gestures".to_owned(),
                "As far as we know, nobody has tried to change a gesture of this model yet. A change counts only when the earbuds confirm it."
                    .to_owned()
            )]
        );
        assert_eq!(not_tried(&of(dc_core::Brand::OnePlus, "Buds 4")), []);
    }
}
