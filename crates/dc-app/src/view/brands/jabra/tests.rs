//! Every expected text is the mock's (design/mock/brands/jabra.js, approved 2026-12-21 by the
//! coordinator, under the owner's delegation; gap G146), drawn with the kit's approved lines
//! (`view::kit`), and each test names the scene it checks. What each model reads and changes is
//! derived-doc: docs/jabra-id-audit.md, "Models", which names a source per model.

use std::collections::BTreeMap;

use dc_api::SettingsSupport;
use dc_api::jabra::Bands;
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
        equalizer_bands: None,
        in_ear_detection: live(true),
        auto_pause: live(false),
        reduce_wind: live(true),
        extras: BTreeMap::new(),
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

    // The maker's app has an own equalizer on every model (docs/jabra-id-audit.md).
    assert_eq!(bands(&rows(&device("Jabra Elite 10", all()))).len(), 5);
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

/// The value of every setting `model` has, as its page can get it.
fn of_the_model(model: &str) -> JabraReadings {
    let row = dc_api::jabra::model_by_name(model).unwrap();
    let switch = |which| {
        if row.switches().contains(&which) {
            live(false)
        } else {
            no("not on this model")
        }
    };
    JabraReadings {
        noise_mode: if row.modes().is_empty() {
            no("not on this model")
        } else {
            live(NoiseMode::Anc)
        },
        hear_through_level: if row.has_hear_through_level() {
            live(level(3))
        } else {
            no("not on this model")
        },
        in_ear_detection: switch(Switch::InEarDetection),
        auto_pause: switch(Switch::AutoPause),
        reduce_wind: switch(Switch::ReduceWind),
        extras: row.extras().iter().map(|e| (*e, live(1))).collect(),
        equalizer: match change_refused(row, JabraFeature::Equalizer) {
            Some(reason) => no(reason),
            None => all().equalizer,
        },
        equalizer_bands: row
            .is_gaia()
            .then(|| Bands::new([100, 400, 1500, 4000, 9000], [6, 6, 6, 6, 10]).unwrap()),
    }
}

// rule A2 of the parity work: whatever a model has, its page has a control for it, in a group of its own, and none without a value
#[test]
fn every_setting_of_every_model_has_its_control() {
    for model in dc_api::jabra::JABRA_MODELS {
        if !model.readable() {
            continue;
        }
        let r = of_the_model(model.name);
        let (g, note) = groups(&device(model.name, r));
        let untried = not_tried(model).is_some();
        assert_eq!(note.contains("nobody has tried"), untried, "{}", model.name);
        assert!(note.starts_with("Every setting shows"), "{note}");
        assert!(g.iter().all(|g| !g.rows.is_empty()), "{}", model.name);
        let rows: Vec<Row> = g.into_iter().flat_map(|g| g.rows).collect();
        assert_eq!(values(&rows), [], "{}: {rows:?}", model.name);
        // the presets and five bands, then one row each
        let want = 6
            + usize::from(!model.modes().is_empty())
            + usize::from(model.has_hear_through_level())
            + model.switches().len()
            + model.extras().len();
        assert_eq!(rows.len(), want, "{}: {rows:?}", model.name);
    }
}

// `jabra-headset`: an Evolve2 85 has the older noise control, and its words are those of headphones.
#[test]
fn headphones_have_their_own_words() {
    let name = "Jabra Evolve2 85";
    let (g, note) = groups(&device(name, of_the_model(name)));
    assert!(note.ends_with("the headphones confirm it."), "{note}");
    let text = format!("{g:?}");
    for words in [
        "Wear detection",
        "Pause when taken off",
        "Mute by taking the headphones off",
        "The headphones do not say whether their equalizer is on.",
    ] {
        assert!(text.contains(words), "{words}");
    }
    assert!(!text.contains("earbud"), "{text}");
    let Row::Choice(noise) = &g[0].rows[0] else {
        panic!("{:?}", g[0].rows);
    };
    assert_eq!(noise.title, "Noise control");
    assert_eq!(noise.options.len(), 4);
    assert_eq!(
        noise.write(3),
        Some(Setting::Jabra(JabraSetting::Extra(
            Extra::OlderNoiseControl,
            3
        )))
    );
}

// `jabra-curve`
#[test]
fn a_curve_this_app_does_not_know_is_one_row_with_the_reason() {
    let name = "Jabra Elite 65t";
    let mut r = of_the_model(name);
    r.equalizer = no("another curve");
    let (g, _) = groups(&device(name, r));
    let sound = g.iter().find(|g| g.title == "Sound").unwrap();
    assert_eq!(values(&sound.rows), [("EQ preset", None)]);
    assert_eq!(sound.rows.len(), 1);
}

fn nothing(reason: &str) -> JabraReadings {
    JabraReadings {
        noise_mode: no(reason),
        hear_through_level: no(reason),
        equalizer: no(reason),
        equalizer_bands: None,
        in_ear_detection: no(reason),
        auto_pause: no(reason),
        reduce_wind: no(reason),
        extras: BTreeMap::new(),
    }
}

// No model is left that is known by name only; the page still has the state for one.
#[test]
fn a_model_known_by_name_only_says_so() {
    let model = JabraModel {
        name: "Jabra Speak2 75",
        body: Body::Headband,
        products: &[],
        access: dc_api::jabra::Access::None,
    };
    let s = device(model.name, nothing("not asked"));
    let page = name_only(Kit::new(&s, &Writes::new(), &now()), &model);
    let text = format!("{page:?}");
    assert!(text.contains(NAME_ONLY_NOTE), "{text}");
    assert!(
        text.contains(
            "Device Center knows the Jabra Speak2 75 by name only, so it sends it nothing and \
             shows neither its battery nor its settings."
        ),
        "{text}"
    );
}

// `jabra-gaia`: the mode first, then the level, in rows that other models have.
#[test]
fn an_elite_5_has_its_modes_as_a_choice() {
    let name = "Jabra Elite 5";
    let (g, _) = groups(&device(name, of_the_model(name)));
    let Row::Choice(noise) = &g[0].rows[0] else {
        panic!("{:?}", g[0].rows);
    };
    assert_eq!(noise.title, "Noise control");
    assert_eq!(noise.options.len(), 3);
    assert_eq!(
        noise.write(2),
        Some(Setting::Jabra(JabraSetting::Extra(Extra::NoiseModes, 2)))
    );
    // what the earbuds do not list has no row
    let mut r = of_the_model(name);
    r.extras
        .retain(|extra, _| *extra == Extra::HearThroughAlone);
    r.in_ear_detection = no("not there");
    r.auto_pause = no("not there");
    let (g, _) = groups(&device(name, r));
    let titles: Vec<_> = g.iter().map(|g| g.title.clone()).collect();
    assert_eq!(titles, ["Noise control", "Sound"]);
}

// Listed and never answered: the row says so, and offers no change.
#[test]
fn a_listed_setting_without_an_answer_offers_no_change() {
    let name = "Jabra Elite 5";
    let mut r = of_the_model(name);
    r.extras
        .insert(Extra::NoiseModes, Reading::Error(ReadError::NoReply));
    // The session never has both.
    r.extras.remove(&Extra::HearThroughAlone);
    r.hear_through_level = no("another highest level");
    let (g, _) = groups(&device(name, r));
    assert_eq!(g[0].title, "Noise control");
    let [Row::Value(noise)] = g[0].rows.as_slice() else {
        panic!("one row without a control: {:?}", g[0].rows);
    };
    assert_eq!(
        (noise.title.as_str(), noise.value.as_deref()),
        ("Noise control", None)
    );
    assert_eq!(noise.sub.as_deref(), Some("Peak Buds did not answer."));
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
        equalizer_bands: None,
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
    for extra in dc_api::jabra::model_by_name(ELITE_8).unwrap().extras() {
        r.extras.insert(*extra, live(0));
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

// `jabra-gaia`: the bands and their ends are the earbuds' own, and nothing says that a preset turns the equalizer on.
#[test]
fn earbuds_that_say_their_bands_have_those() {
    let mut r = of_the_model("Jabra Elite 5");
    r.equalizer = live(Equalizer::Preset(EqPreset::TrebleBoost));
    let (g, _) = groups(&device("Jabra Elite 5", r));
    let sound = g.iter().find(|g| g.title == "Sound").unwrap();
    assert_eq!(sound.note.as_deref(), Some(EQ_NOTE_BANDS));
    let these: Vec<&Slider> = sound
        .rows
        .iter()
        .filter_map(|row| {
            if let Row::Slider(slider) = row {
                Some(slider)
            } else {
                None
            }
        })
        .collect();
    let titles: Vec<_> = these.iter().map(|s| s.title.as_str()).collect();
    assert_eq!(titles, ["100 Hz", "400 Hz", "1.5 kHz", "4 kHz", "9 kHz"]);
    let ends: Vec<_> = these.iter().map(|s| (s.range.min, s.range.max)).collect();
    assert_eq!(ends[0], (-360, 360));
    assert_eq!(ends[4], (-600, 600));
    // 40 % of 10 dB
    assert_eq!(these[4].value, 240);
    assert!(!format!("{sound:?}").contains("turns the equalizer on"));
    // The others keep their gains: 33 % of 6 dB, not of the bands of the other models.
    assert_eq!(
        these[4].targets.last().copied(),
        Some(set(JabraSetting::Curve([-72, -118, 0, 118, 600])))
    );
}
