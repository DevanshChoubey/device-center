//! The settings that a mouse had before, which can be written back: the mock's scenes `in-settings-kept`,
//! `in-settings-cut` and `in-settings-others`.

use dc_api::WriteOutcome;
use dc_api::input_devices::{InputSnapshot, KeptCopy};
use egui::Ui;

use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::screens::Intent;
use crate::theme::tokens::Palette;
use crate::widgets::banner::{BannerButton, BannerKind, banner_with_actions};
use crate::widgets::button::BtnKind;

const LABEL: &str = "Put settings back";

/// The banner over the settings, and what its button asks for.
pub(super) fn banner_of(kept: KeptCopy) -> (BannerKind, &'static str) {
    match kept {
        KeptCopy::PutBack => (BannerKind::Info, "The old settings are kept."),
        KeptCopy::CutOff => (BannerKind::Warn, "Writing was cut off."),
        KeptCopy::OthersChanged => (BannerKind::Warn, "Other settings changed too."),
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
    let kept = device.settings.as_ref().and_then(|s| s.kept_copy)?;
    if core.input_devices.busy(id) || !crate::view::input::is_live(device) {
        return None;
    }
    let (kind, title) = banner_of(kept);
    let button = BannerButton {
        label: LABEL,
        kind: BtnKind::Plain,
        name: None,
    };
    let (_, clicked) = banner_with_actions(ui, kind, title, kept.words(), &[button], svgs, pal);
    clicked.map(|_| Intent::PutSettingsBack(id))
}
