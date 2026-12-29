//! The pages "Ready sets for games" (design/mock/ready.js, scenes `rdy-*`). What the keyboard has is made up.

#![expect(
    clippy::unwrap_used,
    reason = "test support: a scene that cannot be built must stop the test"
)]

mod rig;

use dc_api::ApiError;
use dc_api::input_devices::{
    InputSnapshot, KeyPosition, KeyRequest, KeySet, KeyWrite, PressDepth, ReadySet, ReadyState,
};
use dc_app::route::{InputSub, Route};
use rig::inputs::*;
use rig::{Rig, ThemeMode};

/// W, A, S and D.
const WASD: [KeyPosition; 4] = [
    KeyPosition(14),
    KeyPosition(9),
    KeyPosition(15),
    KeyPosition(21),
];
const QUICK: KeyRequest = KeyRequest::Ready(ReadySet::QuickSteps);

/// The keyboard as it was before: every key at 2.0 mm, without rapid trigger.
fn plain() -> InputSnapshot {
    let mut s = fun60();
    let keys = s.keys.as_mut().unwrap();
    for depth in &mut keys.depths {
        (depth.press, depth.rapid) = (PressDepth(200), false);
    }
    keys.changed_depths.clear();
    s
}

/// With "Quick steps", which the keys in `missing` do not have.
fn quick(missing: &[KeyPosition], whole: bool) -> InputSnapshot {
    let mut s = plain();
    let keys = s.keys.as_mut().unwrap();
    let mut before = keys.depths.clone();
    before.retain(|d| WASD.contains(&d.position));
    for depth in &mut keys.depths {
        if WASD.contains(&depth.position) && !missing.contains(&depth.position) {
            (depth.press, depth.rapid) = (PressDepth(80), true);
            depth.moves = Some(moves(30));
        }
    }
    keys.has_backup = true;
    keys.ready = Some(ReadyState {
        set: ReadySet::QuickSteps,
        at: at("14:32"),
        keys: KeySet::of(WASD).unwrap(),
        missing: KeySet::of(missing.iter().copied()).unwrap(),
        whole,
        before,
    });
    s
}

fn failed_with(mut s: InputSnapshot, requested: KeyRequest) -> InputSnapshot {
    s.keys.as_mut().unwrap().change = Some(KeyWrite::NotConfirmed {
        requested,
        differing: Vec::new(),
    });
    s
}

fn open_in(s: InputSnapshot, set: Option<ReadySet>, theme: ThemeMode) -> (Rig, Fake) {
    let id = s.peripheral.id;
    let fake = Fake::with(vec![s]);
    fake.0.lock().unwrap().key_read_ends = None;
    let mut rig = home(&fake, theme);
    rig.resize(1140.0, 1000.0, 1.0);
    rig.go(Route::Input(id, InputSub::Ready(set)));
    rig.advance_ms(100);
    (rig, fake)
}

fn open(s: InputSnapshot, set: Option<ReadySet>) -> (Rig, Fake) {
    open_in(s, set, ThemeMode::Dark)
}

fn says(rig: &Rig, part: &str) -> bool {
    painted(rig).iter().any(|t| t.contains(part))
}

#[test]
fn a_row_on_the_page_of_the_depths_leads_to_them_and_back() {
    let (mut rig, fake) = open(plain(), None);
    let id = plain().peripheral.id;
    rig.go(Route::Input(id, InputSub::Depth));
    rig.advance_ms(100);
    shows(
        "rdy-row",
        &rig,
        &["Three starting points for depth and rapid trigger"],
    );
    rig.click("Ready sets for games");
    shows(
        "rdy-list",
        &rig,
        &["Quick steps", "On the beat", "No slips", "Key depth"],
    );
    hides("rdy-list", &rig, &["Put back what was there before"]);
    rig.click("Quick steps");
    shows("rdy-move", &rig, &["Ready sets", "What the keys will have"]);
    rig.click("Not now");
    shows("rdy-list", &rig, &["On the beat"]);
    assert_eq!(fake.key_sets(), [], "nothing is sent before \"Use it\"");
}

#[test]
fn a_keyboard_whose_depths_are_only_read_has_none() {
    let s = depths_only_read();
    let id = s.peripheral.id;
    let (mut rig, _) = open(s, None);
    rig.go(Route::Input(id, InputSub::Depth));
    rig.advance_ms(100);
    hides("no row", &rig, &["Ready sets for games"]);
}

#[test]
fn it_shows_what_each_key_will_have_and_has_now() {
    let (mut rig, fake) = open(plain(), Some(ReadySet::QuickSteps));
    shows(
        "rdy-move",
        &rig,
        &[
            "Shooters: W A S D react early and let go at once.",
            "4 keys, the others stay as they are",
            "W A S D count as pressed after 0.8 mm",
            "2.0 mm now",
            "Rapid trigger for these keys, 0.3 mm down and up",
            "Off now",
        ],
    );
    assert_eq!(painted(&rig).iter().filter(|t| *t == "0.8").count(), 4);
    assert!(says(&rig, "gives each key its own old value back"));
    rig.click("Use it");
    assert_eq!(fake.key_sets(), [QUICK]);
}

#[test]
fn the_number_of_keys_stands_on_the_button_for_all() {
    let (mut rig, fake) = open(plain(), Some(ReadySet::NoSlips));
    let n = plain().keys.unwrap().depths.len() - 1;
    let button = format!("Use it for {n} keys");
    shows(
        "rdy-calm",
        &rig,
        &[&button, "Every key but Fn, which stays as it is"],
    );
    rig.click(&button);
    assert_eq!(fake.key_sets(), [KeyRequest::Ready(ReadySet::NoSlips)]);
}

#[test]
fn rapid_trigger_is_left_out_by_name_and_a_depth_it_lacks_is_said() {
    let mut s = plain();
    let keys = s.keys.as_mut().unwrap();
    keys.farthest_move = Some(PressDepth(0));
    keys.limits.as_mut().unwrap().min = PressDepth(150);
    let (rig, _) = open(s, Some(ReadySet::QuickSteps));
    shows(
        "rdy-norapid",
        &rig,
        &[
            "Rapid trigger is left out",
            "This keyboard has none that Device Center can change.",
            "W A S D count as pressed after 1.5 mm",
        ],
    );
    assert!(says(&rig, "The set has 0.8 mm"));
}

#[test]
fn in_use_it_offers_the_way_back() {
    let (mut rig, fake) = open(quick(&[], true), Some(ReadySet::QuickSteps));
    shows(
        "rdy-done",
        &rig,
        &[
            "Quick steps is in use. 4 of 4 keys confirmed it.",
            "What the keys have",
            "2.0 mm before",
            "Off before",
        ],
    );
    hides("rdy-done", &rig, &["Use it", "Not now"]);
    rig.click("Put back what was there before");
    assert_eq!(fake.key_sets(), [KeyRequest::Unready]);

    let (mut rig, fake) = open(quick(&[], true), None);
    shows(
        "rdy-list-on",
        &rig,
        &["Quick steps is in use. Set today at 14:32.", "In use"],
    );
    rig.click("Put back what was there before");
    assert_eq!(fake.key_sets(), [KeyRequest::Unready]);

    let (rig, _) = open(quick(&[], true), Some(ReadySet::OnTheBeat));
    assert!(says(&rig, "This set goes on top of it."));
    shows("rdy-beat", &rig, &["Use it"]);
}

#[test]
fn a_key_that_was_changed_after_it_is_named() {
    let (rig, _) = open(quick(&WASD[..1], true), Some(ReadySet::QuickSteps));
    assert!(says(
        &rig,
        "Quick steps is in use, and W was changed after it."
    ));
}

#[test]
fn what_did_not_take_it_is_counted_and_named() {
    let one = failed_with(quick(&WASD[3..], false), QUICK);
    let (mut rig, fake) = open(one, Some(ReadySet::QuickSteps));
    let text =
        "MonsGeek FUN60 Ultra did not take all of it for D. 3 of 4 keys have the set.".to_owned();
    shows("rdy-some", &rig, &[&text]);
    rig.click("Try again");
    assert_eq!(fake.key_sets(), [QUICK]);

    let back = failed_with(quick(&WASD[..3], false), KeyRequest::Unready);
    let (rig, _) = open(back, Some(ReadySet::QuickSteps));
    shows(
        "rdy-undo-failed",
        &rig,
        &["MonsGeek FUN60 Ultra did not confirm it for D. The others have back what they had."],
    );
}

#[test]
fn after_a_cut_the_number_is_not_guessed() {
    let s = failed_with(quick(&WASD[1..], false), QUICK);
    let s = away(s, dc_api::input_devices::InputState::Unplugged);
    let (rig, fake) = open(s, Some(ReadySet::QuickSteps));
    assert!(says(
        &rig,
        "How many keys have the set is known once it answers again."
    ));
    assert_eq!(fake.key_sets(), []);
    // Begun, and the app was started again since: the page still offers to go on or back.
    let (rig, _) = open(quick(&WASD[1..], false), None);
    assert!(says(
        &rig,
        "Quick steps was begun, and not every key has it."
    ));
    shows(
        "rdy-cut",
        &rig,
        &["Begun", "Put back what was there before"],
    );
}

#[test]
fn a_refusal_is_told_where_it_was_asked_for() {
    let (mut rig, fake) = open(plain(), Some(ReadySet::QuickSteps));
    let why = ApiError::Refused {
        reason: "what the keys have now could not be saved on this computer, so nothing was changed",
    };
    fake.0.lock().unwrap().set_ends = Some(Err(why));
    rig.click("Use it");
    rig.advance_ms(100);
    assert!(says(&rig, "could not be saved on this computer"));
}

#[cfg(feature = "snapshots")]
#[test]
fn it_matches_its_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        for (name, s, set) in [
            ("list", plain(), None),
            ("move", plain(), Some(ReadySet::QuickSteps)),
            ("done", quick(&[], true), Some(ReadySet::QuickSteps)),
        ] {
            let (mut rig, _) = open_in(s, set, mode);
            rig.snapshot(&format!("input_ready_{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }
}
