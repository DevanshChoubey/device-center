//! The Galaxy Sound page's view model: the equalizer presets, the balance reading and low latency,
//! pure functions of a [`DeviceSnapshot`] (no egui). Texts are the approved mock's
//! (`design/mock/index.html:1082-1083`, commit ad7aa27; `gxEq` and `gxLatency`, G130 and G128).

use dc_api::{
    DeviceSnapshot, GalaxyEq, GalaxyReadings, GalaxyRefusal, GalaxySetting, galaxy_can_set,
    galaxy_can_set_feature,
};
use dc_core::{Freshness, LinkState, Reading, Timestamp, WriteState};

use super::noise::{
    GroupLine, SwitchRow, group_line, not_confirmed, reason, refusal, stale_of, switch_row,
};
use super::{
    Cell, Field, can_change_field, cell, cell_enum, feature_of, out_of_range, refused_text,
    unrecognised, value_label,
};
use crate::view::device::{can_write, display_name};
use crate::view::kit::sentence;
use crate::view::labels::{EarlierWhy, earlier};
use crate::view::time::{Now, day_time};
use crate::writes::Writes;

/// The presets in the mock's order (`EQL`, mock :932). On a model with an own curve "Custom" follows them.
pub const PRESETS: [GalaxyEq; 6] = [
    GalaxyEq::Off,
    GalaxyEq::BassBoost,
    GalaxyEq::Soft,
    GalaxyEq::Dynamic,
    GalaxyEq::Clear,
    GalaxyEq::TrebleBoost,
];

/// The footnote under the equalizer group (mock :1082), with the name of the device's model, and that nobody is known to have
/// tried the presets on it, where that is so.
pub fn eq_note(s: &DeviceSnapshot) -> String {
    let model = s.model.unwrap_or("This model");
    let note = if has_own_curve(s) {
        "Custom is your own curve. Its sliders are here while it is chosen.".to_owned()
    } else {
        format!("{model} has presets only. There are no band sliders.")
    };
    if s.galaxy_equalizer_not_tried() {
        format!(
            "{note} As far as we know, nobody has tried the equalizer on this model yet. A change counts only when the earbuds \
             confirm it."
        )
    } else {
        note
    }
}

/// Whether the model has an own curve beside the presets.
fn has_own_curve(s: &DeviceSnapshot) -> bool {
    galaxy_can_set(s, &GalaxySetting::Eq(GalaxyEq::Custom)).is_ok()
}

/// The line that says why the presets take no click: the reason the API gives on a model whose
/// equalizer changes are off; `None` on a model whose presets can be set (G130). The presets stay
/// as a read-only reading of what the device reports. Unlike a missing reading, this is never a
/// fault of the device.
pub fn eq_read_only_line(s: &DeviceSnapshot) -> Option<String> {
    refused_text(s, Field::Eq)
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
    /// The line under the buttons: what the preset is, what it waits for, or why there is none
    /// (mock :1082, `gxEq`).
    pub status: Option<String>,
    /// The line is an error (red): the device did not confirm, or the request was refused.
    pub error: bool,
    /// The write "Try again" after the line sends, if there is one. Usable while `usable`.
    pub retry: Option<GalaxySetting>,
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

/// When a preset that cannot be changed is from, and why its controls are off (`gxEq`); `None`
/// while the link is up, where the line says "as of" instead.
fn dated_preset(s: &DeviceSnapshot, g: &GalaxyReadings, now: &Now) -> Option<String> {
    let Reading::Value { freshness, .. } = &g.eq else {
        return None;
    };
    if matches!(s.link, LinkState::Connected { .. }) {
        return None;
    }
    let (from, why) = earlier(s, freshness, now).unwrap_or_else(|| {
        let own = match freshness {
            Freshness::Live { received_at: at } | Freshness::Snapshot { read_at: at } => *at,
            Freshness::Stale { since } => *since,
        };
        (day_time(own, now), EarlierWhy::Disconnected)
    });
    Some(format!("Preset from {from} \u{b7} {}", why.tail()))
}

/// The line under presets that can be set, in the listening mode's order: not live, waiting, not
/// confirmed, refused, confirmed (`gxEq`). `none` is the line of a reading with no preset.
struct PresetLine {
    text: String,
    error: bool,
    retry: Option<GalaxySetting>,
    stale: Option<Timestamp>,
}

fn preset_line(
    s: &DeviceSnapshot,
    g: &GalaxyReadings,
    writes: &Writes,
    now: &Now,
    none: Option<String>,
) -> Option<PresetLine> {
    let line = |text: String, error, retry| PresetLine {
        text,
        error,
        retry,
        stale: None,
    };
    let label = |e: GalaxyEq| value_label(&GalaxySetting::Eq(e));
    let Some(state) = g.eq.value() else {
        return none.map(|text| line(text, false, None));
    };
    if !can_write(s, &g.eq) {
        let as_of = |text| PresetLine {
            stale: stale_of(&g.eq),
            ..line(text, false, None)
        };
        return Some(match (none, dated_preset(s, g, now)) {
            (Some(text), _) => as_of(text),
            (None, Some(text)) => line(text, false, None),
            (None, None) => as_of(label(*state.shown())),
        });
    }
    let refused = refusal(s, writes, &[Field::Eq]);
    Some(match state {
        WriteState::Pending { requested, .. } => line(
            format!(
                "Waiting for {} to confirm {}\u{2026}",
                display_name(s),
                label(*requested)
            ),
            false,
            None,
        ),
        WriteState::NotConfirmed {
            requested,
            last_confirmed,
        } => line(
            format!(
                "{} did not confirm {}. Still on {}.",
                display_name(s),
                label(*requested),
                label(*last_confirmed)
            ),
            true,
            Some(GalaxySetting::Eq(*requested)),
        ),
        WriteState::Confirmed(preset) => match (refused, none) {
            (Some(error), _) => line(sentence(&error.to_string()), true, None),
            (None, Some(text)) => line(text, false, None),
            (None, None) => line(
                format!("{} \u{b7} confirmed by the device", label(*preset)),
                false,
                None,
            ),
        },
    })
}

/// What the equalizer group draws.
pub fn equalizer(
    device: &DeviceSnapshot,
    g: &GalaxyReadings,
    writes: &Writes,
    now: &Now,
) -> Equalizer {
    let cell = cell_enum(&g.eq, |e| match e {
        GalaxyEq::Unknown(n) => Some(*n),
        GalaxyEq::Off
        | GalaxyEq::BassBoost
        | GalaxyEq::Soft
        | GalaxyEq::Dynamic
        | GalaxyEq::Clear
        | GalaxyEq::TrebleBoost
        | GalaxyEq::Custom => None,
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
        Cell::Unsupported(why) => Some(format!("{why} Equalizer: \u{2014}")),
        Cell::Error(why) => Some(format!("{why}. Equalizer: \u{2014}")),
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
    let own = has_own_curve(device).then_some(GalaxyEq::Custom);
    let presets = PRESETS
        .iter()
        .chain(&own)
        .map(|e| Preset {
            eq: *e,
            label: value_label(&GalaxySetting::Eq(*e)),
            on: shown == Some(*e),
            pending: target == Some(*e),
        })
        .collect();
    // Where dc-api takes no change the presets show the reading, never take a click, and the
    // reason always sits under them.
    if let Some(read_only) = eq_read_only_line(device) {
        return Equalizer {
            presets,
            usable: false,
            status: Some(match status {
                Some(why) => format!("{read_only} {why}"),
                None => read_only,
            }),
            error: false,
            retry: None,
            stale: stale_of(&g.eq),
        };
    }
    let line = preset_line(device, g, writes, now, status);
    let (status, error, retry, stale) = match line {
        Some(l) => (Some(l.text), l.error, l.retry, l.stale),
        None => (None, false, None, None),
    };
    Equalizer {
        presets,
        usable: can_change_field(device, Field::Eq, &g.eq, writes),
        status,
        error,
        retry,
        stale,
    }
}

/// The title of the low latency group (`gxLatency`).
pub const GAMES_GROUP: &str = "Games";
/// The title of the low latency row (`gxLatency`).
pub const LOW_LATENCY_TITLE: &str = "Low latency";
/// The line under the low latency row's title (`gxLatency`).
pub const LOW_LATENCY_SUB: &str = "Less audio delay, for games";
/// The footnote under the low latency group (`gxLatency`).
pub const LOW_LATENCY_NOTE: &str = "Samsung makes this for its own phones and tablets. On this computer the delay may stay the same.";

/// The low latency group (G128).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LowLatency {
    /// The row. Where `read_only` is set its state is drawn as a word, never as a switch.
    pub row: SwitchRow,
    /// Why the model's low latency cannot be changed (dc-api's own sentence), where it cannot.
    pub read_only: Option<String>,
    /// The line about its write.
    pub line: GroupLine,
}

/// What the low latency group draws, or `None` on a model that does not have it.
pub fn low_latency(s: &DeviceSnapshot, g: &GalaxyReadings, writes: &Writes) -> Option<LowLatency> {
    let read_only = match galaxy_can_set_feature(s, feature_of(Field::LowLatency)) {
        Ok(()) => None,
        Err(GalaxyRefusal::NotOnModel { .. } | GalaxyRefusal::UnknownModel) => return None,
        Err(
            refused @ (GalaxyRefusal::NotSupportedYet { .. }
            | GalaxyRefusal::EqualizerOff
            | GalaxyRefusal::Unproven { .. }
            | GalaxyRefusal::NoSuchValue { .. }),
        ) => Some(refused.reason()),
    };
    let r = &g.low_latency;
    let retry = not_confirmed(r, GalaxySetting::LowLatency)
        .map(|setting| (setting, can_change_field(s, Field::LowLatency, r, writes)));
    Some(LowLatency {
        row: switch_row(
            s,
            writes,
            (Field::LowLatency, r),
            LOW_LATENCY_TITLE,
            Some(LOW_LATENCY_SUB),
        ),
        // A row with no value already says why.
        read_only: read_only.filter(|_| reason(&cell(r)).is_none()),
        line: group_line(s, g, writes, &[Field::LowLatency], retry),
    })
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
