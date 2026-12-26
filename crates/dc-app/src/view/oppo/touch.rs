//! An OPPO-family device's Touch Controls page and its More row (gap G142; design/mock/index.html
//! `pageOppoTouch`, `oxMore`, scenes `oppo-touch…`, approved 2026-12-21 by the coordinator, under
//! the owner's delegation): what each gesture of each earbud does.
//!
//! Which gestures a model has, which actions it offers and which of them this app sends come from
//! dc-api (`OppoModel::gestures`, [`dc_api::oppo::offered`], [`dc_api::oppo::changes`]). A gesture
//! none of whose actions is sent is a value without a control. A chip is on only when the earbuds
//! confirmed that action (rule A5), and one change waits at a time.

use dc_api::oppo::{
    Gesture, GestureAction, OppoGestures, OppoModel, OppoSetting, Side, changes, changes_gesture,
    offered,
};
use dc_api::{DeviceSnapshot, Setting};
use dc_core::{Reading, WriteState};

use super::{
    BY_NAME_READ_ONLY, CONFIRMED_NOTE, Ctx, EARLIER_NOTE, READING_NOTE, by_name, drawn_model,
    no_value_line, refused_write, stale, unconfirmed,
};
use crate::view::device::{can_write, link_is_connected};
use crate::view::galaxy::WriteLine;
use crate::view::skeleton::reading_in_flight;
use crate::view::sony_touch::{Chip, NOT_CONNECTED, OFF_NOTE};
use crate::view::time::Now;
use crate::writes::Writes;

/// The page's title and the More row's: the Sony page's.
pub const TITLE: &str = crate::view::sony_touch::TITLE;
/// The width of a row's value skeleton.
pub const SKELETON: f32 = 110.0;

/// A gesture's title.
pub fn gesture_title(gesture: Gesture) -> &'static str {
    match gesture {
        Gesture::SingleTap => "Single tap",
        Gesture::DoubleTap => "Double tap",
        Gesture::TripleTap => "Triple tap",
        Gesture::LongPress => "Touch and hold",
    }
}

/// An earbud's group title.
pub fn side_title(side: Side) -> &'static str {
    match side {
        Side::Left => "Left earbud",
        Side::Right => "Right earbud",
    }
}

/// An action's label (the mock's `TAP_ACTS`, with "Game mode"). `None` for a byte this app has no
/// name for.
pub fn action_label(action: GestureAction) -> Option<&'static str> {
    match action {
        GestureAction::None => Some("Nothing"),
        GestureAction::PlayPause => Some("Play or pause"),
        GestureAction::VoiceAssistant => Some("Voice assistant"),
        GestureAction::PreviousTrack => Some("Previous track"),
        GestureAction::NextTrack => Some("Next track"),
        GestureAction::NoiseControlCycle => Some("Noise control"),
        GestureAction::VolumeUp => Some("Volume up"),
        GestureAction::VolumeDown => Some("Volume down"),
        GestureAction::GameMode => Some("Game mode"),
        GestureAction::Unknown(_) => None,
    }
}

/// An action's words: its label, or "unrecognised value (0x0D)".
fn action_words(action: GestureAction) -> String {
    match (action_label(action), action) {
        (Some(label), _) => label.to_owned(),
        (None, GestureAction::Unknown(raw)) => format!("unrecognised value (0x{raw:02X})"),
        (
            None,
            GestureAction::None
            | GestureAction::PlayPause
            | GestureAction::VoiceAssistant
            | GestureAction::PreviousTrack
            | GestureAction::NextTrack
            | GestureAction::NoiseControlCycle
            | GestureAction::VolumeUp
            | GestureAction::VolumeDown
            | GestureAction::GameMode,
        ) => String::new(),
    }
}

/// The Touch Controls page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TouchPage {
    /// Left, then right.
    pub sides: [SideGroup; 2],
    /// The footnote under the right earbud's group.
    pub note: Option<String>,
}

/// One earbud's group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SideGroup {
    /// "Left earbud" or "Right earbud".
    pub title: &'static str,
    /// The gestures the model has.
    pub rows: Vec<GestureRow>,
}

/// One gesture of one earbud.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GestureRow {
    /// The gesture's title.
    pub title: &'static str,
    /// What the row holds.
    pub body: Body,
}

/// What a gesture's row holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    /// The read is in flight.
    Reading,
    /// No value: why, with a dash.
    Dash(String),
    /// The action the earbuds reported, on a gesture this app only reads, and why it is only read
    /// where the page's footnote does not say it.
    Value {
        /// The action.
        value: String,
        /// The line under the title.
        line: Option<String>,
    },
    /// The actions to choose from.
    Chips(Chips),
}

/// The actions of one gesture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chips {
    /// The earbud.
    pub side: Side,
    /// The gesture.
    pub gesture: Gesture,
    /// The actions this app sends, in the model's order, then the reported one if it is another.
    pub chips: Vec<Chip<GestureAction>>,
    /// The chips' accessible names, which tell the gestures apart.
    pub names: Vec<String>,
    /// Whether a click is accepted.
    pub enabled: bool,
    /// The earbuds reported an action this app has no name for, or one it cannot set again.
    pub notice: Option<String>,
    /// The line about a write.
    pub line: WriteLine,
    /// What "Try again" sends, when the line offers it.
    pub retry: Option<Setting>,
}

impl Chips {
    /// The write a click on chip `index` makes. `None` for a chip that cannot be used or is on.
    pub fn write(&self, index: usize) -> Option<Setting> {
        if !self.enabled {
            return None;
        }
        let action = self.chips.get(index).filter(|c| !c.on)?.value;
        Some(setting(self.side, self.gesture, action))
    }
}

fn setting(side: Side, gesture: Gesture, action: GestureAction) -> Setting {
    Setting::Oppo(OppoSetting::Gesture(side, gesture, action))
}

/// The gestures `model` has and this app reads, in [`Gesture::ALL`] order.
fn gestures_of(model: &OppoModel) -> Vec<Gesture> {
    if model.gestures_not_ported() {
        return Vec::new();
    }
    let Some(row) = model.gestures() else {
        return Vec::new();
    };
    Gesture::ALL.into_iter().filter(|g| row.has(*g)).collect()
}

/// Whether the device's page has the Touch Controls row and page.
pub fn has_page(s: &DeviceSnapshot) -> bool {
    drawn_model(s).is_some_and(|(model, _)| !gestures_of(model).is_empty())
}

/// The gestures' readings, for the pages that date their values.
pub fn readings(s: &DeviceSnapshot) -> Option<&OppoGestures> {
    has_page(s)
        .then(|| s.oppo.as_ref().map(|o| &o.gestures))
        .flatten()
}

/// The More row's line: the gestures the page has, or that the device is not connected. `None` for
/// a device without the page.
pub fn row_sub(s: &DeviceSnapshot) -> Option<String> {
    let (model, _) = drawn_model(s)?;
    let gestures = gestures_of(model);
    if gestures.is_empty() {
        return None;
    }
    if !link_is_connected(s) {
        return Some(NOT_CONNECTED.to_owned());
    }
    let mut line = gestures
        .into_iter()
        .map(|g| gesture_title(g).to_lowercase())
        .collect::<Vec<_>>()
        .join(", ");
    if let Some(first) = line.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    Some(line)
}

/// The Touch Controls page of `s`, or `None` for a device without it ([`has_page`]).
pub fn page(s: &DeviceSnapshot, writes: &Writes, now: &Now) -> Option<TouchPage> {
    let (model, brand) = drawn_model(s)?;
    let gestures = gestures_of(model);
    if gestures.is_empty() {
        return None;
    }
    let o = s.oppo.as_ref()?;
    let ctx = Ctx::of(s, model, brand, writes, o);
    let group = |side| SideGroup {
        title: side_title(side),
        rows: gestures
            .iter()
            .map(|g| GestureRow {
                title: gesture_title(*g),
                body: body(&ctx, side, *g, o.gestures.get(side, *g), now),
            })
            .collect(),
    };
    let sides = [group(Side::Left), group(Side::Right)];
    let any_stale = o.gestures.all().any(|(_, _, r)| stale(r));
    let note = note(&ctx, &sides, any_stale);
    Some(TouchPage { sides, note })
}

/// The page's footnote.
fn note(ctx: &Ctx<'_>, sides: &[SideGroup; 2], any_stale: bool) -> Option<String> {
    if !link_is_connected(ctx.s) {
        return Some(OFF_NOTE.to_owned());
    }
    let has = |f: fn(&Body) -> bool| sides.iter().flat_map(|g| &g.rows).any(|r| f(&r.body));
    if has(|b| matches!(b, Body::Reading)) {
        return Some(READING_NOTE.to_owned());
    }
    if ctx.by_name_only_read {
        return Some(BY_NAME_READ_ONLY.to_owned());
    }
    if any_stale {
        return Some(EARLIER_NOTE.to_owned());
    }
    if has(|b| matches!(b, Body::Chips(_))) {
        return Some(match dc_api::oppo::gestures_not_tried(ctx.model) {
            Some(new) => format!("{CONFIRMED_NOTE} {new}"),
            None => CONFIRMED_NOTE.to_owned(),
        });
    }
    if !has(|b| matches!(b, Body::Value { .. })) {
        return None;
    }
    Some(if ctx.model.is_unconfirmed() {
        unconfirmed::note(ctx.model, ctx.brand)
    } else {
        format!(
            "Device Center only shows the gestures of this model. Change them in the {} app.",
            ctx.brand
        )
    })
}

fn body(
    ctx: &Ctx<'_>,
    side: Side,
    gesture: Gesture,
    r: &Reading<WriteState<GestureAction>>,
    now: &Now,
) -> Body {
    if !link_is_connected(ctx.s) {
        return Body::Dash(NOT_CONNECTED.to_owned());
    }
    if reading_in_flight(ctx.s, r, now) {
        return Body::Reading;
    }
    let Reading::Value { value, .. } = r else {
        return Body::Dash(no_value_line(ctx.s, r));
    };
    let shown = *value.shown();
    if ctx.by_name_only_read {
        return Body::Value {
            value: capital(&action_words(shown)),
            line: None,
        };
    }
    if !changes_gesture(ctx.model, side, gesture) {
        // The footnote says why unless the earbuds' other gestures can be changed: then this one
        // is a hold that only steps through noise control (`Hold::NoiseCycle`).
        let others = gestures_of(ctx.model)
            .into_iter()
            .any(|g| changes_gesture(ctx.model, side, g));
        return Body::Value {
            value: capital(&action_words(shown)),
            line: others.then(|| {
                format!(
                    "Read only: Device Center does not change this gesture on these earbuds. Change it in the {} app.",
                    ctx.brand
                )
            }),
        };
    }
    Body::Chips(chips(ctx, (side, gesture), r, value))
}

/// `text` with a capital letter first.
fn capital(text: &str) -> String {
    let mut out = text.to_owned();
    if let Some(first) = out.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    out
}

fn chips(
    ctx: &Ctx<'_>,
    (side, gesture): (Side, Gesture),
    r: &Reading<WriteState<GestureAction>>,
    value: &WriteState<GestureAction>,
) -> Chips {
    let shown = *value.shown();
    let asked = match value {
        WriteState::Pending { requested, .. } => Some(*requested),
        WriteState::Confirmed(_) | WriteState::NotConfirmed { .. } => None,
    };
    let mut actions: Vec<GestureAction> = offered(ctx.model, gesture)
        .into_iter()
        .filter(|a| changes(ctx.model, OppoSetting::Gesture(side, gesture, *a)))
        .collect();
    let settable = actions.contains(&shown);
    // A named action this app does not send is still what the earbuds reported: its chip is added
    // at the end, so it is shown (voice assistant, whose byte the sources dispute).
    if !settable && action_label(shown).is_some() {
        actions.push(shown);
    }
    let chips: Vec<Chip<GestureAction>> = actions
        .into_iter()
        .filter_map(|a| {
            Some(Chip {
                value: a,
                label: action_label(a)?,
                on: a == shown,
                pending: asked == Some(a) && a != shown,
            })
        })
        .collect();
    let title = gesture_title(gesture);
    let names = chips
        .iter()
        .map(|c| {
            format!(
                "{}, {}: {}",
                side_title(side),
                title.to_lowercase(),
                c.label
            )
        })
        .collect();
    // Only the name says which model they are, and the model of that name has no such action: dc-api
    // changes nothing on it then.
    let odd = by_name(ctx.s) && !offered(ctx.model, gesture).contains(&shown);
    let notice = match action_label(shown) {
        Some(_) | None if odd => Some(format!(
            "{title}: {}. It can be changed once the earbuds say which model they are.",
            action_words(shown)
        )),
        None => Some(format!(
            "{title}: {}. No option is selected.",
            action_words(shown)
        )),
        Some(label) if !settable => Some(format!(
            "Device Center cannot set {label} on these earbuds. After a change, set it again in the {} app.",
            ctx.brand
        )),
        Some(_) => None,
    };
    let enabled = ctx.free && can_write(ctx.s, r) && !odd;
    let (line, retry) = write_line(ctx, (side, gesture), value, enabled);
    Chips {
        side,
        gesture,
        chips,
        names,
        enabled,
        notice,
        line,
        retry,
    }
}

/// The line under the chips about a write, and what its "Try again" sends.
fn write_line(
    ctx: &Ctx<'_>,
    (side, gesture): (Side, Gesture),
    value: &WriteState<GestureAction>,
    enabled: bool,
) -> (WriteLine, Option<Setting>) {
    let name = &ctx.name;
    let refused = refused_write(
        ctx.s,
        ctx.writes,
        |o| matches!(o, OppoSetting::Gesture(s, g, _) if (*s, *g) == (side, gesture)),
    );
    refused.unwrap_or_else(|| match value {
        WriteState::Pending { .. } => (
            WriteLine::Waiting(format!("Waiting for {name} to confirm\u{2026}")),
            None,
        ),
        WriteState::NotConfirmed {
            requested,
            last_confirmed,
        } => (
            WriteLine::NotConfirmed {
                text: format!(
                    "{name} did not confirm the change. Still {}.",
                    action_words(*last_confirmed)
                ),
            },
            enabled.then_some(setting(side, gesture, *requested)),
        ),
        WriteState::Confirmed(_) => (WriteLine::None, None),
    })
}

#[cfg(test)]
mod tests;
