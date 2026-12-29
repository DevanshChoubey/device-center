//! What the kittest rig (`tests/rig`) needs of [`DcApp`]: building it around a core the rig
//! started on its own runtime and clock, and reading the core back. Behind the non-default `test-seams` feature
//! with the other test seams; nothing here is used by the app itself.

use crate::DcApp;
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::window::Chrome;

impl DcApp {
    /// The app around a core the caller built, for tests that drive the manager's runtime and
    /// clock themselves (the real constructor starts the system clock and a boot thread of its
    /// own).
    pub fn from_core(core: AppCore) -> Self {
        Self {
            core: crate::CoreSlot::Owned(Box::new(core)),
            tray_host: None,
            batteries: crate::tray_window::TrayWindow::default(),
            note: crate::caps_note::CapsNote::default(),
            keys_host: None,
            close_mode: crate::CloseMode::Close,
            visibility: crate::Visibility::Shown,
            waker: None,
            closed_to_tray: false,
            closing: false,
            svgs: Svgs::default(),
            // The macOS traffic lights, whatever the OS the tests run on: they are where the
            // sidebar's title bar always had its dots, so the committed pictures stay as they
            // are. The tests of the other chrome set it with `with_chrome`.
            chrome: Chrome::Mac,
            fitted: true,
            front: crate::single::Front::default(),
            watch: None,
        }
    }

    /// The app with this chrome (the window buttons of another OS).
    #[must_use]
    pub fn with_chrome(mut self, chrome: Chrome) -> Self {
        self.chrome = chrome;
        self
    }

    /// Changes the chrome of a running app, as the rig does for the tests of the other OS's.
    pub fn set_chrome(&mut self, chrome: Chrome) {
        self.chrome = chrome;
    }

    /// Marks the window as fitted to its monitor or not, so a test can bring the monitor's size
    /// in late.
    pub fn set_fitted(&mut self, fitted: bool) {
        self.fitted = fitted;
    }

    /// A second start of the app, waiting for this window; the answer comes once it is in front.
    pub fn start_again(&self) -> tokio::sync::oneshot::Receiver<()> {
        let (shown, answer) = tokio::sync::oneshot::channel();
        self.front.show(std::sync::Arc::new(|| {}))(shown);
        answer
    }

    /// Closes to the tray as `mode` says, and starts hidden when `starts_hidden`, as Windows and
    /// macOS do; the tests run it on any system.
    pub fn set_close_mode(&mut self, mode: crate::CloseMode, starts_hidden: bool) {
        self.close_mode = mode;
        if starts_hidden && mode == crate::CloseMode::Hide {
            self.visibility = crate::Visibility::StartsHidden;
        }
    }

    /// Whether the window is hidden in the tray.
    pub fn is_hidden(&self) -> bool {
        self.visibility != crate::Visibility::Shown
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
    /// Writes the preferences into `dir`, keeping the ones in use.
    pub fn write_prefs_into(&mut self, dir: std::path::PathBuf) {
        let prefs = self.settings.prefs();
        self.settings = crate::prefs::Settings::new(prefs, Some(dir));
    }

    /// Whether the system says where the tray icon is, as Windows and macOS do; the tests run both on
    /// any system.
    pub fn set_knows_icon_place(&mut self, knows: bool) {
        self.beside_icon = if knows {
            crate::core::BesideIcon::Possible
        } else {
            crate::core::BesideIcon::Impossible
        };
    }

    /// Makes the app ask for another frame after every frame, as an animation that never ends
    /// would (the rig must refuse to call such a page settled).
    pub fn set_repaint_forever(&mut self, on: bool) {
        self.frames = if on {
            crate::core::FrameRequests::Forever
        } else {
            crate::core::FrameRequests::OnDemand
        };
    }

    /// Stores a refusal of `setting` for the device, as the manager answers a request it cannot
    /// pass on (a device that is connected has few ways to be refused, and none a replay makes).
    pub fn refuse_write(
        &mut self,
        id: dc_core::DeviceId,
        setting: dc_api::Setting,
        error: dc_api::ApiError,
    ) {
        self.writes.refuse(id, setting, error);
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

/// Where the headphones page leaves the mode line it drew.
const MODE_STATUS: &str = "dc-mode-status";

/// The status line the headphones page drew under the mode buttons in the last frame (the line is
/// painted, so it has no label to read).
pub fn mode_status(ctx: &egui::Context) -> Option<crate::view::labels::ModeStatus> {
    ctx.data(|d| d.get_temp(egui::Id::new(MODE_STATUS)))
}

/// Empties the slot before the page draws, so a page that draws no mode line (no listening mode,
/// the reading in error) leaves nothing a test could read from an earlier frame.
pub(crate) fn clear_mode_status(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<crate::view::labels::ModeStatus>(egui::Id::new(MODE_STATUS)));
}

pub(crate) fn record_mode_status(ctx: &egui::Context, status: &crate::view::labels::ModeStatus) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(MODE_STATUS), status.clone()));
}

/// Where the shell leaves the id the screen's widgets hang from.
const SCREEN_ID: &str = "dc-screen-id";
/// Where a test leaves the intent the next screen will return.
const INTENT: &str = "dc-screen-intent";

/// The id the screen's widgets hang from, in the last frame (differs from page to page).
pub fn screen_id(ctx: &egui::Context) -> Option<egui::Id> {
    ctx.data(|d| d.get_temp(egui::Id::new(SCREEN_ID)))
}

pub(crate) fn record_screen_id(ctx: &egui::Context, id: egui::Id) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(SCREEN_ID), id));
}

/// Makes the screen of the next frame return `intent`, as a stub screen that asks for a page
/// would (no screen does yet).
pub fn inject_intent(ctx: &egui::Context, intent: crate::screens::Intent) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(INTENT), Some(intent)));
}

pub(crate) fn take_intent(ctx: &egui::Context) -> Option<crate::screens::Intent> {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Option<crate::screens::Intent>>(egui::Id::new(INTENT))
            .take()
    })
}

/// Where a test leaves the time the spinner turns by.
const SPINNER_CLOCK: &str = "dc-spinner-clock";

/// Freezes the pending spinner at `seconds` on the frame clock, so a snapshot does not depend on
/// how many frames ran before it was taken (the harness advances the clock 0.25 s a frame, and a
/// loaded machine runs more of them). The spinner still asks for the next frame; only its angle
/// stands still.
pub fn freeze_spinner(ctx: &egui::Context, seconds: f64) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(SPINNER_CLOCK), seconds));
}

/// Where a spinner leaves the number of the frame it was drawn in, for [`spinner_drawn`].
const SPINNER_FRAME: &str = "dc-spinner-frame";

/// A spinner was drawn in this frame.
pub(crate) fn spinner_was_drawn(ctx: &egui::Context) {
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(SPINNER_FRAME), frame));
}

/// Whether the last finished frame drew a spinner, on whatever page.
pub fn spinner_drawn(ctx: &egui::Context) -> bool {
    let drawn = ctx.data(|d| d.get_temp::<u64>(egui::Id::new(SPINNER_FRAME)));
    // The number is that of the next frame once a frame has ended.
    drawn.is_some_and(|f| f.saturating_add(1) == ctx.cumulative_frame_nr())
}

/// The frozen spinner time, when a test set one.
pub(crate) fn spinner_clock(ctx: &egui::Context) -> Option<f64> {
    ctx.data(|d| d.get_temp(egui::Id::new(SPINNER_CLOCK)))
}

/// A switch a sub page, or a device page of the kit, drew in the last frame, as the screen gave it to the widget.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrawnSwitch {
    /// The title of its row.
    pub title: String,
    /// Whether it was drawn on (the confirmed value).
    pub on: bool,
    /// Whether it was drawn as waiting for the device.
    pub pending: bool,
    /// Whether it was given as usable (a connected link and a current value).
    pub enabled: bool,
}

/// Where the sub pages leave the switches they drew.
const SWITCHES: &str = "dc-sub-switches";

/// The switches the page drew in the last frame, in order. Read from the page, never
/// rebuilt in a test, so a screen that passes the widget the wrong state shows.
pub fn drawn_switches(ctx: &egui::Context) -> Vec<DrawnSwitch> {
    ctx.data(|d| d.get_temp(egui::Id::new(SWITCHES)))
        .unwrap_or_default()
}

/// Empties the list at the top of a sub page, so a frame never reads an earlier page's switches.
pub(crate) fn clear_drawn_switches(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<Vec<DrawnSwitch>>(egui::Id::new(SWITCHES)));
}

pub(crate) fn record_switch(ctx: &egui::Context, switch: DrawnSwitch) {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Vec<DrawnSwitch>>(egui::Id::new(SWITCHES))
            .push(switch);
    });
}

/// Where a test leaves the time the skeletons sweep by.
const SKELETON_CLOCK: &str = "dc-skeleton-clock";

/// Freezes the skeletons' sweep at `seconds` on the frame clock, so a snapshot does not depend on
/// how many frames ran before it (the mock's `#skt=0.45`). A frozen sweep still asks for the
/// next frame like a moving one; only its position stands still.
pub fn freeze_skeleton(ctx: &egui::Context, seconds: f64) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(SKELETON_CLOCK), seconds));
}

/// The frozen sweep time, when a test set one.
pub(crate) fn skeleton_clock(ctx: &egui::Context) -> Option<f64> {
    ctx.data(|d| d.get_temp(egui::Id::new(SKELETON_CLOCK)))
}

/// How many skeleton blocks the last finished frame painted (0: none on screen, so no frame was
/// asked for).
pub fn skeletons_painted(ctx: &egui::Context) -> u32 {
    crate::paint::skeleton::painted_last_frame(ctx)
}
