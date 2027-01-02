//! Every expected text is the mock's (`design/mock/brands/nothing.js`; approved 2026-12-21 by the
//! coordinator, under the owner's delegation), and each test names the scene it checks. Which model
//! has what is dc-protocol's `nothing::models` and `nothing::guard` (`docs/nothing-id-audit.md`);
//! the values are made up.

use dc_api::DeviceSnapshot;
use dc_api::nothing::NothingHost;
use dc_api::testing::nothing_snapshot;
use dc_core::{Freshness, LinkState, ReadError, Timestamp};

use super::*;
use crate::view::fixtures::{at, live_at, now};
use crate::view::galaxy::WriteLine;
use crate::view::kit::{Choice, Group, ModeStrip, Row, Slider, Switch, Value};
use crate::view::labels::ModeStatus;

const NAME: &str = "Pocket Buds";
const EAR: u16 = 0xB171;
const EAR_2: u16 = 0xB155;
const HEADPHONE_A: u16 = 0xB190;
const BUDS_NEO: u16 = 0xB193;
const HEADPHONE_1: u16 = 0xB170;
const BUDS_PRO_2: u16 = 0xB172;
const BUDS_2A: u16 = 0xB185;
const CLIP_PRO: u16 = 0xB189;
/// Every id of `NOTHING_MODELS` and `EXTRA_MODELS`.
const ALL: [u16; 24] = [
    0xB184, 0xB172, 0xB187, 0xB185, 0xB179, 0xB163, 0xB168, 0xB193, 0xB175, 0xB164, 0xB170, 0xB162,
    0xB183, 0xB174, 0xB190, 0xB173, 0xB155, 0xB181, 0xB157, 0xB171, 0xB198, 0xB186, 0xB189, 0xB192,
];

fn state<T>(value: WriteState<T>) -> Reading<WriteState<T>> {
    Reading::Value {
        value,
        freshness: live_at("2026-11-25T14:32:00Z"),
    }
}

fn live<T>(value: T) -> Reading<WriteState<T>> {
    state(WriteState::Confirmed(value))
}

fn pending<T>(requested: T, last_confirmed: T) -> Reading<WriteState<T>> {
    state(WriteState::Pending {
        requested,
        last_confirmed,
        since: Timestamp::from_millis(0),
    })
}

fn gesture(control: NothingControl, press: NothingPress, action: NothingAction) -> NothingGesture {
    NothingGesture {
        control,
        press,
        action,
    }
}

/// Fills a reading the model has; one it lacks stays `Unsupported`, as in a session.
fn fill<T>(reading: &mut Reading<T>, value: Reading<T>) {
    if !matches!(reading, Reading::Unsupported { .. }) {
        *reading = value;
    }
}

/// A connected device of the model with everything it reports read.
fn device(id: u16) -> DeviceSnapshot {
    use NothingPress::{Double, Hold, Single};

    let mut s = nothing_snapshot(NAME, id).unwrap();
    s.link = LinkState::Connected {
        since: at("2026-11-25T14:00:00Z"),
    };
    let n = s.nothing.as_mut().unwrap();
    fill(&mut n.noise_control, live(NothingNoise::AncHigh));
    fill(&mut n.personalized_anc, live(true));
    let eq = n.choices.eq.first().copied();
    fill(&mut n.eq_preset, live(eq.unwrap_or(NothingEq::Balanced)));
    fill(
        &mut n.enhanced_bass,
        live(EnhancedBass {
            enabled: true,
            level: (id != BUDS_NEO).then_some(3),
        }),
    );
    fill(&mut n.low_latency, live(false));
    fill(&mut n.in_ear_detection, live(true));
    fill(&mut n.spatial_audio, live(false));
    fill(&mut n.multipoint, live(true));
    fill(
        &mut n.custom_eq,
        live(NothingCurve {
            bass: 3,
            mid: 0,
            treble: -2,
        }),
    );
    let table = match id {
        HEADPHONE_1 => vec![
            gesture(NothingControl::Wheel, Hold, NothingAction::NoiseCycle),
            gesture(NothingControl::Button, Single, NothingAction::ChannelHop),
            gesture(NothingControl::Button, Hold, NothingAction::Assistant),
        ],
        _ => vec![
            gesture(NothingControl::Left, Double, NothingAction::Next),
            gesture(NothingControl::Left, Hold, NothingAction::NoiseCycle),
            gesture(NothingControl::Right, Hold, NothingAction::NoiseCycle),
        ],
    };
    fill(&mut n.gestures, live(table));
    let host = |name: &str, this_computer, connected| NothingHost {
        name: name.to_owned(),
        this_computer,
        connected,
    };
    fill(
        &mut n.paired_devices,
        Reading::Value {
            value: NothingHosts {
                list: vec![
                    host("Laptop", true, Some(true)),
                    host("Work phone", false, Some(false)),
                    host(" ", false, None),
                ],
                more: false,
            },
            freshness: live_at("2026-11-25T14:32:00Z"),
        },
    );
    s
}

fn with(id: u16, change: impl FnOnce(&mut NothingReadings)) -> DeviceSnapshot {
    let mut s = device(id);
    change(s.nothing.as_mut().unwrap());
    s
}

fn groups(s: &DeviceSnapshot) -> (Vec<Group>, Option<String>) {
    match page(s, &Writes::new(), &now()).unwrap() {
        Page::Groups { groups, footnote } => (groups, footnote),
        other @ (Page::Loading { .. } | Page::Notice(_)) => panic!("{other:?}"),
    }
}

fn rows(s: &DeviceSnapshot) -> Vec<Row> {
    groups(s).0.into_iter().flat_map(|g| g.rows).collect()
}

fn strip(s: &DeviceSnapshot) -> ModeStrip {
    rows(s)
        .into_iter()
        .find_map(|r| match r {
            Row::ModeStrip(m) => Some(m),
            Row::Choice(_) | Row::Switch(_) | Row::Slider(_) | Row::Value(_) | Row::Reason(_) => {
                None
            }
        })
        .unwrap()
}

fn find<T>(s: &DeviceSnapshot, title: &str, of: impl Fn(Row) -> Option<(String, T)>) -> Option<T> {
    rows(s)
        .into_iter()
        .filter_map(of)
        .find_map(|(t, row)| (t == title).then_some(row))
}

fn choice(s: &DeviceSnapshot, title: &str) -> Option<Choice> {
    find(s, title, |r| match r {
        Row::Choice(c) => Some((c.title.clone(), c)),
        Row::ModeStrip(_) | Row::Switch(_) | Row::Slider(_) | Row::Value(_) | Row::Reason(_) => {
            None
        }
    })
}

fn switch(s: &DeviceSnapshot, title: &str) -> Option<Switch> {
    find(s, title, |r| match r {
        Row::Switch(c) => Some((c.title.clone(), c)),
        Row::ModeStrip(_) | Row::Choice(_) | Row::Slider(_) | Row::Value(_) | Row::Reason(_) => {
            None
        }
    })
}

fn slider(s: &DeviceSnapshot, title: &str) -> Option<Slider> {
    find(s, title, |r| match r {
        Row::Slider(c) => Some((c.title.clone(), c)),
        Row::ModeStrip(_) | Row::Choice(_) | Row::Switch(_) | Row::Value(_) | Row::Reason(_) => {
            None
        }
    })
}

fn value(s: &DeviceSnapshot, title: &str) -> Option<Value> {
    find(s, title, |r| match r {
        Row::Value(c) => Some((c.title.clone(), c)),
        Row::ModeStrip(_) | Row::Choice(_) | Row::Switch(_) | Row::Slider(_) | Row::Reason(_) => {
            None
        }
    })
}

fn labels(c: &Choice) -> Vec<&str> {
    c.options.iter().map(|o| o.label.as_str()).collect()
}

fn status(m: &ModeStrip) -> &str {
    match &m.block.status {
        ModeStatus::Line { text, .. } | ModeStatus::Note(text) => text,
        other @ (ModeStatus::LastKnown
        | ModeStatus::Earlier { .. }
        | ModeStatus::Waiting { .. }
        | ModeStatus::Failed { .. }
        | ModeStatus::Confirmed { .. }
        | ModeStatus::Refused(_)) => panic!("{other:?}"),
    }
}

fn nothing(setting: NothingSetting) -> Setting {
    Setting::Nothing(setting)
}

// Scene `nothing`.
#[test]
fn the_nothing_ear_has_its_settings() {
    let s = device(EAR);
    let titles: Vec<String> = groups(&s).0.into_iter().map(|g| g.title).collect();
    assert_eq!(titles, ["Noise control", "Sound", "Controls"]);
    let m = strip(&s);
    let segments: Vec<&str> = m.block.buttons.iter().map(|b| b.label).collect();
    assert_eq!(
        segments,
        ["Off", "Transparency", "Noise Cancelling", "Adaptive"]
    );
    assert_eq!(
        status(&m),
        "Noise cancelling, high \u{b7} confirmed by the device"
    );
    let level = choice(&s, "Noise cancelling level").unwrap();
    assert_eq!(labels(&level), ["Low", "Mid", "High"]);
    assert_eq!(
        level.write(0),
        Some(nothing(NothingSetting::NoiseControl(NothingNoise::AncLow)))
    );
    let eq = choice(&s, "EQ preset").unwrap();
    assert_eq!(
        labels(&eq),
        ["Balanced", "Voice", "More treble", "More bass", "Custom"]
    );
    // The CMF Buds Neo has the two presets whose number is disputed (`guard::OFF_PRESETS`).
    assert!(rows(&device(BUDS_NEO)).contains(&Row::Reason(
        "Dirac and Custom are turned off for this model until they are checked on a real device."
            .to_owned()
    )));
    let personal = value(&s, "Personalised noise cancelling").unwrap();
    assert_eq!(personal.value, None);
    assert_eq!(
        personal.sub.as_deref(),
        Some("Not confirmed on this model yet, so Device Center does not show it.")
    );
    // The model has none, and what is not supported on it yet has no row either.
    for title in ["Spatial audio", "Custom EQ", "Gestures", "Paired devices"] {
        assert_eq!(value(&s, title), None, "{title}");
        assert!(switch(&s, title).is_none(), "{title}");
    }
}

// The level alone waits: the strip stays confirmed (scene `nothing-level-wait`).
#[test]
fn a_level_change_is_the_level_rows() {
    let s = with(EAR, |n| {
        n.noise_control = pending(NothingNoise::AncLow, NothingNoise::AncHigh);
    });
    let m = strip(&s);
    assert_eq!(
        status(&m),
        "Noise cancelling, high \u{b7} confirmed by the device"
    );
    assert!(m.block.buttons.iter().all(|b| !b.enabled && !b.pending));
    let level = choice(&s, "Noise cancelling level").unwrap();
    assert_eq!(
        level.line,
        WriteLine::Waiting(format!("Waiting for {NAME} to confirm\u{2026}"))
    );
    assert!(level.options[0].pending && level.options[2].on);
}

// Scenes `nothing-nc-wait` and `nothing-nc-failed`, and leaving noise cancelling: the change is the
// strip's alone.
#[test]
fn a_mode_change_is_the_strips() {
    let s = with(EAR, |n| {
        n.noise_control = live(NothingNoise::Transparency);
    });
    let m = strip(&s);
    let high = Some(nothing(NothingSetting::NoiseControl(NothingNoise::AncHigh)));
    assert_eq!(m.write(2), high, "the strongest level the model has");
    assert_eq!(choice(&s, "Noise cancelling level"), None);
    let waits = with(EAR, |n| {
        n.noise_control = pending(NothingNoise::AncHigh, NothingNoise::Transparency);
    });
    assert_eq!(
        status(&strip(&waits)),
        format!("Waiting for {NAME} to confirm Noise cancelling, high\u{2026}")
    );
    assert!(!switch(&waits, "Low latency").unwrap().enabled);
    let failed = with(EAR, |n| {
        n.noise_control = state(WriteState::NotConfirmed {
            requested: NothingNoise::AncHigh,
            last_confirmed: NothingNoise::Transparency,
        });
    });
    let m = strip(&failed);
    assert_eq!(
        status(&m),
        format!("{NAME} did not confirm Noise cancelling, high. Still on Transparency.")
    );
    assert_eq!(m.retry, high);
    let leaving = with(EAR, |n| {
        n.noise_control = pending(NothingNoise::Off, NothingNoise::AncHigh);
    });
    let level = choice(&leaving, "Noise cancelling level").unwrap();
    assert_eq!(level.line, WriteLine::None);
}

// Every model's strip offers exactly the model's modes (rule A10), and the level row its levels.
#[test]
fn the_strip_follows_the_model() {
    let modes = |id| {
        let s = device(id);
        let all: Vec<&str> = strip(&s).block.buttons.iter().map(|b| b.label).collect();
        let levels = choice(&s, "Noise cancelling level");
        let levels = levels.map(|c| labels(&c).join(" "));
        (all.join(" "), levels)
    };
    // Buds Pro: levels without adaptive. Ear (1): high and low.
    assert_eq!(
        modes(0xB163),
        (
            "Off Transparency Noise Cancelling".to_owned(),
            Some("Low Mid High".to_owned())
        )
    );
    assert_eq!(modes(0xB181).1.as_deref(), Some("Low High"));
}

// Scene `nothing-eq-unknown`: the device's preset has a number the sources name differently.
#[test]
fn a_preset_without_a_settled_number_selects_none() {
    let s = with(EAR, |n| {
        n.eq_preset = Reading::Error(ReadError::InvalidValue {
            what: "equalizer preset",
            raw: 3,
        });
    });
    let eq = choice(&s, "EQ preset").unwrap();
    assert!(eq.options.iter().all(|o| !o.on) && !eq.enabled);
    assert_eq!(
        eq.notes,
        ["EQ preset: unrecognised value (0x03). No option is selected."]
    );
}

// Scenes `nothing-bass-wait` and `nothing-bass-off`: one setting on the device, two rows here.
#[test]
fn enhanced_bass_is_a_switch_and_a_level() {
    let bass = |enabled, level| EnhancedBass {
        enabled,
        level: Some(level),
    };
    let s = device(EAR);
    let level = slider(&s, "Bass level").unwrap();
    assert_eq!((level.range, level.words.as_str()), (Range::new(1, 5), "3"));
    assert_eq!(
        level.write(4),
        Some(nothing(NothingSetting::EnhancedBass(bass(true, 5))))
    );
    assert_eq!(
        switch(&s, "Enhanced bass").unwrap().write(),
        Some(nothing(NothingSetting::EnhancedBass(bass(false, 3))))
    );
    let waits = with(EAR, |n| {
        n.enhanced_bass = pending(bass(true, 5), bass(true, 3));
    });
    assert!(!switch(&waits, "Enhanced bass").unwrap().pending);
    assert_eq!(
        slider(&waits, "Bass level").unwrap().line,
        WriteLine::Waiting(format!("Waiting for {NAME} to confirm 5\u{2026}"))
    );
    let off = with(EAR, |n| n.enhanced_bass = live(bass(false, 2)));
    let level = slider(&off, "Bass level").unwrap();
    assert!(!level.enabled);
    assert_eq!(
        level.sub.as_deref(),
        Some("Turn on Enhanced bass to change the level.")
    );
    // A level of 0 is not one that can be asked for.
    let zero = with(EAR, |n| n.enhanced_bass = live(bass(false, 0)));
    assert_eq!(
        switch(&zero, "Enhanced bass").unwrap().write(),
        Some(nothing(NothingSetting::EnhancedBass(bass(true, 1))))
    );
}

// Scenes `nothing`, `nothing-single`, `nothing-pro2`: a switch that says what it does, or the value and
// that changing it restarts the device, as `dcx` refuses it.
#[test]
fn multipoint_warns_or_is_only_read() {
    let on = switch(&device(EAR), "Multipoint").unwrap();
    assert_eq!(
        on.sub.as_deref(),
        Some("Turning it off disconnects the other device.")
    );
    let off = |id| {
        let s = with(id, |n| n.multipoint = live(false));
        switch(&s, "Multipoint").unwrap().sub.unwrap()
    };
    assert_eq!(off(EAR), "The earbuds keep one connection at a time.");
    assert_eq!(
        off(HEADPHONE_1),
        "The headphones keep one connection at a time."
    );
    // `dual_connection_reboot` in the model table.
    for id in [EAR_2, BUDS_PRO_2, 0xB187, 0xB168, 0xB164, 0xB190] {
        let s = device(id);
        assert!(switch(&s, "Multipoint").is_none(), "{id:04X}");
        let row = value(&s, "Multipoint").unwrap();
        assert_eq!(row.value.as_deref(), Some("On"));
        assert_eq!(
            row.sub.as_deref(),
            Some("Changing multipoint restarts this device, so it can only be read here.")
        );
    }
}

// Scene `nothing-neo`: the CMF Buds 2a's bass can be changed since 2026-12-24 (`guard::lists`, two owners).
#[test]
fn what_is_turned_off_or_only_read_says_why() {
    let s = device(BUDS_NEO);
    let bass = value(&s, "Enhanced bass").unwrap();
    assert_eq!(bass.value.as_deref(), Some("On"));
    assert_eq!(
        bass.sub.as_deref(),
        Some("Not confirmed on this model yet, so Device Center only shows it.")
    );
    let level = value(&s, "Bass level").unwrap();
    assert_eq!(level.value, None);
    assert_eq!(level.sub.as_deref(), Some("Not known on this model yet."));
    // An Ear (Stick) (B157), which has no scene: BudsLink and ear-web have other numbers.
    let noise = value(&device(0xB157), "Noise control").unwrap();
    assert_eq!(noise.value, None);
    assert_eq!(
        noise.sub.as_deref(),
        Some("Not confirmed on this model yet, so Device Center does not show it.")
    );
    // A CMF Buds 2 Plus: its own curve. (The Buds Pro 2's low latency stood here until 2026-12-25: `guard::RESTS_ON`.)
    let curve = value(&device(0xB184), "Custom EQ").unwrap();
    assert!(curve.value.is_some());
    assert_eq!(
        curve.sub.as_deref(),
        Some("Not confirmed on this model yet, so Device Center only shows it.")
    );
    assert!(switch(&device(BUDS_PRO_2), "Low latency").is_some());
}

// Scene `nothing-cmf2a`.
#[test]
fn the_bass_and_latency_of_the_buds_2a_can_be_changed() {
    let s = device(BUDS_2A);
    assert!(switch(&s, "Enhanced bass").is_some());
    assert!(slider(&s, "Bass level").is_some());
    assert!(switch(&s, "Low latency").is_some());
}

// Scene `nothing-cmf2a`: noise cancelling without levels.
#[test]
fn the_buds_2a_has_three_modes_and_no_level() {
    let s = with(BUDS_2A, |n| {
        n.noise_control = live(NothingNoise::NoiseCancelling);
    });
    let m = strip(&s);
    let segments: Vec<&str> = m.block.buttons.iter().map(|b| b.label).collect();
    assert_eq!(segments, ["Off", "Transparency", "Noise Cancelling"]);
    assert_eq!(
        status(&m),
        "Noise cancelling \u{b7} confirmed by the device"
    );
    assert_eq!(choice(&s, "Noise cancelling level"), None);
    assert_eq!(
        m.write(0),
        Some(nothing(NothingSetting::NoiseControl(NothingNoise::Off)))
    );
}

// Scenes `nothing-pro2` (written) and `nothing-headphone` (only read).
#[test]
fn the_curve_is_a_slider_per_band_or_a_value() {
    let s = device(BUDS_PRO_2);
    let treble = slider(&s, "Treble").unwrap();
    assert_eq!(treble.words, "-2 dB");
    assert_eq!(treble.range, Range::new(-6, 6));
    assert_eq!(
        treble.write(12),
        Some(nothing(NothingSetting::CustomEq(NothingCurve {
            bass: 3,
            mid: 0,
            treble: 6
        })))
    );
    // One band waits, the others stay confirmed.
    let curve = |bass| NothingCurve {
        bass,
        mid: 0,
        treble: 0,
    };
    let waits = with(BUDS_PRO_2, |n| n.custom_eq = pending(curve(4), curve(0)));
    assert_eq!(
        slider(&waits, "Bass").unwrap().line,
        WriteLine::Waiting(format!("Waiting for {NAME} to confirm +4 dB\u{2026}"))
    );
    assert_eq!(slider(&waits, "Mid").unwrap().line, WriteLine::None);

    let headphone = device(HEADPHONE_1);
    let row = value(&headphone, "Custom EQ").unwrap();
    assert_eq!(
        row.value.as_deref(),
        Some("Bass +3 dB, Mid 0 dB, Treble -2 dB")
    );
    assert!(
        row.sub
            .unwrap()
            .starts_with("Not confirmed on this model yet, so Device Center only shows it")
    );
}

// Scenes `nothing-pro2`, `nothing-gesture-wait`, `nothing-headphone` and `nothing-ear2`.
#[test]
fn gestures_are_chosen_or_shown() {
    let s = device(BUDS_PRO_2);
    let double = choice(&s, "Left: double press").unwrap();
    assert_eq!(
        labels(&double),
        [
            "Play or pause",
            "Previous track",
            "Next track",
            "Voice assistant",
            "Nothing"
        ]
    );
    assert_eq!(
        double.write(0),
        Some(nothing(NothingSetting::Gesture(gesture(
            NothingControl::Left,
            NothingPress::Double,
            NothingAction::PlayPause
        ))))
    );
    let hold = choice(&s, "Right: press and hold").unwrap();
    assert_eq!(hold.sub.as_deref(), Some("One setting for both earbuds"));

    // The table is one reading: only the press that changes waits.
    let table = |action| {
        vec![
            gesture(NothingControl::Left, NothingPress::Double, action),
            gesture(
                NothingControl::Left,
                NothingPress::Triple,
                NothingAction::Next,
            ),
        ]
    };
    let waits = with(BUDS_PRO_2, |n| {
        n.gestures = pending(table(NothingAction::Next), table(NothingAction::None));
    });
    assert!(matches!(
        choice(&waits, "Left: double press").unwrap().line,
        WriteLine::Waiting(_)
    ));
    let other = choice(&waits, "Left: triple press").unwrap();
    assert_eq!((other.line, other.enabled), (WriteLine::None, false));

    // An action for a Nothing phone is shown and never offered.
    let button = choice(&device(HEADPHONE_1), "Button: single press").unwrap();
    assert!(!labels(&button).contains(&"Channel hop"));
    assert_eq!(
        button.notes,
        ["Button: single press: Channel hop. No option is selected."]
    );

    // Read only, with the reason once. No model is left where it is so (the Ear (2) was one until 2026-12-25).
    let ear_2 = with(EAR_2, |n| {
        n.choices.gestures.clear();
        let reason = "not confirmed on this model yet, so Device Center only shows it";
        n.read_only.push((NothingFeature::Gestures, reason));
    });
    assert_eq!(
        value(&ear_2, "Left: double press")
            .unwrap()
            .value
            .as_deref(),
        Some("Next track")
    );
    let note = groups(&ear_2)
        .0
        .into_iter()
        .find(|g| g.title == "Gestures")
        .and_then(|g| g.note);
    assert_eq!(
        note.as_deref(),
        Some("Not confirmed on this model yet, so Device Center only shows it.")
    );
}

// Scene `nothing-headphone`. A link the headset does not speak of is never called connected or not.
#[test]
fn paired_devices_are_listed_with_what_is_known() {
    let s = device(HEADPHONE_1);
    let said = |name| value(&s, name).unwrap().value.unwrap();
    assert_eq!(said("Laptop"), "This computer");
    assert_eq!(said("Work phone"), "Not connected");
    assert_eq!(said("Unnamed device"), "Paired");
    let note = groups(&s).0.pop().unwrap().note;
    assert_eq!(
        note.as_deref(),
        Some("The list comes from the headphones. Device Center only reads it.")
    );
}

// Scene `nothing-open`: nothing is changed, so the footnote says why once. No model is left where everything is only read
// (the Ear (open) was one until 2026-12-24, its presets until 2026-12-25), so this one has told only its preset, which is.
#[test]
fn a_model_that_is_only_read_says_so_once() {
    fn untold<T>(reading: &mut Reading<T>) {
        *reading = Reading::Unsupported {
            reason: "not told".to_owned(),
        };
    }
    let s = with(HEADPHONE_A, |n| {
        untold(&mut n.noise_control);
        untold(&mut n.personalized_anc);
        untold(&mut n.enhanced_bass);
        untold(&mut n.low_latency);
        untold(&mut n.in_ear_detection);
        untold(&mut n.spatial_audio);
        untold(&mut n.multipoint);
        untold(&mut n.custom_eq);
        untold(&mut n.gestures);
        untold(&mut n.paired_devices);
    });
    let (groups, footnote) = groups(&s);
    assert_eq!(
        footnote.as_deref(),
        Some(
            "Device Center only shows the settings of this model. Change them in the Nothing X app."
        )
    );
    let rows: Vec<Row> = groups.into_iter().flat_map(|g| g.rows).collect();
    assert_ne!(rows, []);
    for row in rows {
        assert!(matches!(&row, Row::Value(v) if v.sub.is_none()), "{row:?}");
    }
}

// Scene `nothing-clip`: a model that is only recognised. No model is left of which nothing is known (the Clip Pro was one until
// 2026-12-25), so here one says it of every reading.
#[test]
fn a_model_with_no_checked_command_says_so() {
    fn unknown<T>(reading: &mut Reading<T>) {
        *reading = Reading::Unsupported {
            reason: "the settings of this model are not confirmed yet, so Device Center does not show them"
                .to_owned(),
        };
    }
    let s = with(CLIP_PRO, |n| {
        unknown(&mut n.noise_control);
        unknown(&mut n.personalized_anc);
        unknown(&mut n.eq_preset);
        unknown(&mut n.enhanced_bass);
        unknown(&mut n.low_latency);
        unknown(&mut n.power_off);
        unknown(&mut n.in_ear_detection);
        unknown(&mut n.spatial_audio);
        unknown(&mut n.multipoint);
        unknown(&mut n.custom_eq);
        unknown(&mut n.gestures);
        unknown(&mut n.paired_devices);
        n.turned_off.clear();
    });
    let (groups, footnote) = groups(&s);
    assert_eq!(groups, []);
    assert_eq!(
        footnote.as_deref(),
        Some(
            "The settings of this model are not confirmed yet, so Device Center does not show them."
        )
    );
}

// Rules A5 and A10 over every model: a control is drawn exactly where dc-api takes the change, and
// every feature that is turned off or only read says why. Where nothing can be changed, the footnote
// says it for the settings that are shown.
#[test]
fn every_model_follows_dc_api() {
    use NothingFeature as F;
    let mut said_once = Vec::new();
    for id in ALL {
        let s = device(id);
        let once = groups(&s).1.as_deref()
            == Some(
                "Device Center only shows the settings of this model. Change them in the Nothing X app.",
            );
        if once {
            said_once.push(id);
        }
        let n = s.nothing.as_ref().unwrap();
        let unsupported = |r: &Reading<WriteState<bool>>| matches!(r, Reading::Unsupported { .. });
        for (feature, title, reading) in [
            (F::PersonalizedAnc, PERSONALIZED, &n.personalized_anc),
            (F::Spatial, SPATIAL, &n.spatial_audio),
            (F::InEar, IN_EAR, &n.in_ear_detection),
            (F::Latency, LATENCY, &n.low_latency),
            (F::Multipoint, MULTIPOINT, &n.multipoint),
        ] {
            let refused = n.change_refusal(feature);
            let can = refused.is_none() && !unsupported(reading);
            assert_eq!(switch(&s, title).is_some(), can, "{id:04X} {title}");
            let why = value(&s, title).and_then(|v| v.sub);
            let said = refused
                .filter(|_| !once || unsupported(reading))
                .map(sentence);
            assert_eq!(why, said, "{id:04X} {title}");
        }
        assert_eq!(
            choice(&s, EQ).is_some(),
            !n.choices.eq.is_empty(),
            "{id:04X}"
        );
        assert_eq!(slider(&s, "Mid").is_some(), n.choices.custom_eq, "{id:04X}");
        assert!(crate::view::device::settings_notice(&s).is_none());
    }
    // The CMF Buds Neo and the Ear (open) were here until two sources were found for each (2026-12-24).
    assert_eq!(said_once, [0_u16; 0]);
}

// Scenes `nothing-lost`, `nothing-reading`.
#[test]
fn an_old_or_missing_value_is_never_live() {
    let mut lost = device(EAR);
    lost.link = LinkState::Lost {
        at: at("2026-11-25T14:29:00Z"),
    };
    let since = Freshness::Stale {
        since: at("2026-11-25T14:29:00Z"),
    };
    let n = lost.nothing.as_mut().unwrap();
    if let Reading::Value { freshness, .. } = &mut n.noise_control {
        *freshness = since;
    }
    assert!(strip(&lost).block.buttons.iter().all(|b| !b.enabled));
    assert!(!switch(&lost, "Low latency").unwrap().enabled);

    let mut reading = nothing_snapshot(NAME, EAR).unwrap();
    reading.link = LinkState::Connected { since: now().at };
    let n = reading.nothing.as_mut().unwrap();
    n.noise_control = Reading::Error(ReadError::NotReadYet);
    assert!(matches!(
        page(&reading, &Writes::new(), &now()),
        Some(Page::Loading { .. })
    ));
}

// A device whose model is not known yet has no page of its own, whatever the link.
#[test]
fn no_page_without_a_model() {
    let mut s = device(EAR);
    s.model = None;
    assert_eq!(page(&s, &Writes::new(), &now()), None);
}

// design/mock/brands/nothing.js, scene `nothing-cmf-timer`.
#[test]
fn the_timed_power_off_of_the_cmf_headphone_pro_has_a_row_and_a_put_back() {
    let mut s = device(0xB175);
    let n = s.nothing.as_mut().unwrap();
    n.power_off = live(120);
    n.power_off_standby = Some(false);
    let row = choice(&s, "Turn off after").unwrap();
    let labels: Vec<_> = row.options.iter().map(|o| o.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "30 minutes",
            "60 minutes",
            "120 minutes",
            "180 minutes",
            "240 minutes"
        ]
    );
    // No source says when the time runs.
    assert_eq!(
        row.sub.as_deref(),
        Some("We do not know if it also turns off while music plays.")
    );
    let set = |s| Some(Setting::Nothing(s));
    assert_eq!(row.write(0), set(NothingSetting::PowerOffTime(30)));
    assert_eq!(row.write(2), None, "it is on");
    assert!(choice(&s, "Turn off after, before the first change").is_none());
    s.nothing.as_mut().unwrap().power_off_before = Some(30);
    let back = choice(&s, "Turn off after, before the first change").unwrap();
    assert_eq!(back.options[0].label, "Put back: 30 minutes");
    assert_eq!(back.write(0), set(NothingSetting::PutBackPowerOffTime));
    assert!(back.notes.is_empty(), "{:?}", back.notes);
}
