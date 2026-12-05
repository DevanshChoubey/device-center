//! The Forget dialog (design/mock/index.html `dialogHtml`, the final branch, :891-894 at ad7aa27;
//! the Part fact is :893).
//!
//! It names the device, its model, the part (the whole device) and the effect (rule A4). It
//! returns an [`Intent`] and never calls the manager: Confirm is [`Intent::ConfirmDialog`], and
//! Cancel (the button or Escape) is [`Intent::CancelDialog`], which sends nothing. The dialog is
//! drawn only for the device the latest snapshot lists (`AppCore::forget_dialog`); it names the
//! device and model from that snapshot only, and a device whose model is not known is
//! "Unrecognised device".

use dc_api::FORGET_EFFECT;
use egui::Context;

use super::Intent;
use crate::core::AppCore;
use crate::paint::svg::{Icon, Svgs};
use crate::theme::tokens::Palette;
use crate::view::device::{display_name, model_label};
use crate::widgets::button::BtnKind;
use crate::widgets::dialog::{DialogOutcome, DialogSpec, dialog};

/// The paragraph (design/mock/index.html:829).
// derived-doc: design/mock/index.html:829, commit 2428585.
pub const FORGET_BODY: &str =
    "This unpairs it from this computer. To use it again you will have to pair it again.";

/// The Part fact: Forget acts on the whole device (owner ruling q10).
// derived-doc: design/mock/index.html:893, commit ad7aa27.
pub const FORGET_PART: &str = "Whole device";

/// Draws the open Forget dialog, if there is one, and returns what the user did with it.
pub fn show(ctx: &Context, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let device = core.forget_dialog()?;
    let name = display_name(device);
    let model = model_label(device);
    // derived-doc: design/mock/index.html:827-831, commit 2428585 (icon, h2, p, the facts, the two
    // buttons); the Part fact is :893 at ad7aa27.
    let title = format!("Forget {name}?");
    let body = [(FORGET_BODY, false)];
    let facts = [
        ("Device", name.as_str()),
        ("Model", model.as_str()),
        ("Part", FORGET_PART),
        ("Effect", FORGET_EFFECT),
    ];
    let spec = DialogSpec {
        icon: Icon::Warn,
        icon_color: pal.red_text,
        title: &title,
        body: &body,
        facts: &facts,
        cancel: "Cancel",
        confirm: "Forget Device",
        confirm_kind: BtnKind::Red,
    };
    match dialog(ctx, &spec, svgs, pal) {
        DialogOutcome::Open => None,
        DialogOutcome::Cancel | DialogOutcome::Escape => Some(Intent::CancelDialog),
        DialogOutcome::Confirm => Some(Intent::ConfirmDialog),
    }
}
