//! "Check my device": the row, the page and what its buttons do. The texts are the mock's (derived-doc:
//! design/mock/check.js, approved 2026-12-23 by the coordinator, under the owner's delegation); what a report
//! says is dc-api's own tests' matter (`dc-api/tests/check`).

mod rig;

use std::path::PathBuf;

use dc_api::testing::ReplayOptions;
use dc_app::checks::Checks;
use dc_app::route::Route;
use egui::OutputCommand;
use egui::accesskit::Role;
use rig::{Rig, ThemeMode};

const MOCK: &str = include_str!("../../../design/mock/check.js");
const ROW: &str = "Check my device";
const RUNNING: &str =
    "Checking Studio Cans… This takes up to 30 seconds. Nothing on it is changed.";

/// The page of the headphones, connected, in a window tall enough for all of it.
fn device(theme: &str) -> Rig {
    let mut rig = Rig::state(&format!("headphones.{theme}"));
    rig.resize(1140.0, 2400.0, 1.0);
    rig
}

fn checked(theme: &str) -> Rig {
    let mut rig = device(theme);
    rig.click(ROW);
    rig.wait_until_shown("Save report");
    rig
}

fn report(rig: &Rig) -> String {
    let dc_app::checks::Stage::Done(report) = rig.core().checks.stage() else {
        return String::new();
    };
    report.text.clone()
}

#[test]
fn every_text_is_the_mocks() {
    use dc_app::screens::check as c;
    for text in [
        c::TITLE,
        c::SUB,
        c::WHICH,
        c::NONE,
        c::COMPUTER,
        c::COMPUTER_SUB,
        c::SAVE,
        c::COPY,
        c::AGAIN,
        c::COPIED,
        c::NOT_SAVED,
        c::REPORT,
        c::FOOTNOTE,
    ] {
        assert!(MOCK.contains(text), "{text}");
    }
    assert!(MOCK.contains(&c::running("${name}")));
    assert!(MOCK.contains(&c::saved("device-center-check-2026-12-23.txt")));
}

#[test]
fn the_page_runs_the_check_and_shows_the_report() {
    let mut rig = device("dark");
    let sent = rig.written_chunks().len();
    rig.click(ROW);
    let Route::Check(Some(id)) = rig.route() else {
        panic!("{:?}", rig.route());
    };
    assert!(rig.has(RUNNING));
    assert!(!rig.has("Save report"));
    // Home stands first, at the left, and the device is one step up.
    let (home, up) = (
        rig.rect_of("Back to Home"),
        rig.rect_of("Back to Studio Cans"),
    );
    assert!(home.right() < up.left());
    rig.wait_until_shown("Save report");
    let text = report(&rig);
    assert!(rig.has(text.lines().next().unwrap()));
    assert!(text.contains("STEPS\n1. "), "{text}");
    assert!(!text.contains("Studio Cans"), "{text}");
    assert!(
        rig.painted_texts()
            .iter()
            .any(|(t, _, _)| *t == text.trim_end())
    );
    assert!(
        rig.written_chunks().len() > sent,
        "it asked on the app's own link"
    );
    rig.click("Back to Studio Cans");
    assert_eq!(rig.route(), Route::Device(id));
    // The report is gone with its page.
    assert_eq!(report(&rig), "");
}

#[test]
fn a_page_without_settings_has_the_row_too() {
    for state in ["headphones.dark.stale", "headphones.dark.reconnecting"] {
        let mut rig = Rig::state(state);
        rig.resize(1140.0, 2400.0, 1.0);
        rig.click(ROW);
        rig.wait_until_shown("Save report");
        assert!(report(&rig).contains("STEPS"), "{state}");
    }
}

fn no_folder() -> Option<PathBuf> {
    None
}

/// A folder of this test alone.
fn folder() -> Option<PathBuf> {
    let dir = std::env::temp_dir().join(format!("dc-check-{}", std::process::id()));
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

#[test]
fn the_report_is_saved_when_asked_for_and_only_then() {
    let dir = folder().unwrap();
    let mut rig = device("dark");
    rig.use_checks(Checks::saving_in(folder));
    rig.click(ROW);
    rig.wait_until_shown("Save report");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    rig.click("Save report");
    rig.wait_until_shown("Saved in your Downloads folder as device-center-check-2026-11-25.txt.");
    let saved = std::fs::read_to_string(dir.join("device-center-check-2026-11-25.txt")).unwrap();
    assert_eq!(saved, report(&rig));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_report_that_cannot_be_saved_says_what_to_do() {
    let mut rig = device("dark");
    rig.use_checks(Checks::saving_in(no_folder));
    rig.click(ROW);
    rig.wait_until_shown("Save report");
    rig.click("Save report");
    rig.wait_until_shown(
        "The report could not be saved in your Downloads folder. Copy it instead.",
    );
}

#[test]
fn the_report_is_copied_as_it_is() {
    let mut rig = checked("dark");
    let text = report(&rig);
    let copied = rig.click_and_copy("Copy report");
    assert_eq!(copied, vec![OutputCommand::CopyText(text)]);
    assert!(rig.has("Copied. Paste it into a message."));
    rig.click("Check again");
    assert!(rig.has(RUNNING));
    assert!(!rig.has("Copied. Paste it into a message."));
}

#[test]
fn settings_lets_a_person_choose_a_device_or_this_computer() {
    let mut rig = Rig::state("settings.dark");
    rig.resize(1140.0, 1800.0, 1.0);
    rig.click(ROW);
    assert_eq!(rig.route(), Route::Check(None));
    assert!(rig.has("Which device does not work?"));
    // The device is in the sidebar and in the list.
    assert_eq!(rig.count_with_role(Role::Button, "Studio Cans"), 1);
    rig.click("Check this computer's Bluetooth");
    rig.wait_until_shown("Save report");
    assert!(
        report(&rig).contains("3. Paired devices: 1, connected: 1"),
        "{}",
        report(&rig)
    );
    rig.click("Back to Settings");
    assert_eq!(rig.route(), Route::Settings);
    rig.click(ROW);
    assert!(
        rig.has("Which device does not work?"),
        "a new page starts at the choice"
    );
    rig.click("Back to Home");
    assert_eq!(rig.route(), Route::Home);
}

#[test]
fn a_check_ends_when_its_page_is_left() {
    let mut rig = device("dark");
    rig.click(ROW);
    rig.click("Back to Home");
    rig.advance_ms(40_000);
    assert_eq!(report(&rig), "");
}

#[test]
fn a_device_that_fails_is_named_on_the_page() {
    let options = ReplayOptions::default();
    let mut rig = Rig::new("xm4_mock_base_derived.txt", options, ThemeMode::Dark);
    rig.resize(1140.0, 2400.0, 1.0);
    rig.at("14:32:00");
    rig.show(rig::Screen::Device);
    rig.click(ROW);
    rig.wait_until_shown("Save report");
    let first = report(&rig).lines().next().unwrap().to_owned();
    assert!(rig.has(&first), "{first}");
}

/// The mock's reports, so that a picture holds nothing of the machine that draws it.
#[cfg(feature = "snapshots")]
fn mock_report(well: bool) -> dc_api::check::Report {
    let (first_line, named, questions) = if well {
        (
            "All is well: the device answered and its settings could be read.",
            "ok, Nord Buds 4",
            "17 of 17",
        )
    } else {
        (
            "The device answers, but it never said which model it is.",
            "FAILED, the device did not say it",
            "6 of 10",
        )
    };
    let text = format!(
        "{first_line}\n\nDevice Center 0.1.20, macOS 15.2 (aarch64)\nFamily: OnePlus, OPPO and realme\n\n\
         STEPS\n1. Bluetooth permission: ok, allowed\n2. Bluetooth is on: ok, on\n\
         3. Paired and connected: ok, paired and connected\n4. Service found: ok, serial service \
         0000079a-d102-11e1-9b23-00025b00a5a5: channel 15; the number was one this computer had kept, \
         not asked fresh\n5. Channel opened: ok, after 0.30 s\n6. First byte from the device: ok, 0.04 s \
         after opening\n7. Questions answered: ok, {questions}\n8. Model named: {named}\n\
         9. How the connection ended: ok, it is still open\n10. Connections tried: 1, the device answered on 1\n"
    );
    dc_api::check::Report {
        first_line: first_line.to_owned(),
        well,
        text,
        subject: None,
    }
}

#[cfg(feature = "snapshots")]
#[test]
fn pictures() {
    use dc_app::checks::Note;
    let mut results = egui_kittest::SnapshotResults::new();
    for theme in ["dark", "light"] {
        let mut rig = Rig::state(&format!("headphones.{theme}"));
        let id = rig.device().id;
        rig.go(Route::Check(Some(id)));
        let file = "device-center-check-2026-12-23.txt".to_owned();
        for (name, well, note) in [
            ("well", true, None),
            ("failed", false, None),
            ("saved", false, Some(Note::Saved(file))),
            ("notsaved", false, Some(Note::NotSaved)),
        ] {
            rig.use_checks(Checks::showing(mock_report(well), note));
            rig.advance_ms(100);
            rig.snapshot(&format!("check_{name}_{theme}"));
        }
        results.extend(rig.take_snapshot_results());
        let mut rig = device(theme);
        rig.resize(1140.0, 780.0, 1.0);
        rig.go(Route::Device(id));
        rig.scroll(2000.0);
        rig.click(ROW);
        rig.snapshot(&format!("check_running_{theme}"));
        results.extend(rig.take_snapshot_results());
        let mut rig = Rig::state(&format!("settings.{theme}"));
        // The row is under the edge of this window.
        rig.scroll(2000.0);
        rig.click(ROW);
        rig.snapshot(&format!("check_choose_{theme}"));
        results.extend(rig.take_snapshot_results());
    }
}
