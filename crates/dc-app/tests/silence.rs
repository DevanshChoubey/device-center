//! The reconnect check as the app draws it, end to end: a recorded session in which the device
//! stops answering (one status request 60 s after its last frame, no reply), run through the real
//! manager and the real screens. The fixtures are `xm4_mock_silent_derived.txt` and
//! `xm4_mock_silent_heard_derived.txt` (made by `gen.py`; synthetic scaffolding, not observed: the
//! request is upstream's battery GET, the silence is the test's). The rig's clock is virtual, so
//! the times are exact: the device's last frame is at 14:28:00.36, the probe goes out 60 s later
//! and the device is judged not answering 5 s after that, at 14:29:05.
//!
//! Each test fails if the app draws the snapshot as the manager reports it (`AppCore::refresh`
//! reading `manager.devices()` without `drawn`): the device would read "Connected" with live
//! values while it says nothing.

mod rig;

use dc_api::Silence;
use dc_api::testing::ReplayOptions;
use dc_core::{Freshness, LinkState, Reading};
use rig::{Rig, Screen, ThemeMode};

const SILENT: &str = "xm4_mock_silent_derived.txt";
const HEARD: &str = "xm4_mock_silent_heard_derived.txt";

fn rig(fixture: &str) -> Rig {
    Rig::new(fixture, ReplayOptions::default(), ThemeMode::Dark)
}

// derived-doc: design/mock/index.html:612 (the `silent` capsule, this commit; "values from 14:28"
// is the last frame), :703 (its banner) and :854 (its sidebar line); owner approval 2026-12-01
// ("Yes, change it", design/mock/NOTES.md); and the mock's "Not responding" Home alert (NOTES.md,
// controller ruling 2026-12-01).
#[test]
fn a_device_that_stopped_answering_is_drawn_not_responding_with_stale_values() {
    let mut rig = rig(SILENT);
    rig.at("14:28:02");
    rig.show(Screen::Device);
    rig.at("14:28:30");
    assert!(rig.has("Connected"), "answering at 30 s");
    assert!(!rig.has("Reconnecting") && !rig.has("Not responding"));
    rig.at("14:29:30");
    let device = rig.device().clone();
    assert!(
        matches!(device.silence, Silence::Silent { .. }),
        "{device:?}"
    );
    assert!(
        matches!(device.link, LinkState::Reconnecting { .. }),
        "{:?}",
        device.link
    );
    assert!(device.battery.iter().all(|b| matches!(
        b.reading,
        Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        }
    )));
    assert!(
        rig.has("Not responding… · values from 14:28"),
        "the capsule says so"
    );
    assert!(!rig.has("Reconnecting"), "nothing is reconnecting");
    assert!(!rig.has("live, updated"));
    rig.show(Screen::Home);
    rig.open_notices();
    assert!(rig.has("Studio Cans stopped responding at 14:28"));
    assert_eq!(
        rig.description_of("Studio Cans stopped responding at 14:28"),
        Some("Not responding. Waiting for the device.".to_owned())
    );
}

#[test]
fn any_frame_clears_it() {
    let mut rig = rig(HEARD);
    rig.at("14:28:02");
    rig.show(Screen::Device);
    rig.at("14:29:20");
    assert!(rig.has("Not responding… · values from 14:28"));
    // The battery push at 14:29:30.36 is the first frame after the silence.
    rig.at("14:29:45");
    assert!(matches!(rig.device().silence, Silence::Answering));
    assert!(matches!(rig.device().link, LinkState::Connected { .. }));
    assert!(!rig.has("Reconnecting") && !rig.has("Not responding"));
}

// M4: a silent spell is not a new link. A device just forgotten (the OS answered Ok, the device
// is still listed) must not be offered Forget again when it goes silent and then answers.
#[test]
fn a_silent_spell_does_not_offer_forget_again_on_a_forgotten_device() {
    const ROW: &str = "Forget This Device\u{2026}";
    let mut rig = Rig::new_probed(
        SILENT_HEARD_FOR_FORGET,
        ReplayOptions::default(),
        None,
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig.show(Screen::Device);
    rig.keep_listed_after_forget();
    rig.open_forget();
    rig.click("Forget Device");
    rig.at("14:28:04");
    assert!(rig.disabled(ROW), "forgotten, still listed");
    rig.at("14:29:20");
    assert!(matches!(rig.device().silence, Silence::Silent { .. }));
    assert!(rig.disabled(ROW), "silent: still forgotten");
    rig.at("14:29:45");
    assert!(matches!(rig.device().silence, Silence::Answering));
    assert!(rig.disabled(ROW), "answering again is not a new link");
}

const SILENT_HEARD_FOR_FORGET: &str = HEARD;
