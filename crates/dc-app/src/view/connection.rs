//! The Connection page's "Sound codec" group and the Connection row (design/mock/index.html
//! `pageFConn` and `codecSub`, New features 6, approved 2026-12-05; G121 approved by the
//! coordinator 2026-12-06). Pure: the sound system's last reading, the switch waiting for it,
//! and the one it did not confirm.
//!
//! The sound system confirms every switch (rule A5): the chips keep the confirmed codec while a
//! switch waits ("Waiting for the sound system to switch to …"), and after one it did not
//! confirm, the codec it reads after the failure stays with a red line and "Try again".
//!
//! The page's "Connected devices" and "Address" groups are [`devices`] (G123).

use std::borrow::Cow;

use dc_api::DeviceSnapshot;
use dc_api::desktop::DesktopError;
use dc_api::desktop::codec::{CodecReading, Link, Offer};
use dc_core::LinkState;

/// The More row's title, and the page's.
pub const ROW_TITLE: &str = "Connection";
/// The group's title.
pub const GROUP: &str = "Sound codec";
/// The row's title.
pub const CODEC: &str = "Codec";
/// Not connected: the row's line and the More row's.
pub const NOT_CONNECTED: &str = "Not connected";
/// `codec-os`: the row's line.
pub const NOT_ON_THIS_SYSTEM: &str =
    "This system chooses the codec and does not let apps read or change it.";
/// `codec-os`: the More row's line.
pub const ROW_NOT_ON_THIS_SYSTEM: &str = "Not available on this computer";
/// `codec-call`: the row's line.
pub const IN_CALL: &str = "Call quality is in use. The music codec can be changed after the call.";
/// `codec`: the row's line over the chips.
pub const CHOOSE: &str = "Music stops for a moment when it changes.";
/// `codec`: the group's footnote.
pub const NOTE: &str = "Only codecs that both the device and this computer offer are listed.";
/// `codec-reading` (G121).
pub const READING: &str = "Reading the sound system\u{2026}";
/// `codec-noanswer` (G121).
pub const NO_ANSWER: &str = "The sound system did not answer.";
/// `codec-notlisted` (G121).
pub const NOT_LISTED: &str = "The sound system does not list this headset.";
/// `codec-best` (G121): the chip of the codec the sound system ranks first, while it is not
/// the one in use.
pub const BEST: &str = "Best available";
/// `codec-off` (G121 (d)): the More row's line while the headset has no audio (the sound
/// system's profile "Off").
pub const ROW_OFF: &str = "Off";

/// What the app knows of the codec, for one page.
#[derive(Debug, Clone, Copy)]
pub struct CodecState<'a> {
    /// The sound system's last reading, while it is current; `None` before one.
    pub reading: Option<&'a Result<CodecReading, DesktopError>>,
    /// The switch waiting for the sound system.
    pub waiting: Option<&'a Offer>,
    /// The codec of the last switch it did not confirm.
    pub not_confirmed: Option<&'a Offer>,
}

/// One chip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chip {
    /// Its label ("LDAC", "Best available").
    pub label: Cow<'static, str>,
    /// The codec in use, as read.
    pub on: bool,
    /// The switch waits for this one.
    pub pending: bool,
    /// What a click asks for.
    pub offer: Offer,
}

/// The line under the row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecLine {
    /// The words.
    pub text: String,
    /// For a switch not confirmed: red, with "Try again", which asks for this codec again.
    /// `None`: grey with a spinner, a switch waits.
    pub again: Option<Offer>,
}

/// The Codec row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodecRow {
    /// A dash, with this line.
    Dash(&'static str),
    /// A value that cannot be changed now (`codec-call`), with this line.
    Value {
        /// The line.
        sub: &'static str,
        /// The value.
        value: Cow<'static, str>,
    },
    /// The chips (`codec`, `codec-wait`, `codec-refused`), and the line under the row.
    Chips {
        /// The chips, the sound system's first choice first.
        chips: Vec<Chip>,
        /// A switch waits: no chip takes a click.
        waiting: bool,
        /// Waiting, or not confirmed.
        line: Option<CodecLine>,
    },
}

/// The "Sound codec" group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecPage {
    /// The Codec row.
    pub row: CodecRow,
    /// The group's footnote.
    pub note: Option<&'static str>,
}

fn label(offer: &Offer) -> Cow<'static, str> {
    match offer {
        Offer::Named(codec) => Cow::Owned(codec.label().to_owned()),
        Offer::Best => Cow::Borrowed(BEST),
    }
}

fn dash(line: &'static str) -> CodecPage {
    CodecPage {
        row: CodecRow::Dash(line),
        note: None,
    }
}

/// The group of `device`.
pub fn codec_page(device: &DeviceSnapshot, state: CodecState<'_>) -> CodecPage {
    if !matches!(device.link, LinkState::Connected { .. }) {
        return dash(NOT_CONNECTED);
    }
    let reading = match state.reading {
        None => return dash(READING),
        Some(Err(error)) => return dash(unavailable(error)),
        Some(Ok(reading)) => reading,
    };
    let Some(headset) = reading.headsets.get(&device.id) else {
        return dash(NOT_LISTED);
    };
    let now = match &headset.link {
        Link::Call(codec) => {
            return CodecPage {
                row: CodecRow::Value {
                    sub: IN_CALL,
                    value: Cow::Owned(codec.label().to_owned()),
                },
                note: None,
            };
        }
        Link::Music(codec) => Some(codec),
        Link::Off => None,
    };
    let chips = headset
        .offered
        .iter()
        .map(|offer| Chip {
            label: label(offer),
            on: matches!((offer, now), (Offer::Named(c), Some(n)) if c == n),
            pending: state.waiting == Some(offer),
            offer: offer.clone(),
        })
        .collect();
    let line = match (state.waiting, state.not_confirmed, now) {
        (Some(to), _, _) => Some(CodecLine {
            text: format!(
                "Waiting for the sound system to switch to {}\u{2026}",
                label(to)
            ),
            again: None,
        }),
        (None, Some(to), Some(still)) => Some(CodecLine {
            text: format!(
                "The sound system did not switch. Still on {}.",
                still.label()
            ),
            again: Some(to.clone()),
        }),
        // Not confirmed while the headset has no audio: nothing to say it is still on.
        (None, Some(to), None) => Some(CodecLine {
            text: "The sound system did not switch.".to_owned(),
            again: Some(to.clone()),
        }),
        (None, None, _) => None,
    };
    CodecPage {
        row: CodecRow::Chips {
            chips,
            waiting: state.waiting.is_some(),
            line,
        },
        note: Some(NOTE),
    }
}

/// `codec-os`, or the sound system's silence.
fn unavailable(error: &DesktopError) -> &'static str {
    match error {
        // No backend (Windows, macOS, a replay), or no PipeWire tools.
        DesktopError::NotOnThisSystem | DesktopError::NoService => NOT_ON_THIS_SYSTEM,
        DesktopError::NoBus(_)
        | DesktopError::Refused(_)
        | DesktopError::Blocked
        | DesktopError::Io(_) => NO_ANSWER,
    }
}

/// Whether the device has the Connection row and page, which show the codec: a Galaxy or Sony v1 device, and a
/// Sony v2 one.
pub fn has_codec(device: &DeviceSnapshot) -> bool {
    crate::view::microphone::has_page(device) || crate::view::brands::sonyv2::has_page(device)
}

/// The More row's line (mock `codecSub`).
pub fn row_sub(device: &DeviceSnapshot, state: CodecState<'_>) -> Cow<'static, str> {
    if !matches!(device.link, LinkState::Connected { .. }) {
        return Cow::Borrowed(NOT_CONNECTED);
    }
    match state.reading {
        None => Cow::Borrowed(READING),
        Some(Err(DesktopError::NoService | DesktopError::NotOnThisSystem)) => {
            Cow::Borrowed(ROW_NOT_ON_THIS_SYSTEM)
        }
        Some(Err(
            DesktopError::NoBus(_)
            | DesktopError::Refused(_)
            | DesktopError::Blocked
            | DesktopError::Io(_),
        )) => Cow::Borrowed(NO_ANSWER),
        Some(Ok(r)) => match r.headsets.get(&device.id).map(|h| &h.link) {
            None => Cow::Borrowed(NOT_LISTED),
            Some(Link::Music(codec) | Link::Call(codec)) => Cow::Owned(codec.label().to_owned()),
            Some(Link::Off) => Cow::Borrowed(ROW_OFF),
        },
    }
}

pub mod devices;

#[cfg(test)]
mod tests;
