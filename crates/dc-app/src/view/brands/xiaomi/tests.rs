//! The Xiaomi and Redmi page (gap G136). The expected lines are the mock's
//! (`design/mock/brands/xiaomi.js`, approved 2026-12-21 by the coordinator, under the owner's
//! delegation) and the page kit's; what each model has and takes is `docs/xiaomi-id-audit.md`'s.

use dc_api::SettingsSupport;
use dc_api::xiaomi::XIAOMI_MODELS;
use dc_core::{Brand, DeviceClass, DeviceId, Freshness, LinkState, Timestamp};

use super::*;
use crate::view::fixtures::{at, live_at, now};
use crate::view::galaxy::WriteLine;
use crate::view::kit::{CONFIRMED_NOTE, Choice, Group, Row, Slider, Switch, Value};

const NAME: &str = "Metro Buds";
/// provenance: derived-doc docs/xiaomi-id-audit.md "Result" ("24 also read some settings").
const MODELS_WITH_SETTINGS: usize = 24;
/// The two reasons, as dc-api gives them (`dc_api::xiaomi::read_only_reason`).
const NOT_CHANGED: &str = "Not confirmed on this model yet, so Device Center only shows it.";
const READ_ONLY_NOTE: &str =
    "Device Center only shows the settings of this model. Change them in the Xiaomi Earbuds app.";
/// The footnote where most rows are only shown.
const ONLY_SHOWN_NOTE: &str = "Device Center only shows the settings without a control on this model. Change them in the Xiaomi Earbuds app.";

fn read<T>(value: T) -> Reading<T> {
    Reading::Value {
        value,
        freshness: live_at("2026-11-25T14:32:00Z"),
    }
}

fn live<T>(value: T) -> Reading<WriteState<T>> {
    read(WriteState::Confirmed(value))
}

fn no<T>() -> Reading<T> {
    Reading::Unsupported {
        reason: "not on this model".to_owned(),
    }
}

/// The gestures of the mock's Metro Buds.
fn taps() -> Vec<Gesture> {
    use GestureAction::{Next, NoAction, PlayPause, Previous, VolumeDown, VolumeUp};
    [
        (GestureKind::Single, NoAction, NoAction),
        (GestureKind::Double, PlayPause, PlayPause),
        (GestureKind::Triple, Previous, Next),
        (GestureKind::Hold, VolumeUp, VolumeDown),
    ]
    .map(|(kind, left, right)| Gesture { kind, left, right })
    .to_vec()
}

/// Connected earbuds of `model`, with a value for each setting the model reads.
fn buds(model: &'static str) -> DeviceSnapshot {
    let mut s = DeviceSnapshot::not_connected(
        DeviceId::from_bytes([6; 16]),
        Some(NAME.to_owned()),
        Some(model),
        Some(DeviceClass::Earbuds),
    );
    s.brand = Some(Brand::Xiaomi);
    s.settings = SettingsSupport::CliOnly;
    s.link = LinkState::Connected {
        since: at("2026-11-25T14:00:00Z"),
    };
    let buds = model_of(&s).unwrap();
    let caps = buds.caps;
    let level = NoiseLevel::of(buds, NoiseControl::NoiseCancelling, 0);
    s.xiaomi = Some(XiaomiReadings {
        noise_control: if caps.noise_control {
            live(NoiseControl::NoiseCancelling)
        } else {
            no()
        },
        noise_level: level.map_or_else(no, live),
        auto_noise: if buds.auto_noise() { live(false) } else { no() },
        auto_answer: if buds.auto_answer() {
            live(false)
        } else {
            no()
        },
        eq_preset: if caps.eq_presets.is_empty() {
            no()
        } else {
            live(EqPreset::Standard)
        },
        low_latency: if caps.low_latency { live(false) } else { no() },
        gestures: if caps.gestures { live(taps()) } else { no() },
    });
    s
}

fn play() -> DeviceSnapshot {
    buds("Redmi Buds 6 Play")
}

fn readings(s: &mut DeviceSnapshot) -> &mut XiaomiReadings {
    s.xiaomi.as_mut().unwrap()
}

fn page_of(s: &DeviceSnapshot) -> Page {
    page(s, &Writes::new(), &now()).expect("a page")
}

fn groups(s: &DeviceSnapshot) -> (Vec<Group>, String) {
    match page_of(s) {
        Page::Groups { groups, footnote } => (groups, footnote.unwrap_or_default()),
        other @ (Page::Loading { .. } | Page::Notice(_)) => panic!("not groups: {other:?}"),
    }
}

fn rows(s: &DeviceSnapshot) -> Vec<Row> {
    groups(s).0.into_iter().flat_map(|g| g.rows).collect()
}

fn choice(s: &DeviceSnapshot, title: &str) -> Choice {
    rows(s)
        .into_iter()
        .find_map(|r| match r {
            Row::Choice(c) if c.title == title => Some(c),
            Row::ModeStrip(_)
            | Row::Choice(_)
            | Row::Switch(_)
            | Row::Slider(_)
            | Row::Value(_)
            | Row::Reason(_) => None,
        })
        .unwrap_or_else(|| panic!("no choice {title}"))
}

fn latency(s: &DeviceSnapshot) -> Switch {
    rows(s)
        .into_iter()
        .find_map(|r| match r {
            Row::Switch(s) => Some(s),
            Row::ModeStrip(_)
            | Row::Choice(_)
            | Row::Slider(_)
            | Row::Value(_)
            | Row::Reason(_) => None,
        })
        .expect("the switch")
}

fn value(s: &DeviceSnapshot, title: &str) -> Value {
    rows(s)
        .into_iter()
        .find_map(|r| match r {
            Row::Value(v) if v.title == title => Some(v),
            Row::ModeStrip(_)
            | Row::Choice(_)
            | Row::Switch(_)
            | Row::Slider(_)
            | Row::Value(_)
            | Row::Reason(_) => None,
        })
        .unwrap_or_else(|| panic!("no value {title}"))
}

fn on(c: &Choice) -> Vec<&str> {
    c.options
        .iter()
        .filter(|o| o.on)
        .map(|o| o.label.as_str())
        .collect()
}

fn labels(c: &Choice) -> Vec<&str> {
    c.options.iter().map(|o| o.label.as_str()).collect()
}

fn gesture(kind: GestureKind, side: Side, action: GestureAction) -> Setting {
    Setting::Xiaomi(XiaomiSetting::Gesture { kind, side, action })
}

#[test]
fn a_model_that_reads_a_setting_has_a_page_and_no_other_has() {
    let mut drawn = 0;
    for model in &XIAOMI_MODELS {
        let s = buds(model.name);
        let has_page = page(&s, &Writes::new(), &now()).is_some();
        assert_eq!(has_page, model.caps.reads_settings(), "{}", model.name);
        assert_eq!(
            crate::view::brands::has_page(&s),
            has_page,
            "{}",
            model.name
        );
        drawn += usize::from(has_page);
    }
    assert_eq!(drawn, MODELS_WITH_SETTINGS);
    // Earbuds that have not said their model keep the notice.
    let mut s = play();
    s.model = Some(dc_api::xiaomi::FAMILY_LABEL);
    assert_eq!(page(&s, &Writes::new(), &now()), None);
    s.xiaomi = None;
    assert_eq!(page(&s, &Writes::new(), &now()), None);
}

// The link and the readings do not decide whether there is a page (`view::brands::has_page`).
#[test]
fn the_page_stays_when_the_link_is_lost() {
    let mut s = play();
    s.link = LinkState::Lost {
        at: at("2026-11-25T14:29:00Z"),
    };
    let since = at("2026-11-25T14:29:00Z");
    let x = readings(&mut s);
    x.eq_preset = Reading::Value {
        value: WriteState::Confirmed(EqPreset::Standard),
        freshness: Freshness::Stale { since },
    };
    let eq = choice(&s, "EQ preset");
    assert_eq!((on(&eq), eq.enabled), (vec!["Standard"], false));
    assert_eq!(eq.write(1), None);
    assert_eq!(latency(&s).write(), None);
}

#[test]
fn the_6_play_changes_its_preset_latency_and_gestures() {
    let s = play();
    let (groups, note) = groups(&s);
    assert_eq!(
        groups.iter().map(|g| g.title.as_str()).collect::<Vec<_>>(),
        ["Sound", "Left earbud", "Right earbud"]
    );
    assert_eq!(note, CONFIRMED_NOTE);

    let eq = choice(&s, "EQ preset");
    assert_eq!(
        labels(&eq),
        ["Standard", "Treble", "Bass", "Voice", "Boost volume"]
    );
    assert_eq!(on(&eq), ["Standard"]);
    assert_eq!(
        eq.write(2),
        Some(Setting::Xiaomi(XiaomiSetting::EqPreset(EqPreset::Bass)))
    );
    let low = latency(&s);
    assert_eq!(low.sub.as_deref(), Some("Less audio delay, for games"));
    assert_eq!(
        low.write(),
        Some(Setting::Xiaomi(XiaomiSetting::LowLatency(true)))
    );

    let double = choice(&s, "Left double tap");
    assert_eq!(on(&double), ["Play or pause"]);
    assert_eq!(
        double.write(2),
        Some(gesture(
            GestureKind::Double,
            Side::Left,
            GestureAction::Next
        ))
    );
    assert_eq!(on(&choice(&s, "Left triple tap")), ["Previous track"]);
    let right = choice(&s, "Right triple tap");
    assert_eq!(on(&right), ["Next track"]);
    assert_eq!(
        right.write(5),
        Some(gesture(
            GestureKind::Triple,
            Side::Right,
            GestureAction::NoAction
        ))
    );
    let hold = choice(&s, "Right touch and hold");
    assert_eq!(on(&hold), ["Volume down"]);
    assert_eq!(
        labels(&hold),
        [
            "Play or pause",
            "Previous track",
            "Next track",
            "Volume up",
            "Volume down",
            "Nothing",
            "Voice assistant"
        ]
    );
}

// Rule A5: the confirmed action stays, only the gesture asked for is marked, and all is off.
#[test]
fn a_gesture_that_waits_is_marked_on_its_own_row() {
    let mut asked = taps();
    asked[1].left = GestureAction::Next;
    let mut s = play();
    readings(&mut s).gestures = read(WriteState::Pending {
        requested: asked.clone(),
        last_confirmed: taps(),
        since: Timestamp::from_millis(0),
    });
    let left = choice(&s, "Left double tap");
    assert_eq!(on(&left), ["Play or pause"]);
    assert!(left.options[2].pending && !left.enabled);
    assert_eq!(
        left.line,
        WriteLine::Waiting(format!("Waiting for {NAME} to confirm\u{2026}"))
    );
    let right = choice(&s, "Right double tap");
    assert!(right.options.iter().all(|o| !o.pending) && !right.enabled);
    assert_eq!(right.line, WriteLine::None);
    assert!(!latency(&s).enabled && !choice(&s, "EQ preset").enabled);

    readings(&mut s).gestures = read(WriteState::NotConfirmed {
        requested: asked,
        last_confirmed: taps(),
    });
    let left = choice(&s, "Left double tap");
    assert_eq!(
        left.line,
        WriteLine::NotConfirmed {
            text: format!("{NAME} did not confirm the change. Still Play or pause.")
        }
    );
    assert_eq!(
        left.retry,
        Some(gesture(
            GestureKind::Double,
            Side::Left,
            GestureAction::Next
        ))
    );
    assert_eq!(choice(&s, "Right double tap").line, WriteLine::None);
}

#[test]
fn a_value_that_is_no_option_is_said_and_selects_none() {
    let mut s = play();
    let mut g = taps();
    g[2].left = GestureAction::Unknown(7);
    let x = readings(&mut s);
    x.gestures = live(g);
    x.eq_preset = live(EqPreset::Custom);
    let triple = choice(&s, "Left triple tap");
    assert!(on(&triple).is_empty() && triple.enabled);
    assert_eq!(
        triple.notes,
        ["Left triple tap: unrecognised value (0x07). No option is selected."]
    );
    let eq = choice(&s, "EQ preset");
    assert_eq!(on(&eq), [] as [&str; 0]);
    assert_eq!(eq.notes, ["EQ preset: Custom. No option is selected."]);
}

#[test]
fn a_gesture_the_earbuds_left_out_has_no_value() {
    let mut s = play();
    let mut g = taps();
    g.remove(2);
    readings(&mut s).gestures = live(g);
    for title in ["Left triple tap", "Right triple tap"] {
        let v = value(&s, title);
        assert_eq!(v.value, None);
        assert_eq!(v.sub, Some(format!("{NAME} did not report this setting.")));
    }
    assert!(choice(&s, "Left double tap").enabled);
}

// The number in the error is the list's length, not an action: it is never drawn (rule A1).
#[test]
fn a_message_that_does_not_parse_shows_no_number() {
    let mut s = play();
    let bad = || ReadError::InvalidValue {
        what: "gesture list length",
        raw: 5,
    };
    readings(&mut s).gestures = Reading::Error(bad());
    let v = value(&s, "Left single tap");
    assert_eq!(v.value, None);
    assert_eq!(
        v.sub,
        Some(format!("{NAME} sent a value Device Center could not read."))
    );

    let mut s = buds("Redmi Buds 6 Pro");
    readings(&mut s).noise_control = Reading::Error(bad());
    assert_eq!(value(&s, "Noise control").value, None);
}

// provenance: docs/xiaomi-id-audit.md "Changes per model", the Redmi Buds 6 Pro's row
#[test]
fn the_6_pro_switches_noise_control_and_only_reads_low_latency() {
    let mut s = buds("Redmi Buds 6 Pro");
    let strip = |s: &DeviceSnapshot| {
        rows(s)
            .into_iter()
            .find_map(|r| match r {
                Row::ModeStrip(m) => Some(m),
                Row::Choice(_)
                | Row::Switch(_)
                | Row::Slider(_)
                | Row::Value(_)
                | Row::Reason(_) => None,
            })
            .expect("the strip")
    };
    let noise = |mode| Some(Setting::Xiaomi(XiaomiSetting::NoiseControl(mode)));
    let m = strip(&s);
    let segments: Vec<&str> = m.block.buttons.iter().map(|b| b.label).collect();
    assert_eq!(segments, ["Off", "Transparency", "Noise Cancelling"]);
    assert_eq!(m.write(0), noise(NoiseControl::Off));
    assert_eq!(m.write(1), noise(NoiseControl::Transparency));
    assert_eq!(m.write(2), None, "the one that is on");

    // Low latency is not in the vendor's list for this model: its value, and why.
    let low = value(&s, "Low latency");
    assert_eq!(low.value.as_deref(), Some("Off"));
    assert_eq!(low.sub.as_deref(), Some(NOT_CHANGED));
    let hold = choice(&s, "Left touch and hold");
    assert_eq!(labels(&hold), ["Voice assistant", "Noise control"]);
    assert_eq!(choice(&s, "Left double tap").options.len(), 6);
    // The vendor's list has no "Nothing" on the double tap of the 5 Pro.
    let five = buds("Redmi Buds 5 Pro");
    assert_eq!(choice(&five, "Left single tap").options.len(), 6);
    assert_eq!(choice(&five, "Left double tap").options.len(), 5);

    // A change that waits, and one that was not confirmed (rule A5).
    readings(&mut s).noise_control = read(WriteState::Pending {
        requested: NoiseControl::Off,
        last_confirmed: NoiseControl::NoiseCancelling,
        since: Timestamp::from_millis(0),
    });
    let m = strip(&s);
    assert!(m.block.buttons[0].pending && m.block.buttons[2].on);
    assert_eq!(m.write(1), None);
    readings(&mut s).noise_control = read(WriteState::NotConfirmed {
        requested: NoiseControl::Off,
        last_confirmed: NoiseControl::NoiseCancelling,
    });
    let m = strip(&s);
    assert!(m.block.buttons[2].on && !m.block.buttons[0].on);
    assert_eq!(m.retry, noise(NoiseControl::Off));
}

// provenance: docs/xiaomi-id-audit.md "Changes per model", the Redmi Buds 3 Pro's row
#[test]
fn gestures_that_never_change_say_so_once() {
    let mut s = buds("Redmi Buds 3 Pro");
    let (cards, note) = groups(&s);
    assert_eq!(note, ONLY_SHOWN_NOTE);
    assert!(cards.iter().all(|g| g.note.is_none()));
    assert!(matches!(&rows(&s)[0], Row::ModeStrip(m) if m.write(0).is_some()));

    // A lost link has a footnote of its own: each earbud's card says why then.
    s.link = LinkState::Lost {
        at: at("2026-11-25T14:29:00Z"),
    };
    let (groups, note) = groups(&s);
    assert_ne!(note, ONLY_SHOWN_NOTE);
    for title in ["Left earbud", "Right earbud"] {
        let card = groups.iter().find(|g| g.title == title).unwrap();
        assert_eq!(card.note.as_deref(), Some(NOT_CHANGED));
        assert_eq!(card.rows.len(), 4);
        for row in &card.rows {
            assert!(
                matches!(
                    row,
                    Row::Value(Value {
                        sub: None,
                        value: Some(_),
                        ..
                    })
                ),
                "{row:?}"
            );
        }
    }
}

#[test]
fn a_model_that_takes_no_change_has_values_and_the_reason() {
    for model in &XIAOMI_MODELS {
        if !model.caps.reads_settings() || !dc_api::xiaomi::reads_only(model) {
            continue;
        }
        let s = buds(model.name);
        let (groups, note) = groups(&s);
        assert_eq!(note, READ_ONLY_NOTE, "{}", model.name);
        for group in groups {
            assert_eq!(group.note, None, "{}", model.name);
            for row in group.rows {
                assert!(
                    matches!(
                        &row,
                        Row::Value(Value {
                            sub: None,
                            value: Some(_),
                            ..
                        })
                    ),
                    "a control or a second reason on {}: {row:?}",
                    model.name
                );
            }
        }
    }
}

// These earbuds answer 0 for a setting they do not have: only the model table makes a row.
#[test]
fn a_setting_the_model_does_not_list_has_no_row() {
    let titles = |model| -> Vec<String> {
        groups(&buds(model))
            .0
            .into_iter()
            .map(|g| g.title)
            .collect()
    };
    assert_eq!(
        titles("Redmi Buds 3 Pro"),
        ["Noise control", "Left earbud", "Right earbud"]
    );
    assert_eq!(titles("Redmi Buds 4 Active"), ["Sound"]);
}

#[test]
fn a_mode_no_source_names_is_shown_as_its_code() {
    let mut s = buds("Xiaomi Buds 5 Pro");
    readings(&mut s).noise_control = live(NoiseControl::Unknown(3));
    assert_eq!(
        value(&s, "Noise control").value.as_deref(),
        Some("unrecognised value (0x03)")
    );
}

#[test]
fn nothing_read_yet_names_every_gesture_once() {
    let mut s = play();
    let x = readings(&mut s);
    x.eq_preset = Reading::Error(ReadError::NoReply);
    x.low_latency = Reading::Error(ReadError::NoReply);
    x.gestures = Reading::Error(ReadError::NoReply);
    let (groups, _) = groups(&s);
    assert_eq!(groups.len(), 1);
    let mut titles: Vec<&str> = groups[0]
        .rows
        .iter()
        .map(|r| match r {
            Row::Value(v) => {
                assert_eq!(v.value, None);
                assert_eq!(v.sub, Some(format!("{NAME} did not answer.")));
                v.title.as_str()
            }
            other @ (Row::ModeStrip(_)
            | Row::Choice(_)
            | Row::Switch(_)
            | Row::Slider(_)
            | Row::Reason(_)) => panic!("not a dash: {other:?}"),
        })
        .collect();
    assert_eq!(titles.len(), 10);
    titles.sort_unstable();
    titles.dedup();
    assert_eq!(titles.len(), 10, "each title says which earbud it is");
}

// provenance: docs/xiaomi-id-audit.md "Opened since 2026-12-25"
#[test]
fn the_page_says_what_nobody_tried() {
    let note = |model| groups(&buds(model)).1;
    assert_eq!(
        note("Redmi Buds 6 Active"),
        format!(
            "{CONFIRMED_NOTE} As far as we know, nobody has tried these changes on this model yet: EQ \
             preset, taps. They come from Xiaomi's own list for this model. A change counts only when \
             the earbuds confirm it."
        )
    );
    assert_eq!(note("Redmi Buds 8 Active"), CONFIRMED_NOTE);
}

#[test]
fn the_openwear_pro_names_its_own_presets() {
    let mut s = buds("Xiaomi OpenWear Pro");
    readings(&mut s).eq_preset = live(EqPreset::Balanced);
    let eq = choice(&s, "EQ preset");
    assert_eq!(
        labels(&eq),
        ["Balanced", "Harman", "Harman Master", "Voice", "Treble"]
    );
    assert_eq!((on(&eq), eq.enabled), (vec!["Balanced"], true));
}

// provenance: PairFree data/xiaomi/products.json:418-494 (629c134): function 1002, and no 1004 or 1005
#[test]
fn a_model_without_transparency_is_not_offered_it() {
    let strip = rows(&buds("Xiaomi Buds 5"));
    let Row::ModeStrip(strip) = &strip[0] else {
        panic!("{:?}", strip[0]);
    };
    let segments: Vec<&str> = strip.block.buttons.iter().map(|b| b.label).collect();
    assert_eq!(segments, ["Off", "Noise Cancelling"]);
}

// A value this app could not set again stays (dc-api refuses the change for the same reason).
#[test]
fn a_value_that_could_not_be_put_back_keeps_its_row_off() {
    let why =
        "The earbuds use a value Device Center could not set again, so it does not replace it.";
    let mut s = buds("Redmi Buds 6 Active");
    let mut g = taps();
    g[1].left = GestureAction::Unknown(9);
    let x = readings(&mut s);
    x.gestures = live(g);
    x.eq_preset = live(EqPreset::Custom);
    for title in ["EQ preset", "Left double tap"] {
        let row = choice(&s, title);
        assert!(!row.enabled, "{title}");
        assert_eq!(row.write(0), None);
        assert_eq!(row.sub.as_deref(), Some(why));
    }
    assert!(choice(&s, "Right double tap").enabled);
}

/// provenance: the coordinator's words of 2026-12-29, after the owner's "Open noise strength".
const STRENGTH_LINE: &str = "The earbuds confirm this, but on one model the sound did not change. As far as we know nobody has tried it on yours.";

fn slider(s: &DeviceSnapshot) -> Slider {
    rows(s)
        .into_iter()
        .find_map(|r| match r {
            Row::Slider(l) => Some(l),
            Row::Switch(_)
            | Row::ModeStrip(_)
            | Row::Choice(_)
            | Row::Value(_)
            | Row::Reason(_) => None,
        })
        .expect("the slider")
}

// `xiaomi-auto`: while the earbuds set the level themselves it cannot be moved, and one no list has is not replaced.
#[test]
fn the_level_is_off_while_the_earbuds_set_it() {
    let mut s = buds("Redmi Buds 5");
    readings(&mut s).auto_noise = live(true);
    let level = choice(&s, "Noise cancelling level");
    assert!(!level.enabled);
    assert_eq!(
        level.sub.as_deref(),
        Some("The level can be changed only while automatic noise cancelling is off.")
    );
    let x = readings(&mut s);
    x.auto_noise = live(false);
    x.noise_level = live(NoiseLevel::Unknown(3));
    let level = choice(&s, "Noise cancelling level");
    assert!(!level.enabled && on(&level).is_empty());
}

fn switch_of(s: &DeviceSnapshot, title: &str) -> Switch {
    rows(s)
        .into_iter()
        .find_map(|r| match r {
            Row::Switch(w) if w.title == title => Some(w),
            Row::Switch(_)
            | Row::ModeStrip(_)
            | Row::Choice(_)
            | Row::Slider(_)
            | Row::Value(_)
            | Row::Reason(_) => None,
        })
        .unwrap_or_else(|| panic!("the {title} switch"))
}

// `xiaomi-5`, `xiaomi-pro`: the level of noise cancelling with what is known of it, the type of transparency as a value; the two
// switches; auto answer says what it means.
#[test]
fn the_buds_5_show_their_level_and_have_two_more_switches() {
    let mut s = buds("Redmi Buds 5");
    let level = choice(&s, "Noise cancelling level");
    assert_eq!(labels(&level), ["Light", "Balanced", "Deep"]);
    assert_eq!((on(&level), level.enabled), (vec!["Balanced"], true));
    assert_eq!(level.sub.as_deref(), Some(STRENGTH_LINE));
    let auto = switch_of(&s, "Automatic noise cancelling");
    assert_eq!(
        auto.sub.as_deref(),
        Some("The earbuds set the level by the noise around you")
    );
    let calls = switch_of(&s, "Auto answer");
    assert_eq!(
        calls.sub.as_deref(),
        Some("The earbuds answer calls without a press. The caller can hear you at once.")
    );
    let (cards, note) = groups(&s);
    let titles: Vec<&str> = cards.iter().map(|g| g.title.as_str()).collect();
    assert_eq!(
        titles,
        [
            "Noise control",
            "Sound",
            "On calls",
            "Left earbud",
            "Right earbud"
        ]
    );
    assert!(note.contains("automatic noise cancelling, auto answer, noise cancelling level"));
    let steps = slider(&buds("Redmi Buds 6 Pro"));
    assert_eq!((steps.range.min, steps.range.max, steps.value), (1, 20, 1));
    let two = choice(&buds("Xiaomi Buds 5"), "Noise cancelling level");
    assert_eq!(labels(&two), ["Balanced", "Deep"]);

    // The row is the level of the mode in use, or gone.
    let x = readings(&mut s);
    x.noise_control = live(NoiseControl::Transparency);
    x.noise_level = live(NoiseLevel::Voices);
    let kind = value(&s, "Transparency type");
    assert_eq!(kind.value.as_deref(), Some("Voices"));
    assert_eq!(
        kind.sub.as_deref(),
        Some("Device Center can't change it yet.")
    );
    let x = readings(&mut s);
    x.noise_control = live(NoiseControl::Off);
    x.noise_level = no();
    assert_eq!(groups(&s).0[0].rows.len(), 2);
}
