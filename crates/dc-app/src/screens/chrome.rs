//! The window's own frame: the drag region, the minimize, maximize and close buttons of the OS
//! the app runs on, and the resize zones of an undecorated window (design/mock/index.html:111-129,
//! :559-567; design/mock/NOTES.md, "P0-1 Window" and "P0-4 Keyboard focus").
//!
//! The buttons are drawn last in the frame, so they are the last stops in the tab order and
//! never the first. The drag region and the resize zones only sense a drag, so they are not stops
//! at all.

use egui::{
    Color32, CursorIcon, Rect, Sense, Stroke, StrokeKind, Ui, ViewportCommand, WidgetInfo,
    WidgetType, pos2, vec2,
};

use super::shell::float_panel;
use crate::paint::glass::GlassSpec;
use crate::theme::frame::{
    CONTENT_PAD_TOP_RIGHT_CHROME, MAIN_BAR_RIGHT_CHROME, WINBTN_GLYPH, WINBTN_HEIGHT,
    WINBTN_STROKE, WINBTN_WIDTH, WINCTL_BORDER, WINCTL_GAP, WINCTL_PAD, WINCTL_RIGHT, WINCTL_TOP,
};
use crate::theme::size::{
    DOT_SIZE, DOTS_GAP, SIDEBAR_BORDER_WIDTH, SIDEBAR_MARGIN_LEFT, SIDEBAR_MARGIN_TOP,
    TITLEBAR_HEIGHT, TITLEBAR_PAD_X,
};
use crate::theme::tokens::{DOT_CLOSE, DOT_MAXIMIZE, DOT_MINIMIZE, Palette};
use crate::widgets::{count, focus, radius, square};
use crate::window::{self, Chrome, resize_cursor, resize_zones, toggle_maximized};

/// One of the window's three buttons.
#[derive(Clone, Copy)]
enum Action {
    Close,
    Minimize,
    Maximize,
}

impl Action {
    /// Left to right on the right-hand chrome (Windows and GNOME order).
    const RIGHT: [Self; 3] = [Self::Minimize, Self::Maximize, Self::Close];
    /// Left to right as macOS draws its traffic lights.
    const MAC: [Self; 3] = [Self::Close, Self::Minimize, Self::Maximize];

    /// The accessible name; the mock's dots have none (gap G29).
    fn name(self) -> &'static str {
        match self {
            Self::Close => "Close",
            Self::Minimize => "Minimize",
            Self::Maximize => "Maximize",
        }
    }

    /// The traffic light's colour (design/mock/index.html:122).
    fn color(self) -> Color32 {
        match self {
            Self::Close => DOT_CLOSE,
            Self::Minimize => DOT_MINIMIZE,
            Self::Maximize => DOT_MAXIMIZE,
        }
    }

    /// What it does: close starts the close flow (`DcApp` answers the close request and waits for
    /// the links to close), minimise, and toggle maximise.
    fn run(self, ctx: &egui::Context, chrome: Chrome) {
        let command = match self {
            Self::Close => ViewportCommand::Close,
            Self::Minimize => ViewportCommand::Minimized(true),
            Self::Maximize => {
                let (reported, tracked) = maximized_state(ctx);
                let (want, now) = toggle_maximized(chrome, reported, tracked);
                ctx.data_mut(|d| d.insert_temp(tracked_id(), now));
                ViewportCommand::Maximized(want)
            }
        };
        ctx.send_viewport_cmd(command);
    }
}

/// The window system's maximised flag and the app's own (see [`window::is_maximized`]).
fn maximized_state(ctx: &egui::Context) -> (Option<bool>, bool) {
    let reported = ctx.input(|i| i.viewport().maximized);
    let tracked = ctx
        .data(|d| d.get_temp::<bool>(tracked_id()))
        .unwrap_or(false);
    (reported, tracked)
}

/// Where the app's own maximised flag lives (the egui context outlives every frame).
fn tracked_id() -> egui::Id {
    egui::Id::new("dc-maximized-tracked")
}

fn is_maximized(ctx: &egui::Context, chrome: Chrome) -> bool {
    let (reported, tracked) = maximized_state(ctx);
    window::is_maximized(chrome, reported, tracked)
}

/// How far the page's top padding is from the mock's base when no bar is shown: the right-hand
/// buttons sit over the page's top right, so the page starts below them
/// (`body[data-chrome="right"] .content`, design/mock/index.html:127).
pub(super) fn content_pad_top(chrome: Chrome, base: f32, with_bar: bool) -> f32 {
    match chrome {
        Chrome::Right if !with_bar => CONTENT_PAD_TOP_RIGHT_CHROME,
        Chrome::Right | Chrome::Mac => base,
    }
}

/// The space the main bar leaves at its right edge: the right-hand buttons' (`.main-bar right`,
/// design/mock/index.html:129).
pub(super) fn bar_inset_right(chrome: Chrome, base: f32) -> f32 {
    match chrome {
        Chrome::Right => MAIN_BAR_RIGHT_CHROME,
        Chrome::Mac => base,
    }
}

/// The strip along the window's top that drags it (a double click maximises, as a title bar
/// does). Drawn first, so every control over it wins; it senses a drag only, so it is no tab stop.
pub(super) fn drag_region(ui: &mut Ui, window: Rect, chrome: Chrome) {
    let strip = Rect::from_min_size(window.min, vec2(window.width(), TITLEBAR_HEIGHT));
    let drag = ui.interact(
        strip,
        ui.id().with("dc-titlebar"),
        Sense::CLICK | Sense::DRAG,
    );
    if drag.drag_started() {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
    if drag.double_clicked() {
        Action::Maximize.run(ui.ctx(), chrome);
    }
}

/// Draws the window's buttons over everything else in this OS's style. Call last in the frame.
pub(super) fn window_buttons(ui: &mut Ui, window: Rect, chrome: Chrome, pal: &Palette) {
    match chrome {
        Chrome::Right => right_buttons(ui, window, chrome, pal),
        Chrome::Mac => traffic_lights(ui, window, chrome),
    }
}

/// Minimize, maximize and close in a glass pill at the top right (`.winctl.right`).
fn right_buttons(ui: &mut Ui, window: Rect, chrome: Chrome, pal: &Palette) {
    let inner_w = 3.0 * WINBTN_WIDTH + 2.0 * WINCTL_GAP;
    let pill = Rect::from_min_size(
        pos2(
            window.right() - WINCTL_RIGHT - (inner_w + 2.0 * (WINCTL_PAD + WINCTL_BORDER)),
            window.top() + WINCTL_TOP,
        ),
        vec2(
            inner_w + 2.0 * (WINCTL_PAD + WINCTL_BORDER),
            WINBTN_HEIGHT + 2.0 * (WINCTL_PAD + WINCTL_BORDER),
        ),
    );
    let spec = GlassSpec {
        radius: pill.height() / 2.0,
        ..GlassSpec::main_bar(pal)
    };
    float_panel(ui, pill, pal.window, &spec, pal);
    let first = pill.min + vec2(WINCTL_BORDER + WINCTL_PAD, WINCTL_BORDER + WINCTL_PAD);
    for (i, action) in Action::RIGHT.into_iter().enumerate() {
        let rect = Rect::from_min_size(
            first + vec2(count(i) * (WINBTN_WIDTH + WINCTL_GAP), 0.0),
            vec2(WINBTN_WIDTH, WINBTN_HEIGHT),
        );
        let response = ui
            .interact(rect, ui.id().with(("dc-winbtn", i)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, action.name()));
        focus::register(&response, WINBTN_HEIGHT / 2.0);
        let close = matches!(action, Action::Close);
        let ink = if response.hovered() && close {
            // `.close:hover`: `--red-text` with `--on-status`.
            ui.painter()
                .rect_filled(rect, radius(WINBTN_HEIGHT / 2.0), pal.red_text);
            pal.on_status
        } else {
            if response.hovered() {
                ui.painter()
                    .rect_filled(rect, radius(WINBTN_HEIGHT / 2.0), pal.fill_2);
            }
            pal.text
        };
        glyph(ui, action, rect, ink);
        if response.clicked() {
            action.run(ui.ctx(), chrome);
        }
    }
}

/// The 12 unit glyph of a button, centred in `rect` (design/mock/index.html:560-562).
fn glyph(ui: &Ui, action: Action, rect: Rect, ink: Color32) {
    let stroke = Stroke::new(WINBTN_STROKE, ink);
    let origin = rect.center() - square(WINBTN_GLYPH) / 2.0;
    let at = |x: f32, y: f32| origin + vec2(x, y);
    let painter = ui.painter();
    match action {
        Action::Minimize => {
            painter.line_segment([at(2.0, 6.0), at(10.0, 6.0)], stroke);
        }
        Action::Maximize => {
            painter.rect_stroke(
                Rect::from_min_max(at(2.0, 2.0), at(10.0, 10.0)),
                radius(1.0),
                stroke,
                StrokeKind::Middle,
            );
        }
        Action::Close => {
            painter.line_segment([at(2.5, 2.5), at(9.5, 9.5)], stroke);
            painter.line_segment([at(9.5, 2.5), at(2.5, 9.5)], stroke);
        }
    }
}

/// The three round buttons at the top left, where the sidebar's title bar always had its dots
/// (`.winctl.mac`; the mock puts them 1 pt higher and further left than the title bar's dots
/// were, which this keeps: see the PR's concerns).
fn traffic_lights(ui: &mut Ui, window: Rect, chrome: Chrome) {
    let top_left = window.min
        + vec2(
            SIDEBAR_MARGIN_LEFT + SIDEBAR_BORDER_WIDTH + TITLEBAR_PAD_X,
            SIDEBAR_MARGIN_TOP + SIDEBAR_BORDER_WIDTH + TITLEBAR_HEIGHT / 2.0 - DOT_SIZE / 2.0,
        );
    for (i, action) in Action::MAC.into_iter().enumerate() {
        let rect = Rect::from_min_size(
            top_left + vec2(count(i) * (DOT_SIZE + DOTS_GAP), 0.0),
            square(DOT_SIZE),
        );
        let response = ui
            .interact(rect, ui.id().with(("dc-dot", i)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, action.name()));
        focus::register(&response, DOT_SIZE / 2.0);
        ui.painter()
            .circle_filled(rect.center(), DOT_SIZE / 2.0, action.color());
        if response.clicked() {
            action.run(ui.ctx(), chrome);
        }
    }
}

/// The window's edges and corners, which start a resize by the window system. An undecorated
/// window has none of its own (review P0-1). Created last, so they win where they overlap a
/// control; they sense a drag only, so they are no tab stops; a maximised window has none.
pub(super) fn resize_zones_of(ui: &mut Ui, window: Rect, chrome: Chrome) {
    if is_maximized(ui.ctx(), chrome) || ui.input(|i| i.viewport().fullscreen.unwrap_or(false)) {
        return;
    }
    for (i, (dir, zone)) in resize_zones(window).into_iter().enumerate() {
        let response = ui
            .interact(zone, ui.id().with(("dc-resize", i)), Sense::DRAG)
            .on_hover_cursor(resize_cursor(dir));
        if response.drag_started() {
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::BeginResize(dir));
        }
    }
}
