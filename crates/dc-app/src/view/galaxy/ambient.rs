//! The Galaxy Ambient Sound sub page's view model (Galaxy Task 6): a pure function of the
//! device's snapshot and the writes in flight, no egui. Every text is the approved mock's
//! (`design/mock/index.html`, commit ad7aa27) at the line each item names.

use dc_api::{
    AmbientCustom, DeviceSnapshot, GalaxyReadings, GalaxySetting, galaxy_ambient_tone,
    galaxy_can_set, galaxy_can_set_feature,
};
use dc_core::WriteState;

use super::noise::{
    GroupLine, SwitchRow, group_line, is_pending, not_confirmed, reason, stale_of, switch_row,
};
use super::{Cell, Field, WriteLine, can_change_field, cell, feature_of, out_of_range};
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
/// The largest value of a volume or tone slider of any model (mock :1086). A model may stop lower ([`SliderRow::max`]).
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
/// The footnote on a model whose set has no tone.
pub const FOOTNOTE_NO_TONE: &str = "Custom ambient sound is written as one set: the switch, both volumes and the conversation boost.";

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
    /// The highest value the model takes, which is where the slider ends.
    pub max: u8,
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
    /// The footnote.
    pub note: &'static str,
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

/// The highest value of `knob` the model takes, with everything else as low as it goes; [`SLIDER_MAX`] where it takes none.
fn top_of(s: &DeviceSnapshot, knob: Knob) -> u8 {
    let low = AmbientCustom {
        enabled: false,
        left: 0,
        right: 0,
        tone: 0,
    };
    let takes = |v: &u8| {
        let set = GalaxySetting::AmbientCustom(with_knob(low, knob, *v));
        galaxy_can_set(s, &set).is_ok()
    };
    (1..=SLIDER_MAX).rev().find(takes).unwrap_or(SLIDER_MAX)
}

fn slider_rows(s: &DeviceSnapshot, shown: AmbientCustom, enabled: bool) -> Vec<SliderRow> {
    KNOBS
        .iter()
        .filter(|k| **k != Knob::Tone || galaxy_ambient_tone(s))
        .map(|k| {
            let v = knob_value(shown, *k);
            let max = top_of(s, *k);
            let in_range = v <= max;
            SliderRow {
                knob: *k,
                label: knob_label(*k),
                value: in_range.then_some(v),
                reason: (!in_range).then(|| out_of_range(u32::from(v))),
                max,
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
    let refused = galaxy_can_set_feature(s, feature_of(Field::Custom)).err();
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
    if let (Some(refused), true) = (&refused, shown.is_some())
        && line.line == WriteLine::None
    {
        line.line = WriteLine::Refused(refused.reason());
    }
    CustomGroup {
        switch,
        shown,
        sliders: shown.map_or_else(Vec::new, |set| slider_rows(s, set, enabled)),
        line,
        note: if galaxy_ambient_tone(s) {
            FOOTNOTE
        } else {
            FOOTNOTE_NO_TONE
        },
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
