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

use dc_api::testing::ReplayOptions;
use dc_api::{CycleSet, DeviceSnapshot, GalaxySetting, NoiseControl, NoiseCycle, WearState};
use dc_app::route::SubPage;
use dc_app::view::galaxy::controls::{self, CycleBody, TouchBody};
use dc_app::view::galaxy::page::page;
use dc_app::view::galaxy::{CYCLE_REFUSED, CycleMode, Side, WriteLine, ambient, noise};
use dc_app::view::time::Now;
use dc_app::writes::Writes;
use dc_core::{Battery, Freshness, Percent, ReadError, Reading, Timestamp, WriteState};
use rig::{Rig, Screen, ThemeMode};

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
        matches!(on_buds3.sidetone_line.line, WriteLine::NotOffered(_)),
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
    assert!(matches!(
        on_buds3.earbuds_line.line,
        WriteLine::NotOffered(_)
    ));
    // Voice detection is not disputed on the Buds3 Pro, which has it (the Buds3 has no such
    // feature in the capability table): still offered there.
    let on_buds3_pro =
        noise::page(&of_model(&rig, "Galaxy Buds3 Pro"), &writes).expect("a Galaxy device");
    assert!(on_buds3_pro.detect.enabled);
}

// Four bytes on the Buds Pro; six on the Buds Core and Buds3 Pro, whose form Samsung's own apps show since 2026-12-29; for the other three
// nothing but one real pair at most does (docs/galaxy-id-audit.md, 0x82).
#[test]
fn custom_ambient_sound_is_changed_where_its_form_is_known_and_the_others_say_why() {
    let rig = base();
    let writes = Writes::new();
    let pro = ambient::page(rig.device(), &writes).expect("a Galaxy device");
    assert!(pro.custom.switch.enabled);
    for (model, volume, sliders) in [
        ("Galaxy Buds Core", 2, 3),
        // no tone: Samsung's app has the conversation boost in its place
        ("Galaxy Buds3 Pro", 4, 2),
    ] {
        let page = ambient::page(&of_model(&rig, model), &writes).expect("a Galaxy device");
        assert!(page.custom.switch.enabled, "{model}");
        assert_eq!(page.custom.sliders.len(), sliders, "{model}");
        let top: Vec<u8> = page.custom.sliders.iter().map(|s| s.max).collect();
        assert_eq!(top.first(), Some(&volume), "{model}");
        assert!(page.custom.sliders.iter().all(|s| s.enabled), "{model}");
    }
    for model in ["Galaxy Buds2", "Galaxy Buds2 Pro", "Galaxy Buds FE"] {
        let page = ambient::page(&of_model(&rig, model), &writes).expect("a Galaxy device");
        let custom = page.custom;
        assert_eq!(custom.shown, pro.custom.shown, "{model}: still shown");
        assert!(!custom.switch.enabled, "{model}");
        assert!(custom.sliders.iter().all(|s| !s.enabled), "{model}");
        let (WriteLine::NotOffered(why) | WriteLine::Refused(why)) = &custom.line.line else {
            panic!("{model}: {:?}", custom.line.line);
        };
        assert!(
            why.starts_with("Changing this could change another setting"),
            "{why}"
        );
    }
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
            TouchBody::Missing(why) | TouchBody::Shown(why) => panic!("no touch options: {why}"),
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

// A control with no option in it was drawn as an empty sliver. Every model takes some option since 2026-12-29, so the device here is
// one this build has no table for.
#[test]
fn touch_and_hold_with_no_option_the_model_takes_is_its_value() {
    let rig = base();
    let unknown = of_model(&rig, "Galaxy Buds of another year");
    let p = controls::page(&unknown, &Writes::new());
    for side in &p.touch.sides {
        assert_eq!(side.body, TouchBody::Shown("Noise control".to_owned()));
    }
    assert_eq!(p.touch.note(), None, "nothing on the page says Other");
    assert!(matches!(p.touch.line, WriteLine::NotOffered(_)));
}

// derived-doc: PairFree 67877f4, docs/samsung/PROTOCOL.md L317-L319: 1 Bixby, 2 noise control, 6 volume on the Buds4 family; openbuds
// db6d2ca, re/vendors/samsung/PROTOCOL.md L204: only 1 and 2 are named the same way for the Buds3 Pro.
#[test]
fn the_newest_models_offer_what_their_own_app_names() {
    let rig = base();
    for (model, want) in [
        (
            "Galaxy Buds4 Pro",
            &["Assistant", "Noise control", "Volume"][..],
        ),
        ("Galaxy Buds3 Pro", &["Assistant", "Noise control"][..]),
        ("Galaxy Buds3 FE", &["Assistant", "Noise control"][..]),
    ] {
        let p = controls::page(&of_model(&rig, model), &Writes::new());
        let TouchBody::Options { options, .. } = &p.touch.sides[0].body else {
            panic!("{model}: options");
        };
        let labels: Vec<_> = options.iter().map(|o| o.label).collect();
        assert_eq!(labels, want, "{model}");
    }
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
// 2026-12-21; design/mock/index.html `gxView`), dc-api's answer (`galaxy_noise_modes`).
#[test]
fn adaptive_is_offered_in_the_strip() {
    let rig = base();
    for model in ["Galaxy Buds4", "Galaxy Buds4 Pro"] {
        let mut device = of_model(&rig, model);
        assert_eq!(
            mode_labels(&rig, &device),
            ["Noise Cancelling", "Adaptive", "Ambient Sound", "Off"],
            "{model}"
        );
        let g = device.galaxy.as_mut().expect("galaxy readings");
        g.noise_control = live(NoiseControl::Adaptive);
        let p = page(&device, &Writes::new(), &now_of(&rig), None).expect("a Galaxy page");
        let mode = p.mode.expect("the Listening mode group");
        for b in &mode.block.buttons {
            assert_eq!(b.on, b.label == "Adaptive", "{model}: {}", b.label);
        }
        assert_eq!(mode.adaptive_note, None, "{model}");
    }
}

#[expect(
    clippy::fn_params_excessive_bools,
    reason = "one flag per mode, in the order of the chips"
)]
fn set(off: bool, ambient: bool, anc: bool, adaptive: bool) -> CycleSet {
    CycleSet {
        off,
        ambient,
        anc,
        adaptive,
    }
}

/// `model` with the noise control cycle `cycle`.
fn cycling(rig: &Rig, model: &'static str, cycle: WriteState<NoiseCycle>) -> DeviceSnapshot {
    let mut device = of_model(rig, model);
    let g = device.galaxy.as_mut().expect("galaxy readings");
    g.noise_cycle = Reading::Value {
        value: cycle,
        freshness: Freshness::Live {
            received_at: Timestamp::from_millis(0),
        },
    };
    device
}

#[expect(
    clippy::panic,
    reason = "test support: a cycle without chips must stop the test"
)]
fn chips_of(cycle: &controls::CycleGroup, side: Side) -> Vec<(&'static str, bool, bool)> {
    let CycleBody::Chips { left, right } = &cycle.body else {
        panic!("chips: {:?}", cycle.body);
    };
    match side {
        Side::Left => left,
        Side::Right => right,
    }
    .iter()
    .map(|c| (c.label, c.on, c.enabled))
    .collect()
}

// The Buds4 and Buds4 Pro take a cycle with Adaptive in it and with two modes or more on each side
// (send_gate.rs `writes_new_cycle` and noise.rs `new_cycle_payload`, derived-upstream:
// GalaxyBudsClient 9896f5e, PairFree 0ebba78). Scenes `galaxy-cycle`, `-two`; copy: NOTES (G147).
#[test]
fn the_buds4_cycle_is_changed_with_adaptive_and_keeps_two_modes() {
    let rig = base();
    let shown = NoiseCycle {
        left: set(false, true, true, true),
        right: set(false, false, true, true),
    };
    for model in ["Galaxy Buds4", "Galaxy Buds4 Pro"] {
        let device = cycling(&rig, model, WriteState::Confirmed(shown));
        let cycle = controls::page(&device, &Writes::new()).cycle;
        assert_eq!(cycle.line, WriteLine::None, "{model}");
        assert_eq!(
            cycle.note,
            "Touch and hold steps through the modes you tick. Each earbud needs at least two."
        );
        assert_eq!(
            chips_of(&cycle, Side::Left),
            [
                ("Off", false, true),
                ("Ambient Sound", true, true),
                ("Noise Cancelling", true, true),
                ("Adaptive", true, true)
            ],
            "{model}"
        );
        assert_eq!(cycle.kept(Side::Left), None);
        // The write holds both earbuds, with the one mode changed.
        assert_eq!(
            cycle.toggle(Side::Left, CycleMode::Adaptive),
            Ok(Some(GalaxySetting::NoiseCycle(NoiseCycle {
                left: set(false, true, true, false),
                ..shown
            })))
        );
        // Two modes are left on the right: neither can go, and the row says why.
        assert_eq!(
            chips_of(&cycle, Side::Right),
            [
                ("Off", false, true),
                ("Ambient Sound", false, true),
                ("Noise Cancelling", true, false),
                ("Adaptive", true, false)
            ],
            "{model}"
        );
        assert_eq!(
            cycle.kept(Side::Right),
            Some("At least two modes must stay on.")
        );
        for mode in [CycleMode::Anc, CycleMode::Adaptive] {
            assert_eq!(cycle.toggle(Side::Right, mode), Ok(None), "{model}");
        }
    }
}

// The page as drawn. The status is a real Buds4 Pro's (gen_galaxy.py `RECORDED`): its byte 21 is
// 0x9a, so the left earbud has ambient and noise cancelling, the right one noise cancelling and
// Adaptive (layouts.rs `new_cycle_order_settled`, derived-upstream).
#[test]
fn a_note_beside_short_chips_stays_on_one_line() {
    let mut rig = Rig::new(
        "galaxy_mock_buds4pro_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig.show(Screen::Sub(SubPage::GalaxyControls));
    let rows = rig.top_of("Right earbud: Off") - rig.top_of("Left earbud: Off");
    // `.row { min-height: 54px }`, which a title with one line under it fits (scene `galaxy-cycle-two`).
    assert!((rows - 54.0).abs() < 3.0, "{rows}");
}

#[test]
fn the_buds4_pro_page_has_the_adaptive_chip_and_says_why_two_stay_on() {
    let mut rig = Rig::new(
        "galaxy_mock_buds4pro_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig.show(Screen::Sub(SubPage::GalaxyControls));
    for (name, on) in [
        ("Left earbud: Off", false),
        ("Left earbud: Ambient Sound", true),
        ("Left earbud: Noise Cancelling", true),
        ("Left earbud: Adaptive", false),
        ("Right earbud: Off", false),
        ("Right earbud: Ambient Sound", false),
        ("Right earbud: Noise Cancelling", true),
        ("Right earbud: Adaptive", true),
    ] {
        assert_eq!(rig.selected(name), Some(on), "{name}");
        assert_eq!(rig.disabled(name), on, "{name}: the last two stay on");
    }
    let painted = |text| rig.painted_texts().iter().filter(|t| t.0 == text).count();
    assert_eq!(painted(controls::TWO_MODES), 2);
    assert_eq!(painted(controls::CYCLE_NOTE_TWO), 1);
    assert_eq!(painted(controls::CYCLE_NOTE), 0);
}

// Rule A5; scenes `galaxy-cycle-wait`, `-failed`.
#[test]
fn a_buds4_cycle_change_waits_for_the_earbuds() {
    let rig = base();
    let was = NoiseCycle {
        left: set(false, true, true, false),
        right: set(false, true, true, false),
    };
    let want = NoiseCycle {
        left: set(false, true, true, true),
        ..was
    };
    let device = cycling(
        &rig,
        "Galaxy Buds4 Pro",
        WriteState::Pending {
            requested: want,
            last_confirmed: was,
            since: Timestamp::from_millis(0),
        },
    );
    let cycle = controls::page(&device, &Writes::new()).cycle;
    let CycleBody::Chips { left, right } = &cycle.body else {
        panic!("chips");
    };
    for chip in left.iter().chain(right) {
        let own = chip.side == Side::Left && chip.mode == CycleMode::Adaptive;
        assert_eq!(chip.pending, own, "{}", chip.name);
        assert!(!chip.enabled, "{}", chip.name);
        assert_eq!(
            chip.on,
            matches!(chip.mode, CycleMode::Ambient | CycleMode::Anc),
            "as confirmed: {}",
            chip.name
        );
    }
    assert!(matches!(cycle.line, WriteLine::Waiting(_)));

    let device = cycling(
        &rig,
        "Galaxy Buds4 Pro",
        WriteState::NotConfirmed {
            requested: want,
            last_confirmed: was,
        },
    );
    let cycle = controls::page(&device, &Writes::new()).cycle;
    assert!(matches!(cycle.line, WriteLine::NotConfirmed { .. }));
    assert_eq!(cycle.retry, Some(GalaxySetting::NoiseCycle(want)));
}

// The Buds3 Pro reports Adaptive in its cycle, and since 2026-12-25 it takes the change as the Buds4 family (send_gate.rs
// `writes_new_cycle`): four modes, at least two a side.
#[test]
fn the_buds3_pro_cycle_takes_adaptive() {
    let rig = base();
    let shown = NoiseCycle {
        left: set(false, true, true, false),
        right: set(false, false, true, true),
    };
    let device = cycling(&rig, "Galaxy Buds3 Pro", WriteState::Confirmed(shown));
    let cycle = controls::page(&device, &Writes::new()).cycle;
    assert_eq!(cycle.note, controls::CYCLE_NOTE_TWO);
    assert_eq!(cycle.kept(Side::Left), Some(controls::TWO_MODES));
    assert_eq!(
        cycle.toggle(Side::Left, CycleMode::Adaptive),
        Ok(Some(GalaxySetting::NoiseCycle(NoiseCycle {
            left: set(false, true, true, true),
            right: set(false, false, true, true),
        })))
    );
}

// A model that reports Adaptive in its cycle and takes no change of it (the Buds3 FE: send_gate.rs, one source for its
// write; until 2026-12-25 this test was about the Buds3 Pro). The row names the modes (G127).
#[test]
fn a_cycle_with_adaptive_that_cannot_change_is_only_told() {
    let rig = base();
    let shown = NoiseCycle {
        left: set(false, true, true, false),
        right: set(false, false, true, true),
    };
    let device = cycling(&rig, "Galaxy Buds3 FE", WriteState::Confirmed(shown));
    let cycle = controls::page(&device, &Writes::new()).cycle;
    assert_eq!(
        cycle.body,
        CycleBody::Missing(
            "The cycle is left Ambient Sound, Noise Cancelling; right Noise Cancelling, \
             Adaptive. Device Center shows it but does not offer it yet."
                .to_owned()
        )
    );
    assert_eq!(cycle.retry, None);
    for side in [Side::Left, Side::Right] {
        assert_eq!(cycle.toggle(side, CycleMode::Off), Ok(None));
        assert_eq!(cycle.kept(side), None);
    }
}

// The other models keep the approved group: three modes, and at least one.
#[test]
fn the_buds_pro_cycle_is_as_approved() {
    let rig = base();
    let one = NoiseCycle {
        left: set(false, true, false, false),
        right: set(false, true, false, false),
    };
    let device = cycling(&rig, "Galaxy Buds Pro", WriteState::Confirmed(one));
    let cycle = controls::page(&device, &Writes::new()).cycle;
    assert_eq!(cycle.note, controls::CYCLE_NOTE);
    assert_eq!(cycle.kept(Side::Left), None);
    assert_eq!(
        chips_of(&cycle, Side::Left),
        [
            ("Off", false, true),
            ("Ambient Sound", true, true),
            ("Noise Cancelling", false, true)
        ]
    );
    assert_eq!(
        cycle.toggle(Side::Left, CycleMode::Ambient),
        Err(CYCLE_REFUSED)
    );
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

// The presets take a click on the eleven models dc-protocol lets write 0x86 (docs/galaxy-id-audit.md,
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
        ("Galaxy Buds+", true),
        ("Galaxy Buds Live", true),
        ("Galaxy Buds Pro", true),
        ("Galaxy Buds FE", true),
        ("Galaxy Buds3", true),
        ("Galaxy Buds3 FE", false),
        ("Galaxy Buds Core", true),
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

// The Buds3 Pro takes the mode (a real one acknowledged it: docs/galaxy-id-audit.md, "Adaptive").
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

// Low latency: a switch on the models two sources list it for, the value and dc-api's reason
// where they do not, nothing on the first Buds (docs/galaxy-id-audit.md, "0x85"; G128).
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
        "Galaxy Buds Pro",
        "Galaxy Buds2",
        "Galaxy Buds2 Pro",
        "Galaxy Buds3",
        "Galaxy Buds3 Pro",
        "Galaxy Buds3 FE",
        "Galaxy Buds Core",
        "Galaxy Buds FE",
    ] {
        let m = shown(model).expect("the Games group");
        assert!(m.row.enabled, "{model}");
        assert_eq!(m.read_only, None, "{model}");
        assert_eq!(m.line.line, WriteLine::None, "{model}");
    }
    for model in ["Galaxy Buds4", "Galaxy Buds4 Pro"] {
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
