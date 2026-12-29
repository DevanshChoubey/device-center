//! What counts at the bottom of a magnetic key: its dead zone, and the number for letting go once "Try it" opened it (design/mock/magnetic.js,
//! `ends`, and design/mock/try-it.js). What the keyboard says is made up. Not tested
//! on hardware.

#![expect(
    clippy::unwrap_used,
    reason = "test support: a scene that cannot be built must stop the test"
)]

mod rig;

use std::time::{Duration, Instant};

use dc_api::input_devices::{
    DepthChange, InputSnapshot, KeyPosition, KeyRequest, KeySet, KeyWrite, PressDepth, RapidMove,
    StuckBy, Trial, TrialStage, TrialView, Trials,
};
use dc_app::route::{InputSub, Route};
use rig::inputs::*;
use rig::{Rig, ThemeMode};

const E: KeyPosition = KeyPosition(20);
const WHAT: &str = "The last bit of the way, in which small movements do not count";
/// Why the slider ends before 1.0 mm, on a key as it comes.
const ENDS: &str =
    " It ends at 0.5 mm: with the number for letting go (2.8 mm) it is never more than 3.3 mm";
const TITLE: &str = "Dead zone at the bottom";

fn open_in(s: &InputSnapshot, theme: ThemeMode) -> (Rig, Fake) {
    let fake = Fake::with(vec![s.clone()]);
    fake.0.lock().unwrap().key_read_ends = None;
    let mut rig = home(&fake, theme);
    rig.resize(1140.0, 1240.0, 1.0);
    rig.go(Route::Input(s.peripheral.id, InputSub::Depth));
    rig.advance_ms(100);
    (rig, fake)
}

fn open(s: &InputSnapshot) -> (Rig, Fake) {
    open_in(s, ThemeMode::Dark)
}

fn says(rig: &Rig, what: &str) -> bool {
    painted(rig).iter().any(|t| t.contains(what))
}

fn zone(hundredths: u16) -> DepthChange {
    DepthChange::Bottom(PressDepth(hundredths))
}

/// With this for letting go and this dead zone, both in hundredths, on the key at `position`.
fn with(mut s: InputSnapshot, position: KeyPosition, release: u16, bottom: u16) -> InputSnapshot {
    let keys = s.keys.as_mut().unwrap();
    let mut depths = keys.depths.iter_mut();
    let depth = depths.find(|d| d.position == position).unwrap();
    let ends = depth.ends.as_mut().unwrap();
    ends.release.as_mut().unwrap().count = release;
    ends.bottom.count = bottom;
    s
}

fn change_of(change: DepthChange) -> InputSnapshot {
    let requested = KeyRequest::Depth(E, change);
    let differing = vec![E];
    told(
        fun60_ends(),
        KeyWrite::NotConfirmed {
            requested,
            differing,
        },
    )
}

// `in-depth-ends`.
#[test]
fn the_dead_zone_of_one_key_is_set_where_its_slider_is_let_go() {
    let (mut rig, fake) = open(&fun60_ends());
    rig.click("E, 2.0 millimetres");
    shows(
        "one",
        &rig,
        &[
            "At the bottom",
            TITLE,
            &format!("{WHAT}.{ENDS}"),
            "0.3 mm",
            "None",
            "0.5 mm",
        ],
    );
    assert!(says(&rig, "its dead zone") || says(&rig, "the dead zone at the bottom of a key"));
    let last = rig.sliders().last().unwrap().0;
    rig.click_at(last.right_center() - egui::vec2(10.0, 0.0));
    assert_eq!(fake.key_sets(), [KeyRequest::Depth(E, zone(50))]);
    let waits = "Waiting for MonsGeek FUN60 Ultra to confirm a dead zone of 0.5 mm at the bottom of E\u{2026}";
    // Not before the keyboard said it.
    shows("waits", &rig, &[waits, "0.3 mm"]);
    assert!(rig.sliders().iter().all(|(_, disabled, _)| *disabled));

    let (mut rig, fake) = open(&fun60_ends());
    rig.click("E, 2.0 millimetres");
    let last = rig.sliders().last().unwrap().0;
    rig.click_at(last.left_center() + egui::vec2(10.0, 0.0));
    assert_eq!(fake.key_sets(), [KeyRequest::Depth(E, zone(0))]);
    assert!(says(&rig, "to confirm no dead zone at the bottom of E"));
}

// `in-depth-ends-failed`: the line stands with the dead zone, once.
#[test]
fn one_that_was_not_confirmed_says_what_it_still_is() {
    let (mut rig, fake) = open(&change_of(zone(50)));
    rig.click("E, 2.0 millimetres");
    let line = "MonsGeek FUN60 Ultra did not confirm a dead zone of 0.5 mm at the bottom of E. Still 0.3 mm.";
    let at = |rig: &Rig, text: &str| {
        let texts = painted(rig);
        let mut found = (0..).zip(texts).filter(|(_, t)| t == text);
        let first = found.next().map(|(at, _): (usize, String)| at);
        assert!(found.next().is_none(), "{text} is there twice");
        first
    };
    assert!(at(&rig, line).unwrap() > at(&rig, "At the bottom").unwrap());
    rig.click("Try again");
    assert_eq!(fake.key_sets(), [KeyRequest::Depth(E, zone(50))]);
    // What is about the depth stays where it was.
    let (mut rig, _) = open(&change_of(DepthChange::To(PressDepth(80))));
    rig.click("E, 2.0 millimetres");
    let line = "MonsGeek FUN60 Ultra did not confirm E at 0.8 mm. Still 2.0 mm.";
    assert!(at(&rig, line).unwrap() < at(&rig, "At the bottom").unwrap());
}

#[test]
fn a_changed_one_counts_as_changed_and_goes_back_with_the_key() {
    let mut s = with(fun60_ends(), E, 280, 50);
    let was = RapidMove {
        count: 30,
        per_mm: 100,
    };
    s.keys.as_mut().unwrap().changed_bottoms = vec![(E, was)];
    let (mut rig, fake) = open(&s);
    rig.click("E, 2.0 millimetres, changed");
    let sub = format!("{WHAT}.{ENDS}. The original is 0.3 mm.");
    shows("changed", &rig, &["5 changed", &sub]);
    rig.click("Put the original back");
    assert_eq!(
        fake.key_sets(),
        [KeyRequest::Depth(E, DepthChange::Original)]
    );
}

// `in-depth-several-ends`.
#[test]
fn several_keys_get_the_same_and_no_more_than_each_takes() {
    let of = |all: &[u16]| KeySet::of(all.iter().copied().map(KeyPosition)).unwrap();
    // W takes 0.4 mm at most.
    let s = with(with(fun60_ends(), E, 280, 50), KeyPosition(14), 290, 30);
    let (mut rig, fake) = open(&s);
    rig.click("W A S D");
    rig.click("E, 2.0 millimetres");
    let sub = format!(
        "{WHAT}. It ends at 0.4 mm: with the number for letting go it is never more than 3.3 mm. The slider gives them all the same."
    );
    shows("mixed", &rig, &["0.3 to 0.5 mm", &sub, "0.4 mm"]);
    let last = rig.sliders().last().unwrap().0;
    rig.click_at(last.right_center() - egui::vec2(10.0, 0.0));
    let five = of(&[9, 14, 15, 20, 21]);
    assert_eq!(fake.key_sets(), [KeyRequest::Depths(five, zone(40))]);

    // One with numbers nobody knows keeps its own, and is named.
    let s = with(fun60_ends(), KeyPosition(21), 0, 30);
    let (mut rig, fake) = open(&s);
    rig.click("W A S D");
    assert!(says(&rig, "D keeps its own."));
    let last = rig.sliders().last().unwrap().0;
    rig.click_at(last.right_center() - egui::vec2(10.0, 0.0));
    assert_eq!(
        fake.key_sets(),
        [KeyRequest::Depths(of(&[9, 14, 15]), zone(50))]
    );
}

#[test]
fn one_nobody_knows_is_only_shown_and_a_keyboard_that_says_none_has_no_row() {
    let (mut rig, _) = open(&with(fun60_ends(), E, 0, 340));
    rig.click("E, 2.0 millimetres");
    let sliders = rig.sliders().len();
    assert!(says(&rig, "It stays as it is") && says(&rig, "3.4 mm"));
    rig.click("Q, 2.0 millimetres");
    assert_eq!(rig.sliders().len(), sliders + 1);

    let (mut rig, _) = open(&fun60());
    rig.click("E, 2.0 millimetres");
    hides("none", &rig, &["At the bottom", TITLE]);
    assert!(!says(&rig, "dead zone"));
}

/// The same once the person said yes in "Try it".
fn opened() -> InputSnapshot {
    let mut s = fun60_ends();
    s.keys.as_mut().unwrap().let_go = true;
    s
}

fn failed_let_go() -> InputSnapshot {
    let requested = KeyRequest::Depth(E, DepthChange::LetGo(PressDepth(150)));
    let differing = vec![E];
    told(
        opened(),
        KeyWrite::NotConfirmed {
            requested,
            differing,
        },
    )
}

/// The same for the dead zone at the top.
fn opened_top() -> InputSnapshot {
    let mut s = opened();
    let keys = s.keys.as_mut().unwrap();
    keys.top = true;
    for depth in &mut keys.depths {
        let ends = depth.ends.as_mut().unwrap();
        ends.top = Some(RapidMove {
            count: 20,
            per_mm: 100,
        });
    }
    s
}

// `in-depth-ends-top`.
#[test]
fn the_dead_zone_at_the_top_has_a_group_of_its_own_once_it_was_opened() {
    let title = "Dead zone at the top";
    let (mut rig, _) = open(&opened());
    rig.click("E, 2.0 millimetres");
    hides("closed", &rig, &[title, "At the top"]);
    let s = opened_top();
    let (mut rig, fake) = open(&s);
    rig.click("E, 2.0 millimetres");
    let what = "The first bit of the way, in which nothing counts. Opened by you with \"Try it\".";
    shows(
        "open",
        &rig,
        &["At the top", title, what, "0.2 mm", "1.0 mm"],
    );
    // Below those of the depth, and above letting go and the bottom.
    let sliders = rig.sliders();
    let top = sliders[sliders.len().saturating_sub(3)].0;
    rig.click_at(top.right_center() - egui::vec2(10.0, 0.0));
    let most = DepthChange::Top(PressDepth(100));
    assert_eq!(fake.key_sets(), [KeyRequest::Depth(E, most)]);
    assert!(says(
        &rig,
        "to confirm a dead zone of 1.0 mm at the top of E"
    ));
    // With rapid trigger, too, and not for several.
    let (mut rig, _) = open(&s);
    rig.click("W, 0.4 millimetres, changed");
    shows("rapid", &rig, &[title]);
    rig.click("W A S D");
    hides("several", &rig, &[title]);
}

// A keyboard without a number for letting go, whose maker's app has both dead zones: no trial, and 0.5 mm at most.
#[test]
fn dead_zones_that_the_maker_offers_need_no_trial() {
    let mut s = opened_top();
    let keys = s.keys.as_mut().unwrap();
    keys.let_go = false;
    for ends in keys.depths.iter_mut().filter_map(|d| d.ends.as_mut()) {
        (ends.release, ends.farthest) = (None, PressDepth(50));
    }
    let (mut rig, fake) = open(&s);
    rig.click("E, 2.0 millimetres");
    let top = "The first bit of the way, in which nothing counts.";
    shows("both", &rig, &["At the top", top, TITLE, WHAT, "0.5 mm"]);
    hides("no trial", &rig, &["Number for letting go", "1.0 mm"]);
    assert!(!says(&rig, "Try it") && !says(&rig, "It ends at"));
    let sliders = rig.sliders();
    let slider = sliders[sliders.len().saturating_sub(2)].0;
    rig.click_at(slider.right_center() - egui::vec2(10.0, 0.0));
    let most = DepthChange::Top(PressDepth(50));
    assert_eq!(fake.key_sets(), [KeyRequest::Depth(E, most)]);
}

const UNSURE: &str = "It is not known for certain whether it counts from the top or from the bottom. Opened by you with \"Try it\".";

// `in-depth-ends-open`: one key at a time, only after a yes, and only without rapid trigger.
#[test]
fn the_number_for_letting_go_is_there_only_once_it_was_opened() {
    let title = "Number for letting go";
    let (mut rig, _) = open(&fun60_ends());
    rig.click("E, 2.0 millimetres");
    hides("closed", &rig, &[title, "Letting go, and the bottom"]);

    let (mut rig, fake) = open(&opened());
    rig.click("E, 2.0 millimetres");
    let rows = [
        "Letting go, and the bottom",
        title,
        UNSURE,
        "2.8 mm",
        "0.1 mm",
        "3.0 mm",
        TITLE,
    ];
    shows("open", &rig, &rows);
    let sliders = rig.sliders();
    let number = sliders[sliders.len().saturating_sub(2)].0;
    rig.click_at(number.left_center() + egui::vec2(10.0, 0.0));
    let least = DepthChange::LetGo(PressDepth(10));
    assert_eq!(fake.key_sets(), [KeyRequest::Depth(E, least)]);
    let waits =
        "Waiting for MonsGeek FUN60 Ultra to confirm that E has 0.1 mm for letting go\u{2026}";
    shows("waits", &rig, &[waits, "2.8 mm"]);

    // Not for a key with rapid trigger, and not for several.
    let (mut rig, _) = open(&opened());
    rig.click("W, 0.4 millimetres, changed");
    hides("rapid", &rig, &[title]);
    rig.click("Q, 2.0 millimetres");
    rig.click("Several");
    rig.click("E, 2.0 millimetres");
    hides("several", &rig, &[title]);
    let (mut rig, _) = open(&failed_let_go());
    rig.click("E, 2.0 millimetres");
    let line =
        "MonsGeek FUN60 Ultra did not confirm that E has 1.5 mm for letting go. Still 2.8 mm.";
    shows("failed", &rig, &[line]);
}

#[test]
fn a_number_set_from_here_counts_as_changed() {
    let mut s = with(opened(), E, 150, 30);
    let was = RapidMove {
        count: 280,
        per_mm: 100,
    };
    s.keys.as_mut().unwrap().changed_let_go = vec![(E, was)];
    let (mut rig, fake) = open(&s);
    rig.click("E, 2.0 millimetres, changed");
    let sub = format!("{UNSURE} The original is 2.8 mm.");
    shows("changed", &rig, &["5 changed", &sub, "1.5 mm"]);
    rig.click("Put the original back");
    let back = KeyRequest::Depth(E, DepthChange::Original);
    assert_eq!(fake.key_sets(), [back]);
}

fn trial(stage: TrialStage) -> TrialView {
    TrialView {
        device: fun60_ends().peripheral.id,
        name: "MonsGeek FUN60 Ultra".to_owned(),
        trial: Trial::LetGo,
        way: 1,
        old: "2.8 mm for F".to_owned(),
        stage,
        report: None,
    }
}

fn asking() -> TrialStage {
    TrialStage::Asking {
        until: Instant::now().checked_add(Duration::from_secs(25)).unwrap(),
    }
}

/// The page of the trial, before it starts or at this stage.
fn trying(stage: Option<TrialStage>, theme: ThemeMode) -> (Rig, Fake) {
    let (mut rig, fake) = open_in(&fun60_ends(), theme);
    rig.resize(1140.0, 900.0, 1.0);
    let id = fun60_ends().peripheral.id;
    fake.0.lock().unwrap().trials = Trials {
        can: vec![Trial::LetGo],
        opened: Vec::new(),
    };
    rig.go(Route::Input(id, InputSub::Try(Trial::LetGo)));
    fake.0.lock().unwrap().trial = stage.map(trial);
    rig.advance_ms(100);
    (rig, fake)
}

// `try-let`, `-ask`, `-yes`, `-stuck`.
#[test]
fn the_trial_says_that_the_key_may_stay_pressed_and_needs_no_key() {
    let (rig, _) = trying(None, ThemeMode::Dark);
    for text in [
        "Try it: number for letting go",
        "Use the mouse for the buttons here.",
        "The sources disagree on whether it counts from the top or from the bottom.",
        "The keyboard says: 2.8 mm for F.",
        "F gets 1.0 mm. No other key changes. The key may repeat or stay pressed until the old value is back.",
        "and need no key for it. The old value goes back in any case.",
    ] {
        assert!(says(&rig, text), "{text}: {:#?}", painted(&rig));
    }
    assert!(!says(&rig, "No harm"));

    let (rig, _) = trying(Some(asking()), ThemeMode::Dark);
    let question = "Did F go on typing until it was nearly all the way up?";
    shows("ask", &rig, &[question]);
    assert!(says(
        &rig,
        "If F stays pressed, choose No with the mouse, or wait."
    ));
    let (rig, _) = trying(Some(TrialStage::Kept), ThemeMode::Dark);
    assert!(says(&rig, "F has its old value again."));
    let stuck = TrialStage::Stuck(StuckBy::Away);
    let (rig, _) = trying(Some(stuck), ThemeMode::Dark);
    assert!(says(&rig, "the value that was tried: 1.0 mm for F."));
}

// F itself, held or repeating, must not answer; neither does any other key alone.
#[test]
fn no_key_answers_the_trial() {
    let (mut rig, fake) = trying(Some(asking()), ThemeMode::Dark);
    for key in [egui::Key::F, egui::Key::Enter, egui::Key::Space] {
        rig.press_keys(egui::Modifiers::NONE, key);
    }
    assert_eq!(fake.0.lock().unwrap().trial_asks, []);
}

#[cfg(feature = "snapshots")]
#[test]
fn the_dead_zone_matches_its_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    let mixed = with(fun60_ends(), E, 280, 50);
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        for (name, s, clicks, moves) in [
            ("one", fun60_ends(), &["E, 2.0 millimetres"][..], false),
            ("wait", fun60_ends(), &["E, 2.0 millimetres"], true),
            (
                "failed",
                change_of(zone(50)),
                &["E, 2.0 millimetres"],
                false,
            ),
            ("top", opened_top(), &["E, 2.0 millimetres"], false),
            ("open", opened(), &["E, 2.0 millimetres"], false),
            (
                "let_failed",
                failed_let_go(),
                &["E, 2.0 millimetres"],
                false,
            ),
            (
                "several",
                mixed.clone(),
                &[
                    "Q, 2.0 millimetres",
                    "Several",
                    "W, 0.4 millimetres, changed",
                    "E, 2.0 millimetres",
                ],
                false,
            ),
        ] {
            let (mut rig, _) = open_in(&s, mode);
            for click in clicks {
                rig.click(click);
            }
            if moves {
                let last = rig.sliders().last().unwrap().0;
                rig.click_at(last.right_center() - egui::vec2(10.0, 0.0));
            }
            rig.snapshot(&format!("input_ends_{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
        let stuck = TrialStage::Stuck(StuckBy::Away);
        // Not while it asks: the seconds that are left are not the same in each run.
        for (name, stage) in [
            ("start", None),
            ("yes", Some(TrialStage::Kept)),
            ("stuck", Some(stuck)),
        ] {
            let (mut rig, _) = trying(stage, mode);
            rig.snapshot(&format!("input_let_go_{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }
}
