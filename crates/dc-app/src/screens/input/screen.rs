//! Draws the page "Picture on the screen" of a keyboard (design/mock/ready.js, approved 2026-12-29 by the coordinator, under the owner's
//! delegation).

use dc_api::input_devices::{Picture, SCREEN_DOTS};
use egui::{
    Color32, CornerRadius, Rect, Sense, Stroke, StrokeKind, Ui, WidgetInfo, WidgetType, vec2,
};

use super::super::sony_touch::pick_specs;
use super::{Intent, notice, page_of, plain};
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::screens::actions::make::field;
use crate::screens::headphones::footnote_of;
use crate::screens::home::{HEAD_PAD_TOP, head_line};
use crate::screens::scenes::lead;
use crate::theme::size::{CHECK_ACTIONS_TOP, CHECK_HEAD_BOTTOM};
use crate::theme::text::{HOME_TITLE, ROW_SUB};
use crate::theme::tokens::Palette;
use crate::view::input::Shown;
use crate::view::input::screen::{
    COMES_BACK, LEAD, MARK, PATH, SCREEN, SWAP, ScreenIntent, ScreenLine, ScreenPage, screen_page,
};
use crate::view::time::Now;
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::chips::ChipSpec;
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{row, row_with};
use crate::widgets::status_line::{Retry, StatusLine, status_line_in_card};
use crate::widgets::switch::{SwitchState, switch};

/// The widest a picture is drawn, and the space around it in its card.
const WIDEST: f32 = 528.0;
const PAD_X: f32 = 16.0;
const PAD_Y: f32 = 14.0;
/// The dark edge around its dots, in dots.
const EDGE: f32 = 2.0;
const ROUND: u8 = 8;
/// The colours of such a screen, in either theme.
const DARK: Color32 = Color32::from_rgb(0x05, 0x06, 0x07);
const LIT: Color32 = Color32::from_rgb(0xE9, 0xEE, 0xF2);
/// The field for a path, and the longest one.
const FIELD: egui::Vec2 = vec2(300.0, 34.0);
const LONGEST: usize = 1000;

/// Draws it. Returns what a click asks for.
pub fn show(
    ui: &mut Ui,
    core: &AppCore,
    device: &Shown,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let (at, tz) = core.now();
    let id = device.peripheral.id;
    let state = core.input_devices.screen_state(id);
    let page = screen_page(device, state, &Now { at, tz })?;
    let name = crate::view::input::name(device);
    let tone = page_of(core, device, &name, pal).tone;
    ui.add_space(HEAD_PAD_TOP);
    head_line(ui, SCREEN, HOME_TITLE, pal.text, true);
    ui.add_space(CHECK_HEAD_BOTTOM);
    lead(ui, LEAD, pal);
    for note in &page.banners {
        notice(ui, note, svgs, pal);
    }
    let mut asked = picture_group(ui, &page, state.path, svgs, pal);
    group_title(ui, "For how long", pal);
    group(ui, pal, |ui| {
        row(ui, svgs, &plain(COMES_BACK, Some(MARK), None), pal);
        let specs: Vec<ChipSpec<'_>> = (page.times.iter())
            .map(|(label, _, on)| ChipSpec {
                label,
                on: *on,
                pending: false,
                enabled: page.times_enabled,
                dot: None,
            })
            .collect();
        let of = |t: &(String, u16, bool)| format!("{COMES_BACK}: {}", t.0);
        let names: Vec<String> = page.times.iter().map(of).collect();
        let picked = pick_specs(ui, &specs, &names, tone, pal);
        if let Some((_, minutes, _)) = picked.and_then(|at| page.times.get(at)) {
            asked = Some(ScreenIntent::For(*minutes));
        }
    });
    if let Some(line) = &page.line {
        ui.add_space(CHECK_ACTIONS_TOP);
        group(ui, pal, |ui| {
            if told(ui, line, page.action.2, pal) {
                asked = Some(page.action.1.clone());
            }
        });
    }
    ui.add_space(CHECK_ACTIONS_TOP);
    let (label, does, can) = &page.action;
    if btn(ui, label, BtnKind::Primary, false, *can, pal).clicked() {
        asked = Some(does.clone());
    }
    footnote_of(ui, &page.footnote, pal);
    asked.map(|step| Intent::Screen(id, step))
}

/// The line about what happened. Whether "Try again" was clicked.
fn told(ui: &mut Ui, line: &ScreenLine, can: bool, pal: &Palette) -> bool {
    let (text, error, spinning, again) = match line {
        ScreenLine::Waits(text) => (*text, false, true, false),
        ScreenLine::Said(text) => (text.as_str(), false, false, false),
        ScreenLine::Failed(text, again) => (text.as_str(), true, false, *again),
    };
    let line = StatusLine {
        text,
        error,
        spinning,
        retry: match (again, can) {
            (false, _) => Retry::None,
            (true, true) => Retry::On,
            (true, false) => Retry::Off,
        },
    };
    status_line_in_card(ui, &line, pal)
}

/// The picture, its file, and the switch.
fn picture_group(
    ui: &mut Ui,
    page: &ScreenPage,
    path: &str,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<ScreenIntent> {
    let (label, can) = page.choose;
    let dropped = ui.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()));
    let mut asked = dropped.filter(|_| can).map(ScreenIntent::File);
    group_title(ui, "The picture", pal);
    group(ui, pal, |ui| {
        dots(ui, page.picture.as_ref(), pal);
        let (title, sub) = &page.file;
        if dc_api::actions::CAN_CHOOSE {
            row_with(ui, svgs, &plain(title, Some(sub), None), pal, |ui| {
                if btn(ui, label, BtnKind::Plain, true, can, pal).clicked() {
                    asked = Some(ScreenIntent::Choose);
                }
            });
        } else {
            row(ui, svgs, &plain(title, Some(sub), None), pal);
            let drop = "You can also drop it on this page";
            row_with(ui, svgs, &plain(PATH, Some(drop), None), pal, |ui| {
                let ready = can && !path.trim().is_empty();
                if btn(ui, "Open", BtnKind::Plain, true, ready, pal).clicked() {
                    asked = Some(ScreenIntent::File(path.trim().into()));
                }
                if let Some(text) = field(ui, PATH, path, FIELD, LONGEST, pal) {
                    asked = Some(ScreenIntent::Write(text));
                }
            });
        }
        if let Some((on, enabled)) = page.swap {
            row_with(ui, svgs, &plain(SWAP, None, None), pal, |ui| {
                let state = if on {
                    SwitchState::On
                } else {
                    SwitchState::Off
                };
                if switch(ui, state, false, enabled, pal).clicked() {
                    asked = Some(ScreenIntent::Swap);
                }
            });
        }
    });
    asked
}

/// The dots as the screen will have them, or a frame that says there are none yet.
fn dots(ui: &mut Ui, picture: Option<&Picture>, pal: &Palette) {
    let (columns, rows) = SCREEN_DOTS;
    let (across, down) = (
        f32::from(columns) + 2.0 * EDGE,
        f32::from(rows) + 2.0 * EDGE,
    );
    let width = (ui.available_width() - 2.0 * PAD_X).min(WIDEST);
    let dot = width / across;
    let size = vec2(ui.available_width(), dot * down + 2.0 * PAD_Y);
    let (area, response) = ui.allocate_exact_size(size, Sense::hover());
    let screen = Rect::from_center_size(area.center(), vec2(width, dot * down));
    let round = CornerRadius::same(ROUND);
    let Some(picture) = picture else {
        let edge = Stroke::new(1.0, pal.text_3a);
        ui.painter()
            .rect_stroke(screen, round, edge, StrokeKind::Inside);
        let font = egui::FontId::proportional(ROW_SUB.size);
        let text = "No picture chosen";
        (ui.painter()).text(
            screen.center(),
            egui::Align2::CENTER_CENTER,
            text,
            font,
            pal.text_2a,
        );
        return;
    };
    ui.painter().rect_filled(screen, round, DARK);
    let mut mesh = egui::Mesh::default();
    for y in 0..rows {
        for x in 0..columns {
            if picture.is_lit(x.into(), y.into()) {
                let at = vec2(f32::from(x) + EDGE, f32::from(y) + EDGE) * dot;
                mesh.add_colored_rect(Rect::from_min_size(screen.min + at, vec2(dot, dot)), LIT);
            }
        }
    }
    ui.painter().add(mesh);
    response.widget_info(|| {
        let text = "How the picture will look: 128 by 40 dots";
        WidgetInfo::labeled(WidgetType::Image, true, text)
    });
}
