//! The device-center desktop app.
//!
//! [`core::AppCore`] holds the state and never blocks; [`Window`] is the thin egui layer around
//! it. The manager is started on a boot thread ([`boot::Boot`]), so a slow or missing Bluetooth
//! service never stops a frame. The core outlives the window: closing it to the tray keeps the
//! app running ([`run_loop`]).

pub mod actions;
pub mod add;
pub mod args;
pub mod bluetooth_settings;
pub mod boot;
pub mod browser;
pub mod buds_trials;
pub mod caps_note;
pub mod checks;
pub mod core;
pub mod desktop;
pub mod finds;
pub mod forgets;
pub mod headsets;
pub mod input_devices;
pub mod input_macros;
pub mod link_requests;
pub mod logging;
pub mod one_colour;
pub mod paint;
pub mod prefs;
pub mod render_health;
mod restart;
pub mod route;
pub mod run_loop;
pub mod scenes;
pub mod screens;
pub mod single;
#[cfg(feature = "test-seams")]
pub mod testing;
pub mod theme;
pub mod tray_window;
pub mod updates;
pub mod view;
pub mod widgets;
pub mod window;
pub mod writes;

use crate::headsets::HeadsetHub;
use crate::input_devices::InputHub;
use std::ops::{Deref, DerefMut};
use std::time::Instant;

use dc_api::control::{Kept, Listener, Show};
use dc_api::desktop::service::{Backends, Desktop};
use dc_core::Clock;
use eframe::egui;

use crate::args::Args;
use crate::boot::{Boot, Source};
use crate::caps_note::CapsNote;
use crate::core::{AppCore, CloseStep, WindowAsk};
use crate::desktop::DesktopHub;
use crate::paint::svg::Svgs;
use crate::render_health::RenderWatch;
use crate::run_loop::Waker;
use crate::single::{Front, Start};
use crate::theme::fonts;
use crate::theme::tokens::{Material, ThemeMode, palette};
use crate::tray_window::{Outcome, TrayWindow};
use crate::window::Chrome;
use dc_api::desktop::shortcuts::MainKeys;
use dc_api::desktop::tray::MainTray;
use dc_api::peripherals::SystemBatteries;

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

/// What closing the window to the tray does to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseMode {
    /// The window really closes, and a new one opens from the tray (Linux: Wayland cannot hide
    /// a window, and the tray runs on its own thread).
    Close,
    /// The window hides and stays (Windows, macOS): the tray lives on the window's event loop,
    /// which must keep running.
    Hide,
}

impl CloseMode {
    /// This system's way.
    #[must_use]
    pub fn for_this_system() -> Self {
        if cfg!(any(windows, target_os = "macos")) {
            Self::Hide
        } else {
            Self::Close
        }
    }
}

/// Whether the window is on screen ([`CloseMode::Hide`] hides it in the tray).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Visibility {
    /// On screen.
    Shown,
    /// Hidden in the tray.
    Hidden,
    /// It started in the tray: it hides after its first frame (eframe shows every window once it
    /// painted).
    StartsHidden,
}

/// One window of the app: an [`AppCore`] drawn with egui.
pub struct Window<'a> {
    core: CoreSlot<'a>,
    /// The Windows and macOS tray, which lives on this thread; pumped every frame.
    tray_host: Option<&'a mut MainTray>,
    /// The macOS shortcut keys, registered on this thread; pumped every frame.
    keys_host: Option<&'a mut MainKeys>,
    /// The batteries beside the tray icon (Windows, macOS).
    batteries: TrayWindow,
    note: CapsNote,
    /// What closing to the tray does.
    close_mode: CloseMode,
    /// Whether the window is on screen or hidden in the tray ([`CloseMode::Hide`]).
    visibility: Visibility,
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
    /// What became of each frame, for `--log` (none without it).
    watch: Option<RenderWatch>,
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
            tray_host: None,
            batteries: TrayWindow::default(),
            note: CapsNote::default(),
            keys_host: None,
            close_mode: CloseMode::Close,
            visibility: Visibility::Shown,
            waker: Some(waker.clone()),
            closed_to_tray: false,
            closing: false,
            svgs: Svgs::default(),
            chrome: Chrome::native(),
            fitted: false,
            front,
            watch: None,
        }
    }

    /// The window with `--log`'s render watch, told that a window opened; the GPU adapter the
    /// renderer chose is logged here.
    #[must_use]
    pub fn with_watch(
        mut self,
        cc: &eframe::CreationContext<'_>,
        watch: Option<RenderWatch>,
    ) -> Self {
        if let Some(watch) = &watch {
            watch.opened();
            if let Some(render) = &cc.wgpu_render_state {
                render_health::log_adapter(&render.adapter.get_info());
            } else {
                tracing::info!("render: no wgpu render state");
            }
        }
        self.watch = watch;
        self
    }

    /// `--log`: the app asked to be woken `after` from now, so a pass is due then.
    fn watch_wake(&self, after: std::time::Duration) {
        if let Some(watch) = &self.watch {
            watch.repaint_due(after);
        }
    }

    /// The window with this system's tray host (Windows, macOS), closing to the tray as
    /// `mode` says, and hidden from its first frame when it `starts_hidden` in the tray.
    #[must_use]
    pub fn in_tray(
        mut self,
        tray_host: Option<&'a mut MainTray>,
        mode: CloseMode,
        starts_hidden: bool,
    ) -> Self {
        self.tray_host = tray_host;
        self.close_mode = mode;
        if starts_hidden && mode == CloseMode::Hide {
            self.visibility = Visibility::StartsHidden;
        }
        self
    }

    /// The window with this system's shortcut keys host (macOS), which registers them on this
    /// thread.
    #[must_use]
    pub fn with_keys(mut self, keys_host: Option<&'a mut MainKeys>) -> Self {
        self.keys_host = keys_host;
        self
    }

    /// Acts on what the tray asked: bring the window to the front, or quit (which closes the
    /// links first, as a close does).
    fn window_asks(&mut self, ctx: &egui::Context) {
        for ask in self.core.take_window_asks() {
            match ask {
                WindowAsk::Open => self.bring_up(ctx),
                WindowAsk::Batteries(icon) => {
                    if !self.batteries.click(ctx, icon, Instant::now()) {
                        self.bring_up(ctx);
                    }
                }
                WindowAsk::Quit => self.closing = true,
            }
        }
    }

    /// Has the batteries beside the tray icon shown and kept current while they are open, and does what
    /// was clicked in them.
    fn step_tray_window(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        if !self.core.wants_tray_batteries() {
            // Turned off: the window goes with the next drawing, which no longer keeps it.
            self.batteries.forget();
            return;
        }
        let core = &self.core;
        let screens = || tray_window::screens(frame);
        let outcome = self
            .batteries
            .step(ctx, || core.tray_list(), screens, Instant::now());
        match outcome {
            None => {}
            Some(Outcome::Picked(pick)) => {
                self.core.tray_pick(pick);
                self.window_asks(ctx);
            }
            Some(Outcome::NotShown) => {
                tracing::warn!("the batteries beside the tray icon did not come up");
                self.bring_up(ctx);
            }
        }
    }

    /// Shows the window if it was hidden, and brings it to the front.
    fn bring_up(&mut self, ctx: &egui::Context) {
        if self.visibility != Visibility::Shown {
            self.visibility = Visibility::Shown;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }

    /// Hides the window in the tray ([`CloseMode::Hide`]).
    fn hide(&mut self, ctx: &egui::Context) {
        self.visibility = Visibility::Hidden;
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
    }

    /// The window that started in the tray hides as soon as eframe has shown it, and a hidden
    /// window comes back when the app is out of reach without it (the tray failed or the switch
    /// is off).
    fn keep_hidden_or_show(&mut self, ctx: &egui::Context) {
        match self.visibility {
            Visibility::Hidden | Visibility::StartsHidden if self.core.needs_window() => {
                self.bring_up(ctx);
            }
            Visibility::Shown | Visibility::Hidden => {}
            Visibility::StartsHidden => {
                // eframe shows a window after its first painted frame: hide it after that one.
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                if ctx.cumulative_pass_nr() >= 1 {
                    self.visibility = Visibility::Hidden;
                } else {
                    ctx.request_repaint();
                }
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
        // Closing to the tray: the window goes, the links stay (feature 2). Linux: the request is
        // left standing and closes the window. Windows and macOS: the window hides.
        if requested && !self.closing && self.core.close_keeps_running() {
            match self.close_mode {
                CloseMode::Close => {
                    if !self.closed_to_tray {
                        self.closed_to_tray = true;
                        self.core.closed_to_tray();
                    }
                }
                CloseMode::Hide => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                    self.hide(ctx);
                    self.core.closed_to_tray();
                }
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
fn source(args: &Args, control: Option<(Listener, Show, Kept)>) -> Source {
    if args.is_replay() {
        Source::Replay(args.replay.clone())
    } else {
        Source::System(control)
    }
}

#[cfg(not(feature = "replay"))]
fn source(_args: &Args, control: Option<(Listener, Show, Kept)>) -> Source {
    Source::System(control)
}

impl Drop for Window<'_> {
    fn drop(&mut self) {
        if let Some(waker) = &self.waker {
            waker.detach();
        }
        if let Some(watch) = &self.watch {
            watch.closed();
        }
    }
}

impl eframe::App for Window<'_> {
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        // Under test, a blocking call made in a frame fails (the UI thread never blocks).
        let _ui_frame = dc_api::ui_guard::Frame::enter();
        if let Some(watch) = &self.watch {
            let shown = self.visibility == Visibility::Shown;
            // A pass index above zero: egui runs this frame again after discarding the first.
            let rerun = ctx.current_pass_index() > 0;
            watch.pass(
                rerun,
                ctx.input(|i| {
                    let v = i.viewport();
                    render_health::View {
                        focused: v.focused,
                        minimized: v.minimized,
                        occluded: v.occluded,
                        shown,
                    }
                }),
            );
        }
        // The Windows and macOS tray acts on what the desktop thread asked, on this thread.
        if let Some(host) = self.tray_host.as_deref_mut() {
            host.pump();
        }
        // The macOS shortcut keys likewise (Carbon registers them on the main thread).
        if let Some(keys) = self.keys_host.as_deref_mut() {
            keys.pump();
        }
        self.core
            .set_window_shown(self.visibility == Visibility::Shown);
        let (covered, used) = ctx.input(|i| {
            let v = i.viewport();
            let covered = v.minimized == Some(true) || v.occluded == Some(true);
            (covered, !i.raw.events.is_empty())
        });
        self.core.set_window_use(covered, used, Instant::now());
        let outcome = self.core.tick();
        self.window_asks(ctx);
        self.step_tray_window(ctx, frame);
        self.note
            .step(ctx, self.core.caps_says(), || tray_window::screens(frame));
        // A second start: a hidden window takes no focus (Windows, macOS), so it is shown first.
        if !self.closing && self.visibility != Visibility::Shown && self.front.waiting() {
            self.bring_up(ctx);
        }
        if self.close_mode == CloseMode::Hide {
            self.keep_hidden_or_show(ctx);
        }
        self.fit_to_monitor(ctx);
        self.handle_close(ctx);
        // A closing window is no answer to a second start.
        if !self.closing {
            self.front.frame(ctx);
        }
        if let Some(after) = outcome.repaint_after {
            ctx.request_repaint_after(after);
            self.watch_wake(after);
        }
        // A placeholder that stands still (reduced motion) turns to text when the deadline
        // passes: one wake, and only while one is on screen.
        if let Some(left) = self
            .core
            .skeleton_wake(paint::skeleton::painted_last_frame(ctx))
        {
            ctx.request_repaint_after(left);
            self.watch_wake(left);
        }
        #[cfg(feature = "test-seams")]
        if self.core.frames == core::FrameRequests::Forever {
            ctx.request_repaint();
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let _ui_frame = dc_api::ui_guard::Frame::enter();
        // `theme()` is the stored choice (Settings > Appearance), and for System the desktop's
        // theme, or dark when the desktop does not say (mock `data-theme`).
        let mode = ThemeMode::from_system(Some(ui.ctx().theme()));
        let pal = palette(mode, Material::native());
        if self.close_mode == CloseMode::Hide && self.core.wants_tray_batteries() {
            self.batteries.keep(ui.ctx());
        }
        if self.core.wants_caps_note() {
            self.note.keep(ui.ctx());
        }
        screens::shell(ui, &mut self.core, &mut self.svgs, &pal, self.chrome);
        // A frame that painted a sweeping skeleton asks for the next one; one that painted none
        // asks for nothing (design/mock/NOTES.md, "Cost note for the Rust build").
        paint::skeleton::end_frame(ui.ctx());
        // `--log`: an empty paint callback that tells when this frame is drawn.
        if let Some(watch) = &self.watch {
            ui.painter().add(watch.ui(ui.ctx().content_rect()));
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // Fully transparent, so the corners outside the rounded background show the desktop.
        [0.0; 4]
    }
}

/// The desktop's tray, notifications, open at login, microphones, shortcuts and default output,
/// on their own thread, and the main-thread ends of the tray (Windows, macOS) and of the shortcut
/// keys (macOS). A replay runs beside the app and shows none of them.
fn system_desktop(args: &Args, waker: &Waker) -> (DesktopHub, Option<MainTray>, Option<MainKeys>) {
    let now = Instant::now();
    if args.is_replay() {
        return (DesktopHub::new(Desktop::none(), now), None, None);
    }
    let sandboxed = dc_api::desktop::sandbox::in_flatpak(std::path::Path::new(
        dc_api::desktop::sandbox::FLATPAK_INFO,
    ));
    let login = dc_api::desktop::login::for_this_system(&login_env(sandboxed));
    let (tray, host) = dc_api::desktop::tray::for_this_system(waker.repaint(), sandboxed);
    let (proxy, keys) = dc_api::desktop::shortcuts::main_thread_for_this_system(waker.repaint());
    let wake = waker.repaint();
    let hub = DesktopHub::new(
        Desktop::start(
            move || {
                let key = id_key();
                let ids = |k| dc_api::desktop::mic_ids(k);
                let mics = key.and_then(|k| dc_api::desktop::mic::for_this_system(ids(k)));
                let codecs = key.and_then(|k| dc_api::desktop::codec::for_this_system(ids(k)));
                let outputs = key.and_then(|k| dc_api::desktop::output::for_this_system(ids(k)));
                let soundfix =
                    key.and_then(|k| dc_api::desktop::soundfix::service::for_this_system(ids(k)));
                Backends::system(login, tray, mics, codecs)
                    .with_shortcuts(dc_api::desktop::shortcuts::for_this_system(proxy))
                    .with_outputs(outputs)
                    .with_soundfix(soundfix)
            },
            wake,
        ),
        now,
    )
    .with_icons(desktop::icon::pictures(), desktop::icon::marked_pictures());
    (hub, host, keys)
}

/// The other wireless devices the system lists, read on a thread of their own (the key file too). A
/// replay runs beside the app and lists none.
fn system_batteries(args: &Args, clock: Clock, waker: &Waker) -> SystemBatteries {
    if args.is_replay() {
        return SystemBatteries::none();
    }
    SystemBatteries::start_keyed(id_key, clock, waker.repaint())
}

/// The updater on its own thread, the app's only use of the network. None in a replay, which
/// uses no network, and in a build without the `update` feature.
#[cfg(feature = "update")]
fn system_updates(
    args: &Args,
    dir: Option<std::path::PathBuf>,
    automatic: bool,
    clock: Clock,
    waker: &Waker,
) -> updates::UpdateHub {
    use dc_api::update::{Updater, Version, system_engine};
    if args.is_replay() {
        return updates::UpdateHub::default();
    }
    let Some(current) = Version::parse(env!("CARGO_PKG_VERSION")) else {
        return updates::UpdateHub::default();
    };
    let engine = move || system_engine(current, dir, automatic, clock);
    match Updater::start(engine, waker.repaint()) {
        Ok(updater) => updates::UpdateHub::new(updater),
        Err(error) => {
            tracing::warn!(%error, "the update check could not start");
            updates::UpdateHub::default()
        }
    }
}

#[cfg(not(feature = "update"))]
fn system_updates(
    _: &Args,
    _: Option<std::path::PathBuf>,
    _: bool,
    _: Clock,
    _: &Waker,
) -> updates::UpdateHub {
    updates::UpdateHub::default()
}

/// The key the device manager names devices with, so the headset microphones, the headset codecs
/// and the default output carry the same ids. Without it (no data directory) there are none: the
/// Microphone page and the codec say they are not available, a shortcut press finds its target
/// unclear, and no headset with a dongle, mouse or keyboard on USB is listed. Runs on the threads of the
/// desktop, of the headsets and of the mice and keyboards: it reads the key file.
fn id_key() -> Option<[u8; 32]> {
    let key = boot::system_data_dir()
        .and_then(|dir| dc_api::load_or_create_id_key(&dir).map_err(|e| e.to_string()));
    match key {
        Ok(key) => Some(key),
        Err(error) => {
            tracing::warn!(%error, "the headset microphone, codec, default output, dongles and USB mice and keyboards are not available");
            None
        }
    }
}

/// What open at login needs from the environment, read here once (the backends read none of
/// it). An `AppImage` is started through its own file, not the folder it is mounted at for this
/// run.
fn login_env(sandboxed: bool) -> dc_api::desktop::login::LoginEnv {
    let program = std::env::var_os("APPIMAGE")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::current_exe().ok());
    dc_api::desktop::login::LoginEnv {
        program,
        xdg_config_home: std::env::var_os("XDG_CONFIG_HOME"),
        home: std::env::var_os("HOME"),
        sandboxed,
    }
}

/// Whether the app's windows are those of a Wayland desktop.
fn on_wayland() -> bool {
    cfg!(target_os = "linux")
        && std::env::var_os("WAYLAND_DISPLAY").is_some_and(|name| !name.is_empty())
}

/// Where small files go that are written often and need not outlast the computer: the session's runtime folder, which
/// is in memory, where there is one; else `data`.
fn runtime_dir(data: &std::path::Path) -> std::path::PathBuf {
    let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from) else {
        return data.to_owned();
    };
    // In a Flatpak only its own folder there outlasts a run of the app.
    match std::env::var_os("FLATPAK_ID") {
        Some(id) => runtime.join("app").join(id),
        None => runtime,
    }
}

/// Gives `core` what is kept in the app's folder: the sound presets' old values and the scenes, which can follow the
/// program in front once the person wants that.
fn with_kept_files(mut core: AppCore, dir: Option<std::path::PathBuf>, waker: &Waker) -> AppCore {
    use dc_api::desktop::running::{Running, Started};
    let changed = waker.repaint();
    core.watch_lights_with(waker.repaint());
    core.watch_programs_with(Box::new(move || {
        dc_api::desktop::front::Front::start(std::sync::Arc::clone(&changed))
    }));
    let (changed, since) = (waker.repaint(), waker.repaint());
    core.watch_games_with(
        Box::new(move |signs: Vec<dc_api::scenes::Sign>| {
            let signs = signs.iter().map(Into::into).collect();
            Running::start(signs, std::sync::Arc::clone(&changed))
        }),
        Box::new(move || Started::since_now(std::sync::Arc::clone(&since))),
    );
    let (screen, caps) = (waker.repaint(), waker.repaint());
    // A note needs a window that stands where it is put and takes no focus: Wayland gives an app none.
    let note = dc_api::desktop::caps::SAID && !on_wayland();
    core.watch_keys_and_screen_with(
        Box::new(move || dc_api::desktop::screen::watch(std::sync::Arc::clone(&screen))),
        note.then(|| {
            Box::new(move || dc_api::desktop::caps::watch(std::sync::Arc::clone(&caps)))
                as core::dark::Ask
        }),
    );
    let Some(dir) = dir else { return core };
    let presets = core::SoundPresets::in_data_dir(&dir, waker.repaint());
    let mut core = core.with_sound_presets(presets);
    core.one_colour = one_colour::OneColour::start(dir.clone(), waker.repaint());
    let downloads = checks::system_downloads;
    core.actions = actions::ActionHub::start(dir.clone(), downloads, waker.repaint());
    core.buttons = core::MouseButtons::start(dir.clone(), waker.repaint());
    core.watch_session_with(dc_api::desktop::session::in_front(waker.repaint()));
    core.keep_lights_in(dir.clone(), runtime_dir(&dir), waker.repaint());
    core.scenes = scenes::SceneHub::start(dir, downloads, waker.repaint());
    core
}

/// Gives the buttons of mice back once the app that started this copy is gone (`--give-back-buttons`).
pub fn give_back_buttons() {
    // Ctrl-C or a closed terminal of the app must not end this copy with it.
    dc_api::desktop::session::leave();
    if let (Some(key), Ok(dir)) = (id_key(), boot::system_data_dir()) {
        let pipe = std::io::stdin().lock();
        if let Err(error) = dc_api::input_devices::buttons::give_back_after(pipe, key, &dir) {
            tracing::warn!(%error, "the buttons could not be given back");
        }
    }
}

/// Runs the app until it quits. When it already runs, brings that window to the front instead.
/// With `--tray` (open at login) it starts in the tray, with no window, when the tray switch is
/// on.
///
/// # Errors
/// [`eframe::Error`] when the window or its renderer cannot be created.
pub fn run(args: &Args) -> eframe::Result {
    // The render log file is written on every launch; `--log` adds stderr. The watch over every
    // frame is always on, so its lines reach the file whichever way the app was started.
    logging::install(args.log);
    let watch = RenderWatch::default();
    if let Err(error) = watch.spawn_watchdog() {
        tracing::warn!(%error, "render: the stall watchdog could not start");
    }
    let watch = Some(watch);
    if args.after_update {
        restart::wait_for_the_old_copy();
    }
    // A replay uses no Bluetooth, so it runs beside the app.
    let listener = if args.is_replay() {
        None
    } else {
        let started = if args.after_update {
            single::start_after_update()
        } else {
            single::start()
        };
        match started {
            Start::Open(listener) => listener,
            Start::Shown => return Ok(()),
        }
    };
    let (waker, sleeper) = Waker::new();
    let waker = waker.with_watch(watch.clone());
    // Read once, before the first window (see `prefs::start_up`).
    let dir = boot::system_data_dir().ok();
    let stored = dir
        .as_deref()
        .map_or_else(prefs::Prefs::default, prefs::Prefs::load);
    let front = Front::default();
    let kept = boot::KeptLast::new(stored.last_connected);
    let control = listener.map(|l| (l, front.show(waker.repaint()), kept.reader()));
    let clock = Clock::system();
    let boot = Boot::start(source(args, control), clock.clone(), waker.repaint());
    // The system zone, or UTC when the system has none, which shows times as UTC rather than
    // guessing.
    let tz = jiff::tz::TimeZone::try_system().unwrap_or(jiff::tz::TimeZone::UTC);
    let (hub, mut tray_host, mut keys_host) = system_desktop(args, &waker);
    let clock_of_headsets = clock.clone();
    let clock_of_inputs = clock.clone();
    let batteries = system_batteries(args, clock.clone(), &waker);
    let core_clock = clock.clone();
    let mut core = AppCore::new(boot, clock, tz)
        .with_batteries(batteries)
        .with_prefs(stored, dir.clone())
        .with_kept_last(kept)
        .with_bluetooth(bluetooth_settings::Detection::start())
        .with_desktop(hub);
    core.updates = system_updates(args, dir.clone(), stored.updates, core_clock, &waker);
    core.checks = checks::Checks::on_this_computer(waker.repaint(), args.is_replay());
    if !args.is_replay() {
        core.headsets = HeadsetHub::start(id_key, dir.clone(), clock_of_headsets, waker.repaint());
        let theirs = dir.clone();
        core.input_devices = InputHub::start(id_key, theirs, clock_of_inputs, waker.repaint());
        core = with_kept_files(core, dir, &waker);
    }
    let in_tray = args.tray && stored.tray && !args.is_replay();
    let mode = CloseMode::for_this_system();
    // Linux starts in the tray with no window; Windows and macOS need the window's event loop
    // for their tray, so the window opens and hides at once.
    let window_first = !in_tray || mode == CloseMode::Hide;
    let ran = run_loop::run(&mut core, &sleeper, &front, window_first, |core| {
        let options = window::native_options(watch.as_ref());
        let (waker, front, watch) = (&waker, front.clone(), watch.clone());
        let host = tray_host.as_mut();
        let keys = keys_host.as_mut();
        eframe::run_native(
            "Device Center",
            options,
            Box::new(move |cc| {
                Ok(Box::new(
                    Window::open(cc, core, waker, front)
                        .in_tray(host, mode, in_tray)
                        .with_keys(keys)
                        .with_watch(cc, watch),
                ))
            }),
        )
    });
    if let Some(exe) = core.relaunch() {
        restart::relaunch(exe);
    }
    ran
}
