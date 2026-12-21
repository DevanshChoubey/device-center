//! The Galaxy Sound page's view model: the equalizer presets and the balance reading, pure
//! functions of a [`DeviceSnapshot`] (no egui). Texts are the approved mock's
//! (`design/mock/index.html:1082-1083`, commit ad7aa27).

use dc_api::{DeviceSnapshot, GalaxyEq, GalaxyReadings, GalaxySetting};
use dc_core::{Timestamp, WriteState};

use super::noise::stale_of;
use super::{
    Cell, Field, can_change_field, cell, cell_enum, out_of_range, refused_text, unrecognised,
    value_label,
};
use crate::writes::Writes;

/// The presets in the mock's order (`EQL`, mock :932).
pub const PRESETS: [GalaxyEq; 6] = [
    GalaxyEq::Off,
    GalaxyEq::BassBoost,
    GalaxyEq::Soft,
    GalaxyEq::Dynamic,
    GalaxyEq::Clear,
    GalaxyEq::TrebleBoost,
];

/// The footnote under the equalizer group (mock :1082), with the name of the device's model.
pub fn eq_note(s: &DeviceSnapshot) -> String {
    let model = s.model.unwrap_or("This model");
    format!("{model} has presets only. There are no band sliders.")
}

/// The line under the presets of a model whose equalizer can be changed, but not on this page (the
/// approved mock draws the presets read-only).
pub const EQ_IN_DCX: &str =
    "This page only shows the preset. Change it with the dcx command-line tool.";

/// The line that says why the presets take no click: the reason the API gives on a model whose
/// equalizer changes are off, else [`EQ_IN_DCX`]. The presets stay as a read-only reading of what
/// the device reports. Unlike a missing reading, this is never a fault of the device.
pub fn eq_read_only_line(s: &DeviceSnapshot) -> String {
    refused_text(s, Field::Eq).unwrap_or_else(|| EQ_IN_DCX.to_owned())
}

/// The balance slider's range (mock :1083 `max="32"`).
pub const BALANCE_MAX: u8 = 32;

/// One preset button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preset {
    /// The preset a click sets.
    pub eq: GalaxyEq,
    /// Its label (mock `EQL`).
    pub label: String,
    /// Whether the device confirmed it (the only way a preset is on).
    pub on: bool,
    /// Whether a write of it waits for the device (the dashed outline).
    pub pending: bool,
}

/// The equalizer group: six buttons and the line under them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Equalizer {
    /// The six presets, in order.
    pub presets: Vec<Preset>,
    /// Whether a click may send a write.
    pub usable: bool,
    /// The line under the buttons when the reading has no preset to show (mock :1082).
    pub status: Option<String>,
    /// When the value went stale (the link dropped), if it did: the line says "as of" it.
    pub stale: Option<Timestamp>,
}

/// The preset of a write that waits for the device, if one does.
fn pending_target(g: &GalaxyReadings) -> Option<GalaxyEq> {
    match g.eq.value()? {
        WriteState::Pending { requested, .. } => Some(*requested),
        WriteState::Confirmed(_) | WriteState::NotConfirmed { .. } => None,
    }
}

/// What the equalizer group draws.
pub fn equalizer(device: &DeviceSnapshot, g: &GalaxyReadings) -> Equalizer {
    let cell = cell_enum(&g.eq, |e| match e {
        GalaxyEq::Unknown(n) => Some(*n),
        GalaxyEq::Off
        | GalaxyEq::BassBoost
        | GalaxyEq::Soft
        | GalaxyEq::Dynamic
        | GalaxyEq::Clear
        | GalaxyEq::TrebleBoost => None,
    });
    let status = match &cell {
        Cell::Value(_) => None,
        // mock :1082 `gOut("eq").toLowerCase()`
        Cell::Unrecognised(n) => Some(format!(
            "Equalizer: {}. No preset is selected.",
            unrecognised(*n).to_lowercase()
        )),
        Cell::OutOfRange(n) => Some(format!(
            "Equalizer: {}. No preset is selected.",
            out_of_range(*n).to_lowercase()
        )),
        // mock :1082 `gnote("eq")`
        Cell::Missing(why) => Some(format!("{why}. Equalizer: \u{2014}")),
        Cell::Unsupported(why) | Cell::Error(why) => Some(format!("{why}. Equalizer: \u{2014}")),
    };
    let shown = match &cell {
        Cell::Value(e) => Some(*e),
        Cell::Unrecognised(_)
        | Cell::OutOfRange(_)
        | Cell::Missing(_)
        | Cell::Unsupported(_)
        | Cell::Error(_) => None,
    };
    let target = pending_target(g);
    let presets = PRESETS
        .iter()
        .map(|e| Preset {
            eq: *e,
            label: value_label(&GalaxySetting::Eq(*e)),
            on: shown == Some(*e),
            pending: target == Some(*e),
        })
        .collect();
    // The page never writes the equalizer: the presets show the reading, never take a click, and
    // the reason always sits under them.
    let read_only = eq_read_only_line(device);
    let status = Some(match status {
        Some(why) => format!("{read_only} {why}"),
        None => read_only,
    });
    Equalizer {
        presets,
        usable: false,
        status,
        stale: stale_of(&g.eq),
    }
}

/// The balance row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Balance {
    /// A slider 0 to 32 at the confirmed value, with its text ("16 of 32", mock :1083).
    Slider {
        /// The confirmed value.
        value: u8,
        /// The text at the right.
        text: String,
        /// Whether the slider may send a write.
        usable: bool,
        /// When the value went stale, if it did.
        stale: Option<Timestamp>,
    },
    /// No slider: "—" and this reason under "Left to right".
    NoValue {
        /// Why there is no value.
        why: String,
        /// When the value went stale, if it did.
        stale: Option<Timestamp>,
    },
}

/// What the balance row draws.
pub fn balance(device: &DeviceSnapshot, g: &GalaxyReadings, writes: &Writes) -> Balance {
    let stale = stale_of(&g.stereo_balance);
    let no_value = |why: String| Balance::NoValue { why, stale };
    match cell(&g.stereo_balance) {
        Cell::Value(n) if n <= BALANCE_MAX => Balance::Slider {
            value: n,
            text: value_label(&GalaxySetting::StereoBalance(n)),
            usable: can_change_field(device, Field::Bal, &g.stereo_balance, writes),
            stale,
        },
        Cell::Value(n) => no_value(out_of_range(u32::from(n))),
        Cell::Unrecognised(n) => no_value(unrecognised(n)),
        Cell::OutOfRange(n) => no_value(out_of_range(n)),
        Cell::Missing(why) => no_value(why.to_owned()),
        Cell::Unsupported(why) | Cell::Error(why) => no_value(why),
    }
}

/// The balance a "Try again" sends: the one the device did not confirm.
pub fn retry_balance(g: &GalaxyReadings) -> Option<GalaxySetting> {
    match g.stereo_balance.value()? {
        WriteState::NotConfirmed { requested, .. } => {
            Some(GalaxySetting::StereoBalance(*requested))
        }
        WriteState::Confirmed(_) | WriteState::Pending { .. } => None,
    }
}
