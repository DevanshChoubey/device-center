//! Every word about updates: the rows of Settings, the line on Home and the notification
//! (design/mock/index.html `updRow`, `fUpdates`, `updHome`; approved 2026-12-23,
//! and for macOS 2026-12-24, by the coordinator, under the owner's delegation).

use dc_api::desktop::notify::Notice;
use dc_api::update::{Channel, Command, Phase, Problem, Status, Version};

use crate::view::time::{Now, day_time};

/// The group's title.
pub const GROUP: &str = "Updates";
/// The switch.
pub const SWITCH: &str = "Check for updates automatically";
/// The line under it.
pub const SWITCH_SUB: &str =
    "Asks GitHub once a day for the newest version. Sends nothing about you or your devices.";
/// The only row of a copy something else updates.
pub const SOFTWARE_CENTRE: &str = "Updates come from your software centre";

/// A button and what it asks of the updater.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Button {
    /// Its words.
    pub label: &'static str,
    /// What a click asks.
    pub command: Command,
}

const CHECK: Button = Button {
    label: "Check now",
    command: Command::CheckNow,
};
const INSTALL: Button = Button {
    label: "Install and restart",
    command: Command::Install,
};
/// macOS, where the app cannot replace itself: the disk image is opened and the user drags it.
const OPEN: Button = Button {
    label: "Open download",
    command: Command::Install,
};
const PAGE: Button = Button {
    label: "Open download page",
    command: Command::OpenPage,
};

/// Downloads where this copy can install, and opens the release page where it cannot.
fn update_button(status: &Status) -> Button {
    Button {
        label: "Update",
        command: if status.installable {
            Command::Download
        } else {
            Command::OpenPage
        },
    }
}

fn install_button(status: &Status) -> Button {
    if status.channel == Some(Channel::MacDrag) {
        OPEN
    } else {
        INSTALL
    }
}

/// The row that says where the update stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateRow {
    /// Its title.
    pub title: String,
    /// The line under it: what went wrong, and when GitHub was last asked.
    pub sub: Option<String>,
    /// Its buttons, left to right.
    pub buttons: Vec<Button>,
}

/// The "Updates" group of Settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Section {
    /// Something else updates this copy.
    SoftwareCentre,
    /// The switch and the state.
    Check(StateRow),
}

/// The title of a row with a newer version in this phase.
fn title(status: &Status) -> String {
    match status.phase {
        Phase::NotChecked => "Not checked yet".to_owned(),
        Phase::Checking => "Checking\u{2026}".to_owned(),
        Phase::CheckFailed => "Could not check".to_owned(),
        Phase::UpToDate => "Up to date".to_owned(),
        Phase::Available(v) => format!("Version {v} is available"),
        Phase::Downloading(v) => format!("Downloading version {v}\u{2026}"),
        Phase::Ready(v) => format!("Version {v} is ready to install"),
        Phase::Installing(v) => format!("Installing version {v}\u{2026}"),
        Phase::Installed(v) => format!("Version {v} is installed"),
        Phase::Opened(_) => "Drag Device Center from the download to Applications".to_owned(),
    }
}

fn note(status: &Status) -> Option<&'static str> {
    match status.problem {
        // The title says it.
        Some(Problem::Check) if status.phase == Phase::CheckFailed => None,
        Some(Problem::Check) => Some("Could not check just now."),
        Some(Problem::Download) => Some("Could not download it."),
        Some(Problem::Verify) => Some("The download did not pass its check, so it was deleted."),
        Some(Problem::Install) => Some("It could not be installed."),
        None if matches!(status.phase, Phase::Available(_)) && !status.installable => {
            Some("Update opens the download page.")
        }
        None => None,
    }
}

fn buttons(status: &Status) -> Vec<Button> {
    match status.phase {
        Phase::Checking | Phase::Downloading(_) | Phase::Installing(_) | Phase::Installed(_) => {
            Vec::new()
        }
        Phase::NotChecked | Phase::CheckFailed | Phase::UpToDate | Phase::Opened(_) => vec![CHECK],
        Phase::Available(_) => vec![update_button(status), CHECK],
        Phase::Ready(_) if status.problem == Some(Problem::Install) => {
            vec![install_button(status), PAGE]
        }
        Phase::Ready(_) => vec![install_button(status), CHECK],
    }
}

/// The group, as the status is now.
#[must_use]
pub fn section(status: &Status, now: &Now) -> Section {
    if status.channel == Some(Channel::Managed) {
        return Section::SoftwareCentre;
    }
    let checked = status.last_checked.map(|at| {
        let when = day_time(at, now);
        // "at 14:32" today; "yesterday, 19:05" and "2 Nov, 19:05" have their own words.
        let at = if when.contains(',') { "" } else { "at " };
        format!("Last checked {at}{when}")
    });
    let checked = checked.filter(|_| status.phase != Phase::NotChecked);
    let parts: Vec<String> = note(status)
        .map(str::to_owned)
        .into_iter()
        .chain(checked)
        .collect();
    Section::Check(StateRow {
        title: title(status),
        sub: (!parts.is_empty()).then(|| parts.join(" ")),
        buttons: buttons(status),
    })
}

/// The line on Home when there is a newer version, and its button.
#[must_use]
pub fn home_line(status: &Status) -> Option<(String, Option<Button>)> {
    let line = match status.phase {
        Phase::Available(v) => (
            format!("Device Center {v} is available"),
            Some(update_button(status)),
        ),
        Phase::Downloading(v) => (format!("Downloading Device Center {v}\u{2026}"), None),
        Phase::Ready(v) => (
            format!("Device Center {v} is ready to install"),
            Some(install_button(status)),
        ),
        Phase::Installing(v) => (format!("Installing Device Center {v}\u{2026}"), None),
        Phase::NotChecked
        | Phase::Checking
        | Phase::CheckFailed
        | Phase::UpToDate
        | Phase::Installed(_)
        | Phase::Opened(_) => return None,
    };
    Some(line)
}

/// The value of the Privacy group's "Network" row. `automatic` is the switch; `None` for a run
/// with no updater, or for a copy something else updates.
#[must_use]
pub fn network(status: Option<&Status>, automatic: bool) -> &'static str {
    match status {
        Some(s) if s.channel != Some(Channel::Managed) => {
            if automatic {
                "Only to check for updates"
            } else {
                "Only when you check for updates"
            }
        }
        Some(_) | None => "None \u{b7} works fully offline",
    }
}

/// The notification for a new version, shown once per version.
#[must_use]
pub fn notice(version: Version) -> Notice {
    Notice {
        summary: format!("Device Center {version} is available"),
        body: "Open Device Center to update.".to_owned(),
    }
}
