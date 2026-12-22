//! The Sound correction page (design/mock/index.html `pageSound`, scenes "Sound correction
//! (proposed)"; approved 2026-12-22 by the coordinator under the owner's delegation, without the
//! `sound-graphic` scene). Pure: the last reading, the change waiting, and what did not happen.
//!
//! This computer does the correction; the device confirms nothing, so "on" is what the sound
//! system shows, and the page always says it is not a setting of the headphones.

use dc_api::DeviceSnapshot;
use dc_api::desktop::DesktopError;
use dc_api::desktop::soundfix::service::{Chosen, Reading, Running};
use dc_core::LinkState;

use crate::paint::svg::Art;
use crate::view::device::{art_of, display_name};

/// The page's title, the group's title and the "More" row.
pub const TITLE: &str = "Sound correction";
/// The switch row.
pub const SWITCH_TITLE: &str = "Correct the sound";
/// Its line while off.
pub const OFF_SUB: &str =
    "Turning it on makes the sound quieter, so the correction can never clip.";
/// Its line while on.
pub const ON_SUB: &str = "Running in this computer's sound system.";
/// The level row.
pub const LEVEL_TITLE: &str = "Level";
/// Its line: the warning before turning off.
pub const LEVEL_SUB: &str = "Lowered so nothing can clip. Turning it off makes the sound louder, \
                             back up over about a second.";
/// The row while the headphones are away.
pub const WAITING_TITLE: &str = "Waiting for the headphones";
/// The button of the waiting row and of the not-running banner.
pub const TURN_OFF: &str = "Turn off";
/// The profile group.
pub const PROFILE_GROUP: &str = "Profile";
/// The row with no profile.
pub const NO_PROFILE: &str = "No profile yet";
/// The button that picks another imported profile.
pub const CHANGE: &str = "Change\u{2026}";
/// The import row.
pub const IMPORT_TITLE: &str = "Import profile\u{2026}";
/// Its line.
pub const IMPORT_SUB: &str = "A ParametricEQ.txt file you downloaded, for example from AutoEq. \
                              Device Center includes no profiles and downloads nothing.";
/// Its button.
pub const CHOOSE_FILE: &str = "Choose file\u{2026}";
/// The line while turning on.
pub const TURNING_ON: &str = "Waiting for PipeWire to show it running\u{2026}";
/// The line while turning off.
pub const TURNING_OFF: &str = "Bringing the level back up\u{2026}";
/// Turned on and not shown running.
pub const NOT_CONFIRMED: &str =
    "PipeWire did not show it running, so it was removed. Nothing changed.";
/// Turned off and not shown removed.
pub const NOT_REMOVED: &str = "PipeWire did not show it removed. It may still be on.";
/// Turned on and not answered (not a scene of the mock).
pub const NO_ANSWER: &str = "The sound system did not answer.";
/// No file chooser (not a scene of the mock).
pub const NO_CHOOSER: &str =
    "This desktop has no file chooser. Import it with the dcx command: dcx soundfix import.";

/// The switch row's line when nothing can be switched.
pub const NOT_ON_THIS_SYSTEM: &str = "Not available on this system yet.";
/// Without `WirePlumber` 0.5.
pub const NEEDS_WIREPLUMBER: &str = "Needs PipeWire with WirePlumber 0.5 or newer.";
/// No reading yet.
pub const READING: &str = "Reading the sound system\u{2026}";
/// The device is not connected.
pub const NOT_CONNECTED: &str = "Not connected";
/// `EasyEffects` runs.
pub const EASY_EFFECTS: &str = "EasyEffects is running and already changes what you hear. Close \
                                it, or import the profile into EasyEffects instead.";
/// No profile chosen.
pub const IMPORT_FIRST: &str = "Import a profile first.";
/// Off, with a profile.
pub const READY: &str = "An equalizer made for your headphone model, run by this computer.";

/// What the last change or import came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    /// A profile was imported.
    Imported(Chosen),
    /// A file was not imported, and why.
    NotImported(String),
    /// No file chooser.
    NoChooser,
    /// Turned on, not shown running, removed.
    NotConfirmed,
    /// Turning on was refused, and why.
    Refused(String),
    /// Turning on (`true`) or off was not answered or not confirmed.
    NotDone(bool),
}

/// What the app knows, for one page.
#[derive(Debug, Clone, Copy)]
pub struct State<'a> {
    /// The last reading, while it is current.
    pub reading: Option<&'a Result<Reading, DesktopError>>,
    /// The value a change waiting for its answer asks for.
    pub waiting: Option<bool>,
    /// The file chooser is open.
    pub choosing: bool,
    /// What the last change or import came to.
    pub notice: Option<&'a Notice>,
}

/// The switch row's control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ctl {
    /// A switch: its confirmed value, and whether a change waits.
    Switch {
        /// The confirmed value.
        on: bool,
        /// A change waits: it takes no click.
        waiting: bool,
    },
    /// Nothing can be switched.
    Dash,
}

/// A banner above the groups.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Banner {
    /// A warning (else information).
    pub warn: bool,
    /// The bold part.
    pub bold: String,
    /// The rest.
    pub rest: String,
    /// It has a "Turn off" button.
    pub turn_off: bool,
}

/// The status line under the first group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// The words.
    pub text: String,
    /// For a failure: "Try again" asks for this value. `None` while waiting.
    pub again: Option<bool>,
}

/// The first group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Head {
    /// The headphones left while it is on: a row with "Turn off".
    Waiting(String),
    /// The switch row, its status line, and the level row while on.
    Switch {
        /// The row's line.
        sub: String,
        /// Its control.
        ctl: Ctl,
        /// The status line.
        line: Option<Line>,
        /// "6.5 dB quieter".
        level: Option<String>,
    },
}

/// The profile group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profiles {
    /// The device's profile: name and "10 filters".
    pub chosen: Option<(String, String)>,
    /// The imported profiles "Change…" offers.
    pub others: Vec<String>,
    /// The file chooser is open: its button takes no click.
    pub choosing: bool,
    /// The note that says who does the correction.
    pub note: String,
}

/// What the page draws.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// Banners, in order.
    pub banners: Vec<Banner>,
    /// The first group.
    pub head: Head,
    /// The profile group.
    pub profiles: Option<Profiles>,
}

fn connected(device: &DeviceSnapshot) -> bool {
    matches!(device.link, LinkState::Connected { .. })
}

fn filters(n: usize) -> String {
    if n == 1 {
        "1 filter".to_owned()
    } else {
        format!("{n} filters")
    }
}

/// "6.5 dB quieter" from a preamp in thousandths of a dB (0 or less), rounded up to a tenth, so
/// the page never says less than what was taken off.
fn quieter(preamp: i64) -> String {
    let tenths = preamp.unsigned_abs().div_ceil(100);
    format!("{}.{} dB quieter", tenths / 10, tenths % 10)
}

fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    let first: String = chars
        .next()
        .into_iter()
        .flat_map(char::to_uppercase)
        .collect();
    format!("{first}{}.", chars.as_str().trim_end_matches('.'))
}

fn dash(sub: &str) -> Head {
    Head::Switch {
        sub: sub.to_owned(),
        ctl: Ctl::Dash,
        line: None,
        level: None,
    }
}

fn import_banner(notice: Option<&Notice>) -> Option<Banner> {
    let banner = |warn, bold: String, rest: String| Banner {
        warn,
        bold,
        rest,
        turn_off: false,
    };
    match notice? {
        Notice::Imported(p) => Some(banner(
            false,
            format!("Imported \u{201c}{}\u{201d}.", p.name),
            format!("{}.", filters(p.filters)),
        )),
        Notice::NotImported(why) => Some(banner(true, "Not imported.".to_owned(), sentence(why))),
        Notice::NoChooser => Some(banner(
            true,
            "Not imported.".to_owned(),
            NO_CHOOSER.to_owned(),
        )),
        Notice::NotConfirmed | Notice::Refused(_) | Notice::NotDone(_) => None,
    }
}

fn failed_line(notice: Option<&Notice>) -> Option<Line> {
    let line = |text: String, again| {
        Some(Line {
            text,
            again: Some(again),
        })
    };
    match notice? {
        Notice::NotConfirmed => line(NOT_CONFIRMED.to_owned(), true),
        Notice::Refused(why) => line(sentence(why), true),
        Notice::NotDone(true) => line(NO_ANSWER.to_owned(), true),
        Notice::NotDone(false) => line(NOT_REMOVED.to_owned(), false),
        Notice::Imported(_) | Notice::NotImported(_) | Notice::NoChooser => None,
    }
}

/// The first group, and the warnings it comes with (added to `banners`).
fn head(
    device: &DeviceSnapshot,
    reading: &Reading,
    state: State<'_>,
    banners: &mut Vec<Banner>,
) -> Head {
    let on = matches!(reading.running, Running::On { .. });
    let line = match state.waiting {
        Some(to) => Some(Line {
            text: if to { TURNING_ON } else { TURNING_OFF }.to_owned(),
            again: None,
        }),
        None => failed_line(state.notice),
    };
    let away = reading.running == Running::Waiting || (on && !connected(device));
    if away {
        Head::Waiting(format!(
            "{} is not connected to this computer's sound. Nothing is changed now. It applies \
             again when they return.",
            display_name(device)
        ))
    } else if !reading.smart_filters {
        dash(NEEDS_WIREPLUMBER)
    } else if reading.easy_effects && matches!(reading.running, Running::Off | Running::Stopped) {
        dash(EASY_EFFECTS)
    } else if !connected(device) || !reading.connected {
        dash(NOT_CONNECTED)
    } else if let Running::Elsewhere(name) = &reading.running {
        dash(&format!(
            "On for {}. Turn it off there first.",
            name.as_deref().unwrap_or("other headphones")
        ))
    } else if reading.chosen.is_none() {
        dash(IMPORT_FIRST)
    } else {
        let warn = |bold: &str, rest: &str, turn_off| Banner {
            warn: true,
            bold: bold.to_owned(),
            rest: rest.to_owned(),
            turn_off,
        };
        match reading.running {
            Running::NotRunning => banners.push(warn(
                "Started, but PipeWire does not show it running.",
                "Turn it off, then try again.",
                true,
            )),
            Running::Stopped => banners.push(warn(
                "It stopped on its own.",
                "The sound is not corrected.",
                false,
            )),
            Running::On { .. } if reading.easy_effects => banners.push(warn(
                "EasyEffects is running too,",
                "so the sound is changed twice. Turn one of them off.",
                false,
            )),
            Running::On { .. } | Running::Off | Running::Waiting | Running::Elsewhere(_) => {}
        }
        Head::Switch {
            sub: if on { ON_SUB } else { OFF_SUB }.to_owned(),
            ctl: Ctl::Switch {
                on,
                waiting: state.waiting.is_some(),
            },
            line,
            level: match reading.running {
                Running::On { preamp } => Some(quieter(preamp)),
                Running::Off
                | Running::Stopped
                | Running::Waiting
                | Running::NotRunning
                | Running::Elsewhere(_) => None,
            },
        }
    }
}

/// The page of `device`.
#[must_use]
pub fn page(device: &DeviceSnapshot, state: State<'_>) -> Page {
    let mut banners: Vec<Banner> = import_banner(state.notice).into_iter().collect();
    let bare = |head| Page {
        banners: banners.clone(),
        head,
        profiles: None,
    };
    let reading = match state.reading {
        None => return bare(dash(READING)),
        Some(Err(DesktopError::NotOnThisSystem)) => return bare(dash(NOT_ON_THIS_SYSTEM)),
        Some(Err(_)) => return bare(dash(NO_ANSWER)),
        Some(Ok(reading)) => reading,
    };
    let profiles = Profiles {
        chosen: reading
            .chosen
            .as_ref()
            .map(|c| (c.name.clone(), filters(c.filters))),
        others: reading
            .profiles
            .iter()
            .filter(|p| reading.chosen.as_ref().is_none_or(|c| c.name != **p))
            .cloned()
            .collect(),
        choosing: state.choosing,
        note: format!(
            "This computer changes what it plays to {}. It is not a setting of the headphones, \
             so a phone or another computer does not get it. It stays on when you close Device \
             Center, until you turn it off or log out.",
            display_name(device)
        ),
    };
    let head = head(device, reading, state, &mut banners);
    Page {
        banners,
        head,
        profiles: Some(profiles),
    }
}

/// Whether the device's page has the "Sound correction" row: headphones and earbuds, whoever
/// made them. Sound correction works on what this computer plays, so it needs nothing of the
/// device; the row says when the sound system has no output for it.
#[must_use]
pub fn has_row(device: &DeviceSnapshot) -> bool {
    matches!(art_of(device), Art::Headphones | Art::Earbuds)
}

/// The "More" row's line (mock `scSub`).
#[must_use]
pub fn row_sub(device: &DeviceSnapshot, state: State<'_>) -> &'static str {
    let reading = match state.reading {
        Some(Err(DesktopError::NotOnThisSystem)) => return "Not available on this computer",
        Some(Ok(r)) if !r.smart_filters => return "Not available on this computer",
        Some(Ok(r)) => Some(r),
        Some(Err(_)) => return NO_ANSWER,
        None => None,
    };
    let on = reading.is_some_and(|r| matches!(r.running, Running::On { .. } | Running::Waiting));
    if !connected(device) {
        return if on { WAITING_TITLE } else { NOT_CONNECTED };
    }
    let Some(reading) = reading else {
        return READING;
    };
    match (state.waiting, &reading.running) {
        (Some(true), _) => "Turning on\u{2026}",
        (Some(false), _) => "Turning off\u{2026}",
        (None, Running::Waiting) => WAITING_TITLE,
        (None, Running::NotRunning) => "Started, but not running",
        (None, Running::On { .. }) => "On \u{b7} done by this computer",
        (None, Running::Off | Running::Stopped | Running::Elsewhere(_)) => "Off",
    }
}

#[cfg(test)]
mod tests;
