//! Temporary PNG previews on wired Apex Pro keyboards.
//!
//! derived-doc: design/mock/inputs.js, approved 2026-12-29 by the coordinator.
//! The fake keyboard and test pictures are fixtures. Untested on hardware.

#![expect(
    clippy::unwrap_used,
    reason = "test support: a failed fixture must stop the test"
)]

mod rig;

use dc_api::ApiError;
use dc_api::input_devices::picture::Picture;
use rig::inputs::*;
use rig::{Rig, ThemeMode};

fn says(rig: &Rig, wanted: &str) -> bool {
    painted(rig).join("\n").contains(wanted)
}

const SEND: &str = "Send for 30 seconds";
const CLEAR: &str = "Clear screen";
const LOCAL: &str = "/pictures/range.png";

fn open(device: dc_api::input_devices::InputSnapshot, theme: ThemeMode) -> (Rig, Fake) {
    let fake = Fake::with(vec![device]);
    let reason = "no other settings";
    fake.0.lock().unwrap().read_ends = Some(Err(ApiError::NotSupported { reason }));
    let mut rig = page_in(&fake, theme);
    rig.resize(1140.0, 1000.0, 1.0);
    rig.advance_ms(100);
    (rig, fake)
}

fn wired() -> dc_api::input_devices::InputSnapshot {
    let mut keyboard = apex_pro();
    keyboard.by_cable = true;
    keyboard
}

fn tkl() -> dc_api::input_devices::InputSnapshot {
    let mut keyboard = wired();
    keyboard.ids.1 = 0x1628;
    keyboard.peripheral.name = Some("SteelSeries Apex Pro TKL (2023)".to_owned());
    let keys = keyboard.keys.as_mut().unwrap();
    keys.depths.clear();
    keys.limits = None;
    keyboard
}

// The mountains and sun from the screen mock, in monochrome.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "fixture coordinates are in 0..128 and 0..40"
)]
fn mountains() -> Picture {
    let mut bytes = [0_u8; 640];
    for (y, line) in (0_i32..).zip(bytes.as_chunks_mut::<16>().0) {
        for (x, byte) in (0_i32..).zip(line) {
            for i in 0..8 {
                let px = x * 8 + i;
                let mountain = y < 33
                    && (((px - 28).abs() * 23 <= (y - 10) * 20)
                        || ((px - 56).abs() * 18 <= (y - 15) * 22)
                        || ((105 - px) * 26 <= (y - 7) * 27 && (px - 105) * 26 <= (y - 7) * 16));
                let sun = (px - 80).pow(2) + (y - 10).pow(2) <= 36;
                if mountain || sun {
                    *byte |= 128_u8 >> i;
                }
            }
        }
    }
    Picture::from_bytes(bytes)
}

fn prepare(rig: &mut Rig, fake: &Fake) {
    fake.0.lock().unwrap().picture = Some(Ok(mountains()));
    rig.drop_file(LOCAL);
    rig.advance_ms(100);
    assert!(says(rig, SEND), "{:#?}", painted(rig));
    let state = fake.0.lock().unwrap();
    assert_eq!(state.picture_paths, [std::path::PathBuf::from(LOCAL)]);
    assert_eq!(state.pictures, []);
    assert_eq!(state.releases, []);
}

#[test]
fn only_send_writes_and_it_uses_the_preview_even_if_the_file_changes() {
    let (mut rig, fake) = open(wired(), ThemeMode::Dark);
    assert!(says(&rig, "Keyboard screen"));
    assert!(says(&rig, "can cause burn-in"));
    assert!(!says(&rig, "no other settings"));
    prepare(&mut rig, &fake);
    fake.0.lock().unwrap().picture = Some(Ok(Picture::from_bytes([0; 640])));
    rig.click(SEND);
    rig.advance_ms(100);
    assert!(says(&rig, "Sending picture…"));
    assert!(!says(&rig, SEND));
    {
        let mut state = fake.0.lock().unwrap();
        let id = state.list.first().unwrap().peripheral.id;
        assert_eq!(state.pictures, [(id, mountains())]);
        assert_eq!(state.picture_paths.len(), 1);
        assert!(state.sets.is_empty() && state.key_sets.is_empty() && state.sent.is_empty());
        state.picture_sent = Some(Ok(at("14:32")));
    }
    rig.advance_ms(100);
    assert!(says(&rig, "Picture sent"));
    assert!(says(&rig, "The keyboard can’t confirm what it shows."));
    rig.click(CLEAR);
    rig.advance_ms(100);
    assert!(says(&rig, "Returning control to the keyboard…"));
    {
        let mut state = fake.0.lock().unwrap();
        assert_eq!(state.picture_stop, 1);
        assert_eq!(state.releases, []);
        state.picture_released = Some(Ok(()));
    }
    rig.advance_ms(100);
    assert!(says(&rig, "Clear request sent"));
    assert!(!says(&rig, "Picture sent"));
}

// The service reserves the keyboard until its release attempt ends (tests_screen.rs).
// Avoid repeatedly requesting keys or offering changes that would return WritePending.
#[test]
fn key_pages_wait_for_the_screen_release() {
    use dc_app::route::{InputSub, Route};

    let mut keyboard = wired();
    // The actual Apex fixture has no Jobs page. Give this test double a job
    // so the router exercises all three editors instead of leaving that page.
    keyboard.keys.as_mut().unwrap().jobs.last_wins = true;
    let id = keyboard.peripheral.id;
    let (mut rig, fake) = open(keyboard, ThemeMode::Light);
    prepare(&mut rig, &fake);
    rig.click(SEND);
    rig.advance_ms(100);
    assert!(rig.core_mut().input_devices.busy(id));
    fake.0.lock().unwrap().picture_sent = Some(Ok(at("14:32")));
    rig.advance_ms(100);
    for page in [InputSub::Keys, InputSub::Depth, InputSub::Jobs] {
        rig.go(Route::Input(id, page));
        assert_eq!(*rig.core_mut().route(), Route::Input(id, page));
        assert!(says(&rig, "Key editing paused"), "{:#?}", painted(&rig));
    }
    fake.0.lock().unwrap().picture_released = Some(Ok(()));
    rig.advance_ms(100);
    assert!(!rig.core_mut().input_devices.busy(id));
    assert!(!says(&rig, "Key editing paused"));
}

#[test]
fn timer_release_without_a_click_and_recovery_on_a_fresh_page() {
    let keyboard = tkl();
    let id = keyboard.peripheral.id;
    let (mut rig, fake) = open(keyboard.clone(), ThemeMode::Light);
    prepare(&mut rig, &fake);
    fake.0.lock().unwrap().picture_sent = Some(Ok(at("14:32")));
    rig.click(SEND);
    rig.advance_ms(100);
    assert!(says(&rig, "Picture sent"));
    fake.0.lock().unwrap().picture_released = Some(Ok(()));
    rig.advance_ms(100);
    assert!(says(&rig, "Clear request sent"));
    assert_eq!(fake.0.lock().unwrap().picture_stop, 0);
    drop(rig);

    let (mut rig, fake) = open(keyboard, ThemeMode::Light);
    fake.0.lock().unwrap().picture_released = Some(Err(ApiError::NotConnected));
    rig.click(CLEAR);
    rig.advance_ms(100);
    assert!(says(&rig, "Couldn’t return control to the keyboard"));
    fake.0.lock().unwrap().picture_released = Some(Ok(()));
    rig.click(CLEAR);
    rig.advance_ms(100);
    assert!(says(&rig, "Clear request sent"));
    let state = fake.0.lock().unwrap();
    assert_eq!(state.pictures, []);
    assert_eq!(state.releases, [id, id]);
}

#[test]
fn pasted_paths_and_cancel_never_send_a_picture() {
    let (mut rig, fake) = open(wired(), ThemeMode::Dark);
    rig.click("PNG file path");
    rig.paste_path(LOCAL);
    rig.advance_ms(100);
    assert_eq!(
        fake.0.lock().unwrap().picture_paths,
        Vec::<std::path::PathBuf>::new()
    );
    rig.click("Preview");
    rig.advance_ms(100);
    assert!(says(&rig, "Reading PNG…"), "{:#?}", painted(&rig));
    rig.click("Cancel");
    fake.0.lock().unwrap().picture = Some(Ok(mountains()));
    rig.advance_ms(100);
    assert!(!says(&rig, SEND));
    rig.drop_file(LOCAL);
    rig.advance_ms(100);
    rig.click("Cancel");
    fake.0.lock().unwrap().picture =
        Some(Err(dc_api::input_devices::picture::PictureError::Format));
    rig.drop_file("/pictures/range.gif");
    rig.advance_ms(100);
    assert!(says(&rig, "Save it as a PNG first."));
    assert!(!says(&rig, SEND));
    let state = fake.0.lock().unwrap();
    assert_eq!(state.picture_paths.len(), 3);
    assert!(state.pictures.is_empty() && state.releases.is_empty());
}

#[test]
fn unavailable_or_unrelated_devices_never_preview_and_reconnecting_forgets_the_file() {
    let mut wireless = wired();
    wireless.by_cable = false;
    for other in [wireless, huntsman(), mouse()] {
        let (mut rig, fake) = open(other, ThemeMode::Light);
        assert!(!says(&rig, "Keyboard screen"));
        rig.drop_file(LOCAL);
        assert_eq!(
            fake.0.lock().unwrap().picture_paths,
            Vec::<std::path::PathBuf>::new()
        );
    }
    let (mut rig, fake) = open(wired(), ThemeMode::Light);
    prepare(&mut rig, &fake);
    fake.0.lock().unwrap().list.first_mut().unwrap().state =
        dc_api::input_devices::InputState::Unplugged;
    rig.advance_ms(100);
    assert!(!says(&rig, SEND));
    fake.0.lock().unwrap().list = vec![wired()];
    rig.advance_ms(100);
    assert!(!says(&rig, SEND));
    assert_eq!(fake.0.lock().unwrap().pictures, []);
}

#[test]
fn cancelling_a_queued_send_and_a_failed_send_never_claim_success() {
    let (mut rig, fake) = open(wired(), ThemeMode::Dark);
    prepare(&mut rig, &fake);
    rig.click(SEND);
    rig.advance_ms(100);
    rig.click("Cancel");
    {
        let mut state = fake.0.lock().unwrap();
        assert_eq!(state.picture_stop, 1);
        state.picture_sent = Some(Err(ApiError::Refused {
            reason: "the preview was cancelled",
        }));
        state.picture_released = Some(Ok(()));
    }
    rig.advance_ms(100);
    assert!(says(&rig, "The preview was cancelled."));
    assert!(!says(&rig, "Clear request sent"));
    assert!(!says(&rig, "Picture sent"));
}

#[test]
fn disconnect_stops_the_send_but_preserves_a_late_failure_until_manual_recovery() {
    let (mut rig, fake) = open(wired(), ThemeMode::Dark);
    prepare(&mut rig, &fake);
    fake.0.lock().unwrap().picture_sent = Some(Ok(at("14:32")));
    rig.click(SEND);
    rig.advance_ms(100);
    assert!(says(&rig, "Picture sent"));
    fake.0.lock().unwrap().list.first_mut().unwrap().state =
        dc_api::input_devices::InputState::Unplugged;
    rig.advance_ms(100);
    assert_eq!(fake.0.lock().unwrap().picture_stop, 1);
    fake.0.lock().unwrap().picture_released = Some(Err(ApiError::NotConnected));
    rig.advance_ms(100);
    fake.0.lock().unwrap().list = vec![wired()];
    rig.advance_ms(100);
    assert!(says(&rig, "Couldn’t return control to the keyboard"));
    assert!(!says(&rig, "Picture sent"));
    assert!(!says(&rig, SEND));
    fake.0.lock().unwrap().picture_released = Some(Ok(()));
    rig.click(CLEAR);
    rig.advance_ms(100);
    assert!(says(&rig, "Clear request sent"));
    let state = fake.0.lock().unwrap();
    assert_eq!(state.picture_stop, 1);
    assert_eq!(state.pictures.len(), 1);
    assert_eq!(state.releases.len(), 1);
}

#[test]
fn when_neither_request_went_out_the_page_offers_recovery() {
    let (mut rig, fake) = open(wired(), ThemeMode::Dark);
    prepare(&mut rig, &fake);
    fake.0.lock().unwrap().picture_sent = Some(Err(ApiError::Refused {
        reason: dc_api::input_devices::SCREEN_TRANSFER_FAILED,
    }));
    rig.click(SEND);
    rig.advance_ms(100);
    assert!(says(&rig, "Couldn’t return control to the keyboard"));
    assert!(says(&rig, "Reconnect the USB cable"));
    assert!(!says(&rig, "Picture sent"));
    rig.click(CLEAR);
    assert_eq!(fake.0.lock().unwrap().releases.len(), 1);
}

#[test]
fn a_trial_on_that_keyboard_blocks_new_requests_but_not_a_local_preview() {
    use dc_api::input_devices::{Trial, TrialStage, TrialView};
    let keyboard = wired();
    let device = keyboard.peripheral.id;
    let (mut rig, fake) = open(keyboard, ThemeMode::Light);
    fake.0.lock().unwrap().trial = Some(TrialView {
        device,
        name: "Apex Pro Gen 3".to_owned(),
        trial: Trial::LightColour,
        way: 1,
        old: "breathing".to_owned(),
        stage: TrialStage::Sending,
        report: None,
    });
    rig.advance_ms(100);
    prepare(&mut rig, &fake);
    rig.click(SEND);
    rig.click(CLEAR);
    let state = fake.0.lock().unwrap();
    assert!(state.pictures.is_empty() && state.releases.is_empty());
}

#[cfg(feature = "snapshots")]
#[test]
fn keyboard_screen_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, name) in [(ThemeMode::Dark, "dark"), (ThemeMode::Light, "light")] {
        let (mut rig, fake) = open(wired(), theme);
        prepare(&mut rig, &fake);
        rig.snapshot(&format!("input_picture_ready_{name}"));
        results.extend(rig.take_snapshot_results());
        drop(rig);

        let (mut rig, fake) = open(tkl(), theme);
        rig.snapshot(&format!("input_picture_empty_{name}"));
        prepare(&mut rig, &fake);
        fake.0.lock().unwrap().picture_sent = Some(Ok(at("14:32")));
        rig.click(SEND);
        rig.advance_ms(100);
        rig.snapshot(&format!("input_picture_sent_{name}"));
        fake.0.lock().unwrap().picture_released = Some(Err(ApiError::Refused {
            reason: "Keep it plugged in and try again.",
        }));
        rig.advance_ms(100);
        rig.snapshot(&format!("input_picture_error_{name}"));
        results.extend(rig.take_snapshot_results());
    }
}
