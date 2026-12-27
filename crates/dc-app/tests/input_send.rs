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
use dc_api::input_devices::{
    Colour, InputField, InputSetting, InputSnapshot, InputState, Limits, LiveLights, LiveZone,
    Sending, SentNote, Unread,
};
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

// provenance: derived-doc: design/mock/inputs.js, in-rgb, in-rgb-chosen and in-rgb-sent.
// The Gen 2 reports its polling rate but can't report the colour sent to a zone.
fn gen2() -> InputSnapshot {
    let mut s = charged(device(1, "Aerox 3 Wireless Gen 2", Kind::Mouse, false), 56);
    s.ids = (0x1038, 0x1890);
    s.settings = Some(settings(&[(
        can(
            InputField::PollingRate,
            Limits::Choices(vec![125, 500, 1000]),
        ),
        InputSetting::PollingRate(1000),
    )]));
    s
}

fn wired_gen2() -> InputSnapshot {
    let mut s = gen2();
    s.by_cable = true;
    s.ids.1 = 0x1892;
    s
}

fn only_send(rig: &Rig) {
    assert_eq!(rig.count("Send lighting"), 1);
    for label in [
        "Check",
        "Check onboard lighting",
        "Save to mouse\u{2026}",
        "Save lighting",
        "Cancel",
    ] {
        assert_eq!(rig.count(label), 0, "{label}");
    }
}

#[test]
fn one_send_saves_the_edited_colour_on_either_connection() {
    for s in [gen2(), wired_gen2()] {
        let (mut rig, fake) = page(s);
        assert!(says(&rig, "Polling rate"));
        assert!(says(
            &rig,
            "Send applies the lighting and saves it to the mouse."
        ));
        only_send(&rig);
        assert!(rig.disabled("Send lighting"));
        rig.click("Zone: Top");
        rig.click("Colour: Blue");
        rig.click("Zone: Middle");
        rig.click("Colour: Green");
        rig.click("Other colour\u{2026}");
        assert_eq!(rig.count("Colour as a code"), 1);
        assert!(rig.disabled("Send lighting"));
        rig.click("Use it");
        only_send(&rig);
        assert_eq!(sent(&fake), []);
        rig.click("Send lighting");
        let what = Sending::Onboard(LiveLights::Colour {
            zone: LiveZone::Middle,
            colour: GREEN,
        });
        assert_eq!(sent(&fake), [what]);
        only_send(&rig);
        assert!(rig.disabled("Send lighting"));
        assert!(rig.disabled("Colour: Blue"));
        assert!(rig.disabled("Polling rate: 500"));
        assert!(!says(&rig, "acknowledged"));
        let note = SentNote {
            what,
            at: at("14:32"),
        };
        {
            let mut state = fake.0.lock().unwrap();
            (state.last_sent, state.send_ends) = (Some(note), Some(Ok(note)));
        }
        rig.advance_ms(200);
        assert!(says(&rig, "The mouse acknowledged the lighting save at"));
        assert!(says(&rig, "(#34D058 on the middle zone)."));
        assert!(rig.disabled("Send lighting"));
        assert!(!rig.disabled("Polling rate: 500"));
        assert!(!says(&rig, "Keep in the mouse"));
        assert_eq!(sent(&fake), [what]);
        assert_eq!(fake.sets(), []);
    }
}

#[test]
fn off_and_rainbow_are_only_saved_when_send_is_clicked() {
    let off = LiveLights::Colour {
        zone: LiveZone::All,
        colour: Colour { r: 0, g: 0, b: 0 },
    };
    for s in [gen2(), wired_gen2()] {
        for (pick, lights) in [("Off", off), ("Rainbow", LiveLights::Rainbow)] {
            let (mut rig, fake) = page(s.clone());
            rig.click(pick);
            only_send(&rig);
            assert_eq!(sent(&fake), []);
            rig.click("Send lighting");
            assert_eq!(sent(&fake), [Sending::Onboard(lights)]);
            assert!(rig.disabled("Send lighting"));
            assert_eq!(fake.sets(), []);
        }
    }
}

#[test]
fn a_failed_lighting_save_reports_the_error_without_a_second_write() {
    for s in [gen2(), wired_gen2()] {
        let (mut rig, fake) = page(s);
        fake.0.lock().unwrap().send_ends = Some(Err(ApiError::Refused {
            reason: "the device sleeps",
        }));
        rig.click("Zone: Top");
        rig.click("Colour: Green");
        rig.click("Rainbow");
        assert_eq!(sent(&fake), []);
        rig.click("Send lighting");
        rig.advance_ms(200);
        assert_eq!(sent(&fake), [Sending::Onboard(LiveLights::Rainbow)]);
        assert!(says(&rig, "The device sleeps"));
        assert!(!says(&rig, "acknowledged"));
        only_send(&rig);
        assert_eq!(fake.sets(), []);
    }
}

#[test]
fn rgb_is_for_this_model_only_and_an_awake_mouse() {
    assert_eq!(page(aerox()).0.count("Send lighting"), 0);
    assert!(
        page(away(gen2(), InputState::Off))
            .0
            .disabled("Send lighting")
    );
    assert_eq!(
        page(unread(gen2(), InputState::NoAccess))
            .0
            .count("Send lighting"),
        0
    );
    let (mut rig, fake) = page(gen2());
    rig.click("Colour: Pink");
    rig.click("Polling rate: 500");
    assert!(rig.disabled("Send lighting"));
    assert_eq!(sent(&fake), []);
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
