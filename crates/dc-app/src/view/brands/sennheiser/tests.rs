//! Every expected text is the mock's (design/mock/brands/sennheiser.js, approved 2026-12-21 by the
//! coordinator, under the owner's delegation; gap G137), drawn with the kit's approved lines
//! (`view::kit`), and each test names the scene it checks. What each model reads and changes is
//! derived-doc: docs/sennheiser-id-audit.md, "Models", which names a source per model.

use std::collections::BTreeMap;

use dc_api::SettingsSupport;
use dc_api::sennheiser::{Codec, Press, TapAction};
use dc_core::{Brand, DeviceClass, DeviceId, LinkState, ReadError, Timestamp, WriteState};

use super::*;
use crate::view::fixtures::{at, live_at, now};
use crate::view::galaxy::WriteLine;
use crate::view::kit::{Choice, Group, Row, Slider, Switch as SwitchRow, Value};

const NAME: &str = "Studio Over-Ears";

fn value<T>(value: T) -> Reading<T> {
    Reading::Value {
        value,
        freshness: live_at("2026-11-25T14:32:00Z"),
    }
}

fn live<T>(v: T) -> Reading<WriteState<T>> {
    value(WriteState::Confirmed(v))
}

fn pending<T>(requested: T, last_confirmed: T) -> Reading<WriteState<T>> {
    value(WriteState::Pending {
        requested,
        last_confirmed,
        since: Timestamp::from_millis(0),
    })
}

fn no<T>() -> Reading<T> {
    Reading::Unsupported {
        reason: "device-center does not read it on this model".to_owned(),
    }
}

fn none(why: &ReadError) -> SennheiserReadings {
    fn e<T>(why: &ReadError) -> Reading<T> {
        Reading::Error(why.clone())
    }
    SennheiserReadings {
        noise_cancelling: e(why),
        adaptive: e(why),
        anti_wind: e(why),
        transparency: e(why),
        pause_in_transparency: e(why),
        transparency_level: e(why),
        on_head_detection: e(why),
        smart_pause: e(why),
        auto_answer: e(why),
        comfort_call: e(why),
        bass_boost: e(why),
        auto_power_off: e(why),
        sidetone: e(why),
        sound_mode: e(why),
        equalizer: e(why),
        paired_devices: e(why),
        touch_controls: e(why),
        battery_protection: e(why),
        low_latency: e(why),
        immersive_audio: e(why),
        head_tracking: e(why),
        voice_prompts: e(why),
        tap_sensitivity: e(why),
        codec: e(why),
        taps: BTreeMap::new(),
        picks: BTreeMap::new(),
    }
}

/// The values of the mock's Momentum 4 (`senn`).
fn all() -> SennheiserReadings {
    SennheiserReadings {
        noise_cancelling: live(true),
        adaptive: live(false),
        anti_wind: live(AntiWind::Max),
        transparency: live(false),
        pause_in_transparency: live(false),
        transparency_level: live(30),
        on_head_detection: live(true),
        smart_pause: live(true),
        auto_answer: live(false),
        comfort_call: live(false),
        bass_boost: live(false),
        auto_power_off: live(PowerOff::Minutes15),
        sidetone: live(1),
        sound_mode: live(SoundMode::Equalizer),
        equalizer: live(vec![20, 0, -5, 0, 15]),
        paired_devices: value(vec![
            SennheiserHost {
                name: "Work laptop".to_owned(),
                connected: true,
            },
            SennheiserHost {
                name: String::new(),
                connected: false,
            },
        ]),
        touch_controls: live(true),
        battery_protection: no(),
        low_latency: no(),
        immersive_audio: no(),
        head_tracking: no(),
        voice_prompts: live(Prompts::Voice),
        tap_sensitivity: no(),
        codec: value(Codec::AptXHd),
        taps: BTreeMap::new(),
        picks: BTreeMap::new(),
    }
}

fn device(model: &'static str, h: SennheiserReadings) -> DeviceSnapshot {
    let mut s = DeviceSnapshot::not_connected(
        DeviceId::from_bytes([9; 16]),
        Some(NAME.to_owned()),
        Some(model),
        model_of_name(model).map(|m| match m.body {
            Body::Headband => DeviceClass::Headphones,
            Body::Earbuds => DeviceClass::Earbuds,
        }),
    );
    s.brand = Some(Brand::Sennheiser);
    s.settings = SettingsSupport::CliOnly;
    s.link = LinkState::Connected {
        since: at("2026-11-25T14:00:00Z"),
    };
    s.sennheiser = Some(Box::new(h));
    s
}

fn model_of_name(name: &str) -> Option<&'static SennheiserModel> {
    dc_api::sennheiser::SENNHEISER_MODELS
        .iter()
        .find(|m| m.name == name)
}

fn momentum_4(h: SennheiserReadings) -> DeviceSnapshot {
    device("Momentum 4 Wireless", h)
}

fn drawn(s: &DeviceSnapshot) -> Page {
    page(s, &Writes::new(), &now()).expect("a Sennheiser page")
}

fn groups(s: &DeviceSnapshot) -> (Vec<Group>, String) {
    match drawn(s) {
        Page::Groups { groups, footnote } => (groups, footnote.unwrap_or_default()),
        other @ (Page::Loading { .. } | Page::Notice(_)) => panic!("not groups: {other:?}"),
    }
}

fn rows(s: &DeviceSnapshot) -> Vec<Row> {
    groups(s).0.into_iter().flat_map(|g| g.rows).collect()
}

fn title(r: &Row) -> &str {
    match r {
        Row::Choice(c) => &c.title,
        Row::Switch(s) => &s.title,
        Row::Slider(s) => &s.title,
        Row::Value(v) => &v.title,
        Row::ModeStrip(_) | Row::Reason(_) => "",
    }
}

fn titles(rows: &[Row]) -> Vec<&str> {
    rows.iter().map(title).collect()
}

fn row<'a>(rows: &'a [Row], name: &str) -> &'a Row {
    rows.iter()
        .find(|r| title(r) == name)
        .unwrap_or_else(|| panic!("no row {name}: {:?}", titles(rows)))
}

fn slider<'a>(rows: &'a [Row], name: &str) -> &'a Slider {
    match row(rows, name) {
        Row::Slider(s) => s,
        other @ (Row::ModeStrip(_)
        | Row::Choice(_)
        | Row::Switch(_)
        | Row::Value(_)
        | Row::Reason(_)) => panic!("not a slider: {other:?}"),
    }
}

fn choice<'a>(rows: &'a [Row], name: &str) -> &'a Choice {
    match row(rows, name) {
        Row::Choice(c) => c,
        other @ (Row::ModeStrip(_)
        | Row::Switch(_)
        | Row::Slider(_)
        | Row::Value(_)
        | Row::Reason(_)) => panic!("not a choice: {other:?}"),
    }
}

fn switch_row<'a>(rows: &'a [Row], name: &str) -> &'a SwitchRow {
    match row(rows, name) {
        Row::Switch(s) => s,
        other @ (Row::ModeStrip(_)
        | Row::Choice(_)
        | Row::Slider(_)
        | Row::Value(_)
        | Row::Reason(_)) => panic!("not a switch: {other:?}"),
    }
}

fn shown(rows: &[Row], name: &str) -> (Option<String>, Option<String>) {
    match row(rows, name) {
        Row::Value(Value { sub, value, .. }) => (value.clone(), sub.clone()),
        other @ (Row::ModeStrip(_)
        | Row::Choice(_)
        | Row::Switch(_)
        | Row::Slider(_)
        | Row::Reason(_)) => panic!("not a value: {other:?}"),
    }
}

fn labels(c: &Choice) -> Vec<&str> {
    c.options.iter().map(|o| o.label.as_str()).collect()
}

fn usable(r: &Row) -> bool {
    match r {
        Row::Choice(c) => c.enabled,
        Row::Switch(s) => s.enabled,
        Row::Slider(s) => s.enabled,
        Row::Value(_) | Row::ModeStrip(_) | Row::Reason(_) => false,
    }
}

fn set(setting: SennheiserSetting) -> Setting {
    Setting::Sennheiser(setting)
}

// `senn`
#[test]
fn a_momentum_4_has_every_setting() {
    let (g, note) = groups(&momentum_4(all()));
    let names: Vec<(&str, Vec<&str>)> = g
        .iter()
        .map(|g| (g.title.as_str(), titles(&g.rows)))
        .collect();
    assert_eq!(
        names,
        [
            (
                "Noise control",
                vec![
                    "Noise cancelling",
                    "Adaptive noise cancelling",
                    "Transparency",
                    "Transparency level",
                    "Pause in transparency",
                    "Anti-wind",
                ]
            ),
            (
                "Sound",
                vec![
                    "Sound mode",
                    "Bass boost",
                    "Equalizer band 1 (lowest)",
                    "Equalizer band 2",
                    "Equalizer band 3",
                    "Equalizer band 4",
                    "Equalizer band 5 (highest)",
                    "Codec",
                ]
            ),
            (
                "Controls",
                vec![
                    "On-head detection",
                    "Smart pause",
                    "Auto answer",
                    "Comfort call",
                    "Sidetone",
                    "Voice prompts",
                    "Touch controls",
                    "Auto power off",
                ]
            ),
            ("Connected devices", vec!["Work laptop", "Unnamed device"]),
        ]
    );
    // Sidetone rests on the maker's file alone (`rests_on` of the Sennheiser protocol).
    assert_eq!(
        note,
        "Every setting shows what the headphones last confirmed. As far as we know, nobody has tried these changes on this model yet: \
         sidetone. A change counts only when the headphones confirm it."
    );
    assert_eq!(g[1].note.as_deref(), Some(EQ_NOTE));
    assert_eq!(g[3].note.as_deref(), Some(NOTE));
    let set = |r: &&Row| title(r) != "Codec";
    for r in g.iter().take(3).flat_map(|g| &g.rows).filter(set) {
        assert!(usable(r), "{}", title(r));
    }
}

// `senn`: what each kind of row sends.
#[test]
fn a_momentum_4_sends_what_was_clicked() {
    let rows = rows(&momentum_4(all()));
    assert_eq!(
        switch_row(&rows, "Noise cancelling").write(),
        Some(set(SennheiserSetting::NoiseCancelling(false)))
    );
    assert_eq!(
        switch_row(&rows, "Smart pause").write(),
        Some(set(SennheiserSetting::Switch(Switch::SmartPause, false)))
    );
    let level = slider(&rows, "Transparency level");
    assert_eq!((level.words.as_str(), level.position()), ("30%", 30));
    // provenance: derived-doc, DanSmith888/omarchy-momentum4 PROTOCOL.md:125 (3710f15), which does not
    // name the middle.
    assert_eq!(
        level.sub.as_deref(),
        Some("0% is full noise cancelling, 100% is full transparency")
    );
    assert_eq!(
        level.write(100),
        Some(set(SennheiserSetting::TransparencyLevel(100)))
    );
    let wind = choice(&rows, "Anti-wind");
    assert_eq!(labels(wind), ["Off", "Max", "Auto"]);
    assert_eq!(
        wind.write(2),
        Some(set(SennheiserSetting::AntiWind(AntiWind::Auto)))
    );
    let power = choice(&rows, "Auto power off");
    assert_eq!(
        labels(power),
        ["Never", "15 minutes", "30 minutes", "1 hour"]
    );
    assert_eq!(
        power.write(3),
        Some(set(SennheiserSetting::AutoPowerOff(PowerOff::Minutes60)))
    );
    assert_eq!(
        shown(&rows, "Work laptop"),
        (Some("Connected".to_owned()), None)
    );
    assert_eq!(
        shown(&rows, "Unnamed device"),
        (Some("Not connected".to_owned()), None)
    );
}

// The gains are tenths of a decibel (docs/sennheiser-id-audit.md, `1103`); a band sends itself.
#[test]
fn each_equalizer_band_is_its_own_slider() {
    let rows = rows(&momentum_4(all()));
    let words: Vec<&str> = [
        "Equalizer band 1 (lowest)",
        "Equalizer band 2",
        "Equalizer band 3",
    ]
    .into_iter()
    .map(|t| slider(&rows, t).words.as_str())
    .collect();
    assert_eq!(words, ["+2.0 dB", "0.0 dB", "-0.5 dB"]);
    let third = slider(&rows, "Equalizer band 3");
    assert_eq!(
        third.write(0),
        Some(set(SennheiserSetting::EqualizerBand { band: 2, gain: -60 }))
    );
    assert_eq!(
        third.write(120),
        Some(set(SennheiserSetting::EqualizerBand { band: 2, gain: 60 }))
    );
    assert_eq!(third.write(121), None);
}

// Only the band that changes waits on its row; every control is off meanwhile (rule A5).
#[test]
fn a_waiting_band_says_so_on_its_own_row() {
    let mut h = all();
    h.equalizer = pending(vec![20, 0, 30, 0, 15], vec![20, 0, -5, 0, 15]);
    let rows = rows(&momentum_4(h));
    assert_eq!(
        slider(&rows, "Equalizer band 3").line,
        WriteLine::Waiting(format!("Waiting for {NAME} to confirm +3.0 dB\u{2026}"))
    );
    assert_eq!(slider(&rows, "Equalizer band 2").line, WriteLine::None);
    assert!(rows.iter().all(|r| !usable(r)));
}

// `senn-adaptive`. derived-doc: docs/sennheiser-id-audit.md, "What confirms a write": the level is
// ignored while adaptive is on.
#[test]
fn the_level_is_off_while_adaptive_is_on() {
    let mut h = all();
    h.adaptive = live(true);
    let rows = rows(&momentum_4(h));
    let level = slider(&rows, "Transparency level");
    assert!(!level.enabled);
    assert_eq!(
        level.sub.as_deref(),
        Some("Turn off Adaptive noise cancelling to change this.")
    );
    assert!(switch_row(&rows, "Adaptive noise cancelling").enabled);
}

// `senn-wind-wait` and its failure
#[test]
fn an_anti_wind_change_waits_and_may_fail() {
    let mut h = all();
    h.anti_wind = pending(AntiWind::Auto, AntiWind::Max);
    let waiting = rows(&momentum_4(h));
    let wind = choice(&waiting, "Anti-wind");
    assert!(wind.options[1].on && wind.options[2].pending && !wind.enabled);

    let mut h = all();
    h.anti_wind = value(WriteState::NotConfirmed {
        requested: AntiWind::Auto,
        last_confirmed: AntiWind::Max,
    });
    let failed = rows(&momentum_4(h));
    let wind = choice(&failed, "Anti-wind");
    assert_eq!(
        wind.line,
        WriteLine::NotConfirmed {
            text: format!("{NAME} did not confirm the change. Still Max.")
        }
    );
    assert_eq!(
        wind.retry,
        Some(set(SennheiserSetting::AntiWind(AntiWind::Auto)))
    );
}

// `senn-buds`: what a Momentum True Wireless 4 reports, its in-ear detection read only (smart pause and auto answer were too, until
// 2026-12-26), and an anti-wind without "Auto".
#[test]
fn a_true_wireless_4_shows_what_it_cannot_change() {
    let mut h = all();
    h.adaptive = no();
    h.pause_in_transparency = no();
    h.comfort_call = no();
    h.equalizer = no();
    h.paired_devices = no();
    h.low_latency = live(false);
    h.battery_protection = live(true);
    let (g, note) = groups(&device("Momentum True Wireless 4", h));
    let names: Vec<&str> = g.iter().flat_map(|g| titles(&g.rows)).collect();
    assert_eq!(
        names,
        [
            "Noise mode",
            "Noise cancelling",
            "Transparency",
            "Transparency level",
            "Anti-wind",
            "Sound mode",
            "Bass boost",
            "Low latency",
            "Codec",
            "In-ear detection",
            "Smart pause",
            "Auto answer",
            "Sidetone",
            "Voice prompts",
            "Touch controls",
            "Auto power off",
            "Battery protection",
        ]
    );
    assert_eq!(
        note,
        "Every setting shows what the earbuds last confirmed. As far as we know, nobody has tried these changes on this model yet: \
         pause in transparency, smart pause, auto answer, sidetone, sound mode, voice prompts, touch controls, \
         low latency, battery protection, taps. A change counts only when the earbuds confirm it."
    );
    let rows: Vec<Row> = g.into_iter().flat_map(|g| g.rows).collect();
    assert_eq!(
        shown(&rows, "In-ear detection"),
        (
            Some("On".to_owned()),
            Some("Not confirmed on this model yet, so Device Center only shows it.".to_owned())
        )
    );
    // Its file has two levels, the headphones' four.
    assert_eq!(labels(choice(&rows, "Sidetone")), ["Off", "1", "2"]);
    assert_eq!(labels(choice(&rows, "Anti-wind")), ["Off", "Max"]);
    let level = slider(&rows, "Transparency level");
    assert!(level.enabled && level.sub.is_none());
    assert_eq!(
        switch_row(&rows, "Transparency").sub.as_deref(),
        Some("Outside sound comes through. While on, it wins over noise cancelling")
    );
}

// `senn-buds-covered`, `senn-buds-lock`. derived-doc: docs/sennheiser-id-audit.md, "What confirms a
// write": on the Accentum and the True Wireless 4 transparency wins over noise cancelling.
#[test]
fn transparency_wins_over_noise_cancelling() {
    for name in ["Accentum Wireless", "Momentum True Wireless 4"] {
        let mut h = all();
        let mode = |h: &SennheiserReadings| shown(&rows(&device(name, h.clone())), "Noise mode").0;
        assert_eq!(mode(&h).as_deref(), Some("Noise cancelling"));

        h.transparency = live(true);
        assert_eq!(mode(&h).as_deref(), Some("Transparency"));
        let covered = rows(&device(name, h.clone()));
        let nc = switch_row(&covered, "Noise cancelling");
        assert_eq!(nc.sub.as_deref(), Some(NOT_HEARD));
        assert!(nc.on && nc.enabled, "it can still be turned off");

        h.noise_cancelling = live(false);
        assert_eq!(mode(&h).as_deref(), Some("Transparency"));
        let off = rows(&device(name, h.clone()));
        let nc = switch_row(&off, "Noise cancelling");
        assert_eq!(
            nc.sub.as_deref(),
            Some("Turn off Transparency to change this.")
        );
        assert!(!nc.on && !nc.enabled, "dc-api would refuse to turn it on");

        h.transparency = live(false);
        assert_eq!(mode(&h).as_deref(), Some("Off"));
    }
    // One dial, one mode: no such row on the Momentum 4.
    assert!(!titles(&rows(&momentum_4(all()))).contains(&"Noise mode"));
}

// Rule A1: with transparency not known, nothing says that noise cancelling is heard.
#[test]
fn an_unknown_transparency_leaves_the_mode_unknown() {
    let mut h = all();
    h.transparency = Reading::Error(ReadError::NoReply);
    let rows = rows(&device("Accentum Wireless", h));
    assert_eq!(
        shown(&rows, "Noise mode"),
        (None, Some(format!("{NAME} did not answer.")))
    );
    // dc-api takes the switch's own "on" away (`hide_unproven`); the page does not rely on it.
    assert_eq!(
        shown(&rows, "Noise cancelling"),
        (None, Some(format!("{NAME} did not answer.")))
    );
}

// The Momentum 5's sound mode, on the approved choice row; and a profile of the maker's app, which this app could not put back,
// is shown and locked.
#[test]
fn a_sound_mode_is_chosen_or_kept() {
    let page = |mode| {
        let mut h = all();
        h.sound_mode = live(mode);
        rows(&device("Momentum 5 Wireless", h))
    };
    let open = page(SoundMode::Equalizer);
    let row = choice(&open, "Sound mode");
    assert_eq!(labels(row), ["Equalizer", "Speech clarity"]);
    assert!(row.enabled);
    assert_eq!(
        labels(choice(&open, "Sidetone")),
        ["Off", "1", "2", "3", "4"]
    );
    let kept = page(SoundMode::Personal);
    let row = choice(&kept, "Sound mode");
    assert!(!row.enabled);
    assert!(
        row.sub
            .as_deref()
            .is_some_and(|s| s.contains("Sennheiser app first"))
    );
}

// `senn-sport`. provenance: derived-doc, the maker's app as `sennheiser/rests_on.rs` of the protocol crate names it: three steps of the
// level, and three of the taps.
#[test]
fn a_momentum_sport_has_steps_for_its_level_and_taps() {
    let mut h = all();
    h.transparency_level = live(50);
    h.tap_sensitivity = live(TapSensitivity::Medium);
    let page = rows(&device("Momentum Sport", h.clone()));
    let level = choice(&page, "Transparency level");
    assert_eq!(labels(level), ["Low", "Medium", "High"]);
    assert!(level.options[1].on && level.enabled);
    assert_eq!(
        level.write(2),
        Some(set(SennheiserSetting::TransparencyLevel(100)))
    );
    let taps = choice(&page, "Tap sensitivity");
    assert_eq!(labels(taps), ["High", "Medium", "Low"]);
    assert_eq!(
        taps.write(0),
        Some(set(SennheiserSetting::TapSensitivity(TapSensitivity::High)))
    );
    // A level that is no step is not called one.
    h.transparency_level = live(30);
    let page = rows(&device("Momentum Sport", h));
    let level = choice(&page, "Transparency level");
    assert!(level.options.iter().all(|o| !o.on));
}

// `senn-5`: immersive audio, head tracking and battery protection, and no codec while nothing plays.
#[test]
fn a_momentum_5_has_immersive_audio() {
    let mut h = all();
    h.immersive_audio = live(true);
    h.head_tracking = live(false);
    h.battery_protection = live(true);
    h.codec = value(Codec::None);
    let page = rows(&device("Momentum 5 Wireless", h));
    for (name, which, on) in [
        ("Immersive audio", Switch::Immersive, true),
        ("Head tracking", Switch::HeadTracking, false),
        ("Battery protection", Switch::BatteryProtection, true),
        ("Touch controls", Switch::Touch, true),
    ] {
        let row = switch_row(&page, name);
        assert_eq!((row.on, row.enabled), (on, true), "{name}");
        assert_eq!(
            row.write(),
            Some(set(SennheiserSetting::Switch(which, !on)))
        );
    }
    assert_eq!(shown(&page, "Codec").0.as_deref(), Some("None"));
    let prompts = choice(&page, "Voice prompts");
    assert_eq!(labels(prompts), ["Off", "Tones", "Voice and tones"]);
}

// `senn-none`. No model is left without settings (the two here had none until 2026-12-26), so each is drawn as if it had.
#[test]
fn a_model_without_settings_says_why() {
    for name in ["Momentum True Wireless 3", "Accentum True Wireless"] {
        let mut h = none(&ReadError::NotReadYet);
        for reading in [
            &mut h.noise_cancelling,
            &mut h.adaptive,
            &mut h.transparency,
        ] {
            *reading = no();
        }
        let s = device(name, h);
        let without = dc_api::sennheiser::SennheiserModel {
            changeable: &[],
            ..*model_of_name(name).unwrap()
        };
        let writes = Writes::new();
        let now = now();
        let Page::Groups {
            groups: g,
            footnote,
        } = super::battery_only(Kit::new(&s, &writes, &now), &without)
        else {
            panic!("no groups");
        };
        let note = footnote.unwrap_or_default();
        assert_eq!(
            g[0].rows,
            [Row::Reason(format!(
                "Settings are not confirmed on the {name} yet, so Device Center only shows its battery."
            ))]
        );
        assert_eq!((g.len(), note.as_str()), (1, NONE_NOTE));
    }
}

fn unnamed_with(why: &ReadError) -> DeviceSnapshot {
    device(dc_api::sennheiser::FAMILY_LABEL, none(why))
}

// `senn-model-reading`: a device listed before its model id is read.
#[test]
fn a_device_without_a_model_reads_it_first() {
    let mut s = unnamed_with(&ReadError::NotReadYet);
    s.link = LinkState::Connected { since: now().at };
    match drawn(&s) {
        Page::Loading { groups, note } => {
            assert_eq!(groups.len(), 1);
            assert_eq!((groups[0].0.as_str(), groups[0].1.len()), ("Settings", 1));
            assert_eq!(note, MODEL_NOTE);
        }
        other @ (Page::Groups { .. } | Page::Notice(_)) => panic!("not loading: {other:?}"),
    }
}

// `senn-model-noanswer`, `senn-model-unknown`, `senn-model-off`
#[test]
fn a_device_without_a_model_says_why() {
    let (g, note) = groups(&unnamed_with(&ReadError::NoReply));
    assert_eq!(g[0].title, "Settings");
    assert_eq!(
        shown(&g[0].rows, "Model"),
        (None, Some(format!("{NAME} did not answer.")))
    );
    assert_eq!(note, MODEL_NOTE);

    let reason = "device-center does not know the model id XYZ1, so nothing is read";
    let mut h = none(&ReadError::NoReply);
    h.noise_cancelling = Reading::Unsupported {
        reason: reason.to_owned(),
    };
    let (g, note) = groups(&device(dc_api::sennheiser::FAMILY_LABEL, h));
    let line = "Device Center does not know the model id XYZ1, so nothing is read.";
    assert_eq!(shown(&g[0].rows, "Model"), (None, Some(line.to_owned())));
    assert_eq!(note, UNKNOWN_NOTE);

    let mut s = unnamed_with(&ReadError::NotConnected);
    s.link = LinkState::NotConnected { last_seen: None };
    let (g, note) = groups(&s);
    assert_eq!(
        shown(&g[0].rows, "Model"),
        (None, Some("Not connected".to_owned()))
    );
    assert_eq!(note, "Changes are off while not connected.");
}

// `senn-noanswer`: one row for the equalizer and one for the list, each with its reason.
#[test]
fn an_unread_equalizer_and_list_are_one_row_each() {
    let rows = rows(&momentum_4(none(&ReadError::NoReply)));
    let names = titles(&rows);
    assert_eq!(names.iter().filter(|t| t.contains("Equalizer")).count(), 1);
    for name in ["Equalizer", "Connected devices", "Anti-wind"] {
        assert_eq!(
            shown(&rows, name),
            (None, Some(format!("{NAME} did not answer.")))
        );
    }
}

// `senn-nohosts`
#[test]
fn an_empty_list_says_none() {
    let mut h = all();
    h.paired_devices = value(Vec::new());
    let rows = rows(&momentum_4(h));
    assert_eq!(
        shown(&rows, "Connected devices"),
        (Some("None".to_owned()), None)
    );
}

// `senn-lost`: old values stay, dated and off (rule A2).
#[test]
fn a_lost_link_keeps_dated_values_and_no_control() {
    let mut s = momentum_4(all());
    let since = at("2026-11-25T14:29:00Z");
    s.link = LinkState::Lost { at: since };
    s.make_stale(since);
    let (g, note) = groups(&s);
    assert!(g.iter().flat_map(|g| &g.rows).all(|r| !usable(r)));
    assert!(note.starts_with("Values from "), "{note}");
    assert!(
        note.ends_with("Changes are off while not connected."),
        "{note}"
    );
}

// Another brand's device is not drawn here.
#[test]
fn other_brands_have_no_sennheiser_page() {
    let s = crate::view::fixtures::studio_cans(72);
    assert!(page(&s, &Writes::new(), &now()).is_none());
}

// `senn-taps`, and dc-api's list for the model: a tap has the functions that the maker's app has for it, and one that this app could
// not put back is locked.
#[test]
fn each_tap_has_what_the_model_can_do_with_it() {
    let model = model_of_name("Momentum Sport").unwrap();
    let mut h = all();
    for press in Press::ALL {
        if model.tap_choices(press).next().is_some() {
            h.taps.insert(press, live(TapAction::None));
        }
    }
    h.taps
        .insert(Press::RightTriple, live(TapAction::BassBoost));
    h.taps.insert(Press::LeftHold, live(TapAction::VolumeDown));
    h.battery_protection = live(false);
    let s = device("Momentum Sport", h);
    // A group of their own, the left earbud first, so that nothing else is lost between them.
    let (drawn, _) = groups(&s);
    let of = |name: &str| titles(&drawn.iter().find(|g| g.title == name).unwrap().rows);
    let own = of("What each tap does");
    assert_eq!(
        own,
        [
            "Left, two taps",
            "Left, three taps",
            "Left, touch and hold",
            "Right, two taps",
            "Right, three taps",
            "Right, touch and hold"
        ]
    );
    let controls = of("Controls");
    assert!(controls.contains(&"Battery protection"));
    assert!(!controls.iter().any(|title| own.contains(title)));
    let page = rows(&s);
    let all: Vec<&str> = titles(&page);
    assert!(!all.contains(&"Left, one tap"), "the Sport has none");
    let hold = choice(&page, "Left, touch and hold");
    assert_eq!(labels(hold), ["Volume up", "Volume down"]);
    let up = SennheiserSetting::Tap(Press::LeftHold, TapAction::VolumeUp);
    assert_eq!(hold.write(0), Some(set(up)));
    let kept = choice(&page, "Right, three taps");
    assert!(!kept.enabled && kept.options.iter().all(|o| !o.on));
    assert_eq!(labels(choice(&page, "Left, two taps")).len(), 7);
}
