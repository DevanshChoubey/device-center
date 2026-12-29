//! The page of the one mouse that takes a change only in Corsair's special mode (design/mock/visit.js, scenes `vis-mouse-*`).
//!
//! derived-doc: every expected text is the mock's. The values are made up. The service is a fake one that keeps what it was asked. Not tested on
//! hardware.

#![expect(
    clippy::indexing_slicing,
    reason = "test support: a scene that cannot be built must stop the test"
)]

mod rig;

use dc_api::ApiError;
use dc_api::headsets::SpecialMode;
use dc_api::input_devices::{
    Dpi, InputField, InputSetting, InputSnapshot, LightZone, Limits, More, Offer,
};
use dc_api::peripherals::Kind;
use dc_core::{Reading, WriteState};
use rig::inputs::*;
use rig::{Rig, ThemeMode};

const NAME: &str = "Corsair Ironclaw RGB Wireless";
const FOOT: &str = "Every setting shows what the mouse last confirmed, in its own mode. Others have changed these settings on this model, but \
                    nobody has yet with Device Center. A change counts only when the mouse confirms it after the special mode is off.";
const RATE: &str =
    "Only shown: a change makes this mouse leave the computer in the middle of the special mode.";
const BRIGHTNESS: InputField = InputField::Brightness(LightZone::Whole);

fn percent(of: u8) -> InputSetting {
    InputSetting::Brightness(LightZone::Whole, of)
}

fn only_shown(field: InputField, why: &str) -> Offer {
    Offer {
        read_only: Some(why.to_owned()),
        ..can(field, Limits::Fixed)
    }
}

fn ironclaw(special: SpecialMode) -> InputSnapshot {
    let mut s = device(1, NAME, Kind::Mouse, true);
    s.peripheral.batteries[0].reading = Reading::Unsupported {
        reason: "The battery can't be read by cable".to_owned(),
    };
    let stage = InputField::More(More::StageInUse);
    s.settings = Some(settings(&[
        (
            only_shown(InputField::PollingRate, RATE),
            InputSetting::PollingRate(1000),
        ),
        (
            can(
                BRIGHTNESS,
                Limits::Range {
                    min: 0,
                    max: 100,
                    step: 1,
                },
            ),
            percent(100),
        ),
        (
            only_shown(
                InputField::Dpi,
                "Only shown: a reason that the page leaves out",
            ),
            InputSetting::Dpi(Dpi { x: 1600, y: 1600 }),
        ),
        (
            can(stage, Limits::Choices(vec![0, 1, 2])),
            InputSetting::More(More::StageInUse, 1),
        ),
    ]));
    s.special = special;
    s
}

#[test]
fn it_says_what_a_change_does_and_locks_what_cannot_be_changed_now() {
    for (scene, special, title, can) in [
        (
            "vis-mouse-before",
            SpecialMode::Before,
            "A change takes a moment here.",
            true,
        ),
        (
            "vis-mouse-stuck",
            SpecialMode::Owed,
            "Corsair Ironclaw RGB Wireless may still be in Corsair's special mode.",
            false,
        ),
        (
            "vis-mouse-replugged",
            SpecialMode::StillOwed,
            "Corsair Ironclaw RGB Wireless is plugged in again and still in Corsair's special mode.",
            false,
        ),
        (
            "vis-mouse-back",
            SpecialMode::Back,
            "Corsair Ironclaw RGB Wireless is back in its own mode.",
            true,
        ),
        (
            "vis-mouse-other",
            SpecialMode::AnotherProgram,
            "Another program has this mouse.",
            false,
        ),
        (
            "vis-mouse-wake",
            SpecialMode::JustWoke,
            "This computer may have just woken up.",
            false,
        ),
    ] {
        let (mut rig, fake) = page(ironclaw(special));
        let all = painted(&rig);
        assert!(all.iter().any(|t| t.contains(title)), "{scene}: {all:?}");
        shows(
            scene,
            &rig,
            &[
                "The battery can't be read by cable.",
                "DPI now",
                "1600 DPI",
                "Stage in use",
                "The stages themselves are set in Corsair's app",
                "Polling rate",
                RATE,
                "1000 a second",
                "Brightness",
                "100%",
                FOOT,
            ],
        );
        assert!(
            !all.iter()
                .any(|t| t.contains("a reason that the page leaves out"))
        );
        assert_eq!(!rig.disabled("Stage in use: 3"), can, "{scene}");
        let owed = matches!(special, SpecialMode::Owed | SpecialMode::StillOwed);
        assert_eq!(all.iter().any(|t| t == "Try now"), owed, "{scene}");
        if owed {
            rig.click("Try now");
            assert_eq!(fake.0.lock().unwrap().looks, 1, "{scene}");
        }
        assert_eq!(fake.0.lock().unwrap().sets, []);
    }
}

#[test]
fn a_change_waits_for_the_value_and_the_way_back() {
    let (mut rig, fake) = page(ironclaw(SpecialMode::Before));
    rig.click("Stage in use: 3");
    let third = InputSetting::More(More::StageInUse, 2);
    assert_eq!(fake.0.lock().unwrap().sets, [third]);
    let waits = "Waiting for Corsair Ironclaw RGB Wireless to confirm, and to be back in its own mode\u{2026}";
    rig.advance_ms(100);
    shows("vis-mouse-during", &rig, &[waits]);
    assert!(rig.disabled("Stage in use: 1"));
}

#[test]
fn a_change_that_failed_says_what_is_there_and_that_it_is_back() {
    for (special, back) in [
        (SpecialMode::Before, " It is back in its own mode."),
        (SpecialMode::Owed, ""),
    ] {
        let mut s = ironclaw(special);
        let values = &mut s.settings.as_mut().unwrap().values;
        let failed = WriteState::NotConfirmed {
            requested: percent(60),
            last_confirmed: percent(100),
        };
        values.insert(BRIGHTNESS, read(failed));
        let (rig, _) = page(s);
        let line = format!("{NAME} did not confirm 60%. Still 100%.{back}");
        shows("vis-mouse-failed", &rig, &[&line]);
    }
}

#[test]
fn without_a_note_nothing_is_sent_and_the_line_says_so() {
    let (mut rig, fake) = page(ironclaw(SpecialMode::NoNote));
    let reason = "nothing was sent, because Device Center must first save a note on this computer, and that failed";
    fake.0.lock().unwrap().set_ends = Some(Err(ApiError::Refused { reason }));
    rig.click("Stage in use: 1");
    rig.advance_ms(200);
    let all = painted(&rig);
    assert!(
        all.iter()
            .any(|t| t.starts_with("Nothing was sent, because")),
        "{all:?}"
    );
}

/// Each change is a visit: a slider makes one when it rests, not one for every step (the coordinator, 2026-12-29).
#[test]
fn a_slider_that_is_moved_step_by_step_makes_one_visit() {
    let mut s = ironclaw(SpecialMode::Before);
    let values = &mut s.settings.as_mut().unwrap().values;
    values.insert(BRIGHTNESS, read(WriteState::Confirmed(percent(40))));
    let (mut rig, fake) = page(s);
    let sets = || fake.0.lock().unwrap().sets.clone();
    let end = rig.drag_nth_slider_to_max(0);
    rig.release_at(end);
    shows("chosen", &rig, &["100%"]);
    // Taken up again before it rested.
    let end = rig.drag_nth_slider_to_max(0);
    rig.move_held_to(end - egui::vec2(120.0, 0.0));
    rig.release_at(end - egui::vec2(120.0, 0.0));
    assert_eq!(sets(), [], "sent while it still moves");
    std::thread::sleep(std::time::Duration::from_millis(750));
    rig.advance_ms(100);
    let sent = sets();
    assert!(
        matches!(sent[..], [InputSetting::Brightness(_, 41..100)]),
        "{sent:?}"
    );
}

#[cfg(feature = "snapshots")]
#[test]
fn it_matches_its_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        for (name, special) in [
            ("before", SpecialMode::Before),
            ("stuck", SpecialMode::Owed),
        ] {
            let fake = Fake::with(vec![ironclaw(special)]);
            let mut rig: Rig = page_in(&fake, mode);
            rig.resize(1140.0, 1100.0, 1.0);
            rig.snapshot(&format!("input_visit_{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }
}
