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
const DISMISS: &str = "Dismiss";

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
    let failed = core
        .input_devices
        .kept_ended(id)
        .and_then(|(keeping, answer)| {
            let title = if keeping {
                "The saved copy was not set aside."
            } else {
                "The settings were not put back."
            };
            let why = match answer {
                Ok(WriteOutcome::Confirmed) => return None,
                Ok(WriteOutcome::NotStored | WriteOutcome::NotConfirmed) => {
                    "The mouse did not confirm all of it.".to_owned()
                }
                Err(error) => error.to_string(),
            };
            Some((title, why))
        });
    if let Some((title, why)) = failed {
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
        let label = match kept {
            KeptCopy::Damaged => SET_ASIDE,
            KeptCopy::OthersChanged => DISMISS,
            KeptCopy::PutBack | KeptCopy::CutOff | KeptCopy::CutOffUnknown => KEEP,
        };
        buttons.push(button(label));
        asks.push(Intent::KeepSettings(id));
    }
    let (kind, title) = (kind_of(kept), kept.title());
    let (_, clicked) = banner_with_actions(ui, kind, title, &words, &buttons, svgs, pal);
    clicked.and_then(|i| asks.get(i).cloned())
}
