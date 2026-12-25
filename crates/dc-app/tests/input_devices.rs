//! Mice and keyboards on USB on the Batteries page, in the tray and in the alerts: as the other devices
//! outside Bluetooth. Their page: `input_page.rs`.
//!
//! The requests are those of docs/input-id-audit.md (derived-doc, whisperers26/BatteryInfo a79bf2d);
//! the answers are made up in that layout. Not tested on hardware.

#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "test support: a missing row must stop the test"
)]

mod rig;

use std::sync::Arc;

use dc_api::desktop::service::Command;
use dc_api::desktop::tray::TrayItem;
use dc_api::input_devices::{InputDevices, NO_ACCESS, NO_ACCESS_SHORT};
use dc_api::peripherals::{Kind, SystemStatus};
use dc_app::input_devices::InputHub;
use dc_app::route::Route;
use dc_app::view::batteries::{BatteryRow, Tone};
use dc_core::Clock;
use rig::batteries::{at, other, pct, system};
use rig::{Rig, ThemeMode};

const MOUSE: &str = "Razer Basilisk V3 Pro";
const LEVEL: &str = "out 00 1f 00 00 00 02 07 80 00*80 85 00\n";
const CHARGE: &str = "out 00 1f 00 00 00 02 07 84 00*80 81 00\n";
/// `0x1a` of 255: 10 %.
const AT_10: &str = "in 02 1f 00 00 00 02 07 80 00 1a 00*78 9f 00\n";
const NOT_CHARGING: &str = "in 02 1f 00 00 00 02 07 84 00 00 00*78 81 00\n";
const ASLEEP: &str = "in 04 1f 00 00 00 02 07 80 00*80 85 00\n";

fn on() -> String {
    format!("device 1532 00ab\n{LEVEL}{AT_10}{CHARGE}{NOT_CHARGING}")
}

fn hub(recording: &str) -> InputHub {
    let clock = Clock::fixed(at("14:31"));
    let devices = InputDevices::replay(recording, [0; 32], clock, Arc::new(|| {})).unwrap();
    devices.listed().wait().unwrap();
    InputHub::on(devices)
}

/// The app at 14:32 with these mice, and a system list that has `entries`.
fn app(
    recording: &str,
    entries: Vec<dc_api::peripherals::Peripheral>,
) -> (Rig, dc_api::desktop::fake::Remote) {
    let mut rig = Rig::new(
        "xm4_mock_base_derived.txt",
        dc_api::testing::ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:32:00");
    let remote = rig.mock_desktop();
    let _ = remote.commands();
    rig.use_inputs(hub(recording));
    rig.use_batteries(system(SystemStatus::Listed, entries));
    rig.advance_ms(100);
    (rig, remote)
}

fn row(rig: &Rig) -> BatteryRow {
    let page = rig.core().batteries_page();
    let mut rows = page
        .groups
        .into_iter()
        .flat_map(|g| g.rows)
        .filter(|r| r.name == MOUSE);
    let row = rows.next().unwrap();
    assert_eq!(rows.next(), None, "listed once");
    row
}

/// The tray menu's lines and the notifications, from everything asked of the desktop.
fn desktop(remote: &dc_api::desktop::fake::Remote) -> (Vec<String>, Vec<String>) {
    let (mut menu, mut notices) = (Vec::new(), Vec::new());
    for command in remote.commands() {
        match command {
            Command::ShowTray(tray) => {
                menu = tray
                    .items
                    .into_iter()
                    .filter_map(|i| match i {
                        TrayItem::Action { label, .. } => Some(label),
                        TrayItem::Choice { .. } | TrayItem::Separator => None,
                    })
                    .collect();
            }
            Command::Notify(notice) => notices.push(notice.summary),
            Command::HideTray
            | Command::SetLogin(_)
            | Command::Players(_)
            | Command::Mic(_)
            | Command::Codec(_)
            | Command::Shortcuts(_)
            | Command::SoundFix(_)
            | Command::Output { .. } => {}
        }
    }
    (menu, notices)
}

#[test]
fn a_mouse_that_is_on_is_listed_warned_about_and_opens_its_page() {
    // The system lists it too, with another level.
    let entry = other(9, MOUSE, Kind::Mouse, pct(40));
    let (mut rig, remote) = app(&on(), vec![entry]);
    let row = row(&rig);
    assert_eq!(row.sub, "Mouse · USB · read 1 min ago");
    assert_eq!(row.charges[0].text, "10%");
    let page = row.page.unwrap();
    let (menu, notices) = desktop(&remote);
    assert!(menu.contains(&format!("{MOUSE}: 10%, low")), "{menu:?}");
    assert_eq!(notices, [format!("{MOUSE} battery is low")]);
    rig.click("Batteries");
    rig.click(MOUSE);
    assert_eq!(rig.route(), Route::Device(page));
}

#[test]
fn a_mouse_that_sleeps_has_no_level_and_no_warning() {
    let recording = format!("device 1532 00ab\n{LEVEL}{ASLEEP}{LEVEL}{ASLEEP}");
    let (rig, remote) = app(&recording, vec![other(9, MOUSE, Kind::Mouse, pct(40))]);
    let row = row(&rig);
    assert_eq!(row.sub, "Mouse · USB · not connected");
    assert_eq!(row.charges[0].text, "—");
    assert_eq!(row.charges[0].tone, Tone::Unknown);
    assert!(!row.is_up());
    let (menu, notices) = desktop(&remote);
    assert!(!menu.iter().any(|l| l.contains(MOUSE)), "{menu:?}");
    assert_eq!(notices, Vec::<String>::new());
}

#[test]
fn a_mouse_that_may_not_be_opened_says_why() {
    let (rig, remote) = app("device 1532 00ab\ndenied", Vec::new());
    let row = row(&rig);
    #[cfg(not(target_os = "macos"))]
    assert_eq!(row.sub, "Mouse · USB · battery level could not be read");
    assert_eq!(
        row.sub,
        format!("Mouse · USB · battery level {NO_ACCESS_SHORT}")
    );
    assert_eq!(row.charges[0].text, "—");
    assert_eq!(row.charges[0].name, format!("Battery: {NO_ACCESS}"));
    assert_eq!(desktop(&remote).1, Vec::<String>::new());
}

#[test]
fn an_unplugged_mouse_keeps_its_level_as_an_old_one() {
    let clock = Clock::fixed(at("14:31"));
    let recording = format!("{}{LEVEL}unplug\n", on());
    let devices = InputDevices::replay(&recording, [0; 32], clock, Arc::new(|| {})).unwrap();
    devices.listed().wait().unwrap();
    devices.refresh();
    devices.listed().wait().unwrap();
    let mut rig = Rig::new(
        "xm4_mock_base_derived.txt",
        dc_api::testing::ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:32:00");
    let remote = rig.mock_desktop();
    let _ = remote.commands();
    rig.use_inputs(InputHub::on(devices));
    rig.advance_ms(100);
    let row = row(&rig);
    assert_eq!(row.sub, "Mouse · USB · not connected · values from 14:31");
    assert_eq!(row.charges[0].tone, Tone::Old);
    let (menu, notices) = desktop(&remote);
    assert!(!menu.iter().any(|l| l.contains(MOUSE)), "{menu:?}");
    assert_eq!(notices, Vec::<String>::new());
}
