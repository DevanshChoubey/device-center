//! An OPPO-family model no owner has confirmed (OPPO, `OnePlus`, Realme, DIZO; gap G125): dc-api
//! reads its values and refuses every change with "not confirmed on this model yet", so its page
//! has each value it reports as a row with no control, and one footnote that says why
//! (design/mock/index.html `pageOppoMore`, `readOnly === "unconfirmed"`, scene `oppo-unconf`;
//! approved by the owner on 2026-12-17, "Approve as drawn").
//!
//! The tier is the model row's (`OppoModel::is_unconfirmed`, through `dc_api::oppo::model`).

use dc_api::oppo::{OppoEqPreset, OppoModel};
use dc_core::Reading;

use super::{Control, Ctx, EQ_ROW, eq_label};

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

/// The footnote of a model whose noise control somebody read back on a real pair, with (`eq`) or without its equalizer presets, and
/// nothing else.
pub(super) fn partly_note(model: &OppoModel, brand: &str, eq: bool) -> String {
    let what = if eq {
        "noise control and the EQ preset are"
    } else {
        "noise control is"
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
            | OppoEqPreset::Dynaudio,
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
