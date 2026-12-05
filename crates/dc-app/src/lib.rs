//! The device-center desktop app.
//!
//! [`core::AppCore`] holds the state and never blocks; [`Window`] is the thin egui layer around
//! it. The manager is started on a boot thread ([`boot::Boot`]), so a slow or missing Bluetooth
//! service never stops a frame. The core outlives the window: closing it to the tray keeps the
//! app running ([`run_loop`]).

pub mod add;
pub mod args;
pub mod bluetooth_settings;
pub mod boot;
pub mod core;
pub mod desktop;
pub mod forgets;
pub mod link_requests;
pub mod paint;
pub mod prefs;
pub mod route;
pub mod run_loop;
pub mod screens;
pub mod single;
#[cfg(feature = "test-seams")]
pub mod testing;
pub mod theme;
pub mod view;
pub mod widgets;
pub mod window;
pub mod writes;

use std::ops::{Deref, DerefMut};
use std::time::Instant;

use dc_api::control::{Listener, Show};
use dc_api::desktop::service::{Backends, Desktop};
use dc_core::Clock;
use eframe::egui;

use crate::args::Args;
use crate::boot::{Boot, Source};
use crate::core::{AppCore, CloseStep, WindowAsk};
use crate::desktop::DesktopHub;
use crate::paint::svg::Svgs;
use crate::run_loop::Waker;
use crate::single::{Front, Start};
use crate::theme::fonts;
use crate::theme::tokens::{Material, ThemeMode, palette};
use crate::window::Chrome;

/// The core a window draws: its own (tests), or the app's, lent for the window's life.
enum CoreSlot<'a> {
    #[cfg_attr(
        not(feature = "test-seams"),
        expect(dead_code, reason = "only the tests' windows own their core")
    )]
    Owned(Box<AppCore>),
    Lent(&'a mut AppCore),
}

impl Deref for CoreSlot<'_> {
    type Target = AppCore;

    fn deref(&self) -> &AppCore {
        match self {
            CoreSlot::Owned(core) => core,
            CoreSlot::Lent(core) => core,
        }
    }
}

impl DerefMut for CoreSlot<'_> {
    fn deref_mut(&mut self) -> &mut AppCore {
        match self {
            CoreSlot::Owned(core) => core,
            CoreSlot::Lent(core) => core,
        }
    }
}

/// The app with a core of its own, as the tests build it.
pub type DcApp = Window<'static>;

/// One window of the app: an [`AppCore`] drawn with egui.
pub struct Window<'a> {
    core: CoreSlot<'a>,
    /// Told when the window opens and closes, so wakes reach the window while it is open.
    waker: Option<Waker>,
    /// The window closed to the tray this time (the one-time notice was considered).
    closed_to_tray: bool,
    /// A close was asked for and the window is waiting for the links to close.
    closing: bool,
    /// The icons and drawings, rasterised once per size and colour.
    svgs: Svgs,
    /// How the window's own buttons are drawn: the OS's (`Chrome::native`); the rig picks one.
    chrome: Chrome,
    /// The window has been fitted to its monitor, or there is nothing to fit (see
    /// [`DcApp::fit_to_monitor`]).
    fitted: bool,
    /// Second starts waiting for this window.
    front: Front,
}

impl<'a> Window<'a> {
    /// A window over the app's `core`, which it lends back when it closes. The stored theme is
    /// applied before the first frame, so the window opens in the theme the user chose.
    pub fn open(
        cc: &eframe::CreationContext<'_>,
        core: &'a mut AppCore,
        waker: &Waker,
        front: Front,
    ) -> Self {
        fonts::install(&cc.egui_ctx);
        prefs::apply(&cc.egui_ctx, core.appearance());
        waker.attach(&cc.egui_ctx);
        Self {
            core: CoreSlot::Lent(core),
            waker: Some(waker.clone()),
            closed_to_tray: false,
            closing: false,
            svgs: Svgs::default(),
            chrome: Chrome::native(),
            fitted: false,
            front,
        }
    }

    /// Acts on what the tray asked: bring the window to the front, or quit (which closes the
    /// links first, as a close does).
    fn window_asks(&mut self, ctx: &egui::Context) {
        for ask in self.core.take_window_asks() {
            match ask {
                WindowAsk::Open => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                WindowAsk::Quit => self.closing = true,
            }
        }
    }

    /// Once the platform says how big the monitor is, brings a window that opened bigger than 90%
    /// of it down to that size (and centres it); a window the user already made smaller is left
    /// alone, and one that is resized later is never touched again. The size is the monitor's,
    /// not its work area: egui does not report the work area.
    fn fit_to_monitor(&mut self, ctx: &egui::Context) {
        if self.fitted {
            return;
        }
        let (monitor, inner, zoomed) = ctx.input(|i| {
            let v = i.viewport();
            (
                v.monitor_size,
                v.inner_rect.map(|r| r.size()),
                v.maximized == Some(true) || v.fullscreen == Some(true),
            )
        });
        // A maximised or full-screen window has the size the user asked for; never shrink it.
        if zoomed {
            self.fitted = true;
            return;
        }
        let Some(monitor) = monitor else {
            return;
        };
        self.fitted = true;
        let current = inner.unwrap_or(window::DEFAULT_SIZE);
        if let Some(size) = window::shrink_to_monitor(monitor, current) {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
            if let Some(center) = egui::ViewportCommand::center_on_screen(ctx) {
                ctx.send_viewport_cmd(center);
            }
        }
    }

    /// Keeps the window open until the manager has closed its links (rule D4), without blocking
    /// a frame: every frame until then cancels the close.
    fn handle_close(&mut self, ctx: &egui::Context) {
        let requested = ctx.input(|i| i.viewport().close_requested());
        if !(requested || self.closing) {
            return;
        }
        // Closing to the tray: the window goes, the links stay (feature 2). The request is left
        // standing and closes the window.
        if requested && !self.closing && self.core.close_keeps_running() {
            if !self.closed_to_tray {
                self.closed_to_tray = true;
                self.core.closed_to_tray();
            }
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
fn source(args: &Args, control: Option<(Listener, Show)>) -> Source {
    if args.is_replay() {
        Source::Replay(args.replay.clone())
    } else {
        Source::System(control)
    }
}

#[cfg(not(feature = "replay"))]
fn source(_args: &Args, control: Option<(Listener, Show)>) -> Source {
    Source::System(control)
}

impl Drop for Window<'_> {
    fn drop(&mut self) {
        if let Some(waker) = &self.waker {
            waker.detach();
        }
    }
}

impl eframe::App for Window<'_> {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let outcome = self.core.tick();
        self.window_asks(ctx);
        self.fit_to_monitor(ctx);
        self.handle_close(ctx);
        // A closing window is no answer to a second start.
        if !self.closing {
            self.front.frame(ctx);
        }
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
        screens::shell(ui, &mut self.core, &mut self.svgs, &pal, self.chrome);
        // A frame that painted a sweeping skeleton asks for the next one; one that painted none
        // asks for nothing (design/mock/NOTES.md, "Cost note for the Rust build").
        paint::skeleton::end_frame(ui.ctx());
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // Fully transparent, so the corners outside the rounded background show the desktop.
        [0.0; 4]
    }
}

/// The desktop's tray, notifications and open at login, on their own thread. A replay runs
/// beside the app and shows none of them.
fn system_desktop(args: &Args, waker: &Waker) -> DesktopHub {
    let now = Instant::now();
    if args.is_replay() {
        return DesktopHub::new(Desktop::none(), now);
    }
    let login = login_item();
    let wake = waker.repaint();
    DesktopHub::new(Desktop::start(move || Backends::system(login), wake), now)
        .with_icons(desktop::icon::pictures())
}

/// The autostart entry: the XDG folder, and the program to start, read here once (the backend
/// itself reads neither). An `AppImage` is started through its own file, not the folder it is
/// mounted at for this run.
fn login_item() -> Option<dc_api::desktop::login::XdgAutostart> {
    let dir = dc_api::desktop::login::autostart_dir(
        std::env::var_os("XDG_CONFIG_HOME").as_deref(),
        std::env::var_os("HOME").as_deref(),
    )?;
    let program = std::env::var_os("APPIMAGE")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::current_exe().ok())?;
    Some(dc_api::desktop::login::XdgAutostart::new(dir, program))
}

/// Runs the app until it quits. When it already runs, brings that window to the front instead.
/// With `--tray` (open at login) it starts in the tray, with no window, when the tray switch is
/// on.
///
/// # Errors
/// [`eframe::Error`] when the window or its renderer cannot be created.
pub fn run(args: &Args) -> eframe::Result {
    // A replay uses no Bluetooth, so it runs beside the app.
    let listener = if args.is_replay() {
        None
    } else {
        match single::start() {
            Start::Open(listener) => listener,
            Start::Shown => return Ok(()),
        }
    };
    let (waker, sleeper) = Waker::new();
    let front = Front::default();
    let control = listener.map(|l| (l, front.show(waker.repaint())));
    let clock = Clock::system();
    let boot = Boot::start(source(args, control), clock.clone(), waker.repaint());
    // The system zone, or UTC when the system has none, which shows times as UTC rather than
    // guessing.
    let tz = jiff::tz::TimeZone::try_system().unwrap_or(jiff::tz::TimeZone::UTC);
    // Read once, before the first window (see `prefs::start_up`).
    let dir = boot::system_data_dir().ok();
    let stored = dir
        .as_deref()
        .map_or_else(prefs::Prefs::default, prefs::Prefs::load);
    let mut core = AppCore::new(boot, clock, tz)
        .with_prefs(stored, dir)
        .with_bluetooth(bluetooth_settings::Detection::start())
        .with_desktop(system_desktop(args, &waker));
    let window_first = !(args.tray && stored.tray) || args.is_replay();
    run_loop::run(&mut core, &sleeper, &front, window_first, |core| {
        let options = eframe::NativeOptions {
            viewport: window::viewport(),
            ..eframe::NativeOptions::default()
        };
        let (waker, front) = (&waker, front.clone());
        eframe::run_native(
            "Device Center",
            options,
            Box::new(move |cc| Ok(Box::new(Window::open(cc, core, waker, front)))),
        )
    })
}
