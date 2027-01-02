//! The page of what each key or button does (design/mock/inputs.js `keysPage`), and the drawings it shares with
//! the page of the depths.
//!
//! Which key and which kind of action are open is only the page's own, in egui's memory. The device is asked for
//! nothing before an action is clicked.

use dc_api::input_devices::{KeyChange, KeyCopyChoice, KeyPosition, KeyRequest};
use egui::{
    Color32, CursorIcon, Rect, Response, Sense, Stroke, StrokeKind, TextureHandle, Ui, WidgetInfo,
    WidgetType, pos2, vec2,
};

use super::{Page, notice, plain, skeleton};
use crate::core::AppCore;
use crate::paint::svg::{Art, ArtStyle, Icon, Svgs};
use crate::screens::headphones::footnote_of;
use crate::screens::sony_touch::{note_line, pick_specs, write_line};
use crate::screens::{Intent, actions};
use crate::theme::color::{Mix, mix};
use crate::theme::effect::DISABLED_OPACITY;
use crate::theme::size::{BTN_SMALL_HEIGHT, BTN_SMALL_PAD_X, CONTENT_MAX};
use crate::theme::text::{BTN_SMALL, ROW_SUB, ROW_TITLE, TextSpec};
use crate::theme::tokens::Palette;
use crate::view::input::{
    ActionKind, Board, ChosenKey, Count, Drawing, KeyCell, KeysPage, KeysView, PRESSES, ProfilePick,
};
use crate::widgets::chips::{ChipSpec, outline};
use crate::widgets::group::{group, group_title, not_a_row};
use crate::widgets::row::{RowSpec, row_act, row_with};
use crate::widgets::{count, faded, focus, galley, galley_ellipsized, paint_art, radius, square};

/// `.in-draw`: its padding at the top and the sides, and at the bottom.
const DRAW_PAD: f32 = 16.0;
const DRAW_PAD_BOTTOM: f32 = 6.0;
/// `.in-board`: padding, gap and corners; and the first two in a narrow page.
/// The button beside a key or its depth.
pub(super) const BACK: &str = "Put the original back";
const BOARD_PAD: f32 = 10.0;
const BOARD_GAP: f32 = 4.0;
const BOARD_RADIUS: f32 = 16.0;
const NARROW: f32 = 640.0;
const KEY_HEIGHT: f32 = 34.0;
const DEEP_KEY_HEIGHT: f32 = 38.0;
const KEY_RADIUS: f32 = 7.0;
const KEY: TextSpec = TextSpec {
    size: 11.0,
    weight: 600,
    ..ROW_TITLE
};
const KEY_DEPTH: TextSpec = TextSpec {
    size: 10.0,
    weight: 500,
    ..ROW_TITLE
};
/// `.in-pair`: the gap between the drawing and the list, and the drawing's own size and greatest height.
const PAIR_GAP: f32 = 18.0;
const MOUSE: egui::Vec2 = vec2(300.0, 390.0);
const MOUSE_HEIGHT: f32 = 400.0;
/// The width at which the keys of a wide drawing would have the size of one in one column.
const ONE_COLUMN_BOARD: f32 = 667.0;
/// `.in-dot`: the radius of a number in the drawing, in its units.
const DOT: f32 = 12.0;
/// `.in-list button`: its sides, the space over and under its text, and between two.
const LIST_PAD: egui::Vec2 = vec2(8.0, 5.0);
const LIST_GAP: f32 = 2.0;
const LIST_TEXT_GAP: f32 = 10.0;
const CIRCLE: f32 = 22.0;
const LIST_NAME: TextSpec = TextSpec {
    size: 13.0,
    weight: 600,
    ..ROW_TITLE
};
const LIST_DOES: TextSpec = TextSpec {
    size: 12.0,
    weight: 500,
    ..ROW_TITLE
};
const NUMBER: TextSpec = TextSpec {
    size: 11.5,
    weight: 600,
    ..ROW_TITLE
};
const LEGEND_MARK: f32 = 12.0;
/// `.in-back svg`.
const BACK_ICON: f32 = 14.0;
/// The space before a group without a title.
const UNTITLED: f32 = 31.0;

/// The widest drawing: in a wider group it stands in the middle.
const BOARD_MAX: f32 = 1180.0;

/// How much larger the keys of a drawing are that is wider than one column (`.w-draw .in-key`).
fn board_scale(width: f32) -> f32 {
    if width > CONTENT_MAX {
        width / ONE_COLUMN_BOARD
    } else {
        1.0
    }
}

/// How high the line for the colour of a key is.
const UNDER: f32 = 5.0;

/// One key in a drawing.
pub(super) struct Cell<'a> {
    pub(super) position: KeyPosition,
    /// The name a screen reader says, with what the key does.
    pub(super) label: String,
    pub(super) cap: &'a str,
    /// The line under the cap, on the page of the depths.
    pub(super) below: Option<&'a str>,
    /// The colour of its light, as a line at its lower edge.
    pub(super) under: Option<Color32>,
    pub(super) changed: bool,
    pub(super) pending: bool,
    pub(super) on: bool,
}

impl Page<'_> {
    /// `--in-body`.
    pub(super) fn body(&self) -> Color32 {
        if self.pal.is_dark() {
            Color32::from_white_alpha(15)
        } else {
            mix(self.tone, 8, Mix::Color(self.pal.card))
        }
    }

    pub(super) fn keys(
        &self,
        ui: &mut Ui,
        core: &AppCore,
        page: &KeysPage<KeysView>,
        svgs: &mut Svgs,
    ) -> Option<Intent> {
        match page {
            KeysPage::Nothing => None,
            KeysPage::Notice(note) => {
                notice(ui, note, svgs, self.pal);
                None
            }
            KeysPage::Loading { title, note } => {
                skeleton(ui, title, note, svgs, self.pal);
                None
            }
            KeysPage::Shown(view) => self.shown(ui, core, view, svgs),
        }
    }

    fn shown(
        &self,
        ui: &mut Ui,
        core: &AppCore,
        view: &KeysView,
        svgs: &mut Svgs,
    ) -> Option<Intent> {
        let pal = self.pal;
        let chosen = view.chosen.as_ref().map(|c| c.position);
        let mut asked = self.older(ui, view.older.as_ref(), svgs);
        asked = self.key_profiles(ui, view.profiles.as_ref()).or(asked);
        asked = self.renew(ui, view.renew, svgs).or(asked);
        group_title(ui, view.title, pal);
        group(ui, pal, |ui| {
            if let Some((layers, shown)) = &view.layers {
                self.layers(ui, layers, *shown, view.presses);
            }
            if let Some(note) = &view.layer_note {
                note_line(ui, note, pal);
            }
            let picked = match &view.drawing {
                Drawing::Board(board) => {
                    let cells: Vec<Cell<'_>> =
                        view.keys.iter().map(|k| cell_of(k, chosen)).collect();
                    self.board(ui, board, &cells)
                }
                Drawing::List(spots) => self.pair(ui, view, spots, svgs),
            };
            self.remember(ui, picked);
            self.legend(ui, view.count.as_ref(), &view.hint);
        });
        let mut on_actions = false;
        if let Some(chosen) = &view.chosen {
            group_title(ui, &chosen.name, pal);
            group(ui, pal, |ui| {
                asked = self.chosen(ui, core, view, chosen, svgs).or(asked.take());
            });
            on_actions =
                !chosen.kinds.is_empty() && self.opened_kind(ui, chosen) == ActionKind::Actions;
        }
        let asked = self.back_all(ui, view.back_all.as_ref(), svgs).or(asked);
        if on_actions {
            let more = actions::button::foot();
            footnote_of(ui, &format!("{} {more}", view.footnote), pal);
        } else {
            footnote_of(ui, &view.footnote, pal);
        }
        asked
    }

    /// In place of a copy that no key can be changed against.
    fn renew(&self, ui: &mut Ui, can: Option<bool>, svgs: &mut Svgs) -> Option<Intent> {
        let can = can?;
        let mut asked = None;
        group(ui, self.pal, |ui| {
            let spec = plain(
                "Make a new copy",
                Some(
                    "The saved copy of these keys does not say which keys it is of, so no key is changed against it. A new copy takes \
                     what the keys do now as their original. The old file is kept.",
                ),
                None,
            );
            if row_act(ui, svgs, &spec, can, self.pal).clicked() && can {
                asked = Some(Intent::ChooseKeyCopy(self.device, KeyCopyChoice::New));
            }
        });
        asked
    }

    /// The profiles of the keyboard: the one in use, and a click on another one asks for it.
    fn key_profiles(&self, ui: &mut Ui, pick: Option<&ProfilePick>) -> Option<Intent> {
        let pick = pick?;
        let mut asked = None;
        group_title(ui, "Profile", self.pal);
        group(ui, self.pal, |ui| {
            note_line(ui, &pick.note, self.pal);
            let labels: Vec<&str> = pick.labels.iter().map(String::as_str).collect();
            let picked = self.strip(ui, &labels, Some(pick.in_use));
            if let Some(at) = picked.filter(|at| pick.enabled && *at != pick.in_use)
                && let Ok(at) = u8::try_from(at)
            {
                asked = Some(Intent::ChangeKeys(self.device, KeyRequest::Profile(at)));
            }
            write_line(ui, &pick.line, None::<&KeyRequest>, self.pal);
        });
        asked
    }

    /// The row "Put every original back…". A click only asks first.
    pub(super) fn back_all(
        &self,
        ui: &mut Ui,
        row: Option<&(bool, String)>,
        svgs: &mut Svgs,
    ) -> Option<Intent> {
        let (can, sub) = row?;
        let mut asked = None;
        ui.add_space(UNTITLED);
        group(ui, self.pal, |ui| {
            let spec = RowSpec {
                danger: *can,
                ..plain("Put every original back\u{2026}", Some(sub), None)
            };
            if row_act(ui, svgs, &spec, *can, self.pal).clicked() && *can {
                asked = Some(Intent::ChangeKeys(self.device, KeyRequest::PutAllBack));
            }
        });
        asked
    }

    /// The layers of a keyboard, of which one is shown.
    fn layers(&self, ui: &mut Ui, layers: &[u16], shown: u16, presses: bool) {
        let labels: Vec<String> = layers.iter().map(|l| format!("Layer {l}")).collect();
        let mut labels: Vec<&str> = labels.iter().map(String::as_str).collect();
        if presses {
            labels = PRESSES.to_vec();
        }
        let on = layers.iter().position(|l| *l == shown);
        if let Some(layer) = self.strip(ui, &labels, on).and_then(|i| layers.get(i)) {
            ui.data_mut(|d| d.insert_temp(self.id.with("layer"), *layer));
            ui.ctx().request_repaint();
        }
    }

    /// The key a click in the drawing chose is the open one from the next frame on.
    pub(super) fn remember(&self, ui: &Ui, picked: Option<KeyPosition>) {
        if let Some(position) = picked {
            ui.data_mut(|d| d.insert_temp(self.id.with("key"), position));
            ui.ctx().request_repaint();
        }
    }

    // ---- The keyboard

    /// `.in-board`: the key that was clicked.
    pub(super) fn board(
        &self,
        ui: &mut Ui,
        board: &Board,
        cells: &[Cell<'_>],
    ) -> Option<KeyPosition> {
        let width = ui.available_width();
        let narrow = width <= NARROW;
        let (pad, gap) = if narrow {
            (BOARD_PAD - 2.0, BOARD_GAP - 1.0)
        } else {
            (BOARD_PAD, BOARD_GAP)
        };
        let deep = cells.iter().any(|c| c.below.is_some());
        let drawn = width.min(BOARD_MAX);
        let scale = board_scale(drawn);
        let height = if deep { DEEP_KEY_HEIGHT } else { KEY_HEIGHT } * scale;
        let rows = f32::from(board.rows);
        let inside = rows * height + (rows - 1.0).max(0.0) * gap;
        let whole = inside + 2.0 * pad + 2.0;
        let (area, _) = ui.allocate_exact_size(
            vec2(width, DRAW_PAD + whole + DRAW_PAD_BOTTOM),
            Sense::hover(),
        );
        not_a_row(ui);
        let frame = Rect::from_min_size(
            area.min + vec2((width - drawn) / 2.0 + DRAW_PAD, DRAW_PAD),
            vec2(drawn - 2.0 * DRAW_PAD, whole),
        );
        ui.painter().rect(
            frame,
            radius(BOARD_RADIUS),
            self.body(),
            Stroke::new(1.0, self.pal.line),
            StrokeKind::Inside,
        );
        let keys = frame.shrink(pad + 1.0);
        // The gap after the last key of a row is outside.
        let quarter = (keys.width() + gap) / f32::from(board.width.max(1));
        let mut picked = None;
        for key in &board.keys {
            let Some(cell) = cells.get(key.index) else {
                continue;
            };
            let left = keys.left() + f32::from(key.x) * quarter;
            let top = keys.top() + f32::from(key.row) * (height + gap);
            let up = if key.tall { height + gap } else { 0.0 };
            let rect = Rect::from_min_max(
                pos2(left, top - up),
                pos2(left + f32::from(key.width) * quarter - gap, top + height),
            );
            if self.key(ui, rect, cell, (narrow, scale)).clicked() {
                picked = Some(cell.position);
            }
        }
        picked
    }

    /// `.in-key`.
    fn key(&self, ui: &Ui, rect: Rect, cell: &Cell<'_>, (narrow, scale): (bool, f32)) -> Response {
        let pal = self.pal;
        let response = self.part(ui, rect, cell, KEY_RADIUS);
        let plain = if pal.is_dark() {
            Color32::from_white_alpha(20)
        } else {
            pal.card
        };
        let fill = match (cell.changed, pal.is_dark()) {
            (false, _) => plain,
            (true, true) => mix(self.tone, 38, Mix::Transparent),
            (true, false) => mix(self.tone, 34, Mix::Color(pal.card)),
        };
        let line = if cell.changed {
            self.tone
        } else if response.hovered() && !cell.on {
            pal.text_3
        } else {
            pal.line
        };
        let painter = ui.painter();
        let round = radius(KEY_RADIUS);
        if cell.on {
            let ring = Stroke::new(2.0, pal.text);
            painter.rect(rect, round, fill, ring, StrokeKind::Outside);
        } else {
            painter.rect_filled(rect.translate(vec2(0.0, 1.0)), round, pal.fill_2);
            if !pal.is_dark() {
                painter.rect_filled(rect, round, pal.card);
            }
            painter.rect(
                rect,
                round,
                fill,
                Stroke::new(1.0, line),
                StrokeKind::Inside,
            );
        }
        if let Some(under) = cell.under {
            // `inset 0 -5px`: the lower part of the same rounded shape.
            let low = Rect::from_min_max(pos2(rect.left(), rect.bottom() - UNDER), rect.max);
            painter.with_clip_rect(low).rect_filled(rect, round, under);
        }
        if cell.pending {
            outline(painter, rect, KEY_RADIUS, self.tone);
        }
        let shrink = |spec: TextSpec| TextSpec {
            size: if narrow {
                spec.size - 1.0
            } else {
                spec.size * scale
            },
            ..spec
        };
        let room = rect.width() - 2.0;
        let cap = galley_ellipsized(ui, cell.cap, shrink(KEY), pal.text, room);
        let ink = if cell.changed { pal.text } else { pal.text_2a };
        let below = cell
            .below
            .map(|text| galley_ellipsized(ui, text, KEY_DEPTH, ink, room));
        let height = cap.size().y + below.as_ref().map_or(0.0, |b| b.size().y);
        let mut y = rect.center().y - height / 2.0;
        for (text, ink) in std::iter::once((cap, pal.text)).chain(below.map(|b| (b, ink))) {
            let at = pos2(rect.center().x - text.size().x / 2.0, y);
            y += text.size().y;
            painter.galley(at, text, ink);
        }
        response
    }

    /// What a key, a row of the list and a number in the drawing have in common: a click chooses it.
    fn part(&self, ui: &Ui, rect: Rect, cell: &Cell<'_>, corner: f32) -> Response {
        let response = ui
            .interact(rect, self.id.with(("part", cell.position)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        response.widget_info(|| {
            WidgetInfo::selected(WidgetType::Button, true, cell.on, cell.label.clone())
        });
        focus::register(&response, corner);
        response
    }

    // ---- The mouse

    /// `.in-list` alone, in one column: the entry that was clicked.
    pub(super) fn list(
        &self,
        ui: &mut Ui,
        keys: &[KeyCell],
        chosen: Option<KeyPosition>,
    ) -> Option<KeyPosition> {
        let height = |text| {
            galley(ui, "Mg", text, Color32::WHITE, f32::INFINITY)
                .size()
                .y
        };
        let line = height(LIST_NAME) + height(LIST_DOES) + 2.0 * LIST_PAD.y;
        let width = ui.available_width();
        let all = count(keys.len()) * (line + LIST_GAP) - LIST_GAP;
        let size = vec2(width, DRAW_PAD_BOTTOM + all.max(0.0) + DRAW_PAD);
        let (area, _) = ui.allocate_exact_size(size, Sense::hover());
        not_a_row(ui);
        let mut picked = None;
        for (index, key) in keys.iter().enumerate() {
            let top = area.top() + DRAW_PAD_BOTTOM + count(index) * (line + LIST_GAP);
            let at = pos2(area.left() + DRAW_PAD, top);
            let rect = Rect::from_min_size(at, vec2(width - 2.0 * DRAW_PAD, line));
            if self.list_row(ui, rect, index, key, &cell_of(key, chosen)) {
                picked = Some(key.position);
            }
        }
        picked
    }

    /// `.in-pair`: the drawing with the numbers, and the list. A device without a drawing has two lists.
    fn pair(
        &self,
        ui: &mut Ui,
        view: &KeysView,
        spots: &[(usize, [f32; 2])],
        svgs: &mut Svgs,
    ) -> Option<KeyPosition> {
        let chosen = view.chosen.as_ref().map(|c| c.position);
        let line = {
            let name = galley(ui, "Mg", LIST_NAME, Color32::WHITE, f32::INFINITY);
            let does = galley(ui, "Mg", LIST_DOES, Color32::WHITE, f32::INFINITY);
            name.size().y + does.size().y + 2.0 * LIST_PAD.y
        };
        let all: Vec<usize> = (0..view.keys.len()).collect();
        let first = if spots.is_empty() {
            all.len().div_ceil(2)
        } else {
            0
        };
        let (left, right) = all.split_at(first);
        let column = (ui.available_width() - 2.0 * DRAW_PAD - PAIR_GAP) / 2.0;
        let list = count(left.len().max(right.len())) * (line + LIST_GAP) - LIST_GAP;
        let scale = (column / MOUSE.x).min(MOUSE_HEIGHT / MOUSE.y);
        let drawn = if spots.is_empty() {
            0.0
        } else {
            MOUSE.y * scale
        };
        let height = list.max(drawn);
        let (area, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), DRAW_PAD + height + DRAW_PAD_BOTTOM),
            Sense::hover(),
        );
        not_a_row(ui);
        let top_left = area.min + vec2(DRAW_PAD, DRAW_PAD);
        let mut picked = None;
        if !spots.is_empty() {
            let centre = top_left + vec2(column / 2.0, height / 2.0);
            let rect = Rect::from_center_size(centre, MOUSE * scale);
            picked = self.mouse(ui, (rect, scale), view, spots, svgs);
        }
        let columns = [(left, top_left.x), (right, top_left.x + column + PAIR_GAP)];
        for (indices, x) in columns {
            for (n, index) in indices.iter().enumerate() {
                let Some(key) = view.keys.get(*index) else {
                    continue;
                };
                let top = top_left.y + count(n) * (line + LIST_GAP);
                let rect = Rect::from_min_size(pos2(x, top), vec2(column, line));
                if self.list_row(ui, rect, *index, key, &cell_of(key, chosen)) {
                    picked = Some(key.position);
                }
            }
        }
        picked
    }

    /// The drawing of the mouse. The numbers in it can be clicked too; the list has the names.
    fn mouse(
        &self,
        ui: &Ui,
        (rect, scale): (Rect, f32),
        view: &KeysView,
        spots: &[(usize, [f32; 2])],
        svgs: &mut Svgs,
    ) -> Option<KeyPosition> {
        let pal = self.pal;
        let style = ArtStyle::Stage {
            drop_shadow: (0.0, 0.0, 0.0),
        };
        let colors = (pal.text_2a, self.body());
        let square = Rect::from_center_size(rect.center(), square(rect.height()));
        paint_art(ui, svgs, Art::Buttons, style, colors, square);
        let chosen = view.chosen.as_ref().map(|c| c.position);
        let mut picked = None;
        for (index, [x, y]) in spots {
            let Some(key) = view.keys.get(*index) else {
                continue;
            };
            let at = rect.min + vec2(*x, *y) * scale;
            let round = Rect::from_center_size(at, vec2(DOT, DOT) * 2.0 * scale);
            let response = ui
                .interact(round, self.id.with(("dot", key.position)), Sense::CLICK)
                .on_hover_text(&key.name)
                .on_hover_cursor(CursorIcon::PointingHand);
            response.widget_info(|| {
                let name = format!("{}, in the drawing", key.name);
                WidgetInfo::labeled(WidgetType::Button, true, name)
            });
            let on = chosen == Some(key.position);
            let (fill, ink) = match (on, pal.is_dark()) {
                (true, true) => (Color32::WHITE, Color32::from_rgb(0x14, 0x16, 0x1e)),
                (true, false) => (pal.text, pal.card),
                (false, true) => (Color32::from_rgb(0x2a, 0x2d, 0x38), pal.text),
                (false, false) => (pal.card, pal.text),
            };
            let stroke = match (on, key.changed) {
                (true, _) => Stroke::new(1.5 * scale, fill),
                (false, true) => Stroke::new(3.0 * scale, self.tone),
                (false, false) => Stroke::new(1.5 * scale, pal.text_2a),
            };
            let painter = ui.painter();
            painter.circle(at, DOT * scale, fill, stroke);
            let number = galley(
                ui,
                &index.saturating_add(1).to_string(),
                NUMBER,
                ink,
                f32::INFINITY,
            );
            painter.galley(at - number.size() / 2.0, number, ink);
            if response.clicked() {
                picked = Some(key.position);
            }
        }
        picked
    }

    /// `.in-list button`: whether it was clicked.
    fn list_row(&self, ui: &Ui, rect: Rect, index: usize, key: &KeyCell, cell: &Cell<'_>) -> bool {
        let pal = self.pal;
        let response = self.part(ui, rect, cell, 12.0);
        let painter = ui.painter();
        if cell.on || response.hovered() {
            let fill = if cell.on { pal.fill_2 } else { pal.fill };
            painter.rect_filled(rect, radius(12.0), fill);
        }
        let centre = pos2(rect.left() + LIST_PAD.x + CIRCLE / 2.0, rect.center().y);
        painter.circle_stroke(centre, CIRCLE / 2.0 - 0.5, Stroke::new(1.0, pal.text_3));
        let number = index.saturating_add(1).to_string();
        let number = galley(ui, &number, NUMBER, pal.text, f32::INFINITY);
        painter.galley(centre - number.size() / 2.0, number, pal.text);
        let x = centre.x + CIRCLE / 2.0 + LIST_TEXT_GAP;
        let room = rect.right() - LIST_PAD.x - x;
        let more = match (key.changed, key.fixed) {
            (true, _) => " \u{b7} changed",
            (false, true) => " \u{b7} can't be changed",
            (false, false) => "",
        };
        let ink = if key.changed { pal.text } else { pal.text_2a };
        let name = galley_ellipsized(ui, &key.name, LIST_NAME, pal.text, room);
        let does = format!("{}{more}", key.does);
        let does = galley_ellipsized(ui, &does, LIST_DOES, ink, room);
        let top = rect.top() + LIST_PAD.y;
        let below = top + name.size().y;
        painter.galley(pos2(x, top), name, pal.text);
        painter.galley(pos2(x, below), does, ink);
        if key.pending {
            outline(painter, rect, 12.0, self.tone);
        }
        response.clicked()
    }

    /// `.in-legend`.
    pub(super) fn legend(&self, ui: &mut Ui, count: Option<&Count>, hint: &str) {
        let text = count.map(|c| c.text.as_str());
        let mark = count.is_some_and(|c| c.some);
        let pal = self.pal;
        let margin = 20.0;
        let width = ui.available_width();
        let hint_room = if text.is_some() {
            (width - 2.0 * margin) * 0.75
        } else {
            width - 2.0 * margin
        };
        let hint = galley(ui, hint, ROW_SUB, pal.text_2a, hint_room);
        let size = vec2(width, 6.0 + hint.size().y + 14.0);
        let (area, response) = ui.allocate_exact_size(size, Sense::hover());
        not_a_row(ui);
        let said = [text.unwrap_or_default(), hint.text()].join(" ");
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, said.trim()));
        let middle = area.top() + 6.0 + hint.size().y / 2.0;
        let painter = ui.painter();
        let mut x = area.left() + margin;
        if mark {
            let centre = pos2(x + LEGEND_MARK / 2.0, middle);
            painter.rect(
                Rect::from_center_size(centre, square(LEGEND_MARK)),
                radius(4.0),
                mix(self.tone, 36, Mix::Transparent),
                Stroke::new(1.0, self.tone),
                StrokeKind::Inside,
            );
            x += LEGEND_MARK + 8.0;
        }
        if let Some(text) = text {
            let text = galley(ui, text, ROW_SUB, pal.text, f32::INFINITY);
            painter.galley(pos2(x, middle - text.size().y / 2.0), text, pal.text);
        }
        let at = pos2(area.right() - margin - hint.size().x, area.top() + 6.0);
        painter.galley(at, hint, pal.text_2a);
    }

    // ---- The key that is chosen

    /// The kind that was opened here, or that of what the key does.
    fn opened_kind(&self, ui: &Ui, chosen: &ChosenKey) -> ActionKind {
        let key = self.id.with(("kind", chosen.position));
        let opened: Option<ActionKind> = ui.data(|d| d.get_temp(key));
        opened
            .filter(|k| chosen.kinds.contains(k))
            .unwrap_or(chosen.kind)
    }

    fn chosen(
        &self,
        ui: &mut Ui,
        core: &AppCore,
        view: &KeysView,
        chosen: &ChosenKey,
        svgs: &mut Svgs,
    ) -> Option<Intent> {
        let pal = self.pal;
        let write =
            |position, change| Intent::ChangeKeys(self.device, KeyRequest::One(position, change));
        let mut asked = None;
        let icon = chosen.back.map(|can| back_icon(ui, svgs, pal, can));
        row_with(
            ui,
            svgs,
            &plain(&chosen.does, Some(&chosen.sub), None),
            pal,
            |ui| {
                if let (Some(can), Some(icon)) = (chosen.back, &icon)
                    && self.back_button(ui, BACK, can, icon)
                {
                    asked = Some(write(chosen.position, KeyChange::Original));
                }
            },
        );
        let again = write_line(ui, &view.line, view.retry.as_ref(), pal);
        asked = again
            .map(|requested| Intent::ChangeKeys(self.device, requested))
            .or(asked);
        if chosen.kinds.is_empty() {
            return asked;
        }
        self.layer_notes(ui, view, svgs);
        let key = self.id.with(("kind", chosen.position));
        let kind = self.opened_kind(ui, chosen);
        if let Some(kind) = self.kinds(ui, &chosen.kinds, kind) {
            ui.data_mut(|d| d.insert_temp(key, kind));
            ui.ctx().request_repaint();
        }
        if kind == ActionKind::Actions {
            return actions::button::show(ui, core, self.device, (view, chosen), svgs, pal)
                .or(asked);
        }
        if kind == ActionKind::Macros
            && let Some(macros) = &view.macros
        {
            let given = self.macro_chips(ui, core, chosen, macros, view.enabled, svgs);
            return given.or(asked);
        }
        if matches!(kind, ActionKind::Layers | ActionKind::TapHold) {
            let change = self.layer_parts(ui, view, chosen, kind, svgs);
            return change.map(|to| write(chosen.position, to)).or(asked);
        }
        if kind == ActionKind::Several {
            let sent = self.together(ui, view, chosen, svgs);
            return sent
                .map(|requested| Intent::ChangeKeys(self.device, requested))
                .or(asked);
        }
        let chips = view.chips(kind);
        let names: Vec<String> = chips
            .iter()
            .map(|c| format!("{}: {}", chosen.name, c.label))
            .collect();
        let specs: Vec<ChipSpec<'_>> = chips
            .iter()
            .map(|c| ChipSpec {
                label: &c.label,
                on: c.on,
                pending: c.pending,
                enabled: view.enabled,
                dot: None,
            })
            .collect();
        let picked = pick_specs(ui, &specs, &names, self.tone, pal);
        if let Some(note) = view.chips_note(kind) {
            note_line(ui, note, pal);
        }
        picked
            .and_then(|i| chips.get(i))
            .filter(|c| !c.on)
            .map(|c| write(chosen.position, c.change))
            .or(asked)
    }

    /// `.in-cats`: the kinds of action; the one that was clicked.
    fn kinds(&self, ui: &mut Ui, kinds: &[ActionKind], open: ActionKind) -> Option<ActionKind> {
        let labels: Vec<&str> = kinds.iter().map(|k| k.label()).collect();
        let on = kinds.iter().position(|k| *k == open);
        let picked = self.strip(ui, &labels, on);
        picked.and_then(|i| kinds.get(i).copied())
    }

    /// `.in-back`: "Put the original back".
    pub(super) fn back_button(
        &self,
        ui: &mut Ui,
        words: &str,
        can: bool,
        icon: &TextureHandle,
    ) -> bool {
        let pal = self.pal;
        let ink = back_ink(pal, can);
        let text = galley(ui, words, BTN_SMALL, ink, f32::INFINITY);
        let width = 2.0 * BTN_SMALL_PAD_X + BACK_ICON + 6.0 + text.size().x;
        let sense = if can { Sense::click() } else { Sense::hover() };
        let (rect, response) = ui.allocate_exact_size(vec2(width, BTN_SMALL_HEIGHT), sense);
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, can, words));
        focus::register(&response, BTN_SMALL_HEIGHT / 2.0);
        let fill = if can && response.hovered() {
            pal.fill_2
        } else {
            faded(pal.fill, if can { 1.0 } else { DISABLED_OPACITY })
        };
        ui.painter()
            .rect_filled(rect, radius(BTN_SMALL_HEIGHT / 2.0), fill);
        let left = rect.left() + BTN_SMALL_PAD_X;
        let at = Rect::from_center_size(
            pos2(left + BACK_ICON / 2.0, rect.center().y),
            square(BACK_ICON),
        );
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter().image(icon.id(), at, whole, Color32::WHITE);
        let at = pos2(
            left + BACK_ICON + 6.0,
            rect.center().y - text.size().y / 2.0,
        );
        ui.painter().galley(at, text, ink);
        if can && response.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        can && response.clicked()
    }
}

/// The icon of "Put the original back", for `Page::back_button`.
pub(super) fn back_icon(ui: &Ui, svgs: &mut Svgs, pal: &Palette, can: bool) -> TextureHandle {
    svgs.icon(ui.ctx(), Icon::PutBack, back_ink(pal, can), BACK_ICON)
}

fn back_ink(pal: &Palette, can: bool) -> Color32 {
    faded(pal.text, if can { 1.0 } else { DISABLED_OPACITY })
}

/// A key on this page: its name says what it does when that is not what is printed on it.
fn cell_of(key: &KeyCell, chosen: Option<KeyPosition>) -> Cell<'_> {
    let mut label = key.name.clone();
    if let Some(does) = &key.instead {
        label.push_str(": ");
        label.push_str(does);
    }
    if key.changed {
        label.push_str(", changed");
    } else if key.fixed {
        label.push_str(", can't be changed");
    }
    Cell {
        position: key.position,
        label,
        cap: &key.cap,
        below: None,
        under: None,
        changed: key.changed,
        pending: key.pending,
        on: chosen == Some(key.position),
    }
}
