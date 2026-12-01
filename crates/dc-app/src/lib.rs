//! The device-center desktop app.
//!
//! [`core::AppCore`] holds the state and never blocks; [`DcApp`] is the thin egui layer around
//! it. The manager is started on a boot thread ([`boot::Boot`]), so a slow or missing Bluetooth
//! service never stops a frame.

pub mod add;
pub mod args;
pub mod bluetooth_settings;
pub mod boot;
pub mod core;
pub mod forgets;
pub mod paint;
pub mod prefs;
pub mod route;
pub mod screens;
#[cfg(feature = "test-seams")]
pub mod testing;
pub mod theme;
pub mod view;
pub mod widgets;
pub mod writes;

use std::sync::Arc;

use dc_api::Repaint;
use dc_core::Clock;
use eframe::egui;

use crate::args::Args;
use crate::boot::{Boot, Source};
use crate::core::{AppCore, CloseStep};
use crate::paint::svg::Svgs;
use crate::theme::fonts;
use crate::theme::tokens::{Material, ThemeMode, palette};

/// The window's width and height, and its minimum: the mock's window.
const WINDOW: [f32; 2] = [1140.0, 780.0];

/// The app: an [`AppCore`] drawn with egui.
pub struct DcApp {
    core: AppCore,
    /// A close was asked for and the window is waiting for the links to close.
    closing: bool,
    /// The icons and drawings, rasterised once per size and colour.
    svgs: Svgs,
}

impl DcApp {
    /// Starts the manager on its boot thread and returns at once.
    pub fn new(cc: &eframe::CreationContext<'_>, args: &Args) -> Self {
        fonts::install(&cc.egui_ctx);
        let ctx = cc.egui_ctx.clone();
        let repaint: Repaint = Arc::new(move || ctx.request_repaint());
        let clock = Clock::system();
        let boot = Boot::start(source(args), clock.clone(), repaint);
        // The system zone, or UTC when the system has none, which shows times as UTC rather than
        // guessing.
        let tz = jiff::tz::TimeZone::try_system().unwrap_or(jiff::tz::TimeZone::UTC);
        // The stored choice is read and applied here, before the first frame (see
        // `prefs::start_up`), so the window opens in the theme the user chose.
        let dir = boot::system_data_dir().ok();
        let prefs = prefs::start_up(&cc.egui_ctx, dir.as_deref());
        Self {
            core: AppCore::new(boot, clock, tz)
                .with_prefs(prefs, dir)
                .with_bluetooth(bluetooth_settings::Detection::start()),
            closing: false,
            svgs: Svgs::default(),
        }
    }

    /// Keeps the window open until the manager has closed its links (rule D4), without blocking
    /// a frame: every frame until then cancels the close.
    fn handle_close(&mut self, ctx: &egui::Context) {
        let requested = ctx.input(|i| i.viewport().close_requested());
        if !(requested || self.closing) {
            return;
        }
        match self.core.begin_close() {
            CloseStep::Wait => {
                self.closing = true;
                if requested {
                    ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                }
            }
            CloseStep::Close => {
                // A request is left standing and closes the window; otherwise ask for it.
                if !requested {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }
}

#[cfg(feature = "replay")]
fn source(args: &Args) -> Source {
    if args.replay.is_empty() {
        Source::System
    } else {
        Source::Replay(args.replay.clone())
    }
}

#[cfg(not(feature = "replay"))]
fn source(_args: &Args) -> Source {
    Source::System
}

impl eframe::App for DcApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let outcome = self.core.tick();
        self.handle_close(ctx);
        if let Some(after) = outcome.repaint_after {
            ctx.request_repaint_after(after);
        }
        // A placeholder that stands still (reduced motion) turns to text when the deadline
        // passes: one wake, and only while one is on screen.
        if let Some(left) = self
            .core
            .skeleton_wake(paint::skeleton::painted_last_frame(ctx))
        {
            ctx.request_repaint_after(left);
        }
        #[cfg(feature = "test-seams")]
        if self.core.frames == core::FrameRequests::Forever {
            ctx.request_repaint();
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // `theme()` is the stored choice (Settings > Appearance), and for System the desktop's
        // theme, or dark when the desktop does not say (mock `data-theme`).
        let mode = ThemeMode::from_system(Some(ui.ctx().theme()));
        let pal = palette(mode, Material::native());
        screens::shell(ui, &mut self.core, &mut self.svgs, &pal);
        // A frame that painted a sweeping skeleton asks for the next one; one that painted none
        // asks for nothing (design/mock/NOTES.md, "Cost note for the Rust build").
        paint::skeleton::end_frame(ui.ctx());
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // Fully transparent, so the corners outside the rounded background show the desktop.
        [0.0; 4]
    }
}

/// Runs the app until its window closes.
///
/// # Errors
/// [`eframe::Error`] when the window or its renderer cannot be created.
pub fn run(args: Args) -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Device Center")
            .with_inner_size(WINDOW)
            .with_min_inner_size(WINDOW)
            .with_decorations(false)
            .with_transparent(true),
        ..eframe::NativeOptions::default()
    };
    eframe::run_native(
        "Device Center",
        options,
        Box::new(move |cc| Ok(Box::new(DcApp::new(cc, &args)))),
    )
}
