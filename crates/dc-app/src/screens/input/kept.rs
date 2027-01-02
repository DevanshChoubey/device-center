//! The settings that a mouse had before, which can be written back: the mock's scenes `in-settings-kept`,
//! `in-settings-cut`, `in-settings-cut-unknown`, `in-settings-others` and `in-settings-damaged`; before the first change, `in-settings-first`.

use dc_api::WriteOutcome;
use dc_api::input_devices::{InputSnapshot, KeptCopy, WHOLE_BLOCK, WHOLE_BLOCK_TITLE, kept_file};
use egui::Ui;

use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::screens::Intent;
use crate::theme::tokens::Palette;
use crate::widgets::banner::{BannerButton, BannerKind, banner_with_actions};
use crate::widgets::button::BtnKind;

const PUT_BACK: &str = "Put settings back";
const KEEP: &str = "Keep as it is";
const SET_ASIDE: &str = "Set the file aside";

/// How loud the banner over the settings is.
fn kind_of(kept: KeptCopy) -> BannerKind {
    match kept {
        KeptCopy::PutBack => BannerKind::Info,
        KeptCopy::CutOff
        | KeptCopy::CutOffUnknown
        | KeptCopy::OthersChanged
        | KeptCopy::Damaged => BannerKind::Warn,
    }
}

pub(super) fn banner(
    ui: &mut Ui,
    core: &AppCore,
    device: &InputSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let id = device.peripheral.id;
    let failed = match core.input_devices.put_back_ended(id) {
        Some(Ok(WriteOutcome::Confirmed)) | None => None,
        Some(Ok(WriteOutcome::NotStored | WriteOutcome::NotConfirmed)) => {
            Some("The mouse did not confirm all of it.".to_owned())
        }
        Some(Err(error)) => Some(error.to_string()),
    };
    if let Some(why) = failed {
        let title = "The settings were not put back.";
        crate::widgets::banner::banner(ui, BannerKind::Warn, title, &why, svgs, pal);
    }
    let settings = device.settings.as_ref()?;
    if !crate::view::input::is_live(device) {
        return None;
    }
    let Some(kept) = settings.kept_copy else {
        // Before the first change: what a change of this mouse does.
        if settings.by_hand_only {
            let (title, why) = (WHOLE_BLOCK_TITLE, WHOLE_BLOCK);
            crate::widgets::banner::banner(ui, BannerKind::Info, title, why, svgs, pal);
        }
        return None;
    };
    if core.input_devices.busy(id) {
        return None;
    }
    let words = if kept == KeptCopy::Damaged {
        format!("{} {}", kept.words(), kept_file(id))
    } else {
        kept.words().to_owned()
    };
    let button = |label| BannerButton {
        label,
        kind: BtnKind::Plain,
        name: None,
    };
    let mut buttons = Vec::new();
    let mut asks = Vec::new();
    if kept.can_put_back() {
        buttons.push(button(PUT_BACK));
        asks.push(Intent::PutSettingsBack(id));
    }
    if kept.can_keep() {
        let label = if kept == KeptCopy::Damaged {
            SET_ASIDE
        } else {
            KEEP
        };
        buttons.push(button(label));
        asks.push(Intent::KeepSettings(id));
    }
    let (kind, title) = (kind_of(kept), kept.title());
    let (_, clicked) = banner_with_actions(ui, kind, title, &words, &buttons, svgs, pal);
    clicked.and_then(|i| asks.get(i).cloned())
}
