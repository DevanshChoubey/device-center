//! "Report that it works": the row, the page, and the browser it asks for. The texts are the mock's (derived-doc:
//! design/mock/report.js, approved 2026-12-24 by the coordinator, under the owner's delegation); what the report
//! says and never says is dc-api's own tests' matter (`dc-api/src/works/tests.rs`).

// clippy's test allowances cover `#[test]` functions only; the helpers here are test code too.
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "integration-test helpers outside #[test] functions"
)]

mod rig;

use std::io;
use std::sync::{Arc, Mutex};

use dc_app::browser::Opener;
use dc_app::checks::Checks;
use dc_app::route::Route;
use dc_app::screens::report as r;
use egui::OutputCommand;
use rig::Rig;

const MOCK: &str = include_str!("../../../design/mock/report.js");
/// The row of the WH-1000XM4, which docs/devices.md has as verified by its owner on Linux.
const ROW: &str = "Confirmed by 1 owner";

/// A browser that keeps what it is asked to open.
fn browser(works: bool) -> (Opener, Arc<Mutex<Vec<String>>>) {
    let asked: Arc<Mutex<Vec<String>>> = Arc::default();
    let kept = Arc::clone(&asked);
    let opener: Opener = Arc::new(move |address| {
        kept.lock().unwrap().push(address.to_owned());
        if works {
            Ok(())
        } else {
            Err(io::ErrorKind::NotFound.into())
        }
    });
    (opener, asked)
}

fn device(theme: &str, checks: Checks) -> Rig {
    let mut rig = Rig::state(&format!("headphones.{theme}"));
    rig.resize(1140.0, 2400.0, 1.0);
    rig.use_checks(checks);
    rig
}

/// The page of the report, reached from the device's row.
fn form(works: bool) -> (Rig, Arc<Mutex<Vec<String>>>) {
    let (opener, asked) = browser(works);
    let mut rig = device("dark", Checks::default().opening_with(opener));
    rig.click(ROW);
    rig.wait_until_shown(r::LEAD);
    (rig, asked)
}

fn text(rig: &Rig) -> String {
    let shown = rig.painted_texts().into_iter().map(|(t, _, _)| t);
    let all: Vec<String> = shown.filter(|t| t.starts_with("Brand and model")).collect();
    assert_eq!(all.len(), 1);
    all[0].clone()
}

#[test]
fn every_text_is_the_mocks() {
    for text in [
        r::TITLE,
        r::LEAD,
        r::HINT,
        r::OPEN,
        r::COPY,
        r::BACK,
        r::TEXT,
        r::OPENING,
        r::OPENED,
        r::NO_BROWSER,
        r::COPIED,
        r::RECORDING,
        r::FOOTNOTE[0],
        r::FOOTNOTE[1],
    ] {
        assert!(MOCK.contains(text), "{text}");
    }
}

#[test]
fn the_row_says_who_confirmed_the_model_and_opens_the_report() {
    let (mut rig, asked) = form(true);
    assert!(matches!(rig.route(), Route::Check(Some(_))));
    let text = text(&rig);
    assert!(
        text.starts_with("Brand and model: Sony WH-1000XM4\n"),
        "{text}"
    );
    assert!(!text.contains("Studio Cans"), "{text}");
    // Nothing is said for the person, and nothing leads out before they said something.
    let lines: Vec<&str> = text.lines().filter(|l| l.starts_with("- ")).collect();
    assert!(lines.len() > 3, "{text}");
    assert!(lines.iter().all(|l| l.ends_with(": not tried")), "{text}");
    assert!(rig.has(r::HINT));
    assert!(rig.disabled(r::OPEN) && rig.disabled(r::COPY));
    rig.click(r::OPEN);
    assert!(asked.lock().unwrap().is_empty());
    let (home, up) = (
        rig.rect_of("Back to Home"),
        rig.rect_of("Back to Studio Cans"),
    );
    assert!(home.right() < up.left());
}

#[test]
fn a_model_nobody_confirmed_says_so() {
    let mut rig = Rig::state("galaxy-device.dark");
    rig.resize(1140.0, 2400.0, 1.0);
    assert!(rig.has(ROW));
    let mut rig = Rig::new(
        "nothing_ear_init_derived.txt",
        dc_api::testing::ReplayOptions::default(),
        rig::ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig.resize(1140.0, 2400.0, 1.0);
    rig.show(rig::Screen::Device);
    assert_eq!(
        rig.description_of("Nobody has confirmed this yet")
            .as_deref(),
        Some("Does it work for you? Tell us")
    );
}

#[test]
fn a_mouse_is_confirmed_only_the_way_it_was_plugged_in() {
    let (rig, _) = rig::inputs::page(rig::inputs::mouse());
    assert!(rig.has(ROW));
    let mut cable = rig::inputs::mouse();
    cable.by_cable = true;
    let (rig, _) = rig::inputs::page(cable);
    assert!(!rig.has(ROW) && rig.has("Nobody has confirmed this yet"));
}

#[test]
fn the_browser_opens_what_the_page_shows() {
    let (mut rig, asked) = form(true);
    rig.click("Battery: Works");
    rig.click("Sound: Does not work");
    assert!(!rig.has(r::HINT));
    let text = text(&rig);
    assert!(text.contains("- Battery: works\n") && text.contains("- Sound: does not work\n"));
    assert!(asked.lock().unwrap().is_empty(), "only the button opens it");
    rig.click(r::OPEN);
    rig.wait_until_shown(r::OPENED);
    let asked = asked.lock().unwrap().clone();
    assert_eq!(asked.len(), 1);
    assert!(asked[0].starts_with(
        "https://github.com/DevanshChoubey/device-center/issues/new?template=device.yml&"
    ));
    assert!(
        asked[0].contains("Battery%3A%20works%0A")
            && asked[0].contains("Sound%3A%20does%20not%20work")
    );
    // A changed answer is another text: what was said of the last one is gone.
    rig.click("Sound: Not tried");
    assert!(!rig.has(r::OPENED));
}

#[test]
fn without_a_browser_the_text_can_be_copied() {
    let (mut rig, asked) = form(false);
    rig.click("Battery: Works");
    rig.click(r::OPEN);
    rig.wait_until_shown(r::NO_BROWSER);
    assert_eq!(
        asked.lock().unwrap().len(),
        1,
        "it is not tried again by itself"
    );
    let shown = text(&rig);
    let copied = rig.click_and_copy(r::COPY);
    assert_eq!(copied, vec![OutputCommand::CopyText(shown + "\n")]);
    assert!(rig.has(r::COPIED));
}

#[test]
fn the_check_has_the_button_and_the_choices_stay() {
    let (opener, _) = browser(true);
    let mut rig = device("dark", Checks::default().opening_with(opener));
    rig.click("Check my device");
    rig.wait_until_shown("Save report");
    assert!(!rig.has(r::LEAD));
    rig.click(r::TITLE);
    rig.click("Battery: Works");
    rig.click(r::BACK);
    assert!(rig.has("Save report") && !rig.has(r::LEAD));
    rig.click(r::TITLE);
    assert!(text(&rig).contains("- Battery: works\n"));
    rig.click("Back to Studio Cans");
    rig.click(ROW);
    rig.wait_until_shown(r::LEAD);
    assert!(
        text(&rig).contains("- Battery: not tried\n"),
        "left, it is gone"
    );
}

#[test]
fn this_computer_alone_has_nothing_to_report() {
    let mut rig = Rig::state("settings.dark");
    rig.resize(1140.0, 1800.0, 1.0);
    rig.click("Check my device");
    rig.click("Check this computer's Bluetooth");
    rig.wait_until_shown("Save report");
    assert!(!rig.has(r::TITLE));
}

#[test]
fn a_recording_is_nothing_to_report() {
    let mut rig = device("dark", Checks::of_a_recording());
    rig.click(ROW);
    rig.wait_until_shown(r::RECORDING);
    assert!(!rig.has(r::OPEN) && !rig.has(r::COPY));
    rig.click(r::BACK);
    assert!(rig.has("Save report"));
}

/// The mock's device and computer, so that a picture holds nothing of the machine that draws it.
#[cfg(feature = "snapshots")]
fn mock_report(well: bool, model: Option<&str>) -> dc_api::check::Report {
    let first_line = if well {
        "All is well: the device answered and its settings could be read."
    } else {
        "The device answers, but it never said which model it is."
    };
    serde_json::from_value(serde_json::json!({
        "first_line": first_line,
        "well": well,
        "text": format!("{first_line}\n\nDevice Center 0.1.20, macOS 15.2 (aarch64)\n"),
        "subject": {
            "model": model,
            "product": model.map(|_| "22D9:2A3B"),
            "firmware": "1.2.3.4",
            "app": "0.1.25",
            "system": "macOS 15.2 (aarch64)",
            "connection": "Bluetooth",
            "groups": ["Connecting", "Battery", "Noise", "Sound", "Buttons", "Wearing", "Connections"],
        },
    }))
    .unwrap()
}

#[cfg(feature = "snapshots")]
#[test]
fn pictures() {
    let mut results = egui_kittest::SnapshotResults::new();
    let nord = Some("OnePlus Nord Buds 4");
    for theme in ["dark", "light"] {
        let mut rig = Rig::state(&format!("headphones.{theme}"));
        let id = rig.device().id;
        rig.go(Route::Check(Some(id)));
        for (name, well) in [("button", true), ("button_failed", false)] {
            rig.use_checks(Checks::showing(mock_report(well, nord), None));
            rig.advance_ms(100);
            rig.snapshot(&format!("report_{name}_{theme}"));
        }
        rig.use_checks(Checks::showing(mock_report(false, None), None));
        rig.advance_ms(100);
        rig.click(r::TITLE);
        rig.snapshot(&format!("report_nameless_{theme}"));
        rig.resize(1140.0, 1000.0, 1.0);
        for works in [true, false] {
            let (opener, _) = browser(works);
            let checks = Checks::showing(mock_report(true, nord), None);
            rig.use_checks(checks.opening_with(opener));
            rig.advance_ms(100);
            rig.click(r::TITLE);
            if works {
                rig.snapshot(&format!("report_form_{theme}"));
            }
            for line in ["Connecting", "Battery", "Noise control"] {
                rig.click(&format!("{line}: Works"));
            }
            rig.click("Sound: Does not work");
            rig.click(r::OPEN);
            rig.wait_until_shown(if works { r::OPENED } else { r::NO_BROWSER });
            let name = if works { "opened" } else { "nobrowser" };
            rig.snapshot(&format!("report_{name}_{theme}"));
        }
        results.extend(rig.take_snapshot_results());
        let mut rig = Rig::state(&format!("headphones.{theme}"));
        rig.scroll(2000.0);
        rig.snapshot(&format!("report_page_one_{theme}"));
        results.extend(rig.take_snapshot_results());
    }
}
