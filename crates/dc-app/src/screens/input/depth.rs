//! The page of how deep each magnetic key must go (design/mock/inputs.js `readPage`). It only shows them: no second
//! source confirms the command that sets a depth, so there is nothing to change here.

use dc_api::input_devices::{KeyPosition, PressDepth};
use egui::{
    Color32, Rect, Sense, Shape, Stroke, Ui, UiBuilder, WidgetInfo, WidgetType, pos2, vec2,
};

use super::keys::Cell;
use super::{Page, notice, plain, skeleton};
use crate::paint::svg::Svgs;
use crate::screens::headphones::footnote_of;
use crate::theme::color::{Mix, mix};
use crate::theme::size::ROW_PAD_X;
use crate::theme::text::{ROW_SUB, ROW_TITLE, TextSpec};
use crate::view::headset::Banner;
use crate::view::input::{ChosenDepth, DEPTH_TITLE, DepthView, Drawing, KeysPage, depth_mark};
use crate::widgets::group::{group, group_title, not_a_row};
use crate::widgets::row::row_with;
use crate::widgets::{faded, galley, radius};

/// `.in-side`: the drawing of a pressed key, in the page and in its own units.
const SIDE: egui::Vec2 = vec2(172.0, 137.6);
const SIDE_UNITS: f32 = 150.0;
/// Its top, and what one millimetre is, in those units.
const ZERO: f32 = 26.0;
const MILLIMETRE: f32 = 22.0;
/// The deepest mark that fits in it, in hundredths of a millimetre.
const FITS: u16 = 400;
/// `.in-big`.
const BIG: TextSpec = TextSpec {
    size: 17.0,
    weight: 600,
    ..ROW_TITLE
};
const MARK: TextSpec = TextSpec {
    size: 15.0,
    weight: 600,
    ..ROW_TITLE
};

impl Page<'_> {
    pub(super) fn depth(&self, ui: &mut Ui, page: &KeysPage<DepthView>, svgs: &mut Svgs) {
        let pal = self.pal;
        let view = match page {
            KeysPage::Nothing => return,
            KeysPage::Notice(note) => return notice(ui, note, svgs, pal),
            KeysPage::Loading { title, note } => return skeleton(ui, title, note, svgs, pal),
            KeysPage::Shown(view) => view,
        };
        let only_read = Banner {
            warn: false,
            title: "Key depth can be seen here and not changed yet.".to_owned(),
            text: "Device Center does not know a safe way to set it.".to_owned(),
        };
        notice(ui, &only_read, svgs, pal);
        group_title(ui, DEPTH_TITLE, pal);
        group(ui, pal, |ui| {
            let picked = self.depths(ui, view);
            self.remember(ui, picked);
            let hint = "The number is the depth in millimetres. Choose a key for more.";
            self.legend(ui, None, false, hint);
        });
        if let Some(chosen) = &view.chosen {
            group_title(ui, &chosen.name, pal);
            group(ui, pal, |ui| self.chosen_depth(ui, chosen, svgs));
        }
        footnote_of(ui, &view.footnote, pal);
    }

    fn depths(&self, ui: &mut Ui, view: &DepthView) -> Option<KeyPosition> {
        let chosen = view.chosen.as_ref().map(|c| c.position);
        let cells: Vec<Cell<'_>> = view
            .keys
            .iter()
            .map(|k| Cell {
                position: k.position,
                label: format!("{}, {} millimetres", k.name, k.depth),
                cap: &k.cap,
                below: Some(&k.depth),
                changed: false,
                pending: false,
                on: chosen == Some(k.position),
            })
            .collect();
        match &view.drawing {
            Drawing::Board(board) => self.board(ui, board, &cells),
            // Keys whose places are not known: one after the other, all of the same width.
            Drawing::List(_) => {
                let all: Vec<(usize, u8)> = (0..cells.len()).map(|i| (i, 4)).collect();
                let rows = all.chunks(12).map(<[_]>::to_vec).collect();
                self.board(ui, &rows, &cells)
            }
        }
    }

    /// `.in-depth`: the key from the side, and its two values.
    fn chosen_depth(&self, ui: &mut Ui, chosen: &ChosenDepth, svgs: &mut Svgs) {
        let pal = self.pal;
        let top = ui.cursor().min;
        let width = ui.available_width();
        let mut inner = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(
            pos2(top.x + 14.0 + SIDE.x, top.y + 6.0),
            vec2(width - 14.0 - SIDE.x, SIDE.y),
        )));
        inner.set_width(width - 14.0 - SIDE.x);
        let big = galley(ui, &chosen.words, BIG, pal.text, f32::INFINITY);
        let spec = plain("Counts as pressed after", chosen.sub.as_deref(), None);
        // The two rows stand in the middle of the drawing's height.
        inner.add_space(12.0);
        row_with(&mut inner, svgs, &spec, pal, |ui| {
            let (rect, response) = ui.allocate_exact_size(big.size(), Sense::hover());
            let words = chosen.words.clone();
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, words.clone()));
            ui.painter().galley(rect.min, big, pal.text);
        });
        if let Some(rapid) = chosen.rapid {
            let y = inner.cursor().top();
            let x = inner.max_rect().x_range().shrink(ROW_PAD_X);
            ui.painter().hline(x, y, Stroke::new(1.0, pal.line));
            let sub = "Also reacts when the key changes direction further down";
            let value = if rapid { "On" } else { "Off" };
            row_with(
                &mut inner,
                svgs,
                &plain("Rapid trigger", Some(sub), Some(value)),
                pal,
                |_| {},
            );
        }
        let used = (inner.min_rect().bottom() - top.y).max(SIDE.y + 6.0);
        ui.allocate_exact_size(vec2(width, used), Sense::hover());
        not_a_row(ui);
        self.side(ui, top + vec2(14.0, 6.0), chosen);
    }

    fn side(&self, ui: &Ui, at: egui::Pos2, chosen: &ChosenDepth) {
        let pal = self.pal;
        let scale = SIDE.x / SIDE_UNITS;
        let to = |x: f32, y: f32| at + vec2(x, y) * scale;
        let y =
            |PressDepth(depth): PressDepth| ZERO + f32::from(depth.min(FITS)) / 100.0 * MILLIMETRE;
        let ink = Stroke::new(2.0 * scale, pal.text_2a);
        let faint = Stroke::new(2.0 * scale, faded(pal.text_2a, 0.35));
        let painter = ui.painter();
        let cap = [
            to(30.0, 26.0),
            to(36.0, 10.0),
            to(82.0, 10.0),
            to(88.0, 26.0),
        ];
        painter.add(Shape::convex_polygon(cap.to_vec(), self.body(), ink));
        let line = |y: f32, to_x: f32, stroke| {
            painter.line_segment([to(20.0, y), to(to_x, y)], stroke);
        };
        line(ZERO, 98.0, faint);
        let words = |text: &str, y: f32, spec: TextSpec, ink: Color32| {
            let text = galley(ui, text, spec, ink, f32::INFINITY);
            let at = to(110.0, y) - vec2(0.0, text.size().y / 2.0);
            painter.galley(at, text, ink);
        };
        let pressed = chosen.press;
        // A mark that would touch the depth's own is left out.
        let clear = |mark: f32| pressed.is_none_or(|p| (y(p) - mark).abs() > 11.0);
        if clear(ZERO) {
            words("0", ZERO, ROW_SUB, pal.text_2a);
        }
        if let Some(most) = chosen.most {
            line(y(most), 98.0, faint);
            if clear(y(most)) {
                words(&depth_mark(most), y(most), ROW_SUB, pal.text_2a);
            }
        }
        let Some(press) = pressed else { return };
        let way = Rect::from_min_max(to(30.0, ZERO), to(88.0, y(press)));
        painter.rect_filled(way, radius(0.0), mix(self.tone, 30, Mix::Transparent));
        painter.line_segment(
            [to(59.0, ZERO), to(59.0, 36.0)],
            Stroke::new(2.0 * scale, faded(pal.text_2a, 0.5)),
        );
        line(y(press), 104.0, Stroke::new(3.0 * scale, self.tone));
        words(&depth_mark(press), y(press), MARK, pal.text);
    }
}
