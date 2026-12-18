//! The Galaxy Ambient Sound sub page's view model (Galaxy Task 6): a pure function of the
//! device's snapshot and the writes in flight, no egui. Every text is the approved mock's
//! (`design/mock/index.html`, commit ad7aa27) at the line each item names.

use dc_api::{AmbientCustom, DeviceSnapshot, GalaxyReadings, GalaxySetting, galaxy_can_set};
use dc_core::WriteState;

use super::noise::{
    GroupLine, SwitchRow, group_line, is_pending, not_confirmed, reason, stale_of, switch_row,
};
use super::{Cell, Field, WriteLine, can_change_field, cell, out_of_range};
use crate::writes::Writes;

/// The title of the first group (mock :1084).
pub const CUSTOM_GROUP: &str = "Custom ambient sound";
/// The title of the second group (mock :1087).
pub const CALLS_GROUP: &str = "On calls";
/// The footnote under the custom group (mock :1086).
pub const FOOTNOTE: &str =
    "Custom ambient sound is written as one set: the switch, both volumes and the tone.";
/// The title of the custom ambient sound switch row (mock :1085).
pub const CUSTOM_TITLE: &str = "Custom ambient sound";
/// The title of the sidetone switch row (mock :1087).
pub const SIDETONE_TITLE: &str = "Sidetone";
/// The line under the sidetone title (mock :1087).
pub const SIDETONE_SUB: &str = "Hear yourself on calls";
/// The largest value of a volume or tone slider (mock :1086).
pub const SLIDER_MAX: u8 = 4;

/// Which value of the custom set a slider changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Knob {
    /// The left volume.
    Left,
    /// The right volume.
    Right,
    /// The tone.
    Tone,
}

/// The sliders of the custom set, in the order they are drawn (mock :1086).
pub const KNOBS: [Knob; 3] = [Knob::Left, Knob::Right, Knob::Tone];

/// The label of a slider (mock :1086).
pub fn knob_label(k: Knob) -> &'static str {
    match k {
        Knob::Left => "Left volume",
        Knob::Right => "Right volume",
        Knob::Tone => "Tone",
    }
}

/// The set with one value changed: what a slider writes. The custom ambient sound is always
/// written as one set, built from the value shown with this one change (mock :1295-1298).
pub fn with_knob(shown: AmbientCustom, knob: Knob, value: u8) -> AmbientCustom {
    match knob {
        Knob::Left => AmbientCustom {
            left: value,
            ..shown
        },
        Knob::Right => AmbientCustom {
            right: value,
            ..shown
        },
        Knob::Tone => AmbientCustom {
            tone: value,
            ..shown
        },
    }
}

/// The set with the switch flipped: what the switch writes.
pub fn with_switch(shown: AmbientCustom) -> AmbientCustom {
    AmbientCustom {
        enabled: !shown.enabled,
        ..shown
    }
}

/// One slider of the custom set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SliderRow {
    /// Which value it sets.
    pub knob: Knob,
    /// Its label.
    pub label: &'static str,
    /// What the earbuds last confirmed, 0 to [`SLIDER_MAX`]. `None`: out of range, see `reason`.
    pub value: Option<u8>,
    /// Why there is no slider: the value the earbuds sent is outside 0 to 4.
    pub reason: Option<String>,
    /// The slider can be used.
    pub enabled: bool,
}

/// The custom ambient sound group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomGroup {
    /// The switch row, or the reason there is none.
    pub switch: SwitchRow,
    /// The set the earbuds last confirmed; `None` when the reading has no value.
    pub shown: Option<AmbientCustom>,
    /// The three sliders. Empty when the reading has no value: only the switch row is drawn.
    pub sliders: Vec<SliderRow>,
    /// The line under the group.
    pub line: GroupLine,
}

/// The Ambient Sound page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AmbientPage {
    /// Custom ambient sound.
    pub custom: CustomGroup,
    /// Sidetone.
    pub sidetone: SwitchRow,
    /// The line under the On calls group.
    pub sidetone_line: GroupLine,
}

fn knob_value(set: AmbientCustom, k: Knob) -> u8 {
    match k {
        Knob::Left => set.left,
        Knob::Right => set.right,
        Knob::Tone => set.tone,
    }
}

fn slider_rows(shown: AmbientCustom, enabled: bool) -> Vec<SliderRow> {
    KNOBS
        .iter()
        .map(|k| {
            let v = knob_value(shown, *k);
            let in_range = v <= SLIDER_MAX;
            SliderRow {
                knob: *k,
                label: knob_label(*k),
                value: in_range.then_some(v),
                reason: (!in_range).then(|| out_of_range(u32::from(v))),
                enabled: enabled && in_range,
            }
        })
        .collect()
}

fn custom_group(s: &DeviceSnapshot, writes: &Writes, g: &GalaxyReadings) -> CustomGroup {
    let r = &g.ambient_custom;
    let c = cell(r);
    let shown = match &c {
        Cell::Value(set) => Some(*set),
        Cell::Unrecognised(_)
        | Cell::OutOfRange(_)
        | Cell::Missing(_)
        | Cell::Unsupported(_)
        | Cell::Error(_) => None,
    };
    // The switch is pending only when the waiting set turns it over (a slider has no pending
    // look in the mock; it is off while any write waits).
    let switch_pending = match r.value() {
        Some(WriteState::Pending {
            requested,
            last_confirmed,
            ..
        }) => requested.enabled != last_confirmed.enabled,
        Some(WriteState::Confirmed(_) | WriteState::NotConfirmed { .. }) | None => false,
    };
    let enabled = can_change_field(s, Field::Custom, r, writes);
    // The sliders reach `SLIDER_MAX`; a model whose volumes or tone stop lower would refuse the top
    // of them, so its sliders show the value and take no change.
    let top = galaxy_can_set(
        s,
        &GalaxySetting::AmbientCustom(AmbientCustom {
            enabled: false,
            left: SLIDER_MAX,
            right: SLIDER_MAX,
            tone: SLIDER_MAX,
        }),
    );
    let sliders_enabled = enabled && top.is_ok();
    let switch = SwitchRow {
        title: CUSTOM_TITLE,
        sub: reason(&c),
        state: shown.map(|set| set.enabled),
        pending: switch_pending && is_pending(r),
        enabled,
        stale: stale_of(r),
    };
    let retry = not_confirmed(r, GalaxySetting::AmbientCustom).map(|setting| (setting, enabled));
    let mut line = group_line(s, g, writes, &[Field::Custom], retry);
    if let (Err(refused), true) = (&top, shown.is_some())
        && line.line == WriteLine::None
    {
        line.line = WriteLine::Refused(refused.reason());
    }
    CustomGroup {
        switch,
        shown,
        sliders: shown.map_or_else(Vec::new, |set| slider_rows(set, sliders_enabled)),
        line,
    }
}

/// The Ambient Sound page of a Galaxy device, or `None` for a device that is not one.
pub fn page(s: &DeviceSnapshot, writes: &Writes) -> Option<AmbientPage> {
    let g = s.galaxy.as_ref()?;
    let retry = not_confirmed(&g.sidetone, GalaxySetting::Sidetone).map(|setting| {
        (
            setting,
            can_change_field(s, Field::Sidetone, &g.sidetone, writes),
        )
    });
    Some(AmbientPage {
        custom: custom_group(s, writes, g),
        sidetone: switch_row(
            s,
            writes,
            (Field::Sidetone, &g.sidetone),
            SIDETONE_TITLE,
            Some(SIDETONE_SUB),
        ),
        sidetone_line: group_line(s, g, writes, &[Field::Sidetone], retry),
    })
}
