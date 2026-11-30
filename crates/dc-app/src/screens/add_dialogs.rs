//! The dialogs of the Add a device flow (design/mock/index.html `addDialog`, :1192-1215, commit
//! ad7aa27): the pairing confirmation and the three passkey dialogs.
//!
//! They return an [`Intent::Add`] and never call the manager. The confirmation names the device,
//! its likely model, the controls, the part (the whole device) and the effect (rule A4); the
//! token for it is made by the flow when the dialog opens. A code typed by the user lives only in
//! the field's buffer: it is sent once, cleared at once, and never logged.

use dc_api::PAIR_EFFECT;
use egui::{Context, Id};

use super::Intent;
use crate::add::{AddAnswer, AddIntent};
use crate::core::AppCore;
use crate::paint::svg::{Icon, Svgs};
use crate::theme::tokens::Palette;
use crate::view::add::{AddView, ConfirmFacts, PAIR_PART, Waiting, add_view};
use crate::widgets::button::BtnKind;
use crate::widgets::dialog::{DialogOutcome, DialogSpec, dialog, dialog_with};
use crate::widgets::passkey::{code_field, passkey};

/// Where the code field keeps what the user typed.
const CODE_BUFFER: &str = "dc-add-code-buffer";

/// Draws the open dialog, if any, over the page; returns what it asked for. The signature of
/// [`confirm::show`](super::confirm::show).
pub fn show(ctx: &Context, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let view = add_view(&core.add);
    // A code typed for a dialog that is no longer open is not kept.
    if !matches!(
        view,
        AddView::Pairing {
            waiting: Waiting::Enter { .. },
            ..
        }
    ) {
        ctx.data_mut(|d| d.remove_temp::<String>(Id::new(CODE_BUFFER)));
    }
    let intent = match &view {
        AddView::Confirm { target, .. } => confirm(ctx, target, svgs, pal),
        AddView::Pairing {
            target, waiting, ..
        } => match waiting {
            Waiting::Compare(shown) => compare(ctx, &target.name, shown, svgs, pal),
            Waiting::Enter { sony } => enter(ctx, &target.name, *sony, svgs, pal),
            Waiting::Show(digits) => show_code(ctx, &target.name, digits, svgs, pal),
            Waiting::Pairing | Waiting::Bonded => None,
        },
        AddView::BtOff
        | AddView::NoAdapter
        | AddView::BtUnavailable { .. }
        | AddView::NotOnThisPlatform
        | AddView::Scanning { .. }
        | AddView::ScanEmpty
        | AddView::Success { .. }
        | AddView::NotConnected { .. }
        | AddView::Checking { .. }
        | AddView::NoMatch { .. }
        | AddView::NotReported { .. }
        | AddView::Failed { .. } => None,
    };
    intent.map(Intent::Add)
}

/// The confirmation (mock :1194-1201).
fn confirm(
    ctx: &Context,
    target: &crate::view::add::Target,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<AddIntent> {
    let facts = ConfirmFacts::of(target);
    let body = [(facts.paragraph, false)];
    let rows = [
        ("Device", target.name.as_str()),
        ("Model", facts.model.as_str()),
        ("Controls", facts.controls),
        ("Part", PAIR_PART),
        ("Effect", PAIR_EFFECT),
    ];
    let spec = DialogSpec {
        icon: Icon::Bt,
        icon_color: pal.accent,
        title: &facts.title,
        body: &body,
        facts: &rows,
        cancel: "Cancel",
        confirm: facts.button,
        confirm_kind: BtnKind::Primary,
    };
    match dialog(ctx, &spec, svgs, pal) {
        DialogOutcome::Open => None,
        DialogOutcome::Cancel | DialogOutcome::Escape => Some(AddIntent::CancelConfirm),
        DialogOutcome::Confirm => Some(AddIntent::ConfirmPair),
    }
}

/// "Does this code match?" (mock :1202-1205). Escape cancels the pairing; only the button says the codes differ.
fn compare(
    ctx: &Context,
    name: &str,
    code: &str,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<AddIntent> {
    let text = format!("Check that {name} shows the same code. Only confirm if both match.");
    let body = [(text.as_str(), false)];
    let spec = DialogSpec {
        icon: Icon::Bt,
        icon_color: pal.accent,
        title: "Does this code match?",
        body: &body,
        facts: &[],
        cancel: "They don't match",
        confirm: "They match",
        confirm_kind: BtnKind::Primary,
    };
    match dialog_with(ctx, &spec, svgs, pal, true, |ui| {
        passkey(ui, code, pal);
    }) {
        DialogOutcome::Open => None,
        DialogOutcome::Cancel => Some(AddIntent::Answer(AddAnswer::No)),
        // Escape is not an answer: the user did not say the codes differ.
        DialogOutcome::Escape => Some(AddIntent::CancelPairing),
        DialogOutcome::Confirm => Some(AddIntent::Answer(AddAnswer::Yes)),
    }
}

/// "Enter the code for <name>" (mock :1206-1209).
fn enter(
    ctx: &Context,
    name: &str,
    sony: bool,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<AddIntent> {
    let title = format!("Enter the code for {name}");
    let mut text =
        String::from("Your computer is asking for a code. It may be called a PIN or passkey.");
    if sony {
        // Sony's guide for the headset gives 0000 (owner ruling 7).
        text.push_str(" Sony's guide for this headset gives 0000.");
    }
    let body = [(text.as_str(), false)];
    let spec = DialogSpec {
        icon: Icon::Bt,
        icon_color: pal.accent,
        title: &title,
        body: &body,
        facts: &[],
        cancel: "Cancel",
        confirm: "Continue",
        confirm_kind: BtnKind::Primary,
    };
    let key = Id::new(CODE_BUFFER);
    let mut typed: String = ctx.data_mut(|d| d.get_temp(key)).unwrap_or_default();
    let outcome = dialog_with(ctx, &spec, svgs, pal, !typed.trim().is_empty(), |ui| {
        code_field(ui, &mut typed, pal);
    });
    let intent = match outcome {
        DialogOutcome::Open => None,
        DialogOutcome::Cancel | DialogOutcome::Escape => Some(AddIntent::CancelPairing),
        DialogOutcome::Confirm => Some(AddIntent::Code(std::mem::take(&mut typed))),
    };
    ctx.data_mut(|d| d.insert_temp(key, typed));
    intent
}

/// "Type this code on <name>" (mock :1210-1213).
fn show_code(
    ctx: &Context,
    name: &str,
    code: &str,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<AddIntent> {
    let title = format!("Type this code on {name}");
    let body = [(
        "The device asks for it. This closes by itself when it has the code.",
        false,
    )];
    let spec = DialogSpec {
        icon: Icon::Bt,
        icon_color: pal.accent,
        title: &title,
        body: &body,
        facts: &[],
        cancel: "Cancel",
        confirm: "",
        confirm_kind: BtnKind::Plain,
    };
    match dialog_with(ctx, &spec, svgs, pal, true, |ui| {
        passkey(ui, code, pal);
    }) {
        DialogOutcome::Open | DialogOutcome::Confirm => None,
        DialogOutcome::Cancel | DialogOutcome::Escape => Some(AddIntent::CancelPairing),
    }
}
