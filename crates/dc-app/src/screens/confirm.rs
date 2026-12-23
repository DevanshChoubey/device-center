//! The dialogs of the sensitive actions: Forget, and find my earbuds on a Galaxy device.
//!
//! The Forget dialog (design/mock/index.html `dialogHtml`, the final branch, :891-894 at ad7aa27;
//! the Part fact is :893).
//!
//! It names the device, its model, the part (the whole device) and the effect (rule A4). It
//! returns an [`Intent`] and never calls the manager: Confirm is [`Intent::ConfirmDialog`] (or [`FindIntent::Confirm`]), and
//! Cancel (the button or Escape) is [`Intent::CancelDialog`], which sends nothing. The dialog is
//! drawn only for the device the latest snapshot lists (`AppCore::forget_dialog`); it names the
//! device and model from that snapshot only, and a device whose model is not known is
//! "Unrecognised device".

use dc_api::{DeviceSnapshot, FORGET_EFFECT};
use egui::Context;

use super::{FindIntent, Intent};
use crate::core::AppCore;
use crate::paint::svg::{Icon, Svgs};
use crate::theme::tokens::Palette;
use crate::view::device::{display_name, model_label};
use crate::view::input::{self, Shown};
use crate::widgets::button::BtnKind;
use crate::widgets::dialog::{DialogOutcome, DialogSpec, dialog};

/// The paragraph (design/mock/index.html:829).
// derived-doc: design/mock/index.html:829, commit 2428585.
pub const FORGET_BODY: &str =
    "This unpairs it from this computer. To use it again you will have to pair it again.";

/// The Part fact: Forget acts on the whole device (owner ruling q10).
// derived-doc: design/mock/index.html:893, commit ad7aa27.
pub const FORGET_PART: &str = "Whole device";

/// The paragraph of the find my earbuds dialog, in runs (design/mock/index.html `gxFindDialog`, G129).
pub const FIND_BODY: [(&str, bool); 2] = [
    ("The buds will play a loud sound until you stop it. ", false),
    ("Take them out of your ears first.", true),
];

/// Draws the open dialog, if there is one, and returns what the user did with it.
pub fn show(ctx: &Context, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    // The OPPO family's is `screens::oppo::find::dialog`.
    if let Some(device) = core.find_dialog().filter(|d| d.galaxy.is_some()) {
        return find(ctx, device, svgs, pal);
    }
    if let Some(device) = core.input_devices.put_back_dialog() {
        return put_back(ctx, device, svgs, pal);
    }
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
    outcome(ctx, &spec, Intent::ConfirmDialog, svgs, pal)
}

/// The find my earbuds dialog (`gxFindDialog`): the hearing risk is in it, and it is asked every time.
fn find(ctx: &Context, device: &DeviceSnapshot, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let name = display_name(device);
    let model = model_label(device);
    let title = format!("Play a sound on {name}?");
    let facts = [
        ("Device", name.as_str()),
        ("Model", model.as_str()),
        ("Plays on", "Left and right bud"),
        ("Effect", "Loud sound until you press Stop"),
    ];
    let spec = DialogSpec {
        icon: Icon::Speaker,
        icon_color: pal.orange,
        title: &title,
        body: &FIND_BODY,
        facts: &facts,
        cancel: "Cancel",
        confirm: "Play Sound",
        confirm_kind: BtnKind::Primary,
    };
    outcome(ctx, &spec, Intent::Find(FindIntent::Confirm), svgs, pal)
}

/// "Put every original back?" of a mouse or keyboard (design/mock/inputs.js `dialog`).
fn put_back(ctx: &Context, device: &Shown, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let effect = input::put_back_words(device)?;
    let (name, part) = (input::name(device), input::part(device));
    let changes = match device.keys.as_ref().map_or(0, |k| k.changed.len()) {
        1 => "1 change".to_owned(),
        n => format!("{n} changes"),
    };
    let body = format!(
        "Every {part} does again what it did before the first change made here. Your {changes} will be gone."
    );
    let all = format!("All {part}s, in the profile in use");
    let facts = [
        ("Device", name.as_str()),
        ("Part", all.as_str()),
        ("Effect", effect.as_str()),
        ("Stays as it is", "Other profiles, lights, settings"),
    ];
    let spec = DialogSpec {
        icon: Icon::Warn,
        icon_color: pal.red_text,
        title: "Put every original back?",
        body: &[(&body, false)],
        facts: &facts,
        cancel: "Cancel",
        confirm: "Put back",
        confirm_kind: BtnKind::Red,
    };
    outcome(ctx, &spec, Intent::PutKeysBack, svgs, pal)
}

fn outcome(
    ctx: &Context,
    spec: &DialogSpec<'_>,
    confirm: Intent,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    match dialog(ctx, spec, svgs, pal) {
        DialogOutcome::Open => None,
        DialogOutcome::Cancel | DialogOutcome::Escape => Some(Intent::CancelDialog),
        DialogOutcome::Confirm => Some(confirm),
    }
}
