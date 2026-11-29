//! The device-center desktop app.
//!
//! [`core::AppCore`] holds the state and never blocks; [`DcApp`] is the thin egui layer around
//! it. The manager is started on a boot thread ([`boot::Boot`]), so a slow or missing Bluetooth
//! service never stops a frame.

// An `expect` as the plan says would fail until the first layout code lands (Task 7), because an
// expectation no code fulfils is itself a warning; Task 7 turns this `allow` into the `expect`.
#![allow(
    clippy::float_arithmetic,
    clippy::cast_precision_loss,
    reason = "egui layout and display ratios; rule A8 allows them in dc-app"
)]

pub mod args;
pub mod boot;
pub mod core;
pub mod paint;
pub mod route;

use std::sync::Arc;

use dc_api::Repaint;
use dc_core::Clock;
use eframe::egui;

use crate::args::Args;
use crate::boot::{Boot, Source};
use crate::core::{AppCore, CloseStep};

/// The window's width and height, and its minimum: the mock's window.
const WINDOW: [f32; 2] = [1140.0, 780.0];

/// The app: an [`AppCore`] drawn with egui.
pub struct DcApp {
    core: AppCore,
    /// A close was asked for and the window is waiting for the links to close.
    closing: bool,
}

impl DcApp {
    /// Starts the manager on its boot thread and returns at once.
    pub fn new(cc: &eframe::CreationContext<'_>, args: &Args) -> Self {
        let ctx = cc.egui_ctx.clone();
        let repaint: Repaint = Arc::new(move || ctx.request_repaint());
        let clock = Clock::system();
        let boot = Boot::start(source(args), clock.clone(), repaint);
        // The system zone, or UTC when the system has none, which shows times as UTC rather than
        // guessing.
        let tz = jiff::tz::TimeZone::try_system().unwrap_or(jiff::tz::TimeZone::UTC);
        Self {
            core: AppCore::new(boot, clock, tz),
            closing: false,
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
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // The window is transparent and borderless: draw its rounded solid background. The
        // mock's screens are drawn on it from Task 7 on.
        let rect = ui.max_rect();
        let fill = ui.visuals().panel_fill;
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(14), fill);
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
