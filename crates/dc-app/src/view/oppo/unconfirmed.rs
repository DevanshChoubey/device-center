//! An OPPO-family model no owner has confirmed (OPPO, `OnePlus`, Realme, DIZO; gap G125): dc-api
//! reads its values and refuses every change with "not confirmed on this model yet", so its page
//! has each value it reports as a row with no control, and one footnote that says why
//! (design/mock/index.html `pageOppoMore`, `readOnly === "unconfirmed"`, scene `oppo-unconf`;
//! approved by the owner on 2026-12-17, "Approve as drawn").
//!
//! The tier is the model row's (`OppoModel::is_unconfirmed`, through `dc_api::oppo::model`).

use dc_api::oppo::OppoModel;
use dc_core::Reading;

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

#[cfg(test)]
mod tests;
