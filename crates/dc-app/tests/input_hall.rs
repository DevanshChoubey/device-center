//! The pages of the magnetic keys of a Keychron keyboard: the same as those of other makers (design/mock/magnetic.js), with its keys in the order
//! of a list, and with a job that stays on however long the key is held. What it says is made up. Not tested on hardware.

#![expect(
    clippy::unwrap_used,
    reason = "test support: a scene that cannot be built must stop the test"
)]

mod rig;

use dc_api::input_devices::{DepthChange, JobChange, KeyJob, KeyPosition, KeyRequest, KeySet};
use dc_app::route::{InputSub, Route};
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
    let s = q2he();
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

#[cfg(feature = "snapshots")]
#[test]
fn the_pages_match_their_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        for (name, sub, clicks) in [
            ("depth", InputSub::Depth, &["W A S D"][..]),
            ("stays", InputSub::Jobs, &["W", "Stays on"]),
        ] {
            let (mut rig, _) = open(sub, mode);
            for click in clicks {
                rig.click(click);
            }
            rig.resize(1140.0, 900.0, 1.0);
            rig.snapshot(&format!("input_hall_{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }
}
