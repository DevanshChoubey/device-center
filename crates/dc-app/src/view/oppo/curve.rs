//! The change of a curve the earbuds already keep (design/mock/index.html `oxChange`, scenes
//! `oppo-extra…`; approved 2027-01-01 by the coordinator, under the owner's delegation): per saved preset a slider for each band, "Save", "Flat", and
//! "Put back" to what the curve was before this app first changed it.
//!
//! The sliders start at what the earbuds list. A moved slider is a draft: nothing is sent until
//! "Save", and the line says so. Only the list the earbuds give afterwards says that it was taken.
//! The steps are the earbuds' own, never decibels.

use dc_api::oppo::{
    CUSTOM_EQ_UNTRIED, CustomCurve, CustomPreset, OppoSetting, curve_changeable, same_number,
};
use dc_api::{DeviceSnapshot, Setting, WriteOutcome};
use dc_core::{Freshness, Reading};

use super::{bass_words, drawn_model};
use crate::view::device::link_is_connected;
use crate::view::galaxy::WriteLine;
use crate::view::input::unread::UnreadLine;
use crate::view::kit::{Group as Card, Page, Range, Row, Slider};
use crate::writes::Writes;

/// The button that sends the sliders' curve.
pub const SAVE: &str = "Save";

/// Where a person moved the sliders of one curve. It stands only while the earbuds list the curve it was moved from, under
/// the same name; once it was sent, only while its answer is awaited.
#[derive(Clone)]
pub struct Draft {
    /// The sliders.
    pub curve: CustomCurve,
    /// The curve listed when they were moved.
    pub from: CustomCurve,
    /// Its name then: the person's own words, so this has no `Debug`.
    pub name: String,
    /// "Save" was pressed.
    pub sent: bool,
}

/// One saved curve with its sliders.
pub struct CurveCard {
    /// The preset's id.
    pub preset: u8,
    /// A slider per band; each step is the whole curve.
    pub page: Page<CustomCurve>,
    /// What "Save" sends.
    pub draft: CustomCurve,
    /// The curve the earbuds list.
    pub now: CustomCurve,
    /// Its name.
    pub name: String,
    /// Whether "Save" can be pressed: the sliders differ from what the earbuds list.
    pub save: bool,
    /// What "Flat" moves the sliders to; `None` where 0 is outside the range.
    pub flat: Option<CustomCurve>,
    /// The curve before the first change, where it differs from the one listed.
    pub before: Option<CustomCurve>,
    /// Whether anything can be pressed.
    pub enabled: bool,
    /// The line beside the buttons.
    pub line: UnreadLine,
    /// What is said under the card.
    pub footnote: String,
}

/// The cards of `s`, one per saved curve that can be changed; `draft` is where a preset's sliders
/// were moved. None while the link is down, the list is not current or only the name says which
/// model these are.
pub fn curves(
    s: &DeviceSnapshot,
    writes: &Writes,
    draft: impl Fn(u8) -> Option<Draft>,
) -> Vec<CurveCard> {
    let (Some((model, _)), Some(o), true) = (drawn_model(s), s.oppo.as_ref(), link_is_connected(s))
    else {
        return Vec::new();
    };
    let Reading::Value { value, freshness } = &o.custom_eq else {
        return Vec::new();
    };
    if o.by_name.is_some() || matches!(freshness, Freshness::Stale { .. }) || same_number(value) {
        return Vec::new();
    }
    let enabled = !writes.pending(s.id);
    value
        .iter()
        .filter(|preset| curve_changeable(model, preset))
        .filter_map(|preset| {
            let now: Vec<i8> = preset.bands.iter().map(|b| b.gain).collect();
            let now = CustomCurve::new(preset.id, &now)?;
            let fits = |c: &CustomCurve| c.gains().len() == preset.bands.len();
            let stands = |d: &Draft| {
                d.from == now && d.name == preset.name && fits(&d.curve) && (!d.sent || !enabled)
            };
            let shown = draft(preset.id).filter(stands).map_or(now, |d| d.curve);
            let flat = (preset.min <= 0 && preset.max >= 0)
                .then(|| CustomCurve::new(preset.id, &vec![0; preset.bands.len()]))
                .flatten();
            let before = o
                .custom_before
                .iter()
                .find(|c| c.preset() == preset.id && fits(c) && **c != now)
                .copied();
            let mut line = line(s, writes, preset.id);
            if line == UnreadLine::None && shown != now {
                line = UnreadLine::Failed(
                    "Not saved yet. The earbuds still have their own curve.".to_owned(),
                    false,
                );
            }
            Some(CurveCard {
                preset: preset.id,
                page: sliders(preset, shown, enabled),
                draft: shown,
                now,
                name: preset.name.clone(),
                save: enabled && shown != now,
                flat,
                before,
                enabled,
                line,
                footnote: format!(
                    "Saving also selects this curve. The numbers are the earbuds' own steps, not decibels. Before the first change Device Center keeps the curve on this computer. {CUSTOM_EQ_UNTRIED}"
                ),
            })
        })
        .collect()
}

/// What the last change of preset `preset` has to say.
fn line(s: &DeviceSnapshot, writes: &Writes, preset: u8) -> UnreadLine {
    let of = |setting: &Setting| matches!(setting, Setting::Oppo(OppoSetting::CustomEq(c)) if c.preset() == preset);
    if writes.outstanding(s.id).is_some_and(of) {
        return UnreadLine::Waits("Saving your curve\u{2026}".to_owned());
    }
    if let Some((setting, error)) = writes.refusal_of(s.id)
        && of(setting)
    {
        return UnreadLine::Failed(crate::view::kit::sentence(&error.to_string()), false);
    }
    if let Some((setting, WriteOutcome::NotConfirmed)) = writes.answer_of(s.id)
        && of(setting)
    {
        return UnreadLine::Failed(
            "The earbuds did not confirm the change. The sliders start at what they last listed."
                .to_owned(),
            false,
        );
    }
    UnreadLine::None
}

fn sliders(preset: &CustomPreset, curve: CustomCurve, enabled: bool) -> Page<CustomCurve> {
    let range = Range::new(i32::from(preset.min), i32::from(preset.max));
    let rows = preset
        .bands
        .iter()
        .zip(curve.gains())
        .enumerate()
        .map(|(at, (band, gain))| {
            let targets = (preset.min..=preset.max)
                .filter_map(|step| {
                    let mut gains = curve.gains().to_vec();
                    *gains.get_mut(at)? = step;
                    CustomCurve::new(preset.id, &gains)
                })
                .collect();
            Row::Slider(Slider {
                title: frequency(band.hz),
                sub: None,
                value: i32::from(*gain),
                words: bass_words(*gain),
                range,
                enabled,
                notes: Vec::new(),
                targets,
                line: WriteLine::None,
                retry: None,
            })
        })
        .collect();
    let name = preset.name.trim();
    let name: String = name
        .chars()
        .map(|c| if c.is_control() { '\u{fffd}' } else { c })
        .collect();
    let title = if name.is_empty() {
        format!("Change preset {}", preset.id)
    } else {
        format!("Change \u{201c}{name}\u{201d}")
    };
    Page::Groups {
        groups: vec![Card {
            title,
            rows,
            note: None,
        }],
        footnote: None,
    }
}

/// `62 Hz`, `1 kHz`.
fn frequency(hz: u16) -> String {
    match (hz / 1000, hz % 1000 / 100) {
        (0, _) => format!("{hz} Hz"),
        (k, 0) => format!("{k} kHz"),
        (k, part) => format!("{k}.{part} kHz"),
    }
}

#[cfg(test)]
mod tests;
