//! The Huawei and Honor page against the approved mock (design/mock/brands/huawei.js). What each
//! model takes is the model table of the protocol crate, whose sources are in docs/huawei-id-audit.md.

use dc_api::SettingsSupport;
use dc_api::huawei::{HonorReadings, HuaweiReadings};
use dc_core::{Brand, DeviceClass, DeviceId, LinkState, Reading, WriteState};

use super::*;
use crate::view::fixtures::{live_at, lost, now};
use crate::view::kit::{Choice, Row};

fn live<T>(value: T) -> Reading<WriteState<T>> {
    Reading::Value {
        value: WriteState::Confirmed(value),
        freshness: live_at("2026-11-25T14:32:00Z"),
    }
}

fn no<T>(reason: &str) -> Reading<T> {
    Reading::Unsupported {
        reason: reason.to_owned(),
    }
}

/// Earbuds of `model` with noise cancelling on, connected.
fn device(model: &'static str) -> DeviceSnapshot {
    let id = DeviceId::from_bytes([4; 16]);
    let name = Some("Desk Buds".to_owned());
    let mut s = DeviceSnapshot::not_connected(id, name, Some(model), Some(DeviceClass::Earbuds));
    s.brand = Some(Brand::Huawei);
    s.link = LinkState::Connected {
        since: dc_core::Timestamp::from_millis(0),
    };
    s.settings = SettingsSupport::CliOnly;
    s.huawei = Some(Box::new(HuaweiReadings {
        noise_control: live(NoiseMode::NoiseCancelling),
        cancelling_level: live(CancellingLevel::Cozy),
        in_ear: [Part::Left, Part::Right]
            .map(|part| PartReading {
                part,
                reading: Reading::Error(dc_core::ReadError::NotReported),
            })
            .to_vec(),
        wear_detection: live(true),
        low_latency: live(false),
        touch_controls: live(true),
        eq_preset: live(EqPreset::Bass),
        eq_offered: vec![1, 2, 3, 9, 10],
        honor: HonorReadings {
            ai_awareness: live(true),
            awareness_time: live(AwarenessTime::Seconds10),
            double_tap_left: live(TapAction::PlayPause),
            double_tap_right: live(TapAction::Next),
            taps_offered: vec![1, 2, 7, 0, 255],
            hold: live(HoldAction::NoiseControl),
            hold_modes: live(HoldModes::All),
        },
        gestures: Vec::new(),
    }));
    s
}

fn rows(s: &DeviceSnapshot) -> Vec<(String, Vec<Row>)> {
    match page(s, &Writes::new(), &now()) {
        Some(Page::Groups { groups, .. }) => {
            groups.into_iter().map(|g| (g.title, g.rows)).collect()
        }
        other => panic!("{other:?}"),
    }
}

fn choice<'a>(rows: &'a [(String, Vec<Row>)], title: &str) -> &'a Choice {
    rows.iter()
        .flat_map(|(_, rows)| rows)
        .find_map(|row| match row {
            Row::Choice(c) if c.title == title => Some(c),
            Row::ModeStrip(_)
            | Row::Choice(_)
            | Row::Switch(_)
            | Row::Slider(_)
            | Row::Value(_)
            | Row::Reason(_) => None,
        })
        .unwrap()
}

#[test]
fn a_model_shows_its_modes_levels_and_presets() {
    let s = device("HUAWEI FreeBuds 5");
    let groups = rows(&s);
    let titles: Vec<&str> = groups.iter().map(|(t, _)| t.as_str()).collect();
    assert_eq!(titles, ["Noise control", "Sound", "Wearing"]);
    let Row::ModeStrip(strip) = &groups[0].1[0] else {
        panic!("{:?}", groups[0].1[0]);
    };
    let labels: Vec<&str> = strip.block.buttons.iter().map(|b| b.label).collect();
    assert_eq!(labels, ["Noise Cancelling", "Off"]);
    assert_eq!(
        strip.write(1),
        Some(Setting::Huawei(HuaweiSetting::NoiseControl(NoiseMode::Off)))
    );
    let level = choice(&groups, "Noise cancelling level");
    let shown: Vec<(&str, bool)> = level
        .options
        .iter()
        .map(|o| (o.label.as_str(), o.on))
        .collect();
    assert_eq!(
        shown,
        [("Dynamic", false), ("Cozy", true), ("General", false)]
    );
    let eq = choice(&groups, "Equalizer");
    let shown: Vec<&str> = eq.options.iter().map(|o| o.label.as_str()).collect();
    assert_eq!(shown, ["Default", "Bass", "Treble", "Voice"]);
    // Which earbud is worn has no row until the earbuds say so.
    assert_eq!(groups[2].1.len(), 1);
}

#[test]
fn the_level_says_why_it_is_not_there_in_another_mode() {
    let mut s = device("HUAWEI FreeBuds 5");
    let h = s.huawei.as_mut().unwrap();
    h.noise_control = live(NoiseMode::Off);
    h.cancelling_level = no("available while noise cancelling is on");
    let Row::Value(level) = &rows(&s)[0].1[1] else {
        panic!("a level that cannot be read has no control");
    };
    assert_eq!(level.value, None);
    assert_eq!(
        level.sub.as_deref(),
        Some("Available while noise cancelling is on.")
    );
}

#[test]
fn honor_earbuds_take_the_mode_and_only_show_wearing_detection() {
    let mut s = device("HONOR CHOICE Earbuds X5s Pro");
    s.brand = Some(Brand::Honor);
    let groups = rows(&s);
    let titles: Vec<&str> = groups.iter().map(|(t, _)| t.as_str()).collect();
    assert_eq!(titles, ["Noise control", "Wearing"]);
    assert_eq!(groups[0].1.len(), 1);
    let Row::Value(wear) = &groups[1].1[0] else {
        panic!("{:?}", groups[1].1[0]);
    };
    assert_eq!(wear.value.as_deref(), Some("On"));
    assert_eq!(
        wear.sub.as_deref(),
        Some("The earbuds answer this change and do not make it.")
    );
}

#[test]
fn the_page_depends_on_the_model_alone() {
    let mut s = lost(device("HUAWEI FreeBuds 5"));
    assert!(page(&s, &Writes::new(), &now()).is_some());
    // Batteries only, and known by name only.
    for model in ["HONOR FlyPods 3", "HUAWEI FreeLace"] {
        assert_eq!(page(&device(model), &Writes::new(), &now()), None);
    }
    s.huawei = None;
    assert_eq!(page(&s, &Writes::new(), &now()), None);
}

// The Add flow says the controls are in the app, so every model with a setting has a page.
#[test]
fn a_model_with_settings_has_the_page_that_add_device_promises() {
    for model in [
        "HUAWEI FreeBuds 3i",
        "HUAWEI FreeBuds 4i",
        "HUAWEI FreeClip",
        "HUAWEI FreeClip 2",
        "HUAWEI FreeBuds SE 2",
        "HUAWEI FreeLace Pro 2",
        "HUAWEI FreeArc",
        "HUAWEI FreeBuds 4",
        "HUAWEI FreeBuds SE",
        "HUAWEI FreeBuds SE 3",
        "HUAWEI FreeBuds Neo",
        "HONOR CHOICE Earbuds X5 Pro",
    ] {
        let drawn = page(&device(model), &Writes::new(), &now());
        assert!(drawn.is_some(), "{model}");
    }
}

// A curve of the user's own (preset 100 on a FreeArc) could not be put back.
#[test]
fn a_preset_that_could_not_be_set_again_keeps_the_others_off() {
    let mut s = device("HUAWEI FreeArc");
    let eq = |s: &DeviceSnapshot| choice(&rows(s), "Equalizer").clone();
    let labels: Vec<String> = eq(&s).options.into_iter().map(|o| o.label).collect();
    assert_eq!(labels, ["Default", "Sport", "Bass", "Treble", "Voice"]);
    assert!(eq(&s).enabled);
    s.huawei.as_mut().unwrap().eq_preset = live(EqPreset::Unknown(100));
    let held = eq(&s);
    assert!(!held.enabled);
    assert_eq!(held.write(0), None);
    assert_eq!(
        held.sub.as_deref(),
        Some(
            "The earbuds use a value Device Center could not set again, so it does not replace it."
        )
    );
}

// The model's row has four presets; these earbuds list two of them and one this app has no name for.
#[test]
fn only_the_presets_the_earbuds_list_are_offered() {
    let mut s = device("HUAWEI FreeBuds Pro 3");
    let options = |s: &DeviceSnapshot| -> Vec<String> {
        let eq = choice(&rows(s), "Equalizer").clone();
        eq.options.into_iter().map(|o| o.label).collect()
    };
    s.huawei.as_mut().unwrap().eq_offered = vec![2, 5, 11];
    assert_eq!(options(&s), ["Default", "Bass"]);
    // Without a list nothing is offered where no frames of the model show what it takes.
    s.huawei.as_mut().unwrap().eq_offered = Vec::new();
    let eq = choice(&rows(&s), "Equalizer").clone();
    assert!(!eq.enabled);
    assert_eq!(
        eq.sub.as_deref(),
        Some("The earbuds did not say which equalizer presets they have.")
    );
}

#[test]
fn the_page_says_what_comes_from_the_makers_app_alone() {
    let note = |model| match page(&device(model), &Writes::new(), &now()) {
        Some(Page::Groups { footnote, .. }) => footnote.unwrap(),
        other => panic!("{other:?}"),
    };
    let from_app = |what: &str| {
        format!(
            "Every setting shows what the earbuds last confirmed. As far as we know, nobody has tried \
             these changes on this model yet: {what}. They come from the maker's own app. A change \
             counts only when the earbuds confirm it."
        )
    };
    assert_eq!(
        note("HUAWEI FreeBuds SE 3"),
        from_app("low latency, double tap, triple tap, press and hold")
    );
    assert_eq!(
        note("HUAWEI FreeBuds Lipstick"),
        from_app(
            "noise control, noise cancelling level, wearing detection, double tap, press and hold"
        )
    );
    // Everything but the gestures was seen working on a real pair.
    let gestures = "double tap, triple tap, press and hold, swipe";
    assert_eq!(note("HUAWEI FreeBuds 5"), from_app(gestures));
    // Seen working on a real pair, the gestures too.
    for model in ["HUAWEI FreeLace Pro 2", "HUAWEI FreeBuds 6i"] {
        assert_eq!(
            note(model),
            "Every setting shows what the earbuds last confirmed."
        );
    }
}

// The page of the HONOR Earbuds 3 Pro as design/mock/brands/huawei.js draws it (`huawei-honor-3`).
#[test]
fn the_earbuds_3_pro_have_awareness_and_gestures() {
    let mut s = device("HONOR Earbuds 3 Pro");
    s.brand = Some(Brand::Honor);
    let titles = |s: &DeviceSnapshot| -> Vec<(String, usize)> {
        rows(s).into_iter().map(|(t, r)| (t, r.len())).collect()
    };
    let [noise, gestures, wearing] =
        [("Noise control", 4), ("Gestures", 4), ("Wearing", 1)].map(|(t, n)| (t.to_owned(), n));
    assert_eq!(titles(&s), [noise, gestures, wearing]);
    let labels = |s: &DeviceSnapshot, title| -> Vec<String> {
        let c = choice(&rows(s), title).clone();
        c.options.into_iter().map(|o| o.label).collect()
    };
    assert_eq!(
        labels(&s, "Noise cancelling level"),
        ["Intelligent", "Cozy", "Moderate", "Ultra"]
    );
    assert_eq!(
        labels(&s, "Goes back after"),
        ["5 seconds", "10 seconds", "30 seconds"]
    );
    assert_eq!(
        labels(&s, "Double tap, left"),
        [
            "Play or pause",
            "Next track",
            "Previous track",
            "Voice assistant",
            "Nothing"
        ]
    );
    assert_eq!(labels(&s, "Press and hold"), ["Noise control", "Nothing"]);
    assert_eq!(
        labels(&s, "Noise modes to step through"),
        [
            "Noise cancelling, awareness and off",
            "Noise cancelling and awareness",
            "Noise cancelling and off",
            "Awareness and off"
        ]
    );
    assert_eq!(
        choice(&rows(&s), "Double tap, right").write(0),
        Some(Setting::Huawei(HuaweiSetting::DoubleTap(
            Side::Right,
            TapAction::PlayPause
        )))
    );
    // Only what the earbuds list is offered.
    s.huawei.as_mut().unwrap().honor.taps_offered = vec![1, 2];
    assert_eq!(
        labels(&s, "Double tap, left"),
        ["Play or pause", "Next track"]
    );
    // Seen working on two real pairs.
    let Some(Page::Groups { footnote, .. }) = page(&s, &Writes::new(), &now()) else {
        panic!("no page");
    };
    assert_eq!(
        footnote.as_deref(),
        Some("Every setting shows what the earbuds last confirmed.")
    );
    // The other Honor earbuds have none of it.
    assert_eq!(titles(&device("HONOR CHOICE Earbuds X5 Pro")).len(), 2);
}

#[test]
fn the_time_is_off_with_ai_awareness_and_an_unknown_value_stays() {
    let mut s = device("HONOR Earbuds 3 Pro");
    let honor = |s: &mut DeviceSnapshot, change: fn(&mut HonorReadings)| {
        change(&mut s.huawei.as_mut().unwrap().honor);
    };
    honor(&mut s, |h| h.ai_awareness = live(false));
    let time = choice(&rows(&s), "Goes back after").clone();
    assert!(!time.enabled);
    assert_eq!(time.write(0), None);
    assert_eq!(time.sub.as_deref(), Some(TIME_OFF));
    honor(&mut s, |h| {
        h.double_tap_left = live(TapAction::Unknown(11));
        h.hold_modes = live(HoldModes::Unknown(7));
    });
    for title in ["Double tap, left", "Noise modes to step through"] {
        let held = choice(&rows(&s), title).clone();
        assert!(!held.enabled, "{title}");
        assert_eq!(held.write(0), None);
        assert_eq!(
            held.sub.as_deref(),
            Some(
                "The earbuds use a value Device Center could not set again, so it does not \
                 replace it."
            )
        );
    }
    for title in ["Press and hold", "Double tap, right"] {
        assert!(choice(&rows(&s), title).enabled, "{title}");
    }
}

// The strength that goes with a change is what this computer heard last, and the page says so.
#[test]
fn the_page_says_where_the_strength_comes_from() {
    const SAYS: &str = "Turning noise cancelling on uses the strength last heard on this computer, which may be older than \
                        one set on the phone.";
    let note = |model| match page(&device(model), &Writes::new(), &now()) {
        Some(Page::Groups { footnote, .. }) => footnote.unwrap_or_default(),
        other => panic!("{other:?}"),
    };
    for model in [
        "HONOR Earbuds 2 SE",
        "HONOR Earbuds 2 Lite",
        "HONOR Earbuds 4",
        "HONOR Earbuds X9",
        "HONOR Earbuds X10 Pro",
    ] {
        assert!(note(model).ends_with(SAYS), "{model}: {}", note(model));
    }
    // The X10 Pro is sent a strength where none was heard, and the page says which.
    let x10 = note("HONOR Earbuds X10 Pro");
    assert!(
        x10.contains("3 (dynamic) is sent.") && !x10.contains("OpenFreebuds"),
        "{x10}"
    );
    for model in [
        "HONOR Earbuds S2",
        "HONOR CHOICE Earbuds X5 Pro",
        "HUAWEI FreeBuds 5",
    ] {
        assert!(!note(model).contains(SAYS), "{model}");
    }
}
