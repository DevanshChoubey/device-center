//! What the Galaxy pages offer for each model: only the noise control modes the model takes, a
//! setting the model's protocol refuses is shown with its value and no control, and the Buds Pro
//! page is the one it was.
//!
//! Provenance: the Buds and Buds+ take Ambient Sound and Off, the Buds Live Noise Cancelling and
//! Off (the task brief; BudsLink `deviceConfigs/GalaxyBuds.js`, `GalaxyBudsPlus.js` and
//! `GalaxyBudsLive.js` `features`, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5, derived-upstream).
//! The Galaxy Buds3's one-earbud and sidetone settings are ones where BudsLink and GalaxyBudsClient
//! disagree (`dc-protocol` `galaxy/messages/send_gate.rs`, derived-upstream: BudsLink c7d169b,
//! PairFree 46e760b `data/samsung/devices.json`), so the app does not offer them. The original
//! Galaxy Buds list no noise control touch option (BudsLink `GalaxyBuds.js` `touchOptions`). The
//! session is `fixtures/galaxy_mock_base_derived.txt` with its model name changed in the snapshot:
//! the pages are pure functions of a snapshot. Charging: `chargingState` in BudsLink's config of
//! the Buds2 and not in the Buds Pro's. Wear code 0: the task brief (a 2019 Buds earbud that is
//! not worn), and the wording `not worn` of `dc-cli/src/render_galaxy.rs`.

#![expect(
    clippy::expect_used,
    reason = "test code: a missing fixture or page must stop the test"
)]

mod rig;

use dc_api::{CycleSet, DeviceSnapshot, NoiseControl, NoiseCycle, WearState};
use dc_app::view::galaxy::controls::{self, CycleBody, TouchBody};
use dc_app::view::galaxy::page::page;
use dc_app::view::galaxy::{CycleMode, Side, WriteLine, ambient, noise};
use dc_app::view::time::Now;
use dc_app::writes::Writes;
use dc_core::{Battery, Freshness, Percent, ReadError, Reading, Timestamp, WriteState};
use rig::Rig;

fn base() -> Rig {
    Rig::state("galaxy-device.dark")
}

fn now_of(rig: &Rig) -> Now {
    Now {
        at: rig.now(),
        tz: jiff::tz::TimeZone::UTC,
    }
}

/// The base device with the model name of another Galaxy model.
fn of_model(rig: &Rig, model: &'static str) -> DeviceSnapshot {
    let mut device = rig.device().clone();
    device.model = Some(model);
    device
}

fn mode_labels(rig: &Rig, device: &DeviceSnapshot) -> Vec<String> {
    let p = page(device, &Writes::new(), &now_of(rig), None).expect("a Galaxy page");
    p.mode
        .expect("the Listening mode group")
        .block
        .buttons
        .iter()
        .map(|b| b.label.to_owned())
        .collect()
}

#[test]
fn the_mode_buttons_are_the_modes_the_model_takes() {
    let rig = base();
    for (model, labels) in [
        (
            "Galaxy Buds Pro",
            vec!["Noise Cancelling", "Ambient Sound", "Off"],
        ),
        ("Galaxy Buds", vec!["Ambient Sound", "Off"]),
        ("Galaxy Buds+", vec!["Ambient Sound", "Off"]),
        ("Galaxy Buds Live", vec!["Noise Cancelling", "Off"]),
    ] {
        let device = of_model(&rig, model);
        assert_eq!(mode_labels(&rig, &device), labels, "{model}");
    }
}

#[test]
fn a_mode_the_sources_disagree_on_has_no_button() {
    // send_gate.rs: the Buds3's ambient mode is disputed, so it is not offered.
    let rig = base();
    let device = of_model(&rig, "Galaxy Buds3");
    assert_eq!(mode_labels(&rig, &device), ["Noise Cancelling", "Off"]);
}

#[test]
fn every_mode_button_of_the_pro_can_be_used() {
    let rig = base();
    let p = page(rig.device(), &Writes::new(), &now_of(&rig), None).expect("a Galaxy page");
    let mode = p.mode.expect("the Listening mode group");
    assert_eq!(mode.block.buttons.len(), 3);
    assert!(mode.block.buttons.iter().all(|b| b.enabled));
}

#[test]
fn a_refused_setting_keeps_its_value_and_has_no_control() {
    let rig = base();
    let writes = Writes::new();
    let pro = rig.device();
    let buds3 = of_model(&rig, "Galaxy Buds3");

    // Sidetone, on the Ambient Sound page.
    let on_pro = ambient::page(pro, &writes).expect("a Galaxy device");
    assert!(
        on_pro.sidetone.state.is_some(),
        "the fixture reads sidetone"
    );
    assert!(on_pro.sidetone.enabled);
    assert_eq!(on_pro.sidetone_line.line, WriteLine::None);
    let on_buds3 = ambient::page(&buds3, &writes).expect("a Galaxy device");
    assert_eq!(
        on_buds3.sidetone.state, on_pro.sidetone.state,
        "the value is shown"
    );
    assert!(!on_buds3.sidetone.enabled);
    assert!(
        matches!(on_buds3.sidetone_line.line, WriteLine::Refused(_)),
        "{:?}",
        on_buds3.sidetone_line.line
    );
    assert_eq!(on_buds3.sidetone_line.retry, None);

    // Noise control with one earbud, on the Noise Control page.
    let on_pro = noise::page(pro, &writes).expect("a Galaxy device");
    assert!(on_pro.one_earbud.state.is_some());
    assert!(on_pro.one_earbud.enabled);
    assert_eq!(on_pro.earbuds_line.line, WriteLine::None);
    let on_buds3 = noise::page(&buds3, &writes).expect("a Galaxy device");
    assert_eq!(on_buds3.one_earbud.state, on_pro.one_earbud.state);
    assert!(!on_buds3.one_earbud.enabled);
    assert!(matches!(on_buds3.earbuds_line.line, WriteLine::Refused(_)));
    // Voice detection is not disputed on the Buds3 Pro, which has it (the Buds3 has no such
    // feature in the capability table): still offered there.
    let on_buds3_pro =
        noise::page(&of_model(&rig, "Galaxy Buds3 Pro"), &writes).expect("a Galaxy device");
    assert!(on_buds3_pro.detect.enabled);
}

#[test]
fn a_model_without_the_feature_says_so_in_the_row_it_already_has() {
    // The original Galaxy Buds have no noise cancelling level (BudsLink GalaxyBuds.js): the
    // readings the session gives it are `Unsupported`, so there is no value to show and no control.
    let rig = base();
    let mut device = of_model(&rig, "Galaxy Buds");
    let g = device.galaxy.as_mut().expect("galaxy readings");
    g.sidetone = Reading::Unsupported {
        reason: "not available on Galaxy Buds".to_owned(),
    };
    let on_calls = ambient::page(&device, &Writes::new()).expect("a Galaxy device");
    assert_eq!(on_calls.sidetone.state, None);
    assert_eq!(
        on_calls.sidetone.sub.as_deref(),
        Some("Not available on Galaxy Buds.")
    );
    assert!(!on_calls.sidetone.enabled);
}

#[test]
fn touch_options_are_the_ones_the_model_lists() {
    let rig = base();
    let labels = |device: &DeviceSnapshot| -> Vec<&'static str> {
        let page = controls::page(device, &Writes::new());
        match &page.touch.sides[0].body {
            TouchBody::Options { options, .. } => options.iter().map(|o| o.label).collect(),
            TouchBody::Missing(why) => panic!("no touch options: {why}"),
        }
    };
    assert_eq!(
        labels(rig.device()),
        [
            "Assistant",
            "Noise control",
            "Volume",
            "Spotify",
            "Other (left action)"
        ]
    );
    assert_eq!(
        labels(&of_model(&rig, "Galaxy Buds")),
        ["Assistant", "Volume", "Spotify", "Other (left action)"]
    );
}

#[test]
fn an_earbud_that_is_not_worn_is_not_an_unrecognised_code() {
    let rig = base();
    let mut device = rig.device().clone();
    let g = device.galaxy.as_mut().expect("galaxy readings");
    g.wear[0].reading = Reading::Value {
        value: WearState::Unknown(0),
        freshness: Freshness::Live {
            received_at: Timestamp::from_millis(0),
        },
    };
    let p = page(&device, &Writes::new(), &now_of(&rig), None).expect("a Galaxy page");
    let left = &p.earbuds[0];
    assert_eq!(left.title, "Left earbud");
    assert!(left.value.starts_with("Not worn"), "{}", left.value);
    assert!(
        !left.value.to_lowercase().contains("unrecogni"),
        "{}",
        left.value
    );
    assert!(
        left.sub.as_deref().is_some_and(|s| s.contains("case")),
        "it does not say whether the earbud is in the case: {:?}",
        left.sub
    );
}

fn charging(rig: &Rig, model: &'static str) -> DeviceSnapshot {
    let mut device = of_model(rig, model);
    for part in &mut device.battery {
        if let Reading::Value { value, .. } = &mut part.reading {
            *value = Battery {
                percent: Percent::new(64).expect("a percentage"),
                charging: Some(true),
            };
        }
    }
    device
}

#[test]
fn charging_is_shown_only_for_a_model_that_reports_it() {
    let rig = base();
    let shown = |model| {
        let p = page(&charging(&rig, model), &Writes::new(), &now_of(&rig), None)
            .expect("a Galaxy page");
        assert_ne!(p.hero.batteries.len(), 0);
        p.hero.batteries.iter().all(|b| b.charging)
    };
    assert!(
        !shown("Galaxy Buds Pro"),
        "the Buds Pro does not report charging"
    );
    assert!(shown("Galaxy Buds2"), "the Buds2 does");
}

// dc-protocol `GalaxyCaps::ambient_volume_max` of the original Buds is 4 (BudsLink
// `GalaxyBuds.js` `ambientVolumeMax`, c7d169b); the mock's slider stops at 3.
#[test]
fn a_level_above_the_slider_is_told_and_the_equalizer_note_names_the_model() {
    let rig = base();
    let mut device = of_model(&rig, "Galaxy Buds");
    let galaxy = device.galaxy.as_mut().expect("a Galaxy device");
    galaxy.noise_control = Reading::Value {
        value: dc_core::WriteState::Confirmed(dc_api::NoiseControl::Ambient),
        freshness: Freshness::Live {
            received_at: rig.now(),
        },
    };
    galaxy.ambient_level = Reading::Value {
        value: dc_core::WriteState::Confirmed(4),
        freshness: Freshness::Live {
            received_at: rig.now(),
        },
    };
    let p = page(&device, &Writes::new(), &now_of(&rig), None).expect("a Galaxy page");
    let text = format!("{:?}", p.mode.expect("the Listening mode group"));
    assert!(text.contains("Level 4"), "{text}");
    assert!(!text.contains("Out of range"), "{text}");
    assert_eq!(
        dc_app::view::galaxy::sound::eq_note(&device),
        "Galaxy Buds has presets only. There are no band sliders."
    );
}

fn live<T>(value: T) -> Reading<WriteState<T>> {
    Reading::Value {
        value: WriteState::Confirmed(value),
        freshness: Freshness::Live {
            received_at: Timestamp::from_millis(0),
        },
    }
}

// Adaptive is a segment of the Listening mode on the models that take it (G127, approved
// 2026-12-21; design/mock/index.html `gxView`), dc-api's answer (`galaxy_noise_modes`). The touch
// and hold cycle has no chip for it: G127 leaves that undecided, so the cycle is still only told.
#[test]
fn adaptive_is_offered_in_the_strip_and_only_told_in_the_cycle() {
    let rig = base();
    let writes = Writes::new();
    for model in ["Galaxy Buds4", "Galaxy Buds4 Pro"] {
        let mut device = of_model(&rig, model);
        assert_eq!(
            mode_labels(&rig, &device),
            ["Noise Cancelling", "Adaptive", "Ambient Sound", "Off"],
            "{model}"
        );
        // A cycle with no Adaptive in it: the chips show it and take no click.
        let CycleBody::Chips { left, right } = controls::page(&device, &writes).cycle.body else {
            panic!("{model}: chips");
        };
        assert!(left.iter().chain(&right).all(|c| !c.enabled), "{model}");

        let g = device.galaxy.as_mut().expect("galaxy readings");
        g.noise_control = live(NoiseControl::Adaptive);
        let side = |ambient, adaptive| CycleSet {
            off: false,
            ambient,
            anc: true,
            adaptive,
        };
        g.noise_cycle = live(NoiseCycle {
            left: side(true, false),
            right: side(false, true),
        });
        let p = page(&device, &writes, &now_of(&rig), None).expect("a Galaxy page");
        let mode = p.mode.expect("the Listening mode group");
        for b in &mode.block.buttons {
            assert_eq!(b.on, b.label == "Adaptive", "{model}: {}", b.label);
        }
        assert_eq!(mode.adaptive_note, None, "{model}");
        // The chips have no place for Adaptive, so the row names the modes instead.
        let cycle = controls::page(&device, &writes).cycle;
        assert_eq!(
            cycle.body,
            CycleBody::Missing(
                "The cycle is left Ambient Sound, Noise Cancelling; right Noise Cancelling, \
                 Adaptive. Device Center shows it but does not offer it yet."
                    .to_owned()
            ),
            "{model}"
        );
        assert_eq!(cycle.retry, None);
        for side in [Side::Left, Side::Right] {
            assert_eq!(cycle.toggle(side, CycleMode::Off), Ok(None), "{model}");
        }
    }
}

// The Buds4 firmware has no handler for the double tap message (send_gate.rs, derived-upstream:
// GalaxyBudsClient 9896f5e): the Controls page shows what was read, with a switch that is off limits.
#[test]
fn double_tap_for_volume_has_no_control_on_the_buds4() {
    let rig = base();
    let row = |model| {
        controls::page(&of_model(&rig, model), &Writes::new())
            .panel
            .into_iter()
            .find(|r| r.title == controls::DTAP_TITLE)
            .expect("the double tap row")
    };
    assert!(row("Galaxy Buds Pro").enabled);
    assert!(!row("Galaxy Buds4").enabled);
}

// Which models say why there is no Adaptive segment: the ones a source lists it for and dc-api
// refuses (send_gate.rs `adaptive_mode`: the Buds3 and Buds3 FE). A model without it has no line.
// provenance: derived-doc: design/mock/NOTES.md "Galaxy settings not in the app yet", 1 (G127).
#[test]
fn only_a_model_whose_adaptive_is_not_checked_says_why_it_is_missing() {
    let rig = base();
    let note = |model| {
        page(&of_model(&rig, model), &Writes::new(), &now_of(&rig), None)
            .expect("a Galaxy page")
            .mode
            .expect("the Listening mode group")
            .adaptive_note
    };
    for model in ["Galaxy Buds3", "Galaxy Buds3 FE"] {
        assert_eq!(
            note(model),
            Some(format!(
                "Device Center cannot set Adaptive on the {model} yet, because it has not been checked on this model. Use the Galaxy Wearable app."
            )),
        );
        assert!(!mode_labels(&rig, &of_model(&rig, model)).contains(&"Adaptive".to_owned()));
    }
    for model in [
        "Galaxy Buds",
        "Galaxy Buds+",
        "Galaxy Buds Live",
        "Galaxy Buds Pro",
        "Galaxy Buds2",
        "Galaxy Buds2 Pro",
        "Galaxy Buds FE",
        "Galaxy Buds Core",
        "Galaxy Buds3 Pro",
        "Galaxy Buds4",
        "Galaxy Buds4 Pro",
    ] {
        assert_eq!(note(model), None, "{model}");
    }
}

// The presets take a click on the five models dc-protocol lets write 0x86 (docs/galaxy-id-audit.md,
// "0x86") and are a read-only strip with dc-api's reason on the others.
// provenance: derived-doc: design/mock/index.html `gxEq` (G130) and scene `galaxy-eq-readonly`.
#[test]
fn the_equalizer_is_usable_where_the_model_takes_it_and_its_line_is_true_for_the_model() {
    use dc_app::view::galaxy::sound::equalizer;
    const OFF: &str =
        "Equalizer changes are turned off in this version while a safety fix is checked.";
    const ON: &str = "Dynamic \u{b7} confirmed by the device";
    let rig = base();
    for (model, usable) in [
        ("Galaxy Buds2", true),
        ("Galaxy Buds2 Pro", true),
        ("Galaxy Buds3 Pro", true),
        ("Galaxy Buds4", true),
        ("Galaxy Buds4 Pro", true),
        ("Galaxy Buds", false),
        ("Galaxy Buds+", false),
        ("Galaxy Buds Live", false),
        ("Galaxy Buds Pro", false),
        ("Galaxy Buds FE", false),
        ("Galaxy Buds3", false),
        ("Galaxy Buds3 FE", false),
        ("Galaxy Buds Core", false),
    ] {
        let device = of_model(&rig, model);
        let g = device.galaxy.as_ref().expect("a Galaxy device");
        let shown = equalizer(&device, g, &Writes::new(), &now_of(&rig));
        assert_eq!(shown.usable, usable, "{model}");
        let line = if usable { ON } else { OFF };
        assert_eq!(shown.status.as_deref(), Some(line), "{model}");
        assert!(!shown.error && shown.retry.is_none(), "{model}");
        // The reading is still shown (the fixture is on Dynamic).
        assert!(shown.presets.iter().any(|p| p.on), "{model}");
    }
}

// The Buds3 Pro takes the mode (a real one acknowledged it: docs/galaxy-id-audit.md, "Adaptive") and
// not the cycle with it.
#[test]
fn the_buds3_pro_has_the_adaptive_segment() {
    let rig = base();
    let labels = mode_labels(&rig, &of_model(&rig, "Galaxy Buds3 Pro"));
    assert_eq!(
        labels,
        ["Noise Cancelling", "Adaptive", "Ambient Sound", "Off"]
    );
}

// The level controls end at the highest level dc-api takes for the model: 1 on the Buds Pro (BudsLink
// GalaxyBudsPro.js), 4 on the Buds4 Pro (dc-protocol galaxy/captures/buds4_pro_anc_level.txt), 2 for
// the Buds+ ambient level (BudsLink GalaxyBudsPlus.js:15), and the mock's 3 where a model has more.
#[test]
fn the_level_controls_end_where_the_model_does() {
    use dc_app::view::galaxy::{Field, top_level};
    let rig = base();
    let top = |model, field| top_level(&of_model(&rig, model), field);
    assert_eq!(top("Galaxy Buds Pro", Field::Anc), Some(1));
    assert_eq!(top("Galaxy Buds4 Pro", Field::Anc), Some(4));
    assert_eq!(top("Galaxy Buds3 FE", Field::Anc), None);
    assert_eq!(top("Galaxy Buds Pro", Field::Amb), Some(3));
    assert_eq!(top("Galaxy Buds+", Field::Amb), Some(2));
    // observed: dc-protocol galaxy/captures/buds2_ambient_level.txt (a real one acknowledges 0, 1 and 2).
    assert_eq!(top("Galaxy Buds2", Field::Amb), Some(2));
    assert_eq!(top("Galaxy Buds", Field::Amb), Some(3));
    assert_eq!(top("Galaxy Buds Pro", Field::Eq), None);
}

// provenance: derived-doc: design/mock/index.html scenes `galaxy-ambient` ("1 of 2") and
// `galaxy-ambient-loud` ("Level 3"). Only the Buds2's 3 is told as a level; anything else dc-api could
// not read as one stays out of range.
#[test]
fn the_buds2_ambient_slider_ends_at_two_and_its_extra_loud_level_is_told() {
    use dc_app::view::galaxy::page::AmbView;
    let rig = base();
    let shown = |model, level: Reading<WriteState<u8>>| {
        let mut device = of_model(&rig, model);
        let g = device.galaxy.as_mut().expect("a Galaxy device");
        g.noise_control = live(NoiseControl::Ambient);
        g.ambient_level = level;
        let p = page(&device, &Writes::new(), &now_of(&rig), None).expect("a Galaxy page");
        p.mode.expect("the Listening mode group").amb
    };
    let invalid = |raw| {
        Reading::Error(ReadError::InvalidValue {
            what: "ambient level",
            raw,
        })
    };
    let missing = |text: &str| Some(AmbView::Missing(text.to_owned()));
    for value in 0..=2 {
        assert_eq!(
            shown("Galaxy Buds2", live(value)),
            Some(AmbView::Slider {
                top: 2,
                value,
                enabled: true,
            })
        );
    }
    assert_eq!(shown("Galaxy Buds2", invalid(3)), missing("Level 3"));
    assert_eq!(
        shown("Galaxy Buds2", invalid(4)),
        missing("Out of range (4)")
    );
    assert_eq!(
        shown("Galaxy Buds+", invalid(3)),
        missing("Out of range (3)")
    );
}

// Low latency: a switch on the seven models both sources list it for, the value and dc-api's reason
// where they disagree, nothing on the first Buds (docs/galaxy-id-audit.md, "0x85"; G128).
#[test]
fn low_latency_follows_the_gate() {
    use dc_app::view::galaxy::sound::low_latency;
    let rig = base();
    let shown = |model| {
        let device = of_model(&rig, model);
        let g = device.galaxy.as_ref().expect("a Galaxy device");
        low_latency(&device, g, &Writes::new())
    };
    for model in [
        "Galaxy Buds+",
        "Galaxy Buds Live",
        "Galaxy Buds2",
        "Galaxy Buds2 Pro",
        "Galaxy Buds3",
        "Galaxy Buds3 Pro",
        "Galaxy Buds3 FE",
    ] {
        let m = shown(model).expect("the Games group");
        assert!(m.row.enabled, "{model}");
        assert_eq!(m.read_only, None, "{model}");
        assert_eq!(m.line.line, WriteLine::None, "{model}");
    }
    for model in [
        "Galaxy Buds Pro",
        "Galaxy Buds FE",
        "Galaxy Buds Core",
        "Galaxy Buds4",
        "Galaxy Buds4 Pro",
    ] {
        let m = shown(model).expect("the Games group");
        assert_eq!(m.row.state, Some(false), "{model}: the value is shown");
        assert!(!m.row.enabled, "{model}");
        assert_eq!(
            m.read_only,
            Some(format!(
                "Device Center cannot change this setting on {model} yet."
            )),
        );
    }
    assert_eq!(shown("Galaxy Buds"), None);
}
