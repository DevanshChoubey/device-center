//! The pages of the magnetic keys of a Keychron keyboard: the same as those of other makers (design/mock/magnetic.js), with its keys in the order
//! of a list, and with a job that stays on however long the key is held. What it says is made up. Not tested on hardware.

#![expect(
    clippy::unwrap_used,
    reason = "test support: a scene that cannot be built must stop the test"
)]

mod rig;

use dc_api::input_devices::{
    DepthChange, InputSnapshot, JobChange, KeyJob, KeyPosition, KeyRequest, KeySet, KeyWrite,
    PressDepth,
};
use dc_app::route::{InputSub, Route};
use dc_core::{Freshness, Reading, Timestamp};
use rig::inputs::*;
use rig::{Rig, ThemeMode};

/// W, A, S and D.
const WASD: [KeyPosition; 4] = [
    KeyPosition(1),
    KeyPosition(10),
    KeyPosition(11),
    KeyPosition(12),
];

fn open(sub: InputSub, theme: ThemeMode) -> (Rig, Fake) {
    open_with(&q2he(), sub, theme)
}

fn open_with(s: &InputSnapshot, sub: InputSub, theme: ThemeMode) -> (Rig, Fake) {
    let fake = Fake::with(vec![s.clone()]);
    fake.0.lock().unwrap().key_read_ends = None;
    let mut rig = home(&fake, theme);
    rig.resize(1140.0, 1300.0, 1.0);
    rig.go(Route::Input(s.peripheral.id, sub));
    rig.advance_ms(100);
    (rig, fake)
}

fn says(rig: &Rig, what: &str) -> bool {
    painted(rig).iter().any(|t| t.contains(what))
}

#[test]
fn the_page_of_depths_has_every_key_once_and_knows_wasd() {
    let (mut rig, fake) = open(InputSub::Depth, ThemeMode::Dark);
    let texts = painted(&rig);
    assert_eq!(texts.iter().filter(|t| *t == "W").count(), 1);
    assert!(says(&rig, "The keys are in the order of a list"));
    assert!(says(&rig, "nobody has tried"));
    rig.click("All keys");
    shows("all", &rig, &["All 26 keys"]);
    rig.click("W A S D");
    shows("four", &rig, &["W, A, S and D"]);
    assert!(says(&rig, "3.8 mm"));
    rig.click("Rapid trigger");
    let keys = KeySet::of(WASD).unwrap();
    let asked = KeyRequest::Depths(keys, DepthChange::Rapid(true));
    assert_eq!(fake.key_sets(), [asked]);
}

#[test]
fn a_key_that_stays_does_so_however_long_it_is_held() {
    let (mut rig, fake) = open(InputSub::Jobs, ThemeMode::Dark);
    rig.click("W");
    shows(
        "kinds",
        &rig,
        &["Nothing more", "Last key wins", "Stays on"],
    );
    hides("kinds", &rig, &["Tap and hold"]);
    rig.click("Stays on");
    assert!(says(&rig, "However long you hold it"));
    assert!(!says(&rig, "Held a little longer"));
    // Its depth can still be changed.
    assert!(!says(&rig, "until you take the job off"));
    rig.click("Use it");
    let change = JobChange::Use(KeyJob::Stays { repeats: false });
    assert_eq!(fake.key_sets(), [KeyRequest::Job(WASD[0], change)]);
}

#[test]
fn a_keyboard_that_forgets_says_so_and_does_not_offer_what_it_cannot_confirm() {
    let s = huntsman();
    let (mut rig, fake) = open_with(&s, InputSub::Depth, ThemeMode::Dark);
    assert!(says(&rig, "until it is unplugged"));
    assert!(!says(&rig, "also on another computer"));
    // No key has rapid trigger, and whether it can work then is not known.
    assert!(says(&rig, "which the maker's app can do"));
    rig.click("Rapid trigger");
    assert_eq!(fake.key_sets(), []);
    // What the keys do is only shown.
    rig.go(Route::Input(s.peripheral.id, InputSub::Keys));
    rig.advance_ms(100);
    assert!(says(&rig, "only how the keys react is changed from here"));
    hides("keys", &rig, &["Put every original back\u{2026}"]);

    // With one that has it the others can get it, and the last one keeps it.
    let mut s = huntsman();
    s.keys.as_mut().unwrap().depths[0].rapid = true;
    let (mut rig, fake) = open_with(&s, InputSub::Depth, ThemeMode::Dark);
    assert!(says(&rig, "One key must keep rapid trigger"));
    rig.click("Rapid trigger");
    assert_eq!(fake.key_sets(), []);
    rig.click("W A S D");
    rig.click("Rapid trigger");
    let asked = KeyRequest::Depths(KeySet::of(WASD).unwrap(), DepthChange::Rapid(true));
    assert_eq!(fake.key_sets(), [asked]);
}

/// The one whose live depths another program reads: a change of A was sent, and not read back.
fn read_by_another() -> InputSnapshot {
    let mut s = wooting();
    let keys = s.keys.as_mut().unwrap();
    keys.read_by_another = Some(
        "another program, such as Wootility, is reading this keyboard now. Close it, then try again",
    );
    keys.change = Some(KeyWrite::NotConfirmed {
        requested: KeyRequest::Depth(WASD[1], DepthChange::To(PressDepth(100))),
        differing: Vec::new(),
    });
    if let Reading::Value { freshness, .. } = &mut keys.map {
        *freshness = Freshness::Stale {
            since: Timestamp::from_millis(0),
        };
    }
    s
}

const ANOTHER: &str =
    "Another program, such as Wootility, is reading this keyboard now. Close it, then try again.";

#[test]
fn while_another_program_reads_the_keyboard_the_page_says_so() {
    let (rig, _) = open_with(&read_by_another(), InputSub::Depth, ThemeMode::Dark);
    assert!(says(&rig, ANOTHER));
    assert!(says(&rig, "did not confirm"));
    // Also when nothing was changed.
    let mut s = read_by_another();
    s.keys.as_mut().unwrap().change = None;
    let (rig, _) = open_with(&s, InputSub::Depth, ThemeMode::Dark);
    assert!(says(&rig, ANOTHER) && !says(&rig, "did not confirm"));
    let (rig, _) = open_with(&wooting(), InputSub::Depth, ThemeMode::Dark);
    assert!(!says(&rig, "Another program"));
    assert!(says(&rig, "also on another computer"));
}

#[cfg(feature = "snapshots")]
#[test]
fn the_pages_match_their_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        for (name, s, sub, clicks) in [
            ("depth", q2he(), InputSub::Depth, &["W A S D"][..]),
            ("stays", q2he(), InputSub::Jobs, &["W", "Stays on"]),
            ("forgets", huntsman(), InputSub::Depth, &["W A S D"]),
            ("stored", wooting(), InputSub::Depth, &["W A S D"]),
            ("another", read_by_another(), InputSub::Depth, &[]),
        ] {
            let (mut rig, _) = open_with(&s, sub, mode);
            for click in clicks {
                rig.click(click);
            }
            rig.resize(1140.0, 900.0, 1.0);
            rig.snapshot(&format!("input_hall_{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }
}
