//! "Send" on a mouse that never says how it is set, and "Keep in the mouse".
//!
//! derived-doc: the texts are the mock's (design/mock/try-it.js, approved 2026-12-26 by the coordinator, under the owner's
//! delegation). The service is a fake one that keeps what it was asked. Not tested on hardware.

#![expect(
    clippy::unwrap_used,
    reason = "test support: a scene that cannot be built must stop the test"
)]

mod rig;

use dc_api::ApiError;
use dc_api::input_devices::{InputSnapshot, Sending, SentNote, Unread};
use dc_api::peripherals::Kind;
use rig::inputs::*;
use rig::{Rig, ThemeMode};

const NAME: &str = "Aerox 3 Wireless";
const RATE: Sending = Sending::Value(Unread::PollingRate, 500);

fn aerox() -> InputSnapshot {
    let mut s = charged(device(1, NAME, Kind::Mouse, false), 56);
    s.ids = (0x1038, 0x1838);
    s.settings = None;
    s
}

fn page(s: InputSnapshot) -> (Rig, Fake) {
    let fake = Fake::with(vec![s]);
    let mut rig = page_in(&fake, ThemeMode::Dark);
    rig.resize(1140.0, 1100.0, 1.0);
    rig.advance_ms(100);
    (rig, fake)
}

fn says(rig: &Rig, wanted: &str) -> bool {
    painted(rig).join("\n").contains(wanted)
}

fn sent(fake: &Fake) -> Vec<Sending> {
    fake.0.lock().unwrap().sent.clone()
}

#[test]
fn choosing_sends_nothing_and_sending_marks_nothing() {
    let (mut rig, fake) = page(aerox());
    assert!(says(&rig, "This mouse never says how it is set."));
    assert!(says(&rig, "There is no old value to put back"));
    assert!(!says(&rig, "can't be controlled yet"));
    rig.click("Polling rate: 500");
    rig.advance_ms(100);
    assert_eq!(sent(&fake), []);
    rig.click("Send Polling rate");
    assert_eq!(sent(&fake), [RATE]);
    rig.advance_ms(100);
    assert!(says(&rig, "Sending 500 a second"));
    let note = SentNote {
        what: RATE,
        at: at("14:32"),
    };
    {
        let mut state = fake.0.lock().unwrap();
        (state.last_sent, state.send_ends) = (Some(note), Some(Ok(note)));
    }
    rig.advance_ms(200);
    assert!(
        says(
            &rig,
            "500 a second. The mouse does not say whether it took it."
        ),
        "{:#?}",
        painted(&rig)
    );
    // Nothing is chosen any more, so another click on "Send" sends nothing.
    rig.click("Send Polling rate");
    assert_eq!(sent(&fake), [RATE]);
}

// A Rival 5 tells its report rate and not its DPI.
#[test]
fn a_mouse_that_says_only_some_has_the_rest_below() {
    let mut rival = mouse();
    rival.ids = (0x1038, 0x183C);
    let (mut rig, _) = page(rival);
    rig.resize(1140.0, 2400.0, 1.0);
    rig.advance_ms(100);
    assert!(says(
        &rig,
        "This mouse does not say everything it is set to."
    ));
    assert!(says(&rig, "Takes the place of all DPI steps"));
    assert!(!says(&rig, "never says how it is set"));
}

#[test]
fn what_could_not_be_sent_says_why() {
    let (mut rig, fake) = page(aerox());
    let why = "the device sleeps";
    fake.0.lock().unwrap().send_ends = Some(Err(ApiError::Refused { reason: why }));
    rig.click("Sleep when not used: 5");
    rig.advance_ms(100);
    // The button of a row without a chosen value does nothing.
    rig.click("Send DPI");
    rig.click("Send Sleep when not used");
    rig.advance_ms(200);
    assert_eq!(sent(&fake), [Sending::Value(Unread::SleepAfter, 5)]);
    assert!(says(&rig, "The device sleeps"), "{:#?}", painted(&rig));
}

#[test]
fn keeping_asks_first_and_is_there_only_after_a_change() {
    let (mut rig, fake) = page(mouse());
    // The whole page is in the window, so that its last row can be clicked.
    rig.resize(1140.0, 2400.0, 1.0);
    assert!(!says(&rig, "Keep in the mouse"));
    fake.0.lock().unwrap().can_keep = true;
    rig.advance_ms(1100);
    assert!(says(&rig, "Keep in the mouse"), "{:#?}", painted(&rig));
    rig.click("Keep\u{2026}");
    rig.advance_ms(300);
    assert!(says(&rig, "Keep what the mouse has now?"));
    assert!(says(&rig, "also what another program set"));
    assert_eq!(sent(&fake), []);
    rig.click("Cancel");
    rig.advance_ms(300);
    assert_eq!(sent(&fake), []);
    rig.click("Keep\u{2026}");
    rig.advance_ms(300);
    rig.click("Keep");
    assert_eq!(sent(&fake), [Sending::Keep]);
}

#[cfg(feature = "snapshots")]
#[test]
fn the_pages_of_send_and_keep_match_their_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    let (mut chosen, _) = page(aerox());
    chosen.click("Polling rate: 500");
    chosen.advance_ms(100);
    let (mut sent, fake) = page(aerox());
    fake.0.lock().unwrap().last_sent = Some(SentNote {
        what: RATE,
        at: at("14:32"),
    });
    sent.advance_ms(1100);
    let (mut ask, fake) = page(mouse());
    fake.0.lock().unwrap().can_keep = true;
    ask.resize(1140.0, 2400.0, 1.0);
    ask.advance_ms(1100);
    ask.click("Keep\u{2026}");
    ask.advance_ms(300);
    assert!(says(&ask, "Keep what the mouse has now?"));
    for (name, mut rig) in [("chosen", chosen), ("sent", sent), ("keep_ask", ask)] {
        rig.resize(1140.0, 1100.0, 1.0);
        rig.snapshot(&format!("input_send_{name}_dark"));
        results.extend(rig.take_snapshot_results());
    }
}

// The page of an Apex Pro TKL (2023): what its keys do is known and stays above, how they react can only be sent.
#[test]
fn a_keyboard_that_says_only_what_its_keys_do_keeps_that_page_above() {
    let mut s = apex_pro();
    s.peripheral.name = Some("SteelSeries Apex Pro TKL (2023)".to_owned());
    s.ids = (0x1038, 0x1628);
    s.keys.as_mut().unwrap().depths.clear();
    let fake = Fake::with(vec![s]);
    let no_settings = ApiError::NotSupported { reason: "none" };
    fake.0.lock().unwrap().read_ends = Some(Err(no_settings));
    let mut rig = page_in(&fake, ThemeMode::Dark);
    rig.resize(1140.0, 1500.0, 1.0);
    rig.advance_ms(100);
    for text in [
        "This keyboard does not say how its keys react.",
        "How deep all keys must go",
        "Rapid trigger for all keys",
        "it goes back to what it has stored",
        "nobody has yet with Device Center",
    ] {
        assert!(says(&rig, text), "{text}: {:#?}", painted(&rig));
    }
    assert!(!says(&rig, "never says how it is set"));
    assert!(!says(&rig, "knows no other settings"));
    let all = painted(&rig);
    let at = |text: &str| all.iter().position(|t| t.contains(text));
    let keys = at("What each key does").or_else(|| at("Keys"));
    assert!(keys.is_some(), "{all:#?}");
    assert!(keys.unwrap() < at("How deep all keys must go").unwrap());
    rig.click("How deep all keys must go: 1.0");
    rig.click("Send How deep all keys must go");
    assert_eq!(sent(&fake), [Sending::Value(Unread::PressDepth, 100)]);
}
