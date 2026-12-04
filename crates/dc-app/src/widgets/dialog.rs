//! The confirmation dialog (mock `.scrim`, `.dialog`, design/mock/index.html:327-340, :815-832).

use egui::epaint::Shadow;
use egui::text::LayoutJob;
use egui::{
    Align2, Color32, Context, Frame, Id, Key, Margin, Modifiers, Order, Rect, Sense, Shape, Stroke,
    StrokeKind, Ui, UiBuilder, WidgetInfo, WidgetType, pos2, vec2,
};

use super::button::{BtnKind, btn_sized};
use super::{galley, paint_icon, radius, square, to_u8};
use crate::paint::shadow::css_shadow;
use crate::paint::svg::{Icon, Svgs};
use crate::theme::effect::{
    DIALOG_SHADOW_DARK, DIALOG_SHADOW_LIGHT, RgbaShadow, SCRIM_ALPHA, SCRIM_RGB,
};
use crate::theme::size::{
    DIALOG_ACTIONS_GAP, DIALOG_BODY_MARGIN_BOTTOM, DIALOG_BORDER_RADIUS, DIALOG_BTN_HEIGHT,
    DIALOG_ICON_MARGIN_BOTTOM, DIALOG_ICON_SIZE, DIALOG_PAD_BOTTOM, DIALOG_PAD_TOP, DIALOG_PAD_X,
    DIALOG_TITLE_MARGIN_BOTTOM, DIALOG_WIDTH, FACTS_BORDER_RADIUS, FACTS_GAP, FACTS_MARGIN_BOTTOM,
    FACTS_MARGIN_TOP, FACTS_PAD_X, FACTS_PAD_Y,
};
use crate::theme::text::{
    self, DIALOG_BODY, DIALOG_BODY_BOLD, DIALOG_TITLE, FACTS_ROW, FACTS_VALUE,
};
use crate::theme::tokens::Palette;

/// What a dialog says.
#[derive(Clone, Copy, Debug)]
pub struct DialogSpec<'a> {
    /// The icon.
    pub icon: Icon,
    /// Its colour.
    pub icon_color: Color32,
    /// The title.
    pub title: &'a str,
    /// The paragraph, in runs: text and whether it is bold.
    pub body: &'a [(&'a str, bool)],
    /// The facts: a name and its value.
    pub facts: &'a [(&'a str, &'a str)],
    /// The cancel button's text.
    pub cancel: &'a str,
    /// The confirm button's text.
    pub confirm: &'a str,
    /// The confirm button's fill.
    pub confirm_kind: BtnKind,
}

/// What the dialog reports in one frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogOutcome {
    /// Still open.
    Open,
    /// The cancel button was pressed.
    Cancel,
    /// Escape was pressed: the dialog is dismissed without any button having been chosen.
    Escape,
    /// Confirmed.
    Confirm,
}

/// The 1 px line of the frame, in points.
const BORDER: f32 = 1.0;
/// The space a dialog keeps between its card and the window's top and bottom edges when the
/// window is shorter than the card (the app's own; the mock's window is never that short).
const DIALOG_SCREEN_MARGIN: f32 = 16.0;
/// The least height the scrolling body keeps, in a window too short for anything better.
const DIALOG_MIN_BODY: f32 = 60.0;

/// A CSS shadow with a colour and a spread, as egui's.
fn shadow_of(spec: RgbaShadow) -> Shadow {
    let [r, g, b] = spec.rgb;
    let alpha = to_u8(spec.alpha * 255.0);
    let mut shadow = css_shadow(
        spec.x,
        spec.y,
        spec.blur,
        Color32::from_rgba_unmultiplied(r, g, b, alpha),
    );
    shadow.spread = to_u8(spec.spread);
    shadow
}

/// Shows the dialog over everything, with a scrim that takes every click, and reports a button.
///
/// Escape dismisses it ([`DialogOutcome::Escape`], which is not a button). Enter and a click on the scrim do nothing, and no widget under the card takes
/// the keyboard (`Memory::set_modal_layer`): a sensitive action is confirmed
/// with the confirm button only (rule A4). The scrim has no blur: the window is solid
/// ([`Material::Solid`](crate::theme::tokens::Material::Solid), design/mock/index.html:368-371).
pub fn dialog(
    ctx: &Context,
    spec: &DialogSpec<'_>,
    svgs: &mut Svgs,
    pal: &Palette,
) -> DialogOutcome {
    dialog_with(ctx, spec, svgs, pal, true, |_| {})
}

/// As [`dialog`], with `body` drawn between the facts (if any) and the buttons
/// (the passkey and the code field of the Add flow's dialogs, design/mock/index.html:1203-1215).
/// A `spec` with an empty `confirm` draws one button, full width (the "show code" dialog); a
/// `confirm_enabled` of `false` dims the confirm button and takes no click from it (a code not
/// typed yet). `spec.facts` are drawn when there are any, then `body`.
pub fn dialog_with(
    ctx: &Context,
    spec: &DialogSpec<'_>,
    svgs: &mut Svgs,
    pal: &Palette,
    confirm_enabled: bool,
    body: impl FnOnce(&mut Ui),
) -> DialogOutcome {
    let screen = ctx.content_rect();
    let [r, g, b] = SCRIM_RGB;
    let scrim = Color32::from_rgba_unmultiplied(r, g, b, to_u8(SCRIM_ALPHA * 255.0));
    egui::Area::new(Id::new("dc-dialog-scrim"))
        .order(Order::Foreground)
        .fixed_pos(screen.min)
        .interactable(true)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::CLICK | Sense::DRAG);
            ui.painter().rect_filled(rect, 0.0, scrim);
        });
    let mut outcome = DialogOutcome::Open;
    // The shadow layers: the first listed is on top, so the second goes in the slot before the
    // frame's own shadow.
    let layers = if pal.is_dark() {
        DIALOG_SHADOW_DARK
    } else {
        DIALOG_SHADOW_LIGHT
    };
    let card = egui::Area::new(Id::new("dc-dialog"))
        .order(Order::Tooltip)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            let under = ui.painter().add(Shape::Noop);
            let corner = radius(DIALOG_BORDER_RADIUS);
            let frame = Frame::new()
                .fill(pal.window)
                .stroke(Stroke::new(BORDER, pal.line))
                .corner_radius(corner)
                .inner_margin(Margin {
                    left: DIALOG_PAD_X as i8,
                    right: DIALOG_PAD_X as i8,
                    top: DIALOG_PAD_TOP as i8,
                    bottom: DIALOG_PAD_BOTTOM as i8,
                })
                .shadow(shadow_of(layers[0]));
            let shown = frame.show(ui, |ui| {
                outcome = contents(ui, spec, svgs, pal, confirm_enabled, body);
            });
            ui.painter().set(
                under,
                shadow_of(layers[1]).as_shape(shown.response.rect, corner),
            );
        });
    // Modal for the keyboard as well as the pointer: nothing under the card takes focus, so a
    // stray Enter or Space cannot act on a widget behind a confirmation (rule A4).
    ctx.memory_mut(|m| m.set_modal_layer(card.response.layer_id));
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        outcome = DialogOutcome::Escape;
    }
    outcome
}

/// What is inside the card: the icon, title, paragraph, facts and the two buttons, in the 330 px
/// the 380 px card leaves.
fn contents(
    ui: &mut Ui,
    spec: &DialogSpec<'_>,
    svgs: &mut Svgs,
    pal: &Palette,
    confirm_enabled: bool,
    custom: impl FnOnce(&mut Ui),
) -> DialogOutcome {
    let width = DIALOG_WIDTH - 2.0 * (BORDER + DIALOG_PAD_X);
    ui.set_width(width);
    // Everything above the buttons scrolls when the window is shorter than the card; the buttons
    // are always in view (a confirmation can always be answered, rule A4). A window tall enough
    // for the card sees no scroll area at all.
    let furniture = DIALOG_PAD_TOP + DIALOG_PAD_BOTTOM + 2.0 * BORDER + DIALOG_BTN_HEIGHT;
    let room = ui.ctx().content_rect().height() - 2.0 * DIALOG_SCREEN_MARGIN - furniture;
    egui::ScrollArea::vertical()
        .max_height(room.max(DIALOG_MIN_BODY))
        .auto_shrink([true, true])
        .show(ui, |ui| {
            // The icon, centred.
            let (area, _) = ui.allocate_exact_size(
                vec2(width, DIALOG_ICON_SIZE + DIALOG_ICON_MARGIN_BOTTOM),
                Sense::hover(),
            );
            let icon = Rect::from_center_size(
                pos2(area.center().x, area.top() + DIALOG_ICON_SIZE / 2.0),
                square(DIALOG_ICON_SIZE),
            );
            paint_icon(ui, svgs, spec.icon, spec.icon_color, icon);
            // The title.
            // Centred per line, like the body: `halign: Center` puts the galley's rect around its anchor.
            let mut job = LayoutJob::single_section(
                spec.title.to_owned(),
                text::format(DIALOG_TITLE, pal.text),
            );
            job.halign = egui::Align::Center;
            job.wrap.max_width = width;
            let title = ui.ctx().fonts_mut(|f| f.layout_job(job));
            let (area, response) = ui.allocate_exact_size(
                vec2(width, title.size().y + DIALOG_TITLE_MARGIN_BOTTOM),
                Sense::hover(),
            );
            // The dialog's words are read aloud too: a confirmation names the device and the effect
            // (rule A4) for everyone.
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, title.text()));
            ui.painter()
                .galley(pos2(area.center().x, area.top()), title, pal.text);
            // The paragraph, centred, its runs in one text; the margin below it collapses into the
            // facts' own (the larger of 10 and 14).
            let mut job = LayoutJob::default();
            for (run, bold) in spec.body {
                let which = if *bold { DIALOG_BODY_BOLD } else { DIALOG_BODY };
                job.append(run, 0.0, text::format(which, pal.text_2a));
            }
            job.halign = egui::Align::Center;
            job.wrap.max_width = width;
            let body = ui.ctx().fonts_mut(|f| f.layout_job(job));
            // Without facts the body's own margin meets the paragraph's (they collapse).
            let gap = if spec.facts.is_empty() {
                DIALOG_BODY_MARGIN_BOTTOM
            } else {
                DIALOG_BODY_MARGIN_BOTTOM.max(FACTS_MARGIN_TOP)
            };
            let (area, response) =
                ui.allocate_exact_size(vec2(width, body.size().y + gap), Sense::hover());
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, body.text()));
            ui.painter().galley(
                // `halign: Center` already puts the galley's rect around its anchor x.
                pos2(area.center().x, area.top()),
                body,
                pal.text_2a,
            );
            if !spec.facts.is_empty() {
                facts(ui, spec, width, pal);
            }
            custom(ui);
            // The space after the last row (an `add_space` moves the cursor, not the rect the
            // scroll area measures) belongs to the body.
            ui.expand_to_include_y(ui.cursor().top());
        });
    actions(ui, spec, width, confirm_enabled, pal)
}

/// The facts box: a name at the left and its value, bold, at the right, one row each.
fn facts(ui: &mut Ui, spec: &DialogSpec<'_>, width: f32, pal: &Palette) {
    let inner = width - 2.0 * (BORDER + FACTS_PAD_X);
    // As the mock's flex row (`justify-content: space-between`, :336): the name keeps its own width
    // (its longest word is its minimum, and every name is one word), the value takes the rest, and
    // a value that does not fit wraps in a box that starts after the name, text left-aligned.
    let rows: Vec<_> = spec
        .facts
        .iter()
        .map(|(name, value)| {
            let name = galley(ui, name, FACTS_ROW, pal.text_2a, inner - FACTS_GAP);
            let avail = inner - FACTS_GAP - name.size().x;
            let one_line = galley(ui, value, FACTS_VALUE, pal.text, f32::INFINITY);
            let (value, value_width) = if one_line.size().x <= avail {
                let width = one_line.size().x;
                (one_line, width)
            } else {
                (galley(ui, value, FACTS_VALUE, pal.text, avail), avail)
            };
            let height = name.size().y.max(value.size().y) + 2.0 * FACTS_PAD_Y;
            (name, (value, value_width), height)
        })
        .collect();
    let separators = super::count(rows.len() - 1);
    let height = rows.iter().map(|r| r.2).sum::<f32>() + separators + 2.0 * BORDER;
    let (area, _) =
        ui.allocate_exact_size(vec2(width, height + FACTS_MARGIN_BOTTOM), Sense::hover());
    let rect = Rect::from_min_size(area.min, vec2(width, height));
    // One label per fact, name then value, over the row it is drawn in.
    let mut top = rect.top() + BORDER;
    for (index, (name, (value, _), row)) in rows.iter().enumerate() {
        top += if index > 0 { BORDER } else { 0.0 };
        let at = Rect::from_min_size(pos2(rect.left(), top), vec2(width, *row));
        let response = ui.interact(at, ui.id().with(("dc-dialog-fact", index)), Sense::hover());
        response.widget_info(|| {
            WidgetInfo::labeled(
                WidgetType::Label,
                true,
                format!("{} {}", name.text(), value.text()),
            )
        });
        top += row;
    }
    ui.painter().rect(
        rect,
        radius(FACTS_BORDER_RADIUS),
        pal.surface,
        Stroke::new(BORDER, pal.line),
        StrokeKind::Inside,
    );
    let mut y = rect.top() + BORDER;
    for (index, (name, (value, value_width), row)) in rows.into_iter().enumerate() {
        if index > 0 {
            ui.painter().line_segment(
                [
                    pos2(rect.left() + BORDER, y + 0.5),
                    pos2(rect.right() - BORDER, y + 0.5),
                ],
                Stroke::new(BORDER, pal.sep),
            );
            y += BORDER;
        }
        let middle = y + row / 2.0;
        let left = rect.left() + BORDER + FACTS_PAD_X;
        let right = rect.right() - BORDER - FACTS_PAD_X;
        ui.painter()
            .galley(pos2(left, middle - name.size().y / 2.0), name, pal.text_2a);
        ui.painter().galley(
            pos2(right - value_width, middle - value.size().y / 2.0),
            value,
            pal.text,
        );
        y += row;
    }
}

/// The two buttons, each half the width less half the gap.
fn actions(
    ui: &mut Ui,
    spec: &DialogSpec<'_>,
    width: f32,
    confirm_enabled: bool,
    pal: &Palette,
) -> DialogOutcome {
    let (area, _) = ui.allocate_exact_size(vec2(width, DIALOG_BTN_HEIGHT), Sense::hover());
    if spec.confirm.is_empty() {
        // One button takes the row (`.dialog-actions .btn { flex: 1 }`).
        let size = vec2(width, DIALOG_BTN_HEIGHT);
        let only = ui
            .scope_builder(
                UiBuilder::new().max_rect(Rect::from_min_size(area.min, size)),
                |ui| btn_sized(ui, spec.cancel, BtnKind::Plain, size, true, pal).clicked(),
            )
            .inner;
        return if only {
            DialogOutcome::Cancel
        } else {
            DialogOutcome::Open
        };
    }
    let each = (width - DIALOG_ACTIONS_GAP) / 2.0;
    let size = vec2(each, DIALOG_BTN_HEIGHT);
    let left = Rect::from_min_size(area.min, size);
    let right = Rect::from_min_size(pos2(left.right() + DIALOG_ACTIONS_GAP, area.top()), size);
    let cancel = ui
        .scope_builder(UiBuilder::new().max_rect(left), |ui| {
            btn_sized(ui, spec.cancel, BtnKind::Plain, size, true, pal).clicked()
        })
        .inner;
    let confirm = ui
        .scope_builder(UiBuilder::new().max_rect(right), |ui| {
            btn_sized(
                ui,
                spec.confirm,
                spec.confirm_kind,
                size,
                confirm_enabled,
                pal,
            )
            .clicked()
        })
        .inner;
    // A click on both in one frame is not possible; Cancel wins if it were.
    if cancel {
        DialogOutcome::Cancel
    } else if confirm {
        DialogOutcome::Confirm
    } else {
        DialogOutcome::Open
    }
}
