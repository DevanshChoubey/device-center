//! The Ear Detection page of a Galaxy device, and of `AirPods` and Beats that say where their
//! earbuds are (design/mock/brands/airpods.js `airpods-pause`) (design/mock/index.html `pageFEar`, New features 3,
//! approved 2026-12-05; the left, both and nothing-playing lines approved by the coordinator
//! 2026-12-05). Pure: what the earbuds report now, what the last pause did, and the app's two
//! switches.
//!
//! The line under "Pause when an earbud comes out" says where the earbuds are now, from current
//! wear readings only: a stale or unknown one says nothing (rule A1). "Music was paused at" is the
//! time the player confirmed it paused; "came out at" is when the earbud was read out.

use dc_api::airpods::Placement;
use dc_api::{DeviceSnapshot, WearState};
use dc_core::{Freshness, LinkState, Part, Reading, Timestamp};
use jiff::tz::TimeZone;

use crate::prefs::EarPrefs;
use crate::view::device::model_label;
use crate::view::time::clock_time;

/// The page's group title.
pub const GROUP: &str = "On this computer";
/// The first row's title.
pub const PAUSE_TITLE: &str = "Pause when an earbud comes out";
/// The second row's title.
pub const RESUME_TITLE: &str = "Resume when it goes back in";
/// The second row's line.
pub const RESUME_SUB: &str =
    "Only music that Device Center paused. Music you paused yourself stays paused.";
/// `ear-os`: the system has no way for an app to pause other players.
pub const NOT_ON_THIS_SYSTEM: &str = "This system does not let apps pause other players.";
/// The line while the earbuds are not connected.
pub const NOT_CONNECTED: &str = "Not connected";
/// Both earbuds read as in the ears.
pub const BOTH_IN: &str = "Both earbuds are in your ears.";
/// Both earbuds read as out of the ears.
const BOTH_OUT: &str = "Both earbuds are out.";
/// One earbud is out, of a pair that does not say which is which.
pub const ONE_OUT: &str = "One earbud is out.";
/// `ear-unknown`: no current reading says where an earbud is.
pub const UNKNOWN: &str =
    "The earbuds have not said whether they are worn. Nothing is paused until they do.";
/// The footnote while connected.
pub const NOTE_LIVE: &str = "A lost connection is never read as an earbud coming out.";
/// The footnote while not connected.
pub const NOTE_NOT_LIVE: &str = "Both settings are kept and work again when the earbuds connect.";
/// The row of "More" that opens the page.
pub const ROW_TITLE: &str = "Ear Detection";
/// The row's line.
pub const ROW_SUB: &str = "Pause when an earbud comes out";
/// The row's line on a model whose wear is not read.
pub const ROW_SUB_NOT_READ: &str = "Not read on this model";

/// What the last pause of a device did, while its earbuds are still out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The players were asked to pause; no answer yet.
    Pausing,
    /// Players paused, confirmed at this time.
    Paused {
        /// When the players read back as paused.
        at: Timestamp,
    },
    /// Nothing was playing.
    NothingPlaying,
    /// A player did not pause, or the players could not be reached (`ear-failed`).
    Failed {
        /// When the earbud was read out.
        out_at: Timestamp,
    },
}

/// What the page draws.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EarPage {
    /// `ear-os`: one row with [`NOT_ON_THIS_SYSTEM`] and a dash.
    NotOnThisSystem,
    /// `ear-model`: one row saying the model's wear is not read, and a dash.
    NotRead(String),
    /// The two switches.
    Rows(EarRows),
}

/// The two switches and what goes with them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EarRows {
    /// The line under the pause row.
    pub now: String,
    /// The pause switch.
    pub pause: bool,
    /// The resume switch: on only while both are on.
    pub resume: bool,
    /// Whether the resume switch takes a click (only while pause is on).
    pub resume_enabled: bool,
    /// The red line under the group (`ear-failed`).
    pub error: Option<String>,
    /// The footnote.
    pub note: &'static str,
}

/// Where an earbud is, from its current reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Worn {
    In,
    Out,
    Unknown,
}

fn worn(reading: &Reading<WearState>) -> Worn {
    let Reading::Value { value, freshness } = reading else {
        return Worn::Unknown;
    };
    match freshness {
        Freshness::Live { .. } | Freshness::Snapshot { .. } => {}
        Freshness::Stale { .. } => return Worn::Unknown,
    }
    match value {
        WearState::Wearing => Worn::In,
        WearState::Idle | WearState::Case | WearState::ClosedCase => Worn::Out,
        WearState::Disconnected | WearState::Unknown(_) => Worn::Unknown,
    }
}

fn placed(place: Placement) -> Worn {
    match place {
        Placement::InEar => Worn::In,
        Placement::OutOfEar | Placement::InCase => Worn::Out,
        Placement::NotConnected => Worn::Unknown,
    }
}

/// Where the earbuds of a device that does not say which is which are; both unknown without a
/// current reading.
fn unnamed(device: &DeviceSnapshot) -> Option<[Worn; 2]> {
    let reading = &device.airpods.as_ref()?.ear_detection;
    let Reading::Value { value, freshness } = reading else {
        return Some([Worn::Unknown; 2]);
    };
    Some(match freshness {
        Freshness::Live { .. } | Freshness::Snapshot { .. } => value.map(placed),
        Freshness::Stale { .. } => [Worn::Unknown; 2],
    })
}

/// Whether the model reports wear at all: some earbud's reading is not `Unsupported`.
pub fn reports_wear(device: &DeviceSnapshot) -> bool {
    let counted = device
        .airpods
        .as_ref()
        .is_some_and(|a| !matches!(a.ear_detection, Reading::Unsupported { .. }));
    counted
        || device.galaxy.as_ref().is_some_and(|g| {
            g.wear
                .iter()
                .any(|w| !matches!(w.reading, Reading::Unsupported { .. }))
        })
}

/// The line of the earbuds out, and whether all of them are known to be in the ears.
fn where_now(device: &DeviceSnapshot) -> (Option<&'static str>, bool) {
    if let Some(places) = unnamed(device) {
        let all_in = places == [Worn::In; 2];
        return match places.iter().filter(|p| **p == Worn::Out).count() {
            0 => (None, all_in),
            1 => (Some(ONE_OUT), false),
            2.. => (Some(BOTH_OUT), false),
        };
    }
    let wear = device.galaxy.as_ref().map_or_default(|g| g.wear.as_slice());
    let is_out = |part: Part| {
        wear.iter()
            .any(|w| w.part == part && worn(&w.reading) == Worn::Out)
    };
    let (left, right) = (is_out(Part::Left), is_out(Part::Right));
    let all_in = !wear.is_empty() && wear.iter().all(|w| worn(&w.reading) == Worn::In);
    ((left || right).then(|| out_line(left, right)), all_in)
}

/// The line naming the earbuds out: right, left or both.
fn out_line(left: bool, right: bool) -> &'static str {
    match (left, right) {
        (true, true) => BOTH_OUT,
        (true, false) => "Left earbud is out.",
        (false, true | false) => "Right earbud is out.",
    }
}

/// `ear-failed`'s line.
fn failed_line(out_at: Timestamp, tz: &TimeZone) -> String {
    format!(
        "The earbud came out at {}. The player did not pause, so the music may still be playing.",
        clock_time(out_at, tz)
    )
}

/// The page of `device`. `players_here`: `false` once the desktop said this system cannot pause
/// players. `outcome`: the device's last pause, while its earbuds are out.
pub fn ear_page(
    device: &DeviceSnapshot,
    players_here: bool,
    outcome: Option<Outcome>,
    prefs: EarPrefs,
    tz: &TimeZone,
) -> EarPage {
    if !players_here {
        return EarPage::NotOnThisSystem;
    }
    if !reports_wear(device) {
        return EarPage::NotRead(format!(
            "Device Center does not read when {} is worn.",
            model_label(device)
        ));
    }
    let live = matches!(device.link, LinkState::Connected { .. });
    let (out, all_in) = where_now(device);
    let now = if !live {
        NOT_CONNECTED.to_owned()
    } else if let Some(out) = out {
        match outcome {
            Some(Outcome::Paused { at }) => {
                format!("{out} Music was paused at {}.", clock_time(at, tz))
            }
            Some(Outcome::Pausing | Outcome::NothingPlaying | Outcome::Failed { .. }) | None => {
                out.to_owned()
            }
        }
    } else if all_in {
        BOTH_IN.to_owned()
    } else {
        UNKNOWN.to_owned()
    };
    let error = match outcome {
        Some(Outcome::Failed { out_at }) if live => Some(failed_line(out_at, tz)),
        Some(
            Outcome::Failed { .. }
            | Outcome::Pausing
            | Outcome::Paused { .. }
            | Outcome::NothingPlaying,
        )
        | None => None,
    };
    EarPage::Rows(EarRows {
        now,
        pause: prefs.pause,
        resume: prefs.pause && prefs.resume,
        resume_enabled: prefs.pause,
        error,
        note: if live { NOTE_LIVE } else { NOTE_NOT_LIVE },
    })
}

/// The line of the "More" row.
pub fn row_sub(device: &DeviceSnapshot) -> &'static str {
    if reports_wear(device) {
        ROW_SUB
    } else {
        ROW_SUB_NOT_READ
    }
}
