//! The Microphone page (feature 4; design/mock/index.html `pageMicrophone`, approved
//! 2026-12-05). The view model is `view::microphone::mic_page`; this draws it and turns a click
//! on a switch or on "Try again" into an [`Intent::SetMic`]. The sound system confirms: a switch
//! shows the new value only once its answer reads it back.

use dc_api::DeviceSnapshot;
use dc_api::desktop::mic::HELD_BY_THE_APP;
use egui::Ui;

use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::screens::Intent;
use crate::screens::headphones::footnote_of;
use crate::theme::tokens::Palette;
use crate::view::microphone::{
    Control, Ctl, GROUP, KEEP_GROUP, KEEP_NOTE, KEEP_TITLE, Line, MUTE_TITLE, MicPage,
    NO_OTHER_MIC, NO_OTHER_MIC_REST, Row, SOUND_NOW,
};
use crate::view::music::MAC_NOTE;
use crate::widgets::banner::{BannerKind, banner};
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowSpec, row, row_with};
use crate::widgets::status_line::{Retry, StatusLine, status_line_in_card};
use crate::widgets::switch::{SwitchState, switch};

/// What a click asks: the control and the value it asks for.
pub(super) type Click = Option<(Control, bool)>;

/// Draws the page into the page's column.
pub fn show(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    #[cfg(feature = "test-seams")]
    crate::testing::clear_drawn_switches(ui.ctx());
    let rows = match core.mic_page(device) {
        MicPage::Dashes { mute, keep, note } => {
            group_title(ui, GROUP, pal);
            group(ui, pal, |ui| {
                dash_row(ui, svgs, MUTE_TITLE, mute, pal);
                dash_row(ui, svgs, KEEP_TITLE, keep, pal);
            });
            if let Some(note) = note {
                footnote_of(ui, note, pal);
            }
            return None;
        }
        MicPage::Rows(rows) => rows,
    };
    let mut click: Click = None;
    group_title(ui, GROUP, pal);
    group(ui, pal, |ui| {
        let (value, sub) = rows.sound;
        let spec = RowSpec {
            icon: None,
            title: SOUND_NOW,
            sub: Some(sub),
            value: Some(value),
            chevron: false,
            danger: false,
        };
        row(ui, svgs, &spec, pal);
        click = click.or(control_row(ui, svgs, &rows.mute, Control::Mute, pal));
        click = click.or(status(ui, rows.mute_line.as_ref(), Control::Mute, pal));
    });
    group_title(ui, KEEP_GROUP, pal);
    group(ui, pal, |ui| {
        click = click.or(control_row(ui, svgs, &rows.keep, Control::Keep, pal));
        click = click.or(status(ui, rows.keep_line.as_ref(), Control::Keep, pal));
    });
    footnote_of(ui, KEEP_NOTE, pal);
    if HELD_BY_THE_APP {
        footnote_of(ui, MAC_NOTE, pal);
    }
    if rows.no_other_mic {
        banner(
            ui,
            BannerKind::Warn,
            NO_OTHER_MIC,
            NO_OTHER_MIC_REST,
            svgs,
            pal,
        );
    }
    click.map(|(control, to)| Intent::SetMic(device.id, control, to))
}

/// A row with a dash: nothing can be changed.
fn dash_row(ui: &mut Ui, svgs: &mut Svgs, title: &str, sub: &str, pal: &Palette) {
    let spec = RowSpec {
        icon: None,
        title,
        sub: Some(sub),
        value: Some("\u{2014}"),
        chevron: false,
        danger: false,
    };
    row(ui, svgs, &spec, pal);
}

/// A row with its switch, or a dash. A click asks for the other value; a waiting switch takes
/// none.
pub(super) fn control_row(
    ui: &mut Ui,
    svgs: &mut Svgs,
    r: &Row,
    control: Control,
    pal: &Palette,
) -> Click {
    let Ctl::Switch { on, waiting } = r.ctl else {
        dash_row(ui, svgs, r.title, r.sub, pal);
        return None;
    };
    #[cfg(feature = "test-seams")]
    crate::testing::record_switch(
        ui.ctx(),
        crate::testing::DrawnSwitch {
            title: r.title.to_owned(),
            on,
            pending: waiting,
            enabled: true,
        },
    );
    let spec = RowSpec {
        icon: None,
        title: r.title,
        sub: Some(r.sub),
        value: None,
        chevron: false,
        danger: false,
    };
    let state = if on {
        SwitchState::On
    } else {
        SwitchState::Off
    };
    let mut clicked = false;
    row_with(ui, svgs, &spec, pal, |ui| {
        clicked = switch(ui, state, waiting, true, pal).clicked();
    });
    (clicked && !waiting).then_some((control, !on))
}

/// The line under a group: waiting, or not confirmed with "Try again" (which asks again for the
/// value that was not confirmed).
pub(super) fn status(ui: &mut Ui, line: Option<&Line>, control: Control, pal: &Palette) -> Click {
    let line = line?;
    let shown = StatusLine {
        text: line.text,
        error: line.again.is_some(),
        spinning: line.again.is_none(),
        retry: if line.again.is_some() {
            Retry::On
        } else {
            Retry::None
        },
    };
    let again = status_line_in_card(ui, &shown, pal);
    line.again.filter(|_| again).map(|to| (control, to))
}
