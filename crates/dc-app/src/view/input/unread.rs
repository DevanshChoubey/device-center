//! "Send" and "Keep in the mouse" (design/mock/try-it.js, approved 2026-12-26 by the coordinator, under the owner's delegation): the
//! rows of a device that never says how it is set, and the row that keeps what a mouse has. No egui.
//!
//! No value is ever marked as the one the device has. One is marked while it is chosen and being sent; afterwards the line says when it
//! was sent.

use dc_api::input_devices::{
    InputState, LiveLights, Sending, SentNote, Unread, UnreadOffer, has_live_lights,
    live_lights_line, not_tried_to_send, unread_line, unread_offers, unread_title, unread_value,
};

use super::{Banner, Shown, sentence, word};
use crate::view::time::{Now, clock_time};

/// The button that sends the chosen value.
pub const SEND: &str = "Send";
/// The title of the group that keeps.
pub const KEEP_TITLE: &str = "Keep in the mouse";
/// The button of its row, which only opens the dialog.
pub const KEEP: &str = "Keep\u{2026}";

/// What a row or the dialog asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnreadIntent {
    /// Send this once.
    Send(Sending),
    /// Open the dialog that asks before the mouse keeps what it has.
    AskKeep,
    /// The dialog was confirmed.
    Keep,
}

/// What the hub knows of a device.
#[derive(Debug, Clone, Copy, Default)]
pub struct UnreadState<'a> {
    /// What is on its way.
    pub waits: Option<Sending>,
    /// What did not go well, and why.
    pub failed: Option<(Sending, &'a str)>,
    /// What was sent last.
    pub last: Option<SentNote>,
    /// Whether the mouse can be told to keep what it has.
    pub can_keep: bool,
}

/// The line under a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnreadLine {
    /// Nothing to say.
    None,
    /// It is on its way.
    Waits(String),
    /// When it was sent, and that nobody knows more.
    Sent(String),
    /// It did not go well; `true` when it can be sent again.
    Failed(String, bool),
}

/// One thing that can be sent, as a `T`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnreadRow<T = Sending> {
    /// The group it is in.
    pub group: &'static str,
    /// Its title.
    pub title: &'static str,
    /// The line under it.
    pub sub: &'static str,
    /// The values, each with its text.
    pub values: Vec<(String, T)>,
    /// The one on its way, by its place.
    pub waits: Option<usize>,
    /// Whether anything can be sent now.
    pub enabled: bool,
    /// The line under the values.
    pub line: UnreadLine,
}

/// The rows of a device that never says how it is set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnreadPage<T = Sending> {
    /// What this is.
    pub banner: Banner,
    /// The rows, in the order they are drawn.
    pub rows: Vec<UnreadRow<T>>,
    /// The last line.
    pub footnote: String,
}

fn group_of(what: Unread) -> &'static str {
    match what {
        Unread::PollingRate => "Connection",
        Unread::Dpi => "Pointer",
        Unread::SleepAfter => "Power",
        Unread::DimAfter => "Lighting",
    }
}

/// The live "Rainbow" command only releases an override. Saving restores the animation itself.
pub(crate) fn onboard_line(lights: LiveLights) -> String {
    match lights {
        LiveLights::Rainbow => "rainbow on all zones".to_owned(),
        LiveLights::Colour { .. } => live_lights_line(lights),
    }
}

fn said(what: Sending) -> String {
    match what {
        Sending::Value(what, value) => unread_line(what, value),
        Sending::Lights(lights) => live_lights_line(lights),
        Sending::Onboard(lights) => onboard_line(lights),
        Sending::Keep => "what it has now is to be kept".to_owned(),
    }
}

fn line_of(
    state: UnreadState<'_>,
    ours: impl Fn(Sending) -> bool,
    now: &Now,
    it: &str,
) -> UnreadLine {
    if let Some(what) = state.waits.filter(|w| ours(*w)) {
        if let Sending::Onboard(lights) = what {
            return UnreadLine::Waits(format!(
                "Saving {} to the mouse\u{2026}",
                onboard_line(lights)
            ));
        }
        return UnreadLine::Waits(format!("Sending {}\u{2026}", said(what)));
    }
    if let Some((_, why)) = state.failed.filter(|(what, _)| ours(*what)) {
        return UnreadLine::Failed(sentence(why), true);
    }
    match state.last.filter(|note| ours(note.what)) {
        Some(note) => {
            let time = clock_time(note.at, &now.tz);
            let what = said(note.what);
            UnreadLine::Sent(match note.what {
                Sending::Value(..) | Sending::Lights(_) => {
                    format!("Sent at {time}: {what}. The {it} does not say whether it took it.")
                }
                Sending::Onboard(_) => {
                    format!("The mouse acknowledged the lighting save at {time} ({what}).")
                }
                Sending::Keep => format!(
                    "Sent at {time}. The {it} does not say whether it kept them: unplug it once and look."
                ),
            })
        }
        None => UnreadLine::None,
    }
}

/// Show only the last receipt for lighting, never a guessed current colour.
pub(crate) fn lighting_row(
    s: &Shown,
    state: UnreadState<'_>,
    busy: bool,
    now: &Now,
) -> Option<(bool, UnreadLine)> {
    if s.state == InputState::NoAccess || !has_live_lights(s) {
        return None;
    }
    let line = line_of(
        state,
        |w| matches!(w, Sending::Lights(_) | Sending::Onboard(_)),
        now,
        word(s),
    );
    Some((s.state == InputState::On && !busy, line))
}

fn row(offer: &UnreadOffer, state: UnreadState<'_>, on: bool, now: &Now, it: &str) -> UnreadRow {
    let (title, sub) = unread_title(offer.what);
    let values: Vec<_> = (offer.values.iter())
        .map(|v| (unread_value(offer.what, *v), Sending::Value(offer.what, *v)))
        .collect();
    let ours = |s: Sending| matches!(s, Sending::Value(what, _) if what == offer.what);
    UnreadRow {
        group: group_of(offer.what),
        title,
        sub,
        waits: values.iter().position(|v| Some(v.1) == state.waits),
        values,
        enabled: on && state.waits.is_none(),
        line: line_of(state, ours, now, it),
    }
}

/// The page, for a device that never says how it is set; `None` for every other one.
#[must_use]
pub fn unread_page(s: &Shown, state: UnreadState<'_>, now: &Now) -> Option<UnreadPage> {
    let offers = unread_offers(s);
    if offers.is_empty() || s.state == InputState::NoAccess {
        return None;
    }
    let (it, on) = (word(s), s.state == InputState::On);
    Some(UnreadPage {
        banner: Banner {
            warn: false,
            title: format!("This {it} never says how it is set."),
            text: format!(
                "Choose a value and send it. Device Center can't check whether the {it} took it, and shows no value as the one it \
                 has."
            ),
        },
        rows: offers.iter().map(|o| row(o, state, on, now, it)).collect(),
        footnote: format!(
            "There is no old value to put back, because the {it} does not tell it. {}",
            not_tried_to_send(s)
        ),
    })
}

/// The row that keeps what a mouse has: whether its button is there, and the line under it. `None` where nothing is to be kept.
#[must_use]
pub fn keep_row(s: &Shown, state: UnreadState<'_>, now: &Now) -> Option<(bool, UnreadLine)> {
    let can = state.can_keep && s.state == InputState::On;
    let line = line_of(state, |w| w == Sending::Keep, now, word(s));
    (can || line != UnreadLine::None).then_some((can && state.waits.is_none(), line))
}

/// What the row that keeps says under its title.
#[must_use]
pub fn keep_sub(s: &Shown) -> String {
    let it = word(s);
    format!(
        "This {it} forgets them when it is unplugged or switched off. Everything it has now is kept, also what another program set."
    )
}
