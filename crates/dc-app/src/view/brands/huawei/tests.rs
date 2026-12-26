//! The Huawei and Honor page against the approved mock (design/mock/brands/huawei.js). What each
//! model takes is the model table of the protocol crate, whose sources are in docs/huawei-id-audit.md.

use dc_api::SettingsSupport;
use dc_api::huawei::HuaweiReadings;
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
    s.huawei = Some(HuaweiReadings {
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
        eq_preset: live(EqPreset::Bass),
        eq_offered: vec![1, 2, 3, 9, 10],
    });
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
    for model in ["HUAWEI FreeBuds 3", "HUAWEI FreeLace"] {
        assert_eq!(page(&device(model), &Writes::new(), &now()), None);
    }
    s.huawei = None;
    assert_eq!(page(&s, &Writes::new(), &now()), None);
}

// The Add flow says the controls are in the app, so every model with a setting has a page.
#[test]
fn a_model_with_settings_has_the_page_that_add_device_promises() {
    for model in [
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
    assert_eq!(note("HUAWEI FreeBuds SE 3"), from_app("low latency"));
    assert_eq!(
        note("HUAWEI FreeBuds Lipstick"),
        from_app("noise control, noise cancelling level, wearing detection")
    );
    // Seen working on a real pair.
    for model in ["HUAWEI FreeLace Pro 2", "HUAWEI FreeBuds 5"] {
        assert_eq!(
            note(model),
            "Every setting shows what the earbuds last confirmed."
        );
    }
}
