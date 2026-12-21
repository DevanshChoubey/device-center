//! Find my earbuds on an OPPO-family device's pages (gap G142; design/mock/index.html `oxFindRow`,
//! `oxBanner`, `oxFindDialog`, scenes `oppo-find…`, approved 2026-12-21 by the coordinator, under
//! the owner's delegation): the row, the banner with Stop on each page of the device, and the
//! dialog's words.
//!
//! Only a model an owner line names is offered it ([`dc_api::oppo::find_refusal`]). The earbuds
//! answer a command and report no ringing state, so no text says that they ring (rule A1). This app
//! does not read whether they are worn, and the dialog says so.

use dc_api::oppo::{FindAction, OppoSetting, find_refusal};
use dc_api::{ApiError, DeviceSnapshot, FIND_EFFECT, Setting};

use super::drawn_model;
use crate::finds::Ring;
use crate::view::device::{display_name, link_is_connected, stop_sound_name};
use crate::view::headphones::BannerTone;
use crate::view::time::{Now, clock_time};

/// The row's title.
pub const TITLE: &str = "Find My Buds\u{2026}";
/// The button that stops the sound.
pub const STOP: &str = "Stop";
/// The dialog's button that starts it.
pub const PLAY: &str = "Play Sound";
/// The dialog's paragraph, in runs: text and whether it is bold.
pub const BODY: [(&str, bool); 3] = [
    ("The buds will play a loud sound until you stop it. ", false),
    ("Take them out of your ears first.", true),
    (
        " Device Center cannot tell whether they are in your ears.",
        false,
    ),
];
/// The "Plays on" fact: the command has no side, so both ring (`docs/oppo-id-audit.md`).
pub const PLAYS_ON: &str = "Left and right bud";
/// The "Effect" fact: the sentence the confirmation is made for.
pub const EFFECT: &str = FIND_EFFECT;
const IDLE_SUB: &str = "Plays a loud sound from the buds";
const OFF_SUB: &str = "Connect first to play a sound";

/// What stops the sound.
pub const STOP_SETTING: Setting = Setting::Oppo(OppoSetting::Find(FindAction::Stop));

/// Whether `s` is a device this app rings.
pub fn offered(s: &DeviceSnapshot) -> bool {
    drawn_model(s).is_some_and(|(model, _)| find_refusal(model).is_none())
}

/// The dialog's title.
pub fn dialog_title(s: &DeviceSnapshot) -> String {
    format!("Play a sound on {}?", display_name(s))
}

/// The accessible name of a Stop button.
pub fn stop_name(s: &DeviceSnapshot) -> String {
    stop_sound_name(s)
}

/// What is at the right of the row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// The row opens the dialog.
    Open,
    /// Nothing can be asked: not connected.
    Off,
    /// A command waits: a spinner with these words.
    Busy(&'static str),
    /// The Stop button.
    Stop,
}

/// The row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The line under the title.
    pub sub: String,
    /// What is at its right.
    pub end: End,
    /// The line under the row: why the last start was refused.
    pub refused: Option<String>,
}

/// The row of `s`, or `None` for a device this app does not ring.
pub fn row(
    s: &DeviceSnapshot,
    ring: Option<Ring>,
    refusal: Option<&ApiError>,
    now: &Now,
) -> Option<Row> {
    if !offered(s) {
        return None;
    }
    if !link_is_connected(s) {
        return Some(Row {
            sub: OFF_SUB.to_owned(),
            end: End::Off,
            refused: None,
        });
    }
    let started = |at| format!("Sound started at {}", clock_time(at, &now.tz));
    let (sub, end) = match ring {
        None => (IDLE_SUB.to_owned(), End::Open),
        Some(Ring::Starting) => (IDLE_SUB.to_owned(), End::Busy("Starting\u{2026}")),
        Some(Ring::Started(at)) => (started(at), End::Stop),
        Some(Ring::Stopping(at)) => (
            at.map_or_else(|| "They may still be ringing".to_owned(), started),
            End::Busy("Stopping\u{2026}"),
        ),
        Some(Ring::StartNotConfirmed) => ("They may or may not be ringing".to_owned(), End::Stop),
        Some(Ring::StopNotConfirmed | Ring::LinkLost) => {
            ("They may still be ringing".to_owned(), End::Stop)
        }
    };
    let refused = refusal
        .filter(|_| ring.is_none())
        .map(|e| format!("No sound was played: {e}."));
    Some(Row { sub, end, refused })
}

/// The banner on each page of the device while its earbuds may be ringing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Banner {
    /// Its tone.
    pub tone: BannerTone,
    /// The words in bold.
    pub bold: String,
    /// The rest.
    pub rest: String,
    /// Whether it has the Stop button.
    pub stop: bool,
}

/// The banner of `s`; `None` while nothing is known to be playing (a start that waits has the row's
/// spinner).
pub fn banner(s: &DeviceSnapshot, ring: Option<Ring>, now: &Now) -> Option<Banner> {
    let ring = ring?;
    let name = display_name(s);
    let make = |tone, bold: String, rest: String, stop| {
        Some(Banner {
            tone,
            bold,
            rest,
            stop,
        })
    };
    let may_still = || "The earbuds may still be ringing.".to_owned();
    if !link_is_connected(s) {
        return make(
            BannerTone::Err,
            may_still(),
            "The connection was lost while the sound was playing. Device Center can stop it once they connect again.".to_owned(),
            false,
        );
    }
    match ring {
        Ring::Starting => None,
        Ring::Started(at) => make(
            BannerTone::Info,
            "The earbuds should be ringing.".to_owned(),
            format!(
                "{name} accepted the sound at {}. Press Stop when you have found them.",
                clock_time(at, &now.tz)
            ),
            true,
        ),
        Ring::Stopping(_) => make(
            BannerTone::Info,
            "Stopping the sound\u{2026}".to_owned(),
            format!("Waiting for {name} to confirm."),
            // It can be pressed again at any time.
            true,
        ),
        Ring::StopNotConfirmed => make(
            BannerTone::Err,
            format!("{name} did not confirm the stop."),
            "They may still be ringing. Keep them out of your ears.".to_owned(),
            true,
        ),
        Ring::StartNotConfirmed => make(
            BannerTone::Err,
            format!("{name} did not confirm the sound."),
            "They may or may not be ringing. Keep them out of your ears. Device Center does not send it again by itself.".to_owned(),
            true,
        ),
        Ring::LinkLost => make(
            BannerTone::Err,
            may_still(),
            "The connection was lost while the sound was playing. Keep them out of your ears and press Stop.".to_owned(),
            true,
        ),
    }
}

#[cfg(test)]
mod tests;
