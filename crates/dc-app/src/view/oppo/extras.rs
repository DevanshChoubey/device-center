//! What an OPPO-family page has beside its approved rows (gap G142; design/mock/index.html
//! `oxCustom`, `oxHear`, `oxDevices`, scenes `oppo-extra…`, approved 2026-12-21 by the coordinator, under
//! the owner's delegation): the custom equalizer presets, the hearing profile switch and the devices
//! the earbuds list for dual connection. The devices are only read. The presets are listed here; a saved curve is
//! changed in [`super::curve`] (`docs/oppo-id-audit.md`, "Custom equalizer" and "Dual connection").
//!
//! The first two stand in "Sound" ([`super::sections`]), the devices in a group of their own. They
//! are drawn only while the link is connected, each from its own reading, so one that
//! is late never holds the rest of the page. A name is the device's text: control characters never
//! reach the screen as such (rule D5).

use std::fmt;

use dc_api::DeviceSnapshot;
use dc_api::oppo::{CustomPreset, Feature, Host, HostState, OppoReadings, curve_changeable};
use dc_core::Reading;

use super::{
    Control, Ctx, EARLIER_NOTE, bass_words, drawn_model, no_value_line, on_off_title, stale,
    switch_control, unconfirmed,
};
use crate::view::device::link_is_connected;
use crate::view::skeleton::reading_in_flight;
use crate::view::time::Now;
use crate::writes::Writes;

/// The hearing profile's row.
pub const HEARING_ROW: &str = "Hearing profile";
/// The line under the row's title.
pub const HEARING_SUB: &str = "Uses the hearing record saved on the earbuds";
/// The row over the custom equalizer presets, and the only one while there is no list or an empty one.
pub const CUSTOM_ROW: &str = "Custom presets";
/// The line of an empty list.
pub const NO_CUSTOM: &str = "The earbuds keep none.";
/// The group of the dual connection list, and its row while there is no list or an empty one.
pub const DEVICES_GROUP: &str = crate::view::connection::devices::GROUP;
/// The line of an empty list.
pub const NO_DEVICES: &str = "The earbuds list no device.";
/// The value of an empty list.
pub const NONE: &str = "None";
/// The value of the preset the earbuds say is selected.
pub const IN_USE: &str = "In use";
/// The value of any other preset.
pub const NOT_IN_USE: &str = "Not in use";
/// The line of the device asking for the list, which is this computer.
pub const THIS_COMPUTER: &str = "This computer";

/// One of the three: [`CUSTOM_ROW`], [`HEARING_ROW`] or [`DEVICES_GROUP`].
#[derive(Debug, Clone, PartialEq)]
pub struct Extra {
    /// What it is called.
    pub title: &'static str,
    /// Its rows.
    pub rows: Vec<ExtraRow>,
    /// The rows are the entries of a list, not one row that stands for it.
    pub entries: bool,
    /// What is said of all its rows.
    pub note: Option<String>,
}

/// One row of a group.
#[derive(Clone, PartialEq)]
pub enum ExtraRow {
    /// The read is in flight: the value is a skeleton this many points wide.
    Reading(&'static str, f32),
    /// A setting, as the page's others.
    Control(Control),
    /// A value the earbuds reported, with its name in their words.
    Item {
        /// The preset's or the device's name.
        name: String,
        /// The line under it.
        line: Option<String>,
        /// The value.
        value: String,
    },
    /// The title over the entries of a list, with the line under it.
    Heading(&'static str, Option<String>),
    /// A line under the row above it.
    Note(String),
}

impl ExtraRow {
    /// The title of a setting's row; `None` for an entry or a line.
    pub fn title(&self) -> Option<&'static str> {
        match self {
            Self::Reading(title, _) | Self::Heading(title, _) => Some(title),
            Self::Control(control) => Some(control.title()),
            Self::Item { .. } | Self::Note(_) => None,
        }
    }
}

impl fmt::Debug for ExtraRow {
    // The names are personal (rule D7): Debug prints none.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Reading(title, width) => {
                f.debug_tuple("Reading").field(title).field(width).finish()
            }
            Self::Control(control) => f.debug_tuple("Control").field(control).finish(),
            Self::Item { value, line, .. } => f
                .debug_struct("Item")
                .field("name", &"<redacted>")
                .field("line", line)
                .field("value", value)
                .finish(),
            Self::Heading(title, line) => {
                f.debug_tuple("Heading").field(title).field(line).finish()
            }
            Self::Note(line) => f.debug_tuple("Note").field(line).finish(),
        }
    }
}

/// What `s` has of the three, in the mock's order; none for a device without the OPPO page, while it is
/// not connected (the page's own rows say so), and for what the model does not have.
pub fn groups(s: &DeviceSnapshot, writes: &Writes, now: &Now) -> Vec<Extra> {
    let (Some((model, brand)), Some(o), true) =
        (drawn_model(s), s.oppo.as_ref(), link_is_connected(s))
    else {
        return Vec::new();
    };
    let ctx = Ctx::of(s, model, brand, writes, o);
    [
        custom(&ctx, o, now),
        hearing(&ctx, o, now),
        devices(&ctx, o, now),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn hearing(ctx: &Ctx<'_>, o: &OppoReadings, now: &Now) -> Option<Extra> {
    if !ctx.model.has(Feature::HearingProfile) {
        return None;
    }
    let r = unconfirmed::kept(ctx.model.is_unconfirmed(), &o.hearing_profile)?;
    let row = if reading_in_flight(ctx.s, r, now) {
        ExtraRow::Reading(HEARING_ROW, super::SWITCH_SKELETON)
    } else if let (true, Some(value)) = (ctx.by_name_only_read, r.value()) {
        ExtraRow::Control(Control::ReadOnly {
            title: HEARING_ROW,
            line: None,
            value: on_off_title(*value.shown()).to_owned(),
        })
    } else {
        let row = (Feature::HearingProfile, HEARING_ROW, Some(HEARING_SUB));
        ExtraRow::Control(switch_control(ctx, row, r))
    };
    Some(Extra {
        title: HEARING_ROW,
        rows: vec![row],
        entries: false,
        note: stale(r).then(|| EARLIER_NOTE.to_owned()),
    })
}

fn custom(ctx: &Ctx<'_>, o: &OppoReadings, now: &Now) -> Option<Extra> {
    if !ctx.model.has_custom_eq() {
        return None;
    }
    let changeable = ctx.model.has_custom_eq()
        && !ctx.by_name_only_read
        && o.custom_eq
            .value()
            .is_some_and(|list| list.iter().any(|p| curve_changeable(ctx.model, p)));
    let start = if changeable {
        "You can change a saved curve below; add or delete one"
    } else {
        "Device Center only shows custom presets. The numbers are the earbuds' own steps, not decibels. Change them"
    };
    let words = List {
        title: CUSTOM_ROW,
        empty: format!("{NO_CUSTOM} Save one in the {} app first.", ctx.brand),
        note: format!("{start} in the {} app.", ctx.brand),
    };
    list(ctx, &o.custom_eq, now, words, preset_row)
}

fn devices(ctx: &Ctx<'_>, o: &OppoReadings, now: &Now) -> Option<Extra> {
    if !ctx.model.has(Feature::DualConnection) {
        return None;
    }
    let words = List {
        title: DEVICES_GROUP,
        empty: NO_DEVICES.to_owned(),
        note: format!(
            "The list comes from the earbuds. Device Center only reads it. Change it in the {} app.",
            ctx.brand
        ),
    };
    list(ctx, &o.hosts, now, words, host_row)
}

/// What a list the earbuds keep is called.
struct List {
    title: &'static str,
    empty: String,
    note: String,
}

/// A list the earbuds keep: a row per entry, or one row that says why there is none.
fn list<T>(
    ctx: &Ctx<'_>,
    reading: &Reading<Vec<T>>,
    now: &Now,
    words: List,
    entry: fn(&T) -> ExtraRow,
) -> Option<Extra> {
    let r = unconfirmed::kept(ctx.model.is_unconfirmed(), reading)?;
    let one = |row| (vec![row], false, None);
    let (rows, entries, note) = match r {
        Reading::Value { value, .. } if value.is_empty() => one(ExtraRow::Item {
            name: words.title.to_owned(),
            line: Some(words.empty),
            value: NONE.to_owned(),
        }),
        Reading::Value { value, .. } => (value.iter().map(entry).collect(), true, Some(words.note)),
        Reading::Unsupported { .. } | Reading::Error(_) if reading_in_flight(ctx.s, r, now) => {
            one(ExtraRow::Reading(words.title, super::EQ_SKELETON))
        }
        Reading::Unsupported { .. } | Reading::Error(_) => one(ExtraRow::Control(Control::Dash {
            title: words.title,
            line: no_value_line(ctx.s, r),
        })),
    };
    Some(Extra {
        title: words.title,
        rows,
        entries,
        note: if stale(r) {
            Some(EARLIER_NOTE.to_owned())
        } else {
            note
        },
    })
}

/// The device's text on one line: a control character is drawn as the replacement character.
fn printable(text: &str, unnamed: &str) -> String {
    let shown = text.trim();
    if shown.is_empty() {
        return unnamed.to_owned();
    }
    shown
        .chars()
        .map(|c| if c.is_control() { '\u{fffd}' } else { c })
        .collect()
}

/// A custom preset: its bands in the earbuds' own steps, never as decibels.
fn preset_row(p: &CustomPreset) -> ExtraRow {
    let bands: Vec<String> = p
        .bands
        .iter()
        .map(|b| format!("{} Hz {}", b.hz, bass_words(b.gain)))
        .collect();
    ExtraRow::Item {
        name: printable(&p.name, &format!("Preset {}", p.id)),
        line: (!bands.is_empty()).then(|| bands.join(" \u{b7} ")),
        value: if p.selected { IN_USE } else { NOT_IN_USE }.to_owned(),
    }
}

/// A device of the dual connection list. A state no source agrees on is shown as its byte.
fn host_row(h: &Host) -> ExtraRow {
    use crate::view::connection::devices::{CONNECTED, HOST_NOT_CONNECTED, PLAYING, UNNAMED};
    let value = match h.state {
        HostState::Connected if h.playing => PLAYING.to_owned(),
        HostState::Connected => CONNECTED.to_owned(),
        HostState::NotConnected => HOST_NOT_CONNECTED.to_owned(),
        HostState::Unknown(raw) => format!("Unrecognised state (0x{raw:02X})"),
    };
    ExtraRow::Item {
        name: printable(&h.name, UNNAMED),
        line: h.this_device.then(|| THIS_COMPUTER.to_owned()),
        value,
    }
}

#[cfg(test)]
mod tests;
