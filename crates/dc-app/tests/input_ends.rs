//! What counts at the bottom of a magnetic key: its dead zone (design/mock/magnetic.js, `ends`). What the keyboard says is made up. Not tested
//! on hardware.

#![expect(
    clippy::unwrap_used,
    reason = "test support: a scene that cannot be built must stop the test"
)]

mod rig;

use dc_api::input_devices::{
    DepthChange, InputSnapshot, KeyPosition, KeyRequest, KeySet, KeyWrite, PressDepth, RapidMove,
};
use dc_app::route::{InputSub, Route};
use rig::inputs::*;
use rig::{Rig, ThemeMode};

const E: KeyPosition = KeyPosition(20);
const WHAT: &str = "The last bit of the way, in which small movements do not count";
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
    (ends.release.count, ends.bottom.count) = (release, bottom);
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
        &["At the bottom", TITLE, WHAT, "0.3 mm", "None", "0.5 mm"],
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
    let sub = format!("{WHAT}. The original is 0.3 mm.");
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
    let sub = format!("{WHAT}. The slider gives them all the same.");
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
    }
}
