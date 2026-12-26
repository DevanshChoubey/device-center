//! "Try it" on the page of a keyboard, and what stands on Home after a trial was cut off.
//!
//! derived-doc: the texts are the mock's (design/mock/try-it.js, approved 2026-12-26 by the coordinator, under the owner's
//! delegation). The service is a fake one that keeps what it was asked. Not tested on hardware.

#![expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "test support: a scene that cannot be built must stop the test"
)]

mod rig;

use std::time::{Duration, Instant};

use dc_api::ApiError;
use dc_api::input_devices::{Because, StuckBy, Trial, TrialStage, TrialView, Trials};
use dc_app::input_devices::TrialAsk;
use dc_app::route::{InputSub, Route};
use dc_core::DeviceId;
use rig::inputs::*;
use rig::{Rig, Screen, ThemeMode};

const TRY: InputSub = InputSub::Try(Trial::LightColour);

fn view(device: DeviceId, stage: TrialStage) -> TrialView {
    let over = matches!(stage, TrialStage::Kept | TrialStage::Back(_));
    TrialView {
        device,
        name: KEYBOARD.to_owned(),
        trial: Trial::LightColour,
        way: 7,
        old: "breathing, speed 2".to_owned(),
        stage,
        report: over.then(|| "Colour of the light: a report.".to_owned()),
    }
}

/// The page of a keyboard on which the colour of the light can be tried.
fn keyboard_page() -> (Rig, Fake, DeviceId) {
    let s = keyboard();
    let id = s.peripheral.id;
    let fake = Fake::with(vec![s]);
    fake.0.lock().unwrap().trials = Trials {
        can: vec![Trial::LightColour],
        opened: Vec::new(),
    };
    (page_in(&fake, ThemeMode::Dark), fake, id)
}

fn at_stage(stage: TrialStage) -> (Rig, Fake, DeviceId) {
    let (mut rig, fake, id) = keyboard_page();
    rig.go(Route::Input(id, TRY));
    says(&mut rig, &fake, id, stage);
    (rig, fake, id)
}

fn says(rig: &mut Rig, fake: &Fake, id: DeviceId, stage: TrialStage) {
    fake.0.lock().unwrap().trial = Some(view(id, stage));
    rig.advance_ms(100);
}

fn asked(fake: &Fake) -> Vec<TrialAsk> {
    fake.0.lock().unwrap().trial_asks.clone()
}

fn asking() -> TrialStage {
    let until = Instant::now() + Duration::from_secs(25);
    TrialStage::Asking { until }
}

#[test]
fn the_row_leads_to_a_page_that_says_what_will_happen_and_sends_nothing_yet() {
    let (mut rig, fake, id) = keyboard_page();
    shows(
        "row",
        &rig,
        &["Not certain on this model", "Colour of the light"],
    );
    rig.click("Try it\u{2026}");
    assert_eq!(rig.route(), Route::Input(id, TRY));
    shows(
        "start",
        &rig,
        &[
            "Try it: colour of the light",
            "What is not certain",
            "What will happen",
            "The old value is saved",
            "One change is sent",
            "You say whether it worked",
        ],
    );
    assert_eq!(asked(&fake), []);
    rig.click("Try it");
    assert_eq!(asked(&fake), [TrialAsk::Start(id, Trial::LightColour, 7)]);
}

#[test]
fn no_key_alone_keeps_a_value() {
    let (mut rig, fake, _) = at_stage(asking());
    shows(
        "ask",
        &rig,
        &["Did it work?", "Yes, keep it", "No, put it back"],
    );
    let seconds = |t: &String| t.starts_with("The old value goes back in 2");
    assert!(painted(&rig).iter().any(seconds), "{:#?}", painted(&rig));
    for key in [egui::Key::Enter, egui::Key::Space, egui::Key::Y] {
        rig.press_keys(egui::Modifiers::NONE, key);
        rig.advance_ms(50);
    }
    assert_eq!(asked(&fake), []);
    rig.click("Yes, keep it");
    assert_eq!(asked(&fake), [TrialAsk::Answer(true)]);
}

#[test]
fn the_focus_does_not_go_from_the_start_to_an_answer() {
    let (mut rig, fake, id) = keyboard_page();
    rig.go(Route::Input(id, TRY));
    // Tab until the start has the focus, then Enter, as somebody without a mouse does.
    for _ in 0..40 {
        rig.press_keys(egui::Modifiers::NONE, egui::Key::Tab);
        rig.press_keys(egui::Modifiers::NONE, egui::Key::Enter);
        rig.advance_ms(50);
        if !asked(&fake).is_empty() || rig.route() != Route::Input(id, TRY) {
            break;
        }
    }
    let started = [TrialAsk::Start(id, Trial::LightColour, 7)];
    if asked(&fake) != started {
        // The bar's buttons come first in the order: the start was not reached this way.
        rig.go(Route::Input(id, TRY));
        rig.click("Try it");
    }
    fake.0.lock().unwrap().trial_ends = Some(Ok(()));
    says(&mut rig, &fake, id, asking());
    for key in [egui::Key::Enter, egui::Key::Space, egui::Key::Enter] {
        rig.press_keys(egui::Modifiers::NONE, key);
        rig.advance_ms(50);
    }
    assert!(!asked(&fake).contains(&TrialAsk::Answer(true)));
}

#[test]
fn leaving_the_page_is_a_no() {
    let (mut rig, fake, id) = at_stage(asking());
    rig.go(Route::Device(id));
    rig.advance_ms(100);
    assert_eq!(asked(&fake), [TrialAsk::Answer(false)]);
    // Also when it is left before the device has answered.
    let (mut rig, fake, id) = at_stage(TrialStage::Sending);
    rig.go(Route::Home);
    rig.advance_ms(100);
    assert_eq!(asked(&fake), []);
    says(&mut rig, &fake, id, asking());
    assert_eq!(asked(&fake), [TrialAsk::Answer(false)]);
}

#[test]
fn after_a_no_the_other_number_is_offered_and_after_both_none() {
    let (mut rig, fake, id) = at_stage(TrialStage::Back(Because::No));
    shows(
        "no",
        &rig,
        &[
            "Save report",
            "Copy report",
            "Report",
            "Colour of the light: a report.",
        ],
    );
    rig.click("Try the other number");
    shows("other", &rig, &["What will happen"]);
    rig.click("Try it");
    assert_eq!(asked(&fake), [TrialAsk::Start(id, Trial::LightColour, 8)]);
    let mut second = view(id, TrialStage::Back(Because::No));
    second.way = 8;
    fake.0.lock().unwrap().trial_ends = Some(Ok(()));
    fake.0.lock().unwrap().trial = Some(second);
    rig.advance_ms(100);
    hides("both", &rig, &["Try the other number"]);
}

#[test]
fn an_old_value_that_is_not_back_is_never_called_back() {
    let (mut rig, fake, _) = at_stage(TrialStage::Stuck(StuckBy::Away));
    let all = painted(&rig).join("\n");
    assert!(all.contains("The old value is not back yet."), "{all}");
    assert!(
        !all.contains("is back.") && !all.contains("It works"),
        "{all}"
    );
    rig.click("Put it back");
    assert_eq!(asked(&fake), [TrialAsk::PutBack]);
}

#[test]
fn after_a_crash_home_and_the_page_offer_the_old_value() {
    for on_home in [true, false] {
        let (mut rig, fake, id) = keyboard_page();
        if on_home {
            rig.show(Screen::Home);
        }
        says(&mut rig, &fake, id, TrialStage::Unfinished);
        let all = painted(&rig).join("\n");
        assert!(all.contains("was not finished."), "{all}");
        rig.click("Put it back");
        fake.0.lock().unwrap().trial_ends = Some(Ok(()));
        rig.advance_ms(100);
        rig.click("Leave it as it is");
        assert_eq!(asked(&fake), [TrialAsk::PutBack, TrialAsk::Leave]);
        says(&mut rig, &fake, id, TrialStage::Back(Because::CutOff));
        hides("settled", &rig, &["Put it back"]);
    }
}

#[test]
fn a_start_that_sent_nothing_says_why() {
    let (mut rig, fake, id) = keyboard_page();
    rig.go(Route::Input(id, TRY));
    let reason = "the device did not say what it has now";
    fake.0.lock().unwrap().trial_ends = Some(Err(ApiError::Refused { reason }));
    rig.click("Try it");
    rig.advance_ms(100);
    let all = painted(&rig).join("\n");
    assert!(
        all.contains("It can't be tried now.") && all.contains("The device did not say"),
        "{all}"
    );
}

#[cfg(feature = "snapshots")]
#[test]
fn the_pages_of_a_trial_match_their_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    let start = || {
        let (mut rig, _, id) = keyboard_page();
        rig.go(Route::Input(id, TRY));
        rig.advance_ms(100);
        rig
    };
    let rigs = [
        ("start", start()),
        ("ask", at_stage(asking()).0),
        ("no", at_stage(TrialStage::Back(Because::No)).0),
        ("stuck", at_stage(TrialStage::Stuck(StuckBy::Away)).0),
    ];
    for (name, mut rig) in rigs {
        rig.resize(1140.0, 760.0, 1.0);
        // The seconds that are left are not the same in each run.
        if name != "ask" {
            rig.snapshot(&format!("input_trial_{name}_dark"));
            results.extend(rig.take_snapshot_results());
        }
    }
}
