//! Updates on Settings and Home, and what the app does with the updater's status. Expected words
//! and buttons come from the mock (`derived-doc: design/mock/index.html` `updRow`, `fUpdates`,
//! `updHome`, approved 2026-12-23, and for macOS 2026-12-24, by the coordinator, under the owner's
//! delegation).

// clippy's test allowances cover `#[test]` functions only; the helpers here are test code too.
#![allow(clippy::unwrap_used, reason = "integration-test helpers may panic")]

mod rig;

use dc_api::update::fake::Remote;
use dc_api::update::{Channel, Command, Phase, Problem, Restart, Status, Version};
use dc_app::core::WindowAsk;
use dc_app::route::Route;
use rig::Rig;

const SWITCH: &str = "Check for updates automatically";
const AT: &str = "Last checked at 14:28";

fn v() -> Version {
    Version::parse("0.1.21").unwrap()
}

/// Whether this text is painted (the lines under a title are not in the accessibility tree).
fn shown(rig: &Rig, text: &str) -> bool {
    rig.painted_texts().iter().any(|(t, _, _)| t == text)
}

fn notices(desktop: &dc_api::desktop::fake::Remote) -> Vec<(String, String)> {
    let notice = |c| {
        if let dc_api::desktop::service::Command::Notify(n) = c {
            Some((n.summary, n.body))
        } else {
            None
        }
    };
    desktop.commands().into_iter().filter_map(notice).collect()
}

fn status(phase: Phase) -> Status {
    Status {
        channel: Some(Channel::Deb),
        phase,
        last_checked: Some(dc_core::Timestamp::from_millis(1_795_616_880_000)),
        installable: true,
        ..Status::default()
    }
}

fn settings(status_now: Status) -> (Rig, Remote) {
    let mut rig = Rig::state("settings.dark");
    // The last groups are under the edge of the usual window.
    rig.resize(1140.0, 1300.0, 1.0);
    let remote = rig.use_updates();
    remote.set(status_now);
    rig.step();
    (rig, remote)
}

fn home(status_now: Status) -> (Rig, Remote) {
    let (mut rig, remote) = settings(status_now);
    rig.go(Route::Home);
    let _ = remote.commands();
    (rig, remote)
}

#[test]
fn a_build_that_cannot_check_shows_no_update_rows() {
    let mut rig = Rig::state("settings.dark");
    rig.resize(1140.0, 1300.0, 1.0);
    assert_eq!(rig.count(SWITCH), 0);
    assert!(!shown(&rig, "Updates"));
    assert!(shown(&rig, "None · works fully offline"));
}

#[test]
fn the_rows_say_where_the_update_stands_and_offer_what_can_be_done() {
    let cases: [(Status, &str, &[&str]); 11] = [
        (status(Phase::NotChecked), "Not checked yet", &["Check now"]),
        (status(Phase::Checking), "Checking…", &[]),
        (status(Phase::UpToDate), "Up to date", &["Check now"]),
        (
            status(Phase::CheckFailed),
            "Could not check",
            &["Check now"],
        ),
        (
            status(Phase::Available(v())),
            "Version 0.1.21 is available",
            &["Update", "Check now"],
        ),
        (
            status(Phase::Downloading(v())),
            "Downloading version 0.1.21…",
            &[],
        ),
        (
            status(Phase::Ready(v())),
            "Version 0.1.21 is ready to install",
            &["Install and restart", "Check now"],
        ),
        (
            status(Phase::Installing(v())),
            "Installing version 0.1.21…",
            &[],
        ),
        (
            Status {
                channel: Some(Channel::MacApp),
                ..status(Phase::Ready(v()))
            },
            "Version 0.1.21 is ready to install",
            &["Install and restart", "Check now"],
        ),
        (
            Status {
                channel: Some(Channel::MacDrag),
                ..status(Phase::Ready(v()))
            },
            "Version 0.1.21 is ready to install",
            &["Open download", "Check now"],
        ),
        (
            Status {
                channel: Some(Channel::MacApp),
                ..status(Phase::Opened(v()))
            },
            "Drag Device Center from the download to Applications",
            &["Check now"],
        ),
    ];
    for (now, title, buttons) in cases {
        let (rig, _remote) = settings(now);
        assert!(shown(&rig, title), "{title}");
        assert_eq!(
            rig.count_with_role(egui::accesskit::Role::CheckBox, SWITCH),
            1
        );
        for button in [
            "Check now",
            "Update",
            "Install and restart",
            "Open download",
        ] {
            assert_eq!(
                rig.count_with_role(egui::accesskit::Role::Button, button),
                usize::from(buttons.contains(&button)),
                "{button} on {title}"
            );
        }
    }
}

#[test]
fn the_time_of_the_last_check_and_what_went_wrong_are_said() {
    let (rig, _remote) = settings(status(Phase::UpToDate));
    assert!(shown(&rig, AT));
    for (problem, words) in [
        (Problem::Check, "Could not check just now."),
        (Problem::Download, "Could not download it."),
        (
            Problem::Verify,
            "The download did not pass its check, so it was deleted.",
        ),
    ] {
        let (rig, _remote) = settings(Status {
            problem: Some(problem),
            ..status(Phase::Available(v()))
        });
        assert!(shown(&rig, &format!("{words} {AT}")), "{words}");
    }
    let (rig, _remote) = settings(Status {
        problem: Some(Problem::Install),
        ..status(Phase::Ready(v()))
    });
    assert!(shown(&rig, &format!("It could not be installed. {AT}")));
    assert_eq!(
        rig.count_with_role(egui::accesskit::Role::Button, "Open download page"),
        1
    );
}

#[test]
fn a_copy_updated_by_something_else_says_so_and_has_no_switch() {
    let (mut rig, _remote) = settings(Status {
        channel: Some(Channel::Managed),
        ..Status::default()
    });
    // The Privacy group is under the edge of the usual window.
    rig.resize(1140.0, 1100.0, 1.0);
    assert!(shown(&rig, "Updates come from your software centre"));
    assert_eq!(rig.count(SWITCH), 0);
    assert!(shown(&rig, "None · works fully offline"));
}

#[test]
fn the_switch_is_on_by_default_and_its_change_is_passed_on_and_kept() {
    let dir = tempfile::tempdir().unwrap();
    let (mut rig, remote) = settings(status(Phase::UpToDate));
    rig.use_prefs_dir(dir.path());
    assert!(rig.switch_on(SWITCH));
    assert!(rig.has("Only to check for updates"));
    rig.click(SWITCH);
    assert!(remote.commands().contains(&Command::SetAutomatic(false)));
    assert!(!rig.switch_on(SWITCH));
    assert!(rig.has("Only when you check for updates"));
    drop(rig);
    assert!(!dc_app::prefs::Prefs::load(dir.path()).updates);
}

#[test]
fn every_button_asks_the_updater() {
    for (phase, installable, button, command) in [
        (Phase::UpToDate, true, "Check now", Command::CheckNow),
        (Phase::Available(v()), true, "Update", Command::Download),
        // No signing key, or a copy that cannot install: the page, never a download.
        (Phase::Available(v()), false, "Update", Command::OpenPage),
        (
            Phase::Ready(v()),
            true,
            "Install and restart",
            Command::Install,
        ),
    ] {
        let now = Status {
            installable,
            ..status(phase)
        };
        let (mut rig, remote) = settings(now.clone());
        rig.resize(1140.0, 1100.0, 1.0);
        let _ = remote.commands();
        rig.click(button);
        assert_eq!(remote.commands(), [command], "{button} in settings");
        if button != "Check now" {
            let (mut rig, remote) = home(now);
            rig.click(button);
            assert_eq!(remote.commands(), [command], "{button} on Home");
        }
    }
}

#[test]
fn home_has_one_line_for_a_new_version_and_none_otherwise() {
    let (rig, _remote) = home(status(Phase::UpToDate));
    assert!(!shown(&rig, "Device Center 0.1.21"));
    for (phase, line) in [
        (Phase::Available(v()), "Device Center 0.1.21 is available"),
        (Phase::Downloading(v()), "Downloading Device Center 0.1.21…"),
        (
            Phase::Ready(v()),
            "Device Center 0.1.21 is ready to install",
        ),
    ] {
        let (rig, _remote) = home(status(phase));
        assert!(shown(&rig, line), "{line}");
    }
}

#[test]
fn a_new_version_is_notified_once_and_only_with_notifications_on() {
    let now = Status {
        tell: Some(v()),
        ..status(Phase::Available(v()))
    };
    let (mut rig, remote) = settings(status(Phase::UpToDate));
    let desktop = rig.mock_desktop();
    rig.step();
    remote.set(now.clone());
    rig.step();
    rig.step();
    assert_eq!(remote.commands(), [Command::Told(v())]);
    assert_eq!(
        notices(&desktop),
        [(
            "Device Center 0.1.21 is available".to_owned(),
            "Open Device Center to update.".to_owned()
        )]
    );

    let (mut rig, remote) = settings(status(Phase::UpToDate));
    let desktop = rig.mock_desktop();
    rig.step();
    rig.click(dc_app::screens::settings::ALERTS);
    remote.set(now);
    rig.step();
    assert_eq!(remote.commands(), []);
    assert_eq!(notices(&desktop), []);
}

#[test]
fn after_an_install_the_app_quits_and_says_what_to_start_again() {
    let exe = std::path::PathBuf::from("/usr/bin/device-center");
    let (mut rig, remote) = settings(status(Phase::UpToDate));
    remote.set(Status {
        restart: Some(Restart::Relaunch(exe.clone())),
        ..status(Phase::Installed(v()))
    });
    let asks = rig.tick_and_take_asks();
    assert_eq!(asks, [WindowAsk::Quit]);
    assert!(
        !rig.core().close_keeps_running(),
        "the tray does not keep it"
    );
    assert_eq!(rig.core().relaunch(), Some(exe.as_path()));
}

#[cfg(feature = "snapshots")]
#[test]
fn update_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    for theme in ["dark", "light"] {
        let mut rig = Rig::state(&format!("home.{theme}"));
        let remote = rig.use_updates();
        remote.set(status(Phase::Ready(v())));
        rig.step();
        rig.snapshot(&format!("home_update_{theme}"));
        results.extend(rig.take_snapshot_results());
    }
}
