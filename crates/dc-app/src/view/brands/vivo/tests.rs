//! The vivo page (gap G145). The expected lines are the mock's (`design/mock/brands/vivo.js`, approved
//! 2026-12-21 by the coordinator, under the owner's delegation) and the page kit's; what each model has
//! is `docs/vivo-id-audit.md`'s ("Models tried on hardware").

use dc_core::{Brand, DeviceClass, DeviceId, LinkState, ReadError, Timestamp};

use super::*;
use crate::view::fixtures::{at, live_at, now};
use crate::view::galaxy::WriteLine;
use crate::view::kit::{CONFIRMED_NOTE, Choice, ModeStrip, Row, Switch};

const NAME: &str = "Metro Buds";

fn read<T>(value: T) -> Reading<T> {
    Reading::Value {
        value,
        freshness: live_at("2026-11-25T14:32:00Z"),
    }
}

fn live<T>(value: T) -> Reading<WriteState<T>> {
    read(WriteState::Confirmed(value))
}

/// Connected earbuds of `model`. A setting the model does not have has a value here too: the page
/// must go by the model.
fn buds(model: &'static str, mode: NoiseMode) -> DeviceSnapshot {
    let mut s = DeviceSnapshot::not_connected(
        DeviceId::from_bytes([6; 16]),
        Some(NAME.to_owned()),
        Some(model),
        Some(DeviceClass::Earbuds),
    );
    s.brand = Some(Brand::Vivo);
    s.settings = SettingsSupport::CliOnly;
    s.link = LinkState::Connected {
        since: at("2026-11-25T14:00:00Z"),
    };
    s.vivo = Some(VivoReadings {
        noise_control: live(mode),
        noise_level: live(NoiseLevel::Deep),
        transparency: live(TransparencyKind::Standard),
        equalizer: live(EqPreset::Bass),
        game_mode: live(false),
        wear_detection: live(true),
        places: read(Places {
            left: Place::Worn,
            right: Place::InCase,
        }),
    });
    s
}

fn tws_4() -> DeviceSnapshot {
    buds("vivo TWS 4", NoiseMode::NoiseCancelling)
}

fn rows(s: &DeviceSnapshot) -> Vec<Row> {
    match page(s, &Writes::new(), &now()).expect("a page") {
        Page::Groups { groups, footnote } => {
            assert!(footnote.unwrap().starts_with(CONFIRMED_NOTE));
            groups.into_iter().flat_map(|g| g.rows).collect()
        }
        other @ (Page::Loading { .. } | Page::Notice(_)) => panic!("not groups: {other:?}"),
    }
}

fn strip(s: &DeviceSnapshot) -> ModeStrip {
    let Some(Row::ModeStrip(strip)) = rows(s).into_iter().next() else {
        panic!("no strip first");
    };
    strip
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

fn switch(s: &DeviceSnapshot, title: &str) -> Switch {
    rows(s)
        .into_iter()
        .find_map(|r| match r {
            Row::Switch(w) if w.title == title => Some(w),
            Row::ModeStrip(_)
            | Row::Choice(_)
            | Row::Switch(_)
            | Row::Slider(_)
            | Row::Value(_)
            | Row::Reason(_) => None,
        })
        .unwrap_or_else(|| panic!("no switch {title}"))
}

fn titles(s: &DeviceSnapshot) -> Vec<String> {
    rows(s)
        .into_iter()
        .map(|r| match r {
            Row::ModeStrip(_) => "strip".to_owned(),
            Row::Choice(c) => c.title,
            Row::Switch(w) => w.title,
            Row::Slider(l) => l.title,
            Row::Value(v) => format!("{}: {}", v.title, v.value.unwrap_or_default()),
            Row::Reason(text) => text,
        })
        .collect()
}

// provenance: derived-doc: docs/vivo-id-audit.md, "Models tried on hardware"
#[test]
fn a_model_shows_what_was_seen_on_it() {
    let earbuds = "Earbuds: Left in the ear, right in the case";
    let everything = [
        "strip",
        "Noise cancelling level",
        "Transparency lets in",
        "EQ preset",
        "Game mode",
        "In-ear detection",
        earbuds,
    ];
    for (model, expected) in [
        (
            "vivo TWS Air3 Pro",
            &[
                "strip",
                "EQ preset",
                "Game mode",
                "In-ear detection",
                earbuds,
            ][..],
        ),
        (
            "vivo TWS 3e",
            &["strip", "EQ preset", "In-ear detection", earbuds],
        ),
        ("vivo TWS 4", &everything),
        ("vivo TWS 5", &everything),
        ("vivo TWS 5 Hi-Fi", &everything),
    ] {
        assert_eq!(titles(&buds(model, NoiseMode::Off)), expected, "{model}");
    }
    let labels = |model| -> Vec<String> {
        choice(&buds(model, NoiseMode::Off), "EQ preset")
            .options
            .into_iter()
            .map(|o| o.label)
            .collect()
    };
    for model in ["vivo TWS Air3 Pro", "vivo TWS 5"] {
        assert_eq!(
            labels(model),
            ["Standard", "Vocal", "Bass", "Treble", "Audiobook"]
        );
    }
    assert_eq!(
        labels("vivo TWS 5 Hi-Fi"),
        [
            "Standard",
            "Vocal",
            "Bass",
            "Treble",
            "Audiobook",
            "Master Hi-Fi"
        ]
    );
}

// A model of the maker's list has the groups the list gives it, without levels.
#[test]
fn a_listed_model_shows_what_the_list_gives_it() {
    let titles = |model: &'static str| -> Vec<String> {
        match page(&buds(model, NoiseMode::Off), &Writes::new(), &now()).expect("a page") {
            Page::Groups { groups, footnote } => {
                assert!(footnote.unwrap().contains("nobody has tried"), "{model}");
                groups.into_iter().map(|g| g.title).collect()
            }
            other @ (Page::Loading { .. } | Page::Notice(_)) => panic!("not groups: {other:?}"),
        }
    };
    assert_eq!(titles("iQOO TWS 2"), ["Noise control", "Sound", "Controls"]);
    assert_eq!(titles("vivo TWS 2e"), ["Sound"]);
    assert_eq!(titles("vivo TWS 1"), ["Controls"]);
    let s = buds("iQOO TWS 2", NoiseMode::NoiseCancelling);
    assert!(
        !rows(&s)
            .iter()
            .any(|r| matches!(r, Row::Choice(c) if c.title == "Noise cancelling level"))
    );
}

#[test]
fn earbuds_that_are_sent_nothing_have_no_page() {
    // A model without its service, or with another model's code.
    let mut s = tws_4();
    s.settings = SettingsSupport::NotSupported;
    assert!(page(&s, &Writes::new(), &now()).is_none());
    let mut other = tws_4();
    other.vivo = None;
    assert!(page(&other, &Writes::new(), &now()).is_none());
}

#[test]
fn each_control_asks_for_its_setting() {
    let s = tws_4();
    let nc = strip(&s);
    assert_eq!(
        nc.write(1),
        Some(Setting::Vivo(VivoSetting::NoiseControl(
            NoiseMode::Transparency
        )))
    );
    assert_eq!(nc.write(2), None, "already on");
    assert_eq!(
        choice(&s, "Noise cancelling level").write(4),
        Some(Setting::Vivo(VivoSetting::NoiseLevel(NoiseLevel::Plane)))
    );
    assert_eq!(
        choice(&s, "EQ preset").write(4),
        Some(Setting::Vivo(VivoSetting::Equalizer(EqPreset::Audiobook)))
    );
    assert_eq!(
        switch(&s, "Game mode").write(),
        Some(Setting::Vivo(VivoSetting::GameMode(true)))
    );
    assert_eq!(
        switch(&s, "In-ear detection").write(),
        Some(Setting::Vivo(VivoSetting::WearDetection(false)))
    );
}

#[test]
fn a_level_is_locked_outside_its_mode() {
    let level = "The level can be changed only while noise cancelling is on.";
    let kind = "The kind of transparency can be changed only while transparency is on.";
    for (mode, level_on, kind_on) in [
        (NoiseMode::NoiseCancelling, true, false),
        (NoiseMode::Transparency, false, true),
        (NoiseMode::Off, false, false),
    ] {
        let s = buds("vivo TWS 4", mode);
        for (title, on, why) in [
            ("Noise cancelling level", level_on, level),
            ("Transparency lets in", kind_on, kind),
        ] {
            let row = choice(&s, title);
            assert_eq!(row.enabled, on, "{title} in {mode:?}");
            let said = row.sub.iter().chain(&row.notes).any(|n| n == why);
            assert_eq!(said, !on, "{title} in {mode:?}: {row:?}");
        }
    }
}

#[test]
fn a_level_nobody_knows_locks_the_mode() {
    let mut s = tws_4();
    s.vivo.as_mut().unwrap().noise_level = live(NoiseLevel::Unknown(4));
    let nc = strip(&s);
    assert!((0..3).all(|i| nc.write(i).is_none()));
    assert!(
        nc.notes
            .iter()
            .any(|n| n.starts_with("The earbuds report a noise control level Device Center")),
        "{nc:?}"
    );
    let level = choice(&s, "Noise cancelling level");
    assert!(level.options.iter().all(|o| !o.on));
    assert!(
        level
            .notes
            .iter()
            .any(|n| n.contains("unrecognised value (0x04)")),
        "{level:?}"
    );
}

#[test]
fn a_waiting_change_locks_the_page_and_shows_the_old_value() {
    let mut s = tws_4();
    s.vivo.as_mut().unwrap().equalizer = read(WriteState::Pending {
        requested: EqPreset::Vocal,
        last_confirmed: EqPreset::Bass,
        since: Timestamp::from_millis(0),
    });
    let eq = choice(&s, "EQ preset");
    assert_eq!(
        eq.line,
        WriteLine::Waiting("Waiting for Metro Buds to confirm\u{2026}".to_owned())
    );
    let on: Vec<_> = eq.options.iter().filter(|o| o.on).collect();
    assert!(on.len() == 1 && on[0].label == "Bass");
    assert!((0..3).all(|i| strip(&s).write(i).is_none()));
    assert_eq!(switch(&s, "Game mode").write(), None);
}

#[test]
fn a_reading_that_failed_says_so_and_the_others_stay() {
    let mut s = tws_4();
    s.vivo.as_mut().unwrap().equalizer = Reading::Error(ReadError::NoReply);
    let row = rows(&s)
        .into_iter()
        .find_map(|r| match r {
            Row::Value(v) if v.title == "EQ preset" => Some(v),
            Row::ModeStrip(_)
            | Row::Choice(_)
            | Row::Switch(_)
            | Row::Slider(_)
            | Row::Value(_)
            | Row::Reason(_) => None,
        })
        .unwrap();
    assert_eq!(row.value, None);
    assert_eq!(row.sub.as_deref(), Some("Metro Buds did not answer."));
    assert!(strip(&s).write(0).is_some());
}

// provenance: docs/vivo-id-audit.md, "From the maker's app": what no project ran on a real pair
#[test]
fn the_page_says_what_nobody_tried() {
    let note = |model| match page(&buds(model, NoiseMode::Off), &Writes::new(), &now()) {
        Some(Page::Groups { footnote, .. }) => footnote.unwrap(),
        other => panic!("{other:?}"),
    };
    let said = |what: &str| {
        format!(
            "{CONFIRMED_NOTE} As far as we know, nobody has tried these changes on this model yet: \
             {what}. They come from the maker's own app. A change counts only when the earbuds confirm it."
        )
    };
    assert_eq!(
        note("vivo TWS 5"),
        said("EQ preset, game mode, in-ear detection")
    );
    assert_eq!(note("vivo TWS Air3 Pro"), said("in-ear detection"));
    for model in ["vivo TWS 3e", "vivo TWS 4", "vivo TWS 5 Hi-Fi"] {
        assert_eq!(note(model), CONFIRMED_NOTE);
    }
}

#[test]
fn a_preset_that_could_not_be_put_back_keeps_the_others_off() {
    let mut s = buds("vivo TWS 5", NoiseMode::Off);
    s.vivo.as_mut().unwrap().equalizer = live(EqPreset::MasterHiFi);
    let eq = choice(&s, "EQ preset");
    assert!(!eq.enabled);
    assert_eq!(
        eq.sub.as_deref(),
        Some(
            "The earbuds use a value Device Center could not set again, so it does not replace it."
        )
    );
}
