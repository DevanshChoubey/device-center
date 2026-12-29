//! Every expected text is the mock's (design/mock/brands/jabra.js, approved 2026-12-21 by the
//! coordinator, under the owner's delegation; gap G146), drawn with the kit's approved lines
//! (`view::kit`), and each test names the scene it checks. What each model reads and changes is
//! derived-doc: docs/jabra-id-audit.md, "Models", which names a source per model.

use std::collections::BTreeMap;

use dc_api::SettingsSupport;
use dc_core::{Brand, DeviceClass, DeviceId, LinkState, ReadError, Reading, Timestamp, WriteState};

use super::*;
use crate::view::brands::has_page;
use crate::view::fixtures::{at, live_at, now};
use crate::view::galaxy::WriteLine;
use crate::view::kit::{Choice, Group, Row, Slider, Value};

const NAME: &str = "Peak Buds";
const ELITE_8: &str = "Jabra Elite 8 Active";

fn value<T>(value: WriteState<T>) -> Reading<WriteState<T>> {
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

fn failed<T>(requested: T, last_confirmed: T) -> Reading<WriteState<T>> {
    value(WriteState::NotConfirmed {
        requested,
        last_confirmed,
    })
}

fn no<T>(reason: &str) -> Reading<T> {
    Reading::Unsupported {
        reason: reason.to_owned(),
    }
}

/// The values of the mock's Elite 8 Active (`jabra`).
fn all() -> JabraReadings {
    JabraReadings {
        noise_mode: live(NoiseMode::Anc),
        hear_through_level: live(level(3)),
        equalizer: live(Equalizer::Preset(EqPreset::Neutral)),
        in_ear_detection: live(true),
        auto_pause: live(false),
        reduce_wind: live(true),
        extras: BTreeMap::new(),
    }
}

/// The same on a model that is not asked for the level and the on/off settings.
fn fewer() -> JabraReadings {
    JabraReadings {
        noise_mode: live(NoiseMode::Anc),
        equalizer: live(Equalizer::Preset(EqPreset::Neutral)),
        ..nothing("not read")
    }
}

fn device(model: &'static str, r: JabraReadings) -> DeviceSnapshot {
    let mut s = DeviceSnapshot::not_connected(
        DeviceId::from_bytes([9; 16]),
        Some(NAME.to_owned()),
        Some(model),
        Some(DeviceClass::Earbuds),
    );
    s.brand = Some(Brand::Jabra);
    s.settings = SettingsSupport::CliOnly;
    s.link = LinkState::Connected {
        since: at("2026-11-25T14:00:00Z"),
    };
    s.jabra = Some(r);
    s
}

fn drawn(s: &DeviceSnapshot) -> Page {
    page(s, &Writes::new(), &now()).expect("a Jabra page")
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

fn slider(rows: &[Row]) -> &Slider {
    rows.iter()
        .find_map(|r| {
            if let Row::Slider(s) = r {
                Some(s)
            } else {
                None
            }
        })
        .expect("a slider")
}

fn choice(rows: &[Row]) -> &Choice {
    rows.iter()
        .find_map(|r| {
            if let Row::Choice(c) = r {
                Some(c)
            } else {
                None
            }
        })
        .expect("a choice")
}

fn values(rows: &[Row]) -> Vec<(&str, Option<&str>)> {
    rows.iter()
        .filter_map(|r| {
            if let Row::Value(Value { title, value, .. }) = r {
                Some((title.as_str(), value.as_deref()))
            } else {
                None
            }
        })
        .collect()
}

fn set(setting: JabraSetting) -> Setting {
    Setting::Jabra(setting)
}

// `jabra`
#[test]
fn an_elite_8_active_has_every_setting() {
    let (g, note) = groups(&device(ELITE_8, all()));
    let names: Vec<&str> = g.iter().map(|g| g.title.as_str()).collect();
    assert_eq!(names, ["Noise control", "Sound", "Controls"]);
    assert_eq!(note, "Every setting shows what the earbuds last confirmed.");
    assert_eq!(g[1].note.as_deref(), Some(EQ_NOTE));

    let Row::ModeStrip(strip) = &g[0].rows[0] else {
        panic!("not a strip: {:?}", g[0].rows[0]);
    };
    assert_eq!(
        [0, 1, 2].map(|i| strip.write(i)),
        [
            Some(set(JabraSetting::NoiseMode(NoiseMode::Off))),
            Some(set(JabraSetting::NoiseMode(NoiseMode::HearThrough))),
            // It is on.
            None,
        ]
    );
    let hear = slider(&g[0].rows);
    assert_eq!((hear.words.as_str(), hear.enabled), ("3 of 4", true));
    assert_eq!(
        hear.write(4),
        Some(set(JabraSetting::HearThroughLevel(level(4))))
    );
    let eq = choice(&g[1].rows);
    let labels: Vec<&str> = eq.options.iter().map(|o| o.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Neutral",
            "Bass boost",
            "Smooth",
            "Speech",
            "Treble boost",
            "Energize"
        ]
    );
    assert_eq!(
        eq.write(1),
        Some(set(JabraSetting::Equalizer(EqPreset::BassBoost)))
    );
    let switches: Vec<_> = g
        .iter()
        .flat_map(|g| &g.rows)
        .filter_map(|r| match r {
            Row::Switch(s) => Some((s.title.as_str(), s.write())),
            Row::ModeStrip(_)
            | Row::Choice(_)
            | Row::Slider(_)
            | Row::Value(_)
            | Row::Reason(_) => None,
        })
        .collect();
    let to = |switch, on| Some(set(JabraSetting::Switch(switch, on)));
    assert_eq!(
        switches,
        [
            ("Reduce wind", to(Switch::ReduceWind, false)),
            ("In-ear detection", to(Switch::InEarDetection, false)),
            ("Pause when taken out", to(Switch::AutoPause, true))
        ]
    );
}

// `jabra-eq-wait` and `jabra-eq-failed`
#[test]
fn a_preset_waits_and_may_fail() {
    let preset = |p| Equalizer::Preset(p);
    let mut r = all();
    r.equalizer = pending(preset(EqPreset::BassBoost), preset(EqPreset::Neutral));
    let waiting = rows(&device(ELITE_8, r));
    let eq = choice(&waiting);
    assert!(eq.options[0].on && eq.options[1].pending && !eq.enabled);
    assert!(!slider(&waiting).enabled);

    let mut r = all();
    r.equalizer = failed(preset(EqPreset::BassBoost), preset(EqPreset::Neutral));
    let failed = rows(&device(ELITE_8, r));
    let eq = choice(&failed);
    assert_eq!(
        eq.line,
        WriteLine::NotConfirmed {
            text: format!("{NAME} did not confirm the change. Still Neutral.")
        }
    );
    assert_eq!(
        eq.retry,
        Some(set(JabraSetting::Equalizer(EqPreset::BassBoost)))
    );
}

fn bands(rows: &[Row]) -> Vec<&Slider> {
    let names = ["180 Hz", "750 Hz", "3 kHz", "12 kHz", "Highest"];
    rows.iter()
        .filter_map(|r| {
            if let Row::Slider(s) = r {
                names.contains(&s.title.as_str()).then_some(s)
            } else {
                None
            }
        })
        .collect()
}

// `jabra-band` and `jabra-band-wait`: a band is changed in the curve the earbuds have, and its line is under it alone.
#[test]
fn a_band_is_changed_and_the_others_keep_theirs() {
    let curve = |gains| Some(set(JabraSetting::Curve(gains)));
    let mut r = all();
    let bass = Equalizer::Preset(EqPreset::BassBoost);
    r.equalizer = live(bass);
    let shown = rows(&device(ELITE_8, r));
    let b = bands(&shown);
    let words: Vec<_> = b.iter().map(|s| s.words.as_str()).collect();
    assert_eq!(words, ["+4.5 dB", "-2.0 dB", "0 dB", "0 dB", "0 dB"]);
    assert_eq!(b[4].write(0), curve([270, -118, 0, 0, -450]));
    assert_eq!(
        (b[1].range.min, b[1].range.max, b[1].range.step),
        (-360, 360, 30)
    );

    let mut r = all();
    let own = Equalizer::Custom([270, -118, 0, 60, 0]);
    r.equalizer = pending(own, bass);
    let waiting = rows(&device(ELITE_8, r));
    let b = bands(&waiting);
    assert!(b.iter().all(|s| !s.enabled));
    let with_line: Vec<_> = b.iter().filter(|s| s.line != WriteLine::None).collect();
    assert_eq!(with_line.len(), 1);
    assert_eq!(with_line[0].title, "12 kHz");
    assert_eq!(choice(&waiting).line, WriteLine::None);

    let mut r = all();
    r.equalizer = failed(bass, own);
    let not = rows(&device(ELITE_8, r));
    assert!(bands(&not).iter().all(|s| s.line == WriteLine::None));
    assert_eq!(
        choice(&not).retry,
        Some(set(JabraSetting::Equalizer(EqPreset::BassBoost)))
    );

    // An Elite 10 takes the presets; nobody has shown another curve on one.
    assert_eq!(bands(&rows(&device("Jabra Elite 10", all()))).len(), 0);
}

// `jabra-custom`
#[test]
fn a_curve_that_is_no_preset_selects_none() {
    let mut r = all();
    r.equalizer = live(Equalizer::Custom([0, 180, 0, 0, 0]));
    let rows = rows(&device(ELITE_8, r));
    let eq = choice(&rows);
    assert!(eq.enabled && eq.options.iter().all(|o| !o.on));
    assert_eq!(
        eq.notes,
        ["EQ preset: custom curve. No option is selected."]
    );
}

// `jabra-10`: with the level and the pause since 2026-12-25 (docs/jabra-id-audit.md)
#[test]
fn an_elite_10_has_a_level_and_the_pause() {
    let mut r = fewer();
    r.hear_through_level = live(level(3));
    r.auto_pause = live(false);
    let rows = rows(&device("Jabra Elite 10", r));
    assert_eq!(rows.len(), 4, "{rows:?}");
    assert!(slider(&rows).enabled && choice(&rows).enabled);
    assert!(matches!(&rows[0], Row::ModeStrip(_)));
    assert!(values(&rows).is_empty(), "each has a control: {rows:?}");
}

// `jabra-read`
#[test]
fn a_model_that_is_only_read_shows_values() {
    let s = device("Jabra Elite 7 Active", fewer());
    let (_, note) = groups(&s);
    assert_eq!(note, READ_ONLY_NOTE);
    let rows = rows(&s);
    assert_eq!(rows.len(), 2);
    assert_eq!(
        values(&rows),
        [
            ("Noise control", Some("Noise Cancelling")),
            ("EQ preset", Some("Neutral"))
        ]
    );
}

// Of these the noise mode can be changed, and on the Elite 85t the equalizer too (docs/jabra-id-audit.md). Our rule A2: the page says where nobody was seen
// to try it.
#[test]
fn a_model_with_the_noise_mode_shows_the_rest() {
    for (model, modes, untried) in [
        ("Jabra Elite Active 75t", 3, true),
        ("Jabra Elite 85t", 3, false),
        ("Jabra Evolve2 55", 2, false),
    ] {
        let mut readings = fewer();
        if modes == 2 {
            readings.equalizer = no("not asked");
        }
        let s = device(model, readings);
        let (_, note) = groups(&s);
        assert_eq!(
            note.contains("nobody has tried"),
            untried,
            "{model}: {note}"
        );
        assert!(note.starts_with("Every setting shows"), "{note}");
        let rows = rows(&s);
        let Some(Row::ModeStrip(strip)) = rows.first() else {
            panic!("{model}: {rows:?}");
        };
        assert_eq!(strip.targets.len(), modes, "{model}");
        let presets = rows.iter().any(|r| matches!(r, Row::Choice(_)));
        assert_eq!(presets, model == "Jabra Elite 85t", "{model}");
        assert_eq!(rows.len(), modes - 1, "{model}: {rows:?}");
    }
}

fn nothing(reason: &str) -> JabraReadings {
    JabraReadings {
        noise_mode: no(reason),
        hear_through_level: no(reason),
        equalizer: no(reason),
        in_ear_detection: no(reason),
        auto_pause: no(reason),
        reduce_wind: no(reason),
        extras: BTreeMap::new(),
    }
}

// `jabra-name`
#[test]
fn a_model_known_by_name_only_says_so() {
    let s = device("Jabra Evolve2 85", nothing("not asked"));
    let (g, note) = groups(&s);
    assert_eq!(note, NAME_ONLY_NOTE);
    assert_eq!(
        g[0].rows,
        [Row::Reason(
            "Device Center knows the Jabra Evolve2 85 by name only, so it sends it nothing and \
             shows neither its battery nor its settings."
                .to_owned()
        )]
    );
}

// `jabra-other`
#[test]
fn another_product_has_one_reason() {
    let s = device(dc_api::jabra::FAMILY_LABEL, nothing("another product"));
    let (g, note) = groups(&s);
    assert_eq!(note, OTHER_PRODUCT_NOTE);
    assert_eq!(values(&g[0].rows), [("Model", None)]);
}

// `jabra-reading` and `jabra-noanswer`
#[test]
fn before_and_without_an_answer() {
    let none = |why: ReadError| JabraReadings {
        noise_mode: Reading::Error(why.clone()),
        hear_through_level: Reading::Error(why.clone()),
        equalizer: Reading::Error(why.clone()),
        in_ear_detection: Reading::Error(why.clone()),
        auto_pause: Reading::Error(why.clone()),
        reduce_wind: Reading::Error(why),
        extras: BTreeMap::new(),
    };
    let mut s = device(ELITE_8, none(ReadError::NotReadYet));
    // Only just connected: the answers are still on their way.
    s.link = LinkState::Connected { since: now().at };
    assert!(matches!(drawn(&s), Page::Loading { .. }));
    let s = device(ELITE_8, none(ReadError::NoReply));
    assert!(!matches!(drawn(&s), Page::Loading { .. }));
}

// The page replaces the notice that settings are in `dcx`, for every model.
#[test]
fn every_jabra_device_has_a_page() {
    for model in [ELITE_8, "Jabra Elite 3", dc_api::jabra::FAMILY_LABEL] {
        assert!(has_page(&device(model, nothing("none"))), "{model}");
    }
}

// `jabra`: the groups of the settings with a few values. The words are dc-api's.
#[test]
fn the_settings_with_a_few_values_are_choices_and_switches() {
    let mut r = all();
    for extra in Extra::ALL {
        r.extras.insert(extra, live(0));
    }
    r.extras.insert(Extra::Sidetone, live(9));
    let (g, _) = groups(&device(ELITE_8, r));
    let titles: Vec<_> = g.iter().map(|g| g.title.as_str()).collect();
    assert_eq!(
        titles,
        ["Noise control", "Sound", "Controls", "Calls", "Battery"]
    );
    let rows: Vec<Row> = g.into_iter().flat_map(|g| g.rows).collect();
    let choice = |title: &str| {
        rows.iter()
            .find_map(|r| match r {
                Row::Choice(c) if c.title == title => Some(c),
                Row::Choice(_)
                | Row::Value(_)
                | Row::ModeStrip(_)
                | Row::Switch(_)
                | Row::Slider(_)
                | Row::Reason(_) => None,
            })
            .unwrap()
    };
    assert_eq!(
        choice("Turn off when not used").write(3),
        Some(Setting::Jabra(JabraSetting::Extra(Extra::SleepTimer, 3)))
    );
    // A value without a name is said, and is none of the choices.
    let voice = choice("Hear your own voice in calls");
    assert!(voice.options.iter().all(|o| !o.on));
    assert_eq!(voice.notes.len(), 1);
    assert!(rows.iter().any(|r| matches!(
        r,
        Row::Switch(s) if s.title == "Reminder while muted"
            && s.write() == Some(Setting::Jabra(JabraSetting::Extra(Extra::MuteReminder, 1)))
    )));
}
