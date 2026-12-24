//! The Microphone page (design/mock/index.html `pageMicrophone`, New features 2, approved
//! 2026-12-05; `mic-keep-os` approved by the coordinator 2026-12-05). Pure: the sound system's
//! last reading, the write waiting for it, and the one it did not confirm.
//!
//! The sound system confirms every change (rule A5): a switch keeps its old value while a write
//! waits ("Waiting for the sound system to confirm…"), and after one it did not confirm the old
//! value stays with a red line and "Try again".

use dc_api::DeviceSnapshot;
use dc_api::desktop::DesktopError;
use dc_api::desktop::mic::{Keep, MicReading, Quality};
use dc_core::LinkState;

/// The first group's title.
pub const GROUP: &str = "Microphone";
/// The second group's title.
pub const KEEP_GROUP: &str = "When an app wants the microphone";
/// The first row: what the link carries now.
pub const SOUND_NOW: &str = "Sound now";
/// The mute row's title.
pub const MUTE_TITLE: &str = "Mute microphone";
/// The mute row's line.
pub const MUTE_SUB: &str = "Apps on this computer hear silence from this headset.";
/// The mute row's line while music quality is kept.
pub const MUTE_KEPT: &str = "The headset microphone is off while music quality is kept.";
/// The keep row's title.
pub const KEEP_TITLE: &str = "Keep music quality";
/// The keep row's line.
pub const KEEP_SUB: &str =
    "Apps use another microphone of this computer. The headset does not switch to call quality.";
/// The second group's footnote.
pub const KEEP_NOTE: &str =
    "This changes this computer only. Phones connected to the headset are not affected.";
/// The line while a write waits.
pub const WAITING: &str = "Waiting for the sound system to confirm\u{2026}";
/// Both rows while not connected.
pub const NOT_CONNECTED: &str = "Not connected";
/// The footnote while not connected.
pub const NOT_CONNECTED_NOTE: &str = "The microphone can be changed while the device is connected.";
/// `mic-os`: the mute row.
pub const NOT_ON_THIS_SYSTEM: &str =
    "This computer's sound system does not let Device Center change it.";
/// `mic-os` on Linux: the keep row.
pub const NEEDS_WIREPLUMBER: &str = "Needs WirePlumber. This computer uses PulseAudio.";
/// `mic-keep-os`: the keep row on Windows.
pub const KEEP_NOT_ON_WINDOWS: &str =
    "Windows does not let apps choose the microphone for other apps.";
/// `mic-keep-nomic`: the banner's bold part.
pub const NO_OTHER_MIC: &str = "This computer has no other microphone.";
/// `mic-keep-nomic`: the rest.
pub const NO_OTHER_MIC_REST: &str = "Apps hear nothing from you while music quality is kept.";
/// Not in the mock (gap G117): no reading yet.
pub const READING: &str = "Reading the sound system\u{2026}";
/// Not in the mock (gap G117): the sound system did not answer.
pub const NO_ANSWER: &str = "The sound system did not answer.";
/// Not in the mock (gap G117): the sound system lists no microphone for this headset.
pub const NOT_LISTED: &str = "The sound system does not list a microphone for this headset.";

/// The "More" row.
pub const ROW_TITLE: &str = "Microphone";

/// A control of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    /// Mute microphone.
    Mute,
    /// Keep music quality.
    Keep,
}

/// A write the sound system has not answered: the control, and the value asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Waiting {
    /// The control.
    pub control: Control,
    /// The value asked for.
    pub to: bool,
}

/// A write the sound system did not confirm: the control and the value it still has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotConfirmed {
    /// The control.
    pub control: Control,
    /// The value it still has.
    pub still: bool,
}

/// What the app knows of the microphone, for one page.
#[derive(Debug, Clone, Copy)]
pub struct MicState<'a> {
    /// The sound system's last reading, while it is current; `None` before one.
    pub reading: Option<&'a Result<MicReading, DesktopError>>,
    /// The write waiting for the sound system.
    pub waiting: Option<Waiting>,
    /// The last write it did not confirm.
    pub not_confirmed: Option<NotConfirmed>,
}

/// A row's control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ctl {
    /// A switch: its confirmed value, and whether a write waits.
    Switch {
        /// The confirmed value.
        on: bool,
        /// A write waits: the switch takes no click.
        waiting: bool,
    },
    /// A dash: nothing can be changed.
    Dash,
}

/// A row: title, line and control.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The title.
    pub title: &'static str,
    /// The line under it.
    pub sub: &'static str,
    /// Its control.
    pub ctl: Ctl,
}

/// A status line under a group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// The words.
    pub text: &'static str,
    /// For a write not confirmed: red, with "Try again", which asks for this value again.
    /// `None`: grey with a spinner, a write waits.
    pub again: Option<bool>,
}

/// What the page draws.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MicPage {
    /// Two rows with a dash under "Microphone", and a footnote when there is one (not connected,
    /// not read yet, not on this system).
    Dashes {
        /// The mute row's line.
        mute: &'static str,
        /// The keep row's line.
        keep: &'static str,
        /// The footnote.
        note: Option<&'static str>,
    },
    /// The page.
    Rows(Box<MicRows>),
}

/// The page's two groups.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MicRows {
    /// "Sound now": its value ("Music quality", "Call quality") and line.
    pub sound: (&'static str, &'static str),
    /// Mute microphone.
    pub mute: Row,
    /// The line under the first group.
    pub mute_line: Option<Line>,
    /// Keep music quality.
    pub keep: Row,
    /// The line under the second group.
    pub keep_line: Option<Line>,
    /// `mic-keep-nomic`: Keep music quality is on and there is no other microphone.
    pub no_other_mic: bool,
}

/// The page of `device`.
pub fn mic_page(device: &DeviceSnapshot, state: MicState<'_>) -> MicPage {
    if !matches!(device.link, LinkState::Connected { .. }) {
        return MicPage::Dashes {
            mute: NOT_CONNECTED,
            keep: NOT_CONNECTED,
            note: Some(NOT_CONNECTED_NOTE),
        };
    }
    let reading = match state.reading {
        None => return dashes(READING),
        Some(Err(error)) => return unavailable(error),
        Some(Ok(reading)) => reading,
    };
    let kept = reading.keep == Keep::On;
    let headset = reading.headsets.get(&device.id);
    let Some(headset) = headset.copied().map(Some).or(kept.then_some(None)) else {
        return dashes(NOT_LISTED);
    };
    let sound = match headset.map(|h| h.quality) {
        Some(Quality::Call) => (
            "Call quality",
            "An app is using the headset microphone, so music sounds worse.",
        ),
        Some(Quality::Music) | None if kept => ("Music quality", "The headset microphone is off."),
        Some(Quality::Music) | None => ("Music quality", "No app is using the headset microphone."),
    };
    let waiting = |c: Control| state.waiting.filter(|w| w.control == c);
    let failed = |c: Control| state.not_confirmed.filter(|n| n.control == c);
    // Kept, and in call quality all the same (the headset was set to it): its microphone is on.
    let off = kept && headset.is_none_or(|h| h.quality == Quality::Music);
    let (mute, mute_line) = match headset {
        Some(h) if !off => (
            Row {
                title: MUTE_TITLE,
                sub: MUTE_SUB,
                ctl: Ctl::Switch {
                    on: h.muted,
                    waiting: waiting(Control::Mute).is_some(),
                },
            },
            line(waiting(Control::Mute), failed(Control::Mute), mute_failed),
        ),
        Some(_) | None => (
            Row {
                title: MUTE_TITLE,
                sub: MUTE_KEPT,
                ctl: Ctl::Dash,
            },
            None,
        ),
    };
    let keep = match reading.keep {
        Keep::NotOnThisSystem => Row {
            title: KEEP_TITLE,
            sub: KEEP_NOT_ON_WINDOWS,
            ctl: Ctl::Dash,
        },
        Keep::NoOtherMic => Row {
            title: KEEP_TITLE,
            sub: crate::view::music::MAC_NO_OTHER,
            ctl: Ctl::Dash,
        },
        Keep::On | Keep::Off => Row {
            title: KEEP_TITLE,
            sub: KEEP_SUB,
            ctl: Ctl::Switch {
                on: kept,
                waiting: waiting(Control::Keep).is_some(),
            },
        },
    };
    MicPage::Rows(Box::new(MicRows {
        sound,
        mute,
        mute_line,
        keep,
        keep_line: keep_line(state, kept),
        no_other_mic: kept && !reading.other_mic,
    }))
}

fn dashes(line: &'static str) -> MicPage {
    MicPage::Dashes {
        mute: line,
        keep: line,
        note: None,
    }
}

/// `mic-os`, or the sound system's silence.
fn unavailable(error: &DesktopError) -> MicPage {
    match error {
        // Linux without WirePlumber 0.5.
        DesktopError::NoService => MicPage::Dashes {
            mute: NOT_ON_THIS_SYSTEM,
            keep: NEEDS_WIREPLUMBER,
            note: None,
        },
        // No backend: a system the app does not ship for, or a run with none (a replay).
        DesktopError::NotOnThisSystem => dashes(NOT_ON_THIS_SYSTEM),
        DesktopError::NoBus(_)
        | DesktopError::Refused(_)
        | DesktopError::Blocked
        | DesktopError::Io(_) => dashes(NO_ANSWER),
    }
}

/// The line under the Keep music quality switch, which is at `kept`.
pub(crate) fn keep_line(state: MicState<'_>, kept: bool) -> Option<Line> {
    line(
        state.waiting.filter(|w| w.control == Control::Keep),
        // Asked again while it is on (to end call quality): "still switches" would be false.
        state
            .not_confirmed
            .filter(|n| n.control == Control::Keep && (n.still || !kept)),
        keep_failed,
    )
}

/// The line under a group: waiting, or not confirmed (which says what the control still is).
fn line(
    waiting: Option<Waiting>,
    failed: Option<NotConfirmed>,
    words: fn(bool) -> &'static str,
) -> Option<Line> {
    match (waiting, failed) {
        (Some(_), _) => Some(Line {
            text: WAITING,
            again: None,
        }),
        (None, Some(n)) => Some(Line {
            text: words(n.still),
            again: Some(!n.still),
        }),
        (None, None) => None,
    }
}

fn mute_failed(still_muted: bool) -> &'static str {
    if still_muted {
        "The sound system did not unmute the microphone. It is still muted."
    } else {
        "The sound system did not mute the microphone. It is still on."
    }
}

fn keep_failed(still_kept: bool) -> &'static str {
    if still_kept {
        "The sound system did not accept the change. Music quality is still kept."
    } else {
        "The sound system did not accept the change. The headset still switches to call quality."
    }
}

/// Whether the device's page has the Microphone row: the pages that draw settings (a Galaxy
/// device's, and a Sony v1 device's).
pub fn has_page(device: &DeviceSnapshot) -> bool {
    crate::view::galaxy::is_galaxy(device) || crate::view::device::generic_pages(device)
}

/// Whether apps hear nothing from the headset because music quality is kept.
fn is_off(reading: &MicReading, device: &DeviceSnapshot) -> bool {
    reading.keep == Keep::On
        && reading
            .headsets
            .get(&device.id)
            .is_none_or(|h| h.quality == Quality::Music || h.muted)
}

/// The "More" row's line (mock `fRows`).
pub fn row_sub(device: &DeviceSnapshot, state: MicState<'_>) -> &'static str {
    if !matches!(device.link, LinkState::Connected { .. }) {
        return NOT_CONNECTED;
    }
    match state.reading {
        None => READING,
        Some(Err(DesktopError::NoService | DesktopError::NotOnThisSystem)) => {
            "Not available on this computer"
        }
        Some(Err(
            DesktopError::NoBus(_)
            | DesktopError::Refused(_)
            | DesktopError::Blocked
            | DesktopError::Io(_),
        )) => NO_ANSWER,
        Some(Ok(r)) if is_off(r, device) => "Off \u{b7} keeps music quality",
        Some(Ok(r)) => match r.headsets.get(&device.id) {
            None => NOT_LISTED,
            Some(h) if h.muted => "Muted",
            Some(h) => match h.quality {
                Quality::Call => "In use \u{b7} call quality",
                Quality::Music => "Not in use",
            },
        },
    }
}

/// The tray text menu's microphone line of a headset (mock `fMenuMic`, G118).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrayMic {
    /// The sound system reads it muted: the line is "Unmute microphone".
    pub muted: bool,
    /// It can be clicked: read, and no change waits.
    pub enabled: bool,
}

/// The line "Mute microphone" or "Unmute microphone".
#[must_use]
pub const fn tray_label(muted: bool) -> &'static str {
    if muted {
        "Unmute microphone"
    } else {
        "Mute microphone"
    }
}

/// The tray line of `device`, or `None` where the mock leaves it out (not connected, no
/// Microphone page, the sound system cannot change it, music quality kept, not listed). Before a
/// reading, or after one that failed, it is greyed out and says "Mute microphone": nothing is
/// claimed.
pub fn tray_line(device: &DeviceSnapshot, state: MicState<'_>) -> Option<TrayMic> {
    if !matches!(device.link, LinkState::Connected { .. }) || !has_page(device) {
        return None;
    }
    let unknown = Some(TrayMic {
        muted: false,
        enabled: false,
    });
    match state.reading {
        Some(Err(DesktopError::NoService | DesktopError::NotOnThisSystem)) => None,
        None
        | Some(Err(
            DesktopError::NoBus(_)
            | DesktopError::Refused(_)
            | DesktopError::Blocked
            | DesktopError::Io(_),
        )) => unknown,
        // In call quality all the same, the line "In call quality: …" is there instead.
        Some(Ok(r)) if r.keep == Keep::On => None,
        Some(Ok(r)) => r.headsets.get(&device.id).map(|h| TrayMic {
            muted: h.muted,
            enabled: state.waiting.is_none(),
        }),
    }
}

#[cfg(test)]
mod tests;
