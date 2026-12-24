//! Music quality (design/mock/music-quality.js, NOTES.md "Music quality", approved 2026-12-24 by
//! the coordinator, under the owner's delegation): what a headset's page, its Home card and the
//! tray say while its sound is in call quality, and the switch on its page. Pure, from the sound
//! system's last reading ([`MicState`]).
//!
//! Call quality is said only while the sound system reads it now (rule A1); in music quality, or
//! while nothing is known, there is nothing to say.

use dc_api::DeviceSnapshot;
use dc_api::desktop::DesktopError;
use dc_api::desktop::mic::{ENDS_CALL_QUALITY, HELD_BY_THE_APP, Keep, MicReading, Quality};
use dc_api::desktop::notify::Notice;
use dc_api::is_audio;
use dc_core::LinkState;

use super::microphone::{
    Control, KEEP_SUB, KEEP_TITLE, Line, MicState, NO_ANSWER, READING, WAITING, keep_line,
};

/// The banner's bold part.
pub const NOW: &str = "The sound is in call quality now.";
/// The dash's line on a Mac with no other microphone.
pub const MAC_NO_OTHER: &str = "This Mac has no other microphone to use instead.";
/// The switch's footnote on a Mac.
pub const MAC_NOTE: &str = "On a Mac this works while Device Center is running.";

/// What the system can do, which its readings do not say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct System {
    /// Asking again ends call quality that is there although music quality is kept (Linux).
    pub ends_call: bool,
    /// Music quality is kept only while the app runs (a Mac).
    pub held_by_app: bool,
}

/// This computer's.
pub const THIS_SYSTEM: System = System {
    ends_call: ENDS_CALL_QUALITY,
    held_by_app: HELD_BY_THE_APP,
};

/// The one button: each asks for Keep music quality.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fix {
    /// Keep music quality.
    Keep,
    /// The same, with a question first: there is no other microphone.
    Ask,
    /// It is kept already, and the headset is put back on it.
    Back,
    /// The last change was not confirmed.
    Again,
}

impl Fix {
    /// The button's words.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Keep => KEEP_TITLE,
            Self::Ask => "Keep music quality\u{2026}",
            Self::Back => "Back to music quality",
            Self::Again => "Try again",
        }
    }
}

impl Fix {
    /// The button's accessible name on the page or card of `device`.
    #[must_use]
    pub fn name_for(self, device: &str) -> String {
        format!("{} for {device}", self.label())
    }
}

/// What is said while the sound of a headset is in call quality.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Call {
    /// The banner's bold part.
    pub bold: &'static str,
    /// The rest of the banner.
    pub rest: &'static str,
    /// The last change was not confirmed: the banner is red.
    pub failed: bool,
    /// The card's line.
    pub card: &'static str,
    /// The tray's line.
    pub tray: &'static str,
    /// The button, and whether the tray's line can be clicked.
    pub fix: Option<Fix>,
}

const USED: &str = "In call quality: microphone in use";
const THOUGH: &str = "In call quality, though music is kept";
const PLAIN: &str = "In call quality";
const KEEP: &str = "In call quality: keep music quality";

const fn said(
    rest: &'static str,
    card: &'static str,
    tray: &'static str,
    fix: Option<Fix>,
) -> Call {
    Call {
        bold: NOW,
        rest,
        failed: false,
        card,
        tray,
        fix,
    }
}

/// The sound of `device`, if it is in call quality now.
#[must_use]
pub fn call(device: &DeviceSnapshot, state: MicState<'_>, system: System) -> Option<Call> {
    if !connected(device) {
        return None;
    }
    let reading = state.reading?.as_ref().ok()?;
    if reading.headsets.get(&device.id)?.quality != Quality::Call {
        return None;
    }
    let keep_waits = state.waiting.is_some_and(|w| w.control == Control::Keep);
    if keep_waits {
        return Some(said(
            WAITING,
            "In call quality. Waiting for the sound system\u{2026}",
            KEEP,
            None,
        ));
    }
    let can = match reading.keep {
        Keep::Off => true,
        Keep::On => system.ends_call,
        Keep::NoOtherMic | Keep::NotOnThisSystem => false,
    };
    let failed = state
        .not_confirmed
        .is_some_and(|n| n.control == Control::Keep && !n.still);
    if failed && can {
        return Some(Call {
            bold: "The sound system did not accept the change.",
            rest: "The sound is still in call quality.",
            failed: true,
            card: "Not changed: still in call quality",
            tray: KEEP,
            fix: Some(Fix::Again),
        });
    }
    Some(said_now(reading, system))
}

/// What `reading` says of a headset in call quality, with no change in flight.
fn said_now(reading: &MicReading, system: System) -> Call {
    match (reading.keep, reading.other_mic) {
        (Keep::Off, true) => said(
            "An app is using the headset microphone, so music sounds worse. With Keep music \
             quality, apps use another microphone of this computer.",
            USED,
            KEEP,
            Some(Fix::Keep),
        ),
        (Keep::Off, false) => said(
            "An app is using the headset microphone, so music sounds worse. This computer has no \
             other microphone: with Keep music quality, apps hear nothing from you.",
            USED,
            "In call quality: keep music quality\u{2026}",
            Some(Fix::Ask),
        ),
        (Keep::On, _) if system.ends_call => said(
            "The headset is set to use its microphone, although music quality is kept.",
            THOUGH,
            "In call quality: back to music quality",
            Some(Fix::Back),
        ),
        (Keep::On, _) => said(
            "An app chose the headset microphone itself. Choose another microphone in that app.",
            THOUGH,
            PLAIN,
            None,
        ),
        (Keep::NoOtherMic, _) => said(
            "An app is using the headset microphone, so music sounds worse. This Mac has no other \
             microphone to use instead.",
            USED,
            PLAIN,
            None,
        ),
        (Keep::NotOnThisSystem, _) => said(
            // Where Windows lists them: docs/music-quality.md, "Windows".
            "An app is using the headset microphone, so music sounds worse. Windows does not let \
             Device Center change that. Your microphones are listed in Settings > System > Sound > \
             Input.",
            USED,
            PLAIN,
            None,
        ),
    }
}

/// The switch on a headset's page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Switch {
    /// Its line.
    pub sub: &'static str,
    /// Its confirmed value and whether a change waits; `None` is a dash.
    pub on: Option<(bool, bool)>,
    /// The line under it.
    pub line: Option<Line>,
    /// Kept, and this computer has no other microphone: apps hear nothing.
    pub silent: bool,
    /// The footnote.
    pub note: Option<&'static str>,
}

/// The switch of `device`, or `None` where there is none: not connected, not headphones, a
/// system that cannot do it, or no microphone listed for it.
#[must_use]
pub fn switch(device: &DeviceSnapshot, state: MicState<'_>, system: System) -> Option<Switch> {
    if !connected(device) {
        return None;
    }
    let dash = |sub| Switch {
        sub,
        on: None,
        line: None,
        silent: false,
        note: None,
    };
    let reading = match state.reading {
        None => return Some(dash(READING)),
        Some(Err(DesktopError::NoService | DesktopError::NotOnThisSystem)) => return None,
        Some(Err(
            DesktopError::NoBus(_)
            | DesktopError::Refused(_)
            | DesktopError::Blocked
            | DesktopError::Io(_),
        )) => return Some(dash(NO_ANSWER)),
        Some(Ok(reading)) => reading,
    };
    let listed = reading.headsets.contains_key(&device.id);
    let note = system.held_by_app.then_some(MAC_NOTE);
    let kept = match reading.keep {
        Keep::NotOnThisSystem => return None,
        // Kept, WirePlumber lists no microphone for a headset.
        Keep::On => true,
        Keep::Off | Keep::NoOtherMic if !listed => return None,
        Keep::Off => false,
        Keep::NoOtherMic => {
            return Some(Switch {
                note,
                ..dash(MAC_NO_OTHER)
            });
        }
    };
    let waits = state.waiting.is_some_and(|w| w.control == Control::Keep);
    Some(Switch {
        sub: KEEP_SUB,
        on: Some((kept, waits)),
        line: keep_line(state, kept),
        silent: is_silent(reading),
        note,
    })
}

/// Whether apps have no microphone at all: music quality is kept and there is no other one.
#[must_use]
pub fn is_silent(reading: &MicReading) -> bool {
    reading.keep == Keep::On && !reading.other_mic
}

/// Whether turning it on must be asked about first: apps would have no microphone.
#[must_use]
pub fn must_ask(reading: Option<&Result<MicReading, DesktopError>>) -> bool {
    matches!(reading, Some(Ok(r)) if r.keep == Keep::Off && !r.other_mic)
}

/// The notification when the other microphone went away while music quality is kept.
#[must_use]
pub fn silent_notice() -> Notice {
    Notice {
        summary: "Apps have no microphone now".to_owned(),
        body:
            "Music quality is kept, and this computer has no other microphone any more. Turn off \
               Keep music quality to use the headset's."
                .to_owned(),
    }
}

/// Whether music quality is about `device`: connected headphones or earbuds.
#[must_use]
pub fn connected(device: &DeviceSnapshot) -> bool {
    is_audio(device) && matches!(device.link, LinkState::Connected { .. })
}

#[cfg(test)]
mod tests;
