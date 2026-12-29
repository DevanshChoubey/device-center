//! An OPPO-family model no owner has confirmed (OPPO, `OnePlus`, Realme, DIZO; gap G125): dc-api
//! reads its values and refuses every change with "not confirmed on this model yet", so its page
//! has each value it reports as a row with no control, and one footnote that says why
//! (design/mock/index.html `pageOppoMore`, `readOnly === "unconfirmed"`, scene `oppo-unconf`;
//! approved by the owner on 2026-12-17, "Approve as drawn").
//!
//! The tier is the model row's (`OppoModel::is_unconfirmed`, through `dc_api::oppo::model`).

use dc_api::oppo::{
    Bass, Feature, Gesture, OppoEqPreset, OppoModel, OppoSetting, Side, changes_bass,
    changes_gesture, gestures_not_tried, may_change, not_tried, settings_not_tried,
};
use dc_core::Reading;

use super::{
    Control, Ctx, Drawn, EARLIER_NOTE, EQ_ROW, Groups, SWITCHES, bass, eq_control, eq_label,
    noise_group, read_only_noise, read_only_preset, switch_control, values_only,
};

/// `r`, unless the model is unconfirmed and dc-api does not read the setting (`Unsupported`: not
/// on the model, not ported yet, or no data for the model): only the rows the model reports are
/// shown. Every reading of a confirmed model is kept.
pub(super) fn kept<T>(unconfirmed: bool, r: &Reading<T>) -> Option<&Reading<T>> {
    let read = match r {
        Reading::Value { .. } | Reading::Error(_) => true,
        Reading::Unsupported { .. } => false,
    };
    (read || !unconfirmed).then_some(r)
}

/// The footnote: `{model}` is the model's name without the brand, `{brand}` the brand's word
/// (OPPO, `OnePlus`, Realme or DIZO).
pub(super) fn note(model: &OppoModel, brand: &str) -> String {
    format!(
        "These settings are not confirmed on the {} yet, so Device Center only shows them. Change them in the {brand} app.",
        model.name
    )
}

/// The page of such a model: each setting this app changes there as on a confirmed model, every other one as
/// its value, and the footnote.
pub(super) fn groups(ctx: &Ctx<'_>, drawn: &Drawn<'_>) -> Groups {
    let (model, brand) = (ctx.model, ctx.brand);
    let mut groups = values_only(ctx, drawn, String::new());
    // What a real pair was seen to take. What only the maker's list opens has a sentence of its own.
    let mut changed: Vec<&'static str> = Vec::new();
    let new = not_tried(model);
    let mut tried = |what: &'static str| {
        if !new.contains(&what) {
            changed.push(what);
        }
    };
    if let Some(noise) = drawn.noise.filter(|_| read_only_noise(model).is_none()) {
        groups.noise = Some(noise_group(ctx, noise));
        tried("noise control");
    }
    let eq = drawn.eq.filter(|_| !model.eq_presets.is_empty());
    if let Some(eq) = eq.filter(|_| read_only_preset(model).is_none())
        && let Some(row) = groups.sound.first_mut()
    {
        *row = eq_control(ctx, eq);
        tried("the EQ preset");
    }
    if let Some(form) = drawn.bass.filter(|_| changes_bass(model)) {
        let title = bass::title(form);
        if let Some(at) = groups.sound.iter().position(|row| row.title() == title) {
            let rows = bass::controls(ctx, drawn.readings, form);
            let until = at.saturating_add(rows.len()).min(groups.sound.len());
            // The values' rows and the controls' are as many: one, or one over three. A dash stays one row.
            groups.sound.splice(at..until, rows);
        }
        tried(match form {
            Bass::Level => "the bass level",
            Bass::Tones => "the dynamic bass levels",
        });
    }
    for (feature, _, title, sub) in SWITCHES {
        let Some((_, r)) = drawn.switches.iter().find(|(f, _)| *f == feature) else {
            continue;
        };
        if !changes(model, feature) {
            continue;
        }
        let mut rows = groups.sound.iter_mut().chain(&mut groups.controls);
        if let Some(row) = rows.find(|row| row.title() == title) {
            *row = switch_control(ctx, (feature, title, sub), r);
        }
        tried(feature.name());
    }
    if changes(model, Feature::HearingProfile) {
        tried("the hearing profile");
    }
    let gestures = Gesture::ALL
        .into_iter()
        .any(|g| changes_gesture(model, Side::Left, g));
    if gestures && gestures_not_tried(model).is_none() {
        tried("gestures");
    }
    groups.note = if changed.is_empty() && new.is_empty() {
        note(model, brand)
    } else if drawn.any(|r| r.stale()) {
        EARLIER_NOTE.to_owned()
    } else if let Some(new) = settings_not_tried(model) {
        let confirmed = match confirmed(&changed) {
            Some(what) => format!("Only {what} confirmed on the {}. ", model.name),
            None => String::new(),
        };
        let rest = if shows_more(model, drawn) {
            format!(
                " Device Center shows the other settings and does not change them. Change them in the {brand} app."
            )
        } else {
            String::new()
        };
        format!("{confirmed}{new}{rest}")
    } else {
        partly_note(model, brand, &changed)
    };
    groups
}

/// Whether this app changes `feature` on `model`, at least on a link whose capabilities allow it.
fn changes(model: &OppoModel, feature: Feature) -> bool {
    model.has(feature) && may_change(model, OppoSetting::Switch(feature, true))
}

/// Whether the page has a setting this app only shows.
fn shows_more(model: &OppoModel, drawn: &Drawn<'_>) -> bool {
    drawn.noise.is_some() && read_only_noise(model).is_some()
        || drawn.eq.is_some() && (model.eq_presets.is_empty() || read_only_preset(model).is_some())
        || drawn.bass.is_some() && !changes_bass(model)
        || drawn.switches.iter().any(|(f, _)| !changes(model, *f))
}

/// The settings `changed` with their verb: "noise control and gestures are".
fn confirmed(changed: &[&str]) -> Option<String> {
    match changed {
        [] => None,
        [one] => Some(format!("{one} is")),
        [first @ .., last] => Some(format!("{} and {last} are", first.join(", "))),
    }
}

/// The footnote of a model with only the settings `changed` open.
fn partly_note(model: &OppoModel, brand: &str, changed: &[&str]) -> String {
    let Some(what) = confirmed(changed) else {
        return note(model, brand);
    };
    format!(
        "Only {what} confirmed on the {}, so Device Center shows the other settings and does not change them. Change them in the {brand} app.",
        model.name
    )
}

/// The EQ preset row of the preset `shown`: its name, or a dash with why for a preset the page
/// has no name for. A preset the model does not list has the first sentence of the mock's line
/// (`oppo-eq-unknown`, since 2026-12-17: this page has no option to select); a raw id is never the
/// value.
pub(super) fn eq_row(ctx: &Ctx<'_>, shown: OppoEqPreset) -> Control {
    let line = match (shown, eq_label(shown)) {
        (_, Some(label)) => {
            return Control::ReadOnly {
                title: EQ_ROW,
                line: None,
                value: label.to_owned(),
            };
        }
        // The first sentence of the approved line only: the page has no option to select.
        (OppoEqPreset::Unknown(id), None) => {
            format!("The earbuds use preset {id}, which is not in this model's list.")
        }
        // A named preset the page has no words for: what `ST_LINE` says of a value it cannot read.
        (
            OppoEqPreset::Balanced
            | OppoEqPreset::DeepBass
            | OppoEqPreset::Vocal
            | OppoEqPreset::ClearBass
            | OppoEqPreset::Bass
            | OppoEqPreset::Bold
            | OppoEqPreset::UltimateSound
            | OppoEqPreset::HdClarity
            | OppoEqPreset::ThunderingBass
            | OppoEqPreset::Dynaudio
            | OppoEqPreset::BassBoost
            | OppoEqPreset::NaturalInspiration
            | OppoEqPreset::Classic
            | OppoEqPreset::DynamicBass
            | OppoEqPreset::Clear
            | OppoEqPreset::Vibrant
            | OppoEqPreset::CrispHighs
            | OppoEqPreset::DynaudioOriginal
            | OppoEqPreset::DynaudioHighRes
            | OppoEqPreset::Default
            | OppoEqPreset::DynaudioSimpleClear
            | OppoEqPreset::DynaudioWarmSoft
            | OppoEqPreset::Gentle
            | OppoEqPreset::RenoDawn
            | OppoEqPreset::RenoSunriseGlow
            | OppoEqPreset::RenoPurpleGalaxy
            | OppoEqPreset::GalacticMonologue,
            None,
        ) => format!("{} sent a value Device Center could not read.", ctx.name),
    };
    Control::Dash {
        title: EQ_ROW,
        line,
    }
}

#[cfg(test)]
mod tests;
