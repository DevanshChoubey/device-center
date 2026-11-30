//! What the kittest rig (`tests/rig`) needs of [`DcApp`]: building it around a core the rig
//! started on its own runtime and clock, and reading the core back. Behind the non-default `test-seams` feature
//! with the other test seams; nothing here is used by the app itself.

use crate::DcApp;
use crate::core::AppCore;
use crate::paint::svg::Svgs;

impl DcApp {
    /// The app around a core the caller built, for tests that drive the manager's runtime and
    /// clock themselves (the real constructor starts the system clock and a boot thread of its
    /// own).
    pub fn from_core(core: AppCore) -> Self {
        Self {
            core,
            closing: false,
            svgs: Svgs::default(),
        }
    }

    /// The core, to read the devices and the route.
    pub fn core(&self) -> &AppCore {
        &self.core
    }

    /// The core, to drain events between frames and to set the route, as the rig does.
    pub fn core_mut(&mut self) -> &mut AppCore {
        &mut self.core
    }
}

impl AppCore {
    /// Adds `height` points below the page, so a page that draws little can be scrolled.
    pub fn set_extra_content(&mut self, height: f32) {
        self.extra_content = height;
    }
}

/// Where the shell leaves what it gave the screen, for [`screen_probe`].
const SCREEN_PROBE: &str = "dc-screen-probe";

/// What the screen was given in the last frame: the rectangle of its column when it started, and
/// the rectangle its content took when it ended (the shell's padding lies outside it).
pub fn screen_probe(ctx: &egui::Context) -> Option<(egui::Rect, egui::Rect)> {
    ctx.data(|d| d.get_temp(egui::Id::new(SCREEN_PROBE)))
}

/// Records the probe: the shell calls this with the column and its content.
pub(crate) fn record_screen(ctx: &egui::Context, start: egui::Rect, end: egui::Rect) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(SCREEN_PROBE), (start, end)));
}
