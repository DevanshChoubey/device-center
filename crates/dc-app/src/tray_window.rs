//! The small window beside the tray icon that lists the batteries (Windows, macOS): a left click on
//! the icon opens it, a second click, Escape or a click elsewhere closes it.
//!
//! It is a second egui viewport of the app's window. While that window is hidden, eframe may run only
//! the app's logic and no drawing, and a viewport can only be made while drawing. So it is made hidden, with
//! the first frame in which the setting for it is on (off by default), and then only shown and hidden. Hidden, it draws nothing and asks for
//! nothing. If it cannot be shown, the click opens the app's window instead, as it did before.

// Layout maths in points and pixels (rule A8 allows floats in dc-app).
#![expect(
    clippy::float_arithmetic,
    reason = "where the window stands is layout maths; rule A8 allows it in dc-app"
)]

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use dc_api::desktop::tray::IconPlace;
use egui::{Context, Pos2, Ui, Vec2, ViewportBuilder, ViewportCommand, ViewportId, pos2};

use crate::paint::svg::Svgs;
use crate::screens::tray_batteries::{Pick, popover, size};
use crate::theme::tokens::{Material, ThemeMode, palette};
use crate::view::tray_batteries::TrayList;
use crate::widgets::focus;

/// A click on the icon takes the focus from the open window, which closes it, and is told a moment
/// later: within this time it closes and does not open again.
const SAME_CLICK: Duration = Duration::from_millis(400);
/// How long the window may take to draw before the app's own window opens instead.
const PATIENCE: Duration = Duration::from_millis(1500);
/// Between the icon and the window, and between the window and the screen's edges, in points.
const GAP: f32 = 8.0;

/// A screen, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screen {
    /// Its left and top edges.
    pub min: Pos2,
    /// Its size.
    pub size: Vec2,
    /// Pixels per point.
    pub scale: f32,
}

/// What the window did since it was last asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Told {
    /// It lost the focus.
    Left,
    /// Escape, or the system closed it.
    Closed,
    Picked(Pick),
}

/// What both the app's logic and the window's drawing reach. One thread uses it, so it never waits.
#[derive(Default)]
struct Shared {
    list: TrayList,
    svgs: Svgs,
    /// It drew since it was opened.
    drawn: bool,
    /// It had the focus since it was opened.
    focused: bool,
    told: Vec<Told>,
}

struct Open {
    icon: IconPlace,
    since: Instant,
    /// It was put in its place and shown.
    shown: bool,
}

/// What came of the window in a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Something in it was clicked; it is closed.
    Picked(Pick),
    /// It did not come up: the app's window is to open.
    NotShown,
}

/// The window.
#[derive(Default)]
pub struct TrayWindow {
    shared: Arc<Mutex<Shared>>,
    open: Option<Open>,
    /// When it closed because it lost the focus.
    left_at: Option<Instant>,
}

/// The window's id.
pub fn id() -> ViewportId {
    ViewportId::from_hash_of("dc-tray-batteries")
}

fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

impl TrayWindow {
    /// Whether it is on screen, or on its way.
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Keeps the window in being: call it in every drawing of the app's window while it is wanted. The
    /// first call makes it, and a drawing without one takes it away. It asks for no frame.
    pub fn keep(&self, ctx: &Context) {
        if ctx.embed_viewports() {
            return;
        }
        let shared = Arc::clone(&self.shared);
        let builder = ViewportBuilder::default()
            .with_title("Device Center batteries")
            .with_inner_size(size(&TrayList::default()))
            .with_decorations(false)
            .with_resizable(false)
            .with_transparent(true)
            .with_taskbar(false)
            .with_always_on_top()
            .with_active(false)
            .with_visible(false);
        ctx.show_viewport_deferred(id(), builder, move |ui, _| draw(ui, &shared));
    }

    /// The icon was clicked: opens the window beside it, or closes it. Returns false when there is
    /// no window to open.
    pub fn click(&mut self, ctx: &Context, icon: IconPlace, now: Instant) -> bool {
        if self.is_open() {
            self.close(ctx);
            return true;
        }
        let same = |at: Instant| now.saturating_duration_since(at) < SAME_CLICK;
        if self.left_at.take().is_some_and(same) {
            return true;
        }
        if !ctx.input(|i| i.raw.viewports.contains_key(&id())) {
            return false;
        }
        let mut shared = lock(&self.shared);
        shared.drawn = false;
        shared.focused = false;
        shared.told.clear();
        drop(shared);
        self.open = Some(Open {
            icon,
            since: now,
            shown: false,
        });
        true
    }

    /// The window is not wanted any more.
    pub fn forget(&mut self) {
        self.open = None;
        self.left_at = None;
    }

    fn close(&mut self, ctx: &Context) {
        self.open = None;
        // It loses the focus now, which is no news.
        lock(&self.shared).focused = false;
        ctx.send_viewport_cmd_to(id(), ViewportCommand::Visible(false));
    }

    /// Takes in what the window did and, while it is open, shows `list` in it. With it closed this
    /// does nothing.
    pub fn step(
        &mut self,
        ctx: &Context,
        list: impl FnOnce() -> TrayList,
        screens: impl FnOnce() -> Vec<Screen>,
        now: Instant,
    ) -> Option<Outcome> {
        let open = self.open.as_mut()?;
        let (icon, since) = (open.icon, open.since);
        let first = !std::mem::replace(&mut open.shown, true);
        let mut shared = lock(&self.shared);
        let (drawn, told) = (shared.drawn, std::mem::take(&mut shared.told));
        drop(shared);
        if let Some(told) = told.into_iter().next_back() {
            self.close(ctx);
            return match told {
                Told::Left => {
                    self.left_at = Some(now);
                    None
                }
                Told::Closed => None,
                Told::Picked(pick) => Some(Outcome::Picked(pick)),
            };
        }
        let waited = now.saturating_duration_since(since);
        if !drawn && waited >= PATIENCE {
            self.close(ctx);
            return Some(Outcome::NotShown);
        }
        if !drawn {
            ctx.request_repaint_after(PATIENCE.saturating_sub(waited));
        }
        let list = list();
        let mut shared = lock(&self.shared);
        let resized = size(&list) != size(&shared.list);
        let changed = list != shared.list;
        let extent = size(&list);
        shared.list = list;
        drop(shared);
        if first || resized {
            let zoom = ctx.zoom_factor();
            let own = ctx.input(|i| {
                let info = i.raw.viewports.get(&id());
                info.and_then(|v| v.native_pixels_per_point)
            });
            let at = position(icon, &screens(), extent, zoom);
            // macOS places windows in points of the screen they go to; Windows in pixels, which
            // egui makes with the scale of the screen the window is on.
            let scale = if cfg!(target_os = "macos") {
                at.scale
            } else {
                own.unwrap_or(at.scale)
            };
            let points = (at.pixels.x / (scale * zoom), at.pixels.y / (scale * zoom)).into();
            ctx.send_viewport_cmd_to(id(), ViewportCommand::OuterPosition(points));
            ctx.send_viewport_cmd_to(id(), ViewportCommand::InnerSize(extent));
            if first {
                // Before and after it is shown: it must not be seen anywhere else, and a window
                // system may place a window itself when it is shown.
                ctx.send_viewport_cmd_to(id(), ViewportCommand::Visible(true));
                ctx.send_viewport_cmd_to(id(), ViewportCommand::OuterPosition(points));
            }
        }
        if first {
            ctx.send_viewport_cmd_to(id(), ViewportCommand::Focus);
        }
        if first || changed {
            ctx.request_repaint_of(id());
        }
        None
    }
}

/// The screens, as the window system lists them; none in a test.
pub fn screens(frame: &eframe::Frame) -> Vec<Screen> {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "pixels and a scale of a screen"
    )]
    frame.winit_window().map_or_else(Vec::new, |window| {
        window
            .available_monitors()
            .map(|m| {
                let (at, size) = (m.position(), m.size());
                Screen {
                    min: pos2(px(at.x), px(at.y)),
                    size: egui::vec2(size.width as f32, size.height as f32),
                    scale: m.scale_factor() as f32,
                }
            })
            .collect()
    })
}

/// Where the window goes, and the pixels per point there.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Place {
    pixels: Pos2,
    scale: f32,
}

#[expect(clippy::cast_precision_loss, reason = "pixels of a screen")]
fn px(v: i32) -> f32 {
    v as f32
}

/// The window's top left corner in physical pixels: centred on the icon, above it when the icon is in
/// the lower half of its screen and else under it, and wholly on that screen.
fn position(icon: IconPlace, screens: &[Screen], window: Vec2, zoom: f32) -> Place {
    let icon = egui::Rect::from_min_size(
        pos2(px(icon.x), px(icon.y)),
        egui::vec2(px(icon.width), px(icon.height)),
    );
    let of = |s: &Screen| egui::Rect::from_min_size(s.min, s.size);
    let center = icon.center();
    let nearest = screens.iter().min_by(|a, b| {
        let far = |s: &Screen| of(s).distance_sq_to_pos(center);
        far(a).total_cmp(&far(b))
    });
    let Some(screen) = nearest else {
        return Place {
            pixels: icon.left_bottom(),
            scale: 1.0,
        };
    };
    let per_point = screen.scale * zoom;
    let size = egui::vec2(window.x * per_point, window.y * per_point);
    let gap = GAP * per_point;
    let room = of(screen);
    // `max` last: on a screen too small the top left corner is what stays visible.
    let within = |v: f32, low: f32, high: f32| v.min(high - gap).max(low + gap);
    let x = within(center.x - size.x / 2.0, room.left(), room.right() - size.x);
    let y = if center.y > room.center().y {
        icon.top() - gap - size.y
    } else {
        icon.bottom() + gap
    };
    let y = within(y, room.top(), room.bottom() - size.y);
    Place {
        pixels: pos2(x.round(), y.round()),
        scale: screen.scale,
    }
}

/// Draws the window's content and notes what was done in it.
fn draw(ui: &mut Ui, shared: &Mutex<Shared>) {
    let _ui_frame = dc_api::ui_guard::Frame::enter();
    let ctx = ui.ctx().clone();
    // Nothing is behind it, so it is solid.
    let mode = ThemeMode::from_system(Some(ctx.theme()));
    let pal = palette(mode, Material::Solid);
    let mut shared = lock(shared);
    let shared = &mut *shared;
    shared.drawn = true;
    let (focused, closed) = ctx.input(|i| {
        let v = i.viewport();
        let escape = i.key_pressed(egui::Key::Escape);
        (v.focused, escape || v.close_requested())
    });
    let left = shared.focused && focused == Some(false);
    shared.focused |= focused == Some(true);
    focus::track_input(&ctx);
    let picked = popover(ui, &shared.list, &mut shared.svgs, &pal);
    focus::paint(&ctx, &pal);
    let told = match picked {
        Some(pick) => Some(Told::Picked(pick)),
        None if closed => Some(Told::Closed),
        None => left.then_some(Told::Left),
    };
    if let Some(told) = told {
        shared.told.push(told);
        ctx.request_repaint_of(ViewportId::ROOT);
    }
}

#[cfg(test)]
mod tests;
