//! The settings that a mouse had before, which can be written back: the mock's scenes `in-settings-kept`,
//! `in-settings-cut` and `in-settings-others`; before the first change, `in-settings-first`.

use dc_api::WriteOutcome;
use dc_api::input_devices::{InputSnapshot, KeptCopy, WHOLE_BLOCK, WHOLE_BLOCK_TITLE};
use egui::Ui;

use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::screens::Intent;
use crate::theme::tokens::Palette;
use crate::widgets::banner::{BannerButton, BannerKind, banner_with_actions};
use crate::widgets::button::BtnKind;

const LABEL: &str = "Put settings back";

/// How loud the banner over the settings is.
fn kind_of(kept: KeptCopy) -> BannerKind {
    match kept {
        KeptCopy::PutBack => BannerKind::Info,
        KeptCopy::CutOff | KeptCopy::OthersChanged => BannerKind::Warn,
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
    let (kind, title) = (kind_of(kept), kept.title());
    let button = BannerButton {
        label: LABEL,
        kind: BtnKind::Plain,
        name: None,
    };
    let (_, clicked) = banner_with_actions(ui, kind, title, kept.words(), &[button], svgs, pal);
    clicked.map(|_| Intent::PutSettingsBack(id))
}
