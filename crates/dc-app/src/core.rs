//! The app's state without egui: the manager handle, the event pump, the route and closing.
//! Nothing here blocks, so the UI thread can call it every frame.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use dc_api::peripherals::Peripheral;
use dc_api::peripherals::SystemBatteries;
use dc_api::{
    ApiError, Confirmation, DeviceEvent, DeviceManager, DeviceSnapshot, FORGET_EFFECT, Setting,
    Silence, Ticket,
};
use dc_core::{Clock, DeviceId, LinkState, Timestamp};
use jiff::tz::TimeZone;
use tokio::sync::mpsc::{Receiver, error::TryRecvError};

use crate::actions::ActionsPage;
use crate::add::{AddFlow, AddIntent};
use crate::bluetooth_settings::{Detection, Handoff};
use crate::boot::{Boot, KeptLast};
use crate::checks::{Checks, Target};
use crate::desktop::menu::{self, Click, Facts};
use crate::desktop::{DesktopHub, TrayFace};
use crate::finds::Finds;
use crate::forgets::Forgets;
use crate::headsets::HeadsetHub;
use crate::input_devices::{InputHub, Part};
use crate::link_requests::{LinkRequest, LinkRequests};
use crate::one_colour::OneColour;
use crate::prefs::{Appearance, Prefs, Settings};
use crate::route::{InputSub, Route, SubPage};
use crate::scenes::{SceneHub, ScenesPage};
use crate::screens::tray_batteries::Pick;
use crate::updates::UpdateHub;
use crate::view::batteries::{BatteriesPage, TrayOthers, batteries_page, tray_others};
use crate::view::input::trial::TrialIntent;
use crate::view::time::Now;
use crate::view::tray_batteries::TrayList;
use crate::writes::Writes;
use dc_api::desktop::tray::IconPlace;
use dc_api::update::Restart;

/// How long a close waits for the links to close before the window closes anyway.
const CLOSE_LIMIT: Duration = Duration::from_secs(2);
/// At most this many events are taken in one tick, so a flood cannot hold a frame.
const EVENTS_PER_TICK: usize = 512;
/// The shortest wait between idle frames.
const MIN_IDLE: Duration = Duration::from_secs(1);
/// How soon the app looks again for the answer of a worker that opens the Bluetooth settings.
const BLUETOOTH_POLL: Duration = Duration::from_millis(100);
const MINUTE_MS: i64 = 60_000;

pub mod actions;
mod batteries;
pub mod dark;
mod find;
mod games;
mod live_lights;
mod mouse_buttons;
mod music;
mod notices;
mod one_colour;
mod programs;
mod scenes;
mod sound_presets;
mod two_devices;

use batteries::Batteries;
pub use live_lights::{Follow, LiveLights, Unkept};
pub use mouse_buttons::Mouse;
pub(crate) use mouse_buttons::{MouseButtons, own_job};
pub use sound_presets::{PresetIntent, SoundPresets};

/// What one [`AppCore::tick`] found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TickOutcome {
    /// The device list, the boot result or the close state changed: draw again.
    pub changed: bool,
    /// When to draw again if nothing else happens first.
    pub repaint_after: Option<Duration>,
}

/// What to do about a close request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseStep {
    /// Keep the window; the links are still being closed.
    Wait,
    /// Close the window now.
    Close,
}

/// What the tray asks of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowAsk {
    /// Open the window, or bring it to the front.
    Open,
    /// Show the batteries beside the tray icon, which is there.
    Batteries(IconPlace),
    /// Quit: close the links (rule D4), then end.
    Quit,
}

/// What the tray asked of the window and nobody has handled yet, and whether one was Quit.
#[derive(Debug, Default)]
struct Asks {
    pending: Vec<WindowAsk>,
    /// Quit was asked for: closing the window ends the app, whatever the tray switch says.
    quitting: bool,
}

/// A shutdown that was asked for.
struct Closing {
    answer: Ticket<()>,
    give_up_at: Instant,
}

/// A mouse or keyboard is not asked any more when nobody did anything in the window for this long.
const UNUSED: Duration = Duration::from_mins(3);

/// Whether somebody looks at the window, as far as it says so.
#[derive(Debug, Clone, Copy, Default)]
struct WindowUse {
    /// It is minimised or covered.
    covered: bool,
    /// When somebody last did something in it: moved the pointer over it, typed, or came back to it.
    used_at: Option<Instant>,
}

/// Whether the window is on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OnScreen {
    /// On screen.
    Shown,
    /// Closed, or hidden in the tray.
    Away,
}

/// Whether the system says where the tray icon is, so that something can be shown beside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BesideIcon {
    /// Windows and macOS.
    Possible,
    /// Linux.
    Impossible,
}

impl BesideIcon {
    fn on_this_system() -> Self {
        if cfg!(any(windows, target_os = "macos")) {
            Self::Possible
        } else {
            Self::Impossible
        }
    }
}

/// The app's state.
pub struct AppCore {
    boot: Boot,
    manager: Option<DeviceManager>,
    events: Option<Receiver<DeviceEvent>>,
    boot_error: Option<String>,
    devices: Vec<DeviceSnapshot>,
    /// The batteries of the wireless devices this app has no Bluetooth session with.
    batteries: Batteries,
    /// The manager has shut down: its event stream ended.
    stream_ended: bool,
    closing: Option<Closing>,
    /// The window is on screen (not closed, not hidden in the tray): pages read the
    /// microphone only then.
    window: OnScreen,
    window_use: WindowUse,
    /// When the devices stopped being live (a close began, or the manager shut down).
    not_live_since: Option<Timestamp>,
    close_limit: Duration,
    route: Route,
    /// The notices that were cleared, and their popover.
    bell: notices::Bell,
    /// The Add a device flow: scan and pair. It runs only while the route is
    /// [`Route::AddDevice`].
    pub add: AddFlow,
    /// The writes in flight and the last refused request of each device.
    pub(crate) writes: Writes,
    /// The headsets with a USB dongle and the changes asked of them (gap G152).
    pub headsets: HeadsetHub,
    /// The mice and keyboards on USB.
    pub input_devices: InputHub,
    /// What can be tried on earbuds and headphones.
    pub buds_trials: crate::buds_trials::BudsHub,
    /// "Check my device": the check of the open page.
    pub checks: Checks,
    /// Our own named sets of settings.
    pub scenes: SceneHub,
    /// One colour on all mice and keyboards.
    pub one_colour: OneColour,
    /// What a mouse button or a key can do.
    pub actions: crate::actions::ActionHub,
    /// The buttons of mice that do actions.
    pub(crate) buttons: MouseButtons,
    /// Lights that follow the screen, the sound or a sequence.
    pub live_lights: LiveLights,
    /// What the scene that is being put on sent.
    putting: scenes::Putting,
    programs: programs::Programs,
    games: games::Games,
    dark: dark::DarkLights,
    /// The presets stored in the headphones.
    sound_presets: SoundPresets,
    /// The forgets in flight and the last one each device refused.
    forgets: Forgets,
    /// Find my earbuds: its open dialog, and the sound of each device it was asked of.
    finds: Finds,
    /// The connects and disconnects asked for here, and how the last of each device ended.
    link_requests: LinkRequests,
    /// The Forget dialog that is open: the device it is for, and the confirmation made when it
    /// was opened (used up by Confirm, dropped by Cancel).
    forget_dialog: Option<(DeviceId, Confirmation)>,
    /// Keep music quality: its open question, and whether apps have a microphone.
    music: music::Music,
    /// The open question before "Connect to two devices" is turned off.
    two_devices: Option<two_devices::Asked>,
    /// The link each device had at the last refresh: the time it connected, or `None` while it
    /// is not connected. A change is a new link, and ends the refusals of the old one.
    links: BTreeMap<DeviceId, Option<Timestamp>>,
    /// Each device's link as the manager reports it, before [`drawn`] holds a silent device at
    /// Reconnecting. A silent spell is not a new link, so the refusals are keyed on this.
    real_links: BTreeMap<DeviceId, LinkState>,
    /// A new page was shown and its scroll area has not been reset yet.
    scroll_reset: bool,
    /// The device page is scrolled past [`SCROLLED_AFTER`](crate::theme::size::SCROLLED_AFTER).
    scrolled: bool,
    /// A test makes the app ask for another frame after every frame, as an animation that never
    /// ends would.
    #[cfg(feature = "test-seams")]
    pub(crate) frames: FrameRequests,
    /// The app's own preferences (Settings), and their file.
    pub(crate) settings: Settings,
    /// The hand-off to the system's Bluetooth settings (P0-3).
    bluetooth: Handoff,
    /// The tray, notifications and open at login (feature 2). It outlives the window.
    pub(crate) desktop: DesktopHub,
    /// New versions (`dc_api::update`); none in a replay, and in tests that give none.
    pub updates: UpdateHub,
    /// The program to start again once this one has ended, after an update.
    relaunch: Option<std::path::PathBuf>,
    /// The Bluetooth address the user asked to see on a device's Connection page (G123 (c)),
    /// dropped when the page is left: another route, or the window hidden or closed to the tray. Its `Debug` is masked; it is never logged (rule D7).
    shown_address: Option<(DeviceId, dc_api::BluetoothAddress)>,
    /// What the tray asked of the window.
    asks: Asks,
    /// Whether something can be shown beside the tray icon.
    pub(crate) beside_icon: BesideIcon,
    /// The headphones kept as used last, as the local connection reads them for `dcx`.
    kept_last: KeptLast,
    clock: Clock,
    tz: TimeZone,
}

/// How often a test has the app ask for a frame.
#[cfg(feature = "test-seams")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FrameRequests {
    /// Only when something changed (the app as it is).
    OnDemand,
    /// After every frame, as an animation that never ends would.
    Forever,
}

impl AppCore {
    /// A core waiting for `boot`.
    pub fn new(boot: Boot, clock: Clock, tz: TimeZone) -> Self {
        Self {
            boot,
            manager: None,
            events: None,
            boot_error: None,
            devices: Vec::new(),
            // No system list here: the tests never read the machine's. The app gives the real one
            // (`with_batteries`).
            batteries: Batteries::new(SystemBatteries::none()),
            stream_ended: false,
            closing: None,
            window: OnScreen::Shown,
            window_use: WindowUse::default(),
            not_live_since: None,
            close_limit: CLOSE_LIMIT,
            route: Route::Home,
            bell: notices::Bell::default(),
            add: AddFlow::default(),
            writes: Writes::new(),
            // The app starts it (`run`); a test gives its own.
            headsets: HeadsetHub::default(),
            input_devices: InputHub::default(),
            buds_trials: crate::buds_trials::BudsHub::default(),
            checks: Checks::default(),
            scenes: SceneHub::default(),
            one_colour: OneColour::default(),
            actions: crate::actions::ActionHub::default(),
            buttons: MouseButtons::default(),
            live_lights: LiveLights::default(),
            putting: scenes::Putting::default(),
            programs: programs::Programs::default(),
            games: games::Games::default(),
            dark: dark::DarkLights::default(),
            // No folder here: a test gives its own, the app the real one.
            sound_presets: SoundPresets::default(),
            forgets: Forgets::new(),
            finds: Finds::new(),
            link_requests: LinkRequests::new(),
            forget_dialog: None,
            music: music::Music::default(),
            two_devices: None,
            links: BTreeMap::new(),
            real_links: BTreeMap::new(),
            scroll_reset: false,
            scrolled: false,
            #[cfg(feature = "test-seams")]
            frames: FrameRequests::OnDemand,
            settings: Settings::default(),
            // No lookup here: the unit tests and the rig never probe the machine, so they draw no
            // button unless they give a target. The app starts the lookup (`with_bluetooth`).
            bluetooth: Handoff::new(Detection::skipped()),
            // No desktop here either: the tests and the rig never reach the session bus. The app
            // gives the real one (`with_desktop`); a test gives a fake.
            desktop: DesktopHub::new(dc_api::desktop::service::Desktop::none(), Instant::now()),
            // No updater here either: the tests never reach the network or the disk of a user.
            updates: UpdateHub::default(),
            relaunch: None,
            shown_address: None,
            asks: Asks::default(),
            beside_icon: BesideIcon::on_this_system(),
            kept_last: KeptLast::default(),
            clock,
            tz,
        }
    }

    /// The core with the Bluetooth settings hand-off over `detection` (the app starts the lookup
    /// on a worker thread; a test gives the target it wants).
    #[must_use]
    pub fn with_bluetooth(mut self, detection: Detection) -> Self {
        self.bluetooth = Handoff::new(detection);
        self
    }

    /// The core with the desktop's tray, notifications and open at login.
    #[must_use]
    pub fn with_desktop(mut self, desktop: DesktopHub) -> Self {
        self.desktop = desktop;
        self
    }

    /// The core with the system's list of wireless devices.
    #[must_use]
    pub fn with_batteries(mut self, system: SystemBatteries) -> Self {
        self.batteries = Batteries::new(system);
        self
    }

    /// Replaces the system's list of wireless devices (a test's seam).
    #[cfg(feature = "test-seams")]
    pub fn use_batteries(&mut self, system: SystemBatteries) {
        self.batteries = Batteries::new(system);
    }

    /// The wireless devices with no Bluetooth session of ours, each once.
    fn others(&self) -> Vec<Peripheral> {
        self.batteries.others(
            &self.devices,
            self.headsets.list(),
            self.input_devices.list(),
        )
    }

    /// The Batteries page, now.
    pub fn batteries_page(&self) -> BatteriesPage {
        let (at, tz) = self.now();
        let inputs = self.input_devices.each();
        batteries_page(
            &self.devices,
            &self.others(),
            self.batteries.status(),
            !self.booting() && self.boot_error().is_none(),
            &Now { at, tz },
        )
        .with_inputs(inputs, |id| self.input_devices.page_of(id))
    }

    /// Every connected device with a battery, as the tray lists them now.
    pub fn tray_list(&self) -> TrayList {
        let (at, tz) = self.now();
        TrayList::new(&self.devices, &self.others(), &Now { at, tz })
    }

    /// "Other devices" in the tray popover, now.
    pub fn tray_others(&self) -> Option<TrayOthers> {
        let (at, tz) = self.now();
        let others = self.others();
        tray_others(&others, self.batteries.status(), &Now { at, tz })
    }

    /// Replaces the desktop (a test's seam: the rig is built before it knows which desktop the
    /// test wants).
    #[cfg(feature = "test-seams")]
    pub fn use_desktop(&mut self, desktop: DesktopHub) {
        self.desktop = desktop;
    }

    /// Replaces the Bluetooth settings hand-off with one over `detection` (a test's seam: the rig
    /// is built before it knows which panel the test wants).
    #[cfg(feature = "test-seams")]
    pub fn use_bluetooth(&mut self, detection: Detection) {
        self.bluetooth = Handoff::new(detection);
    }

    /// Whether the Bluetooth settings hand-off is waiting to hear from a worker (a lookup or a
    /// launch): the app asks for a frame every 100 ms until it does.
    pub fn bluetooth_settings_waiting(&self) -> bool {
        self.bluetooth.waiting()
    }

    /// Whether this system has a Bluetooth settings panel the app can open: "Open Bluetooth
    /// settings" is drawn only then (a button that cannot act is never shown, G56).
    pub fn bluetooth_settings_available(&self) -> bool {
        self.bluetooth.available()
    }

    /// Opens the system's Bluetooth settings (the button's click). Starts a worker and returns
    /// at once; a failure is read back with [`AppCore::bluetooth_settings_error`].
    pub(crate) fn open_bluetooth_settings(&mut self) {
        self.bluetooth.open();
        self.link_requests.settings_opened();
    }

    /// Asks the OS to connect (`connect`) or disconnect the device (a Connect or Disconnect
    /// button). One request per device; refused here, with nothing sent, while one is waiting or
    /// when there is no manager. Returns whether it was sent. The device's snapshot says when the
    /// OS has done it (rule A5); until then the pages draw the request ([`AppCore::link_request`]).
    pub(crate) fn request_link(&mut self, id: DeviceId, connect: bool) -> bool {
        let Some(manager) = &self.manager else {
            return false;
        };
        let sent = self.link_requests.request(manager, id, connect);
        self.refresh();
        sent
    }

    /// Chooses or drops Device Center's link to the `AirPods` `id` (what a screen's
    /// `Intent::AppleLink` asks for). The device's snapshot says where the link stands.
    pub(crate) fn set_apple_link(&mut self, id: DeviceId, on: bool) {
        let Some(manager) = &self.manager else {
            return;
        };
        // The choice holds at once; the manager logs one it could not write.
        drop(manager.set_apple_link(&id, on));
        self.refresh();
    }

    /// How the device's last connect or disconnect stands: waiting, or how it ended while that
    /// still applies (see [`LinkRequests`]).
    pub fn link_request(&self, id: DeviceId) -> Option<LinkRequest> {
        self.link_requests.of(id)
    }

    /// The sentence of the last failed attempt to open the Bluetooth settings, until the next.
    pub fn bluetooth_settings_error(&self) -> Option<String> {
        self.bluetooth.error_line()
    }

    /// The core with the preferences read at start-up, which are written back into `dir` when
    /// there is one. Without this the core keeps its defaults in memory only.
    #[must_use]
    pub fn with_prefs(mut self, prefs: Prefs, dir: Option<std::path::PathBuf>) -> Self {
        self.settings = Settings::new(prefs, dir);
        self
    }

    /// The core sharing the headphones it keeps as used last with the local connection (the app;
    /// its tests read them back through the `KeptLast` they gave).
    #[must_use]
    pub fn with_kept_last(mut self, kept: KeptLast) -> Self {
        kept.set(self.settings.prefs().last_connected);
        self.kept_last = kept;
        self
    }

    /// The theme choice (Settings > Appearance).
    pub fn appearance(&self) -> Appearance {
        self.settings.appearance()
    }

    /// Takes a new theme choice. The caller applies it to egui; the file is written by the
    /// settings thread.
    pub fn set_appearance(&mut self, appearance: Appearance) {
        self.settings.set_appearance(appearance);
    }

    /// Takes in what happened since the last call: the boot result, device events (the device
    /// list is read again on any), and the end of the event stream. Never blocks.
    pub fn tick(&mut self) -> TickOutcome {
        // Under test, a blocking call made from here fails (the UI thread never blocks).
        let _frame = dc_api::ui_guard::Frame::enter();
        let mut changed = self.poll_boot();
        changed |= self.drain_events();
        // An answered ticket is a change to draw: a refusal, or the end of a pending write.
        let writes = self.writes.poll();
        changed |= !writes.is_empty();
        changed |= self.finds.poll();
        changed |= !self.forgets.poll().is_empty();
        let links = self.link_requests.poll();
        changed |= !links.is_empty();
        changed |= self.follow_service();
        let add_wake = self.add.poll(self.clock.now());
        let bluetooth_changed = self.bluetooth.poll();
        if changed {
            self.refresh();
        }
        changed |= self.tick_sound_presets(&writes);
        changed |= self.batteries.poll();
        changed |= self.headsets.tick();
        let system = self.batteries.others(&self.devices, &[], &[]);
        changed |= self.input_devices.tick(&system);
        let listed = self.devices.iter().map(|d| d.id);
        changed |= self.buds_trials.poll(self.manager.as_ref(), listed);
        self.follow_notices();
        let input_due = self.show_input();
        let booting = self.booting() || self.closing.is_some();
        changed |= self.checks.tick(
            self.manager.as_ref(),
            &self.input_devices,
            (booting, self.boot_error.as_deref()),
        );
        let desktop_changed = self.tick_desktop(changed)
            | self.tick_shortcuts(&writes, &links)
            | self.tick_programs()
            // Before the scenes: one can ask the same device next, and then its answer is gone.
            | self.tick_one_colour()
            | self.tick_actions()
            | self.tick_keys_and_screen()
            | self.tick_dark_answers(&writes)
            | self.tick_game_answers(&writes)
            | self.tick_scenes(&writes)
            | self.tick_dark()
            | self.tick_games()
            | self.tick_updates();
        let mut repaint_after = self.repaint_after(add_wake);
        if self.bluetooth.waiting() {
            // Hear the worker's answer within a few frames; it ends when the answer comes.
            repaint_after = repaint_after.min(BLUETOOTH_POLL);
        }
        if let Some(due) = self.one_colour_due() {
            repaint_after = repaint_after.min(due);
        }
        if let Some(due) = self.programs_due_in() {
            repaint_after = repaint_after.min(due.max(MIN_IDLE));
        }
        if let Some(due) = self.note_ends_in() {
            repaint_after = repaint_after.min(due.max(MIN_IDLE));
        }
        if let Some(due) = self.games_due_in() {
            repaint_after = repaint_after.min(due.max(MIN_IDLE));
        }
        if let Some(due) = self.sound_presets_due() {
            repaint_after = repaint_after.min(due);
        }
        if let Some(due) = input_due {
            repaint_after = repaint_after.min(due.max(MIN_IDLE));
        }
        if let Some(retry) = self.desktop.wake_after(Instant::now()) {
            repaint_after = repaint_after.min(retry.max(MIN_IDLE));
        }
        if let Some(every) = self.sound_read_every() {
            // The microphone is read again while a page or the tray shows it.
            repaint_after = repaint_after.min(every);
        }
        if self.soundfix_shown().is_some() {
            repaint_after = repaint_after.min(crate::desktop::soundfix::READ_EVERY);
        }
        if self.codec_shown().is_some() {
            // The codec is read again while a page shows it.
            repaint_after = repaint_after.min(crate::desktop::codec::READ_EVERY);
        }
        TickOutcome {
            changed: changed | bluetooth_changed | desktop_changed,
            repaint_after: Some(repaint_after),
        }
    }

    /// Has the settings of the mouse or keyboard read whose page is on screen; when they are due again.
    fn show_input(&mut self) -> Option<Duration> {
        let now = Instant::now();
        // Each reading asks the device, which may keep it awake: not for a page nobody looks at.
        let idle = self
            .window_use
            .used_at
            .map(|at| UNUSED.saturating_sub(now.saturating_duration_since(at)));
        let seen = self.window == OnScreen::Shown
            && self.closing.is_none()
            && !self.window_use.covered
            && idle.is_none_or(|left| !left.is_zero());
        let shown = match self.route {
            Route::Device(id) if seen => Some((id, Part::Settings)),
            Route::Input(
                id,
                InputSub::Keys | InputSub::Depth | InputSub::Jobs | InputSub::Ready(_),
            ) if seen => Some((id, Part::Keys)),
            // The settings were read on the page before it, and are read again by the trial.
            Route::Input(id, InputSub::Macros | InputSub::Macro(_) | InputSub::NewMacro)
                if seen =>
            {
                Some((id, Part::Macros))
            }
            Route::Device(_)
            | Route::Home
            | Route::Batteries
            | Route::Sub(..)
            | Route::Input(..)
            | Route::Check(_)
            | Route::Scenes(_)
            | Route::OneColour
            | Route::Actions(_)
            | Route::Settings
            | Route::AddDevice => None,
        };
        let due = self.input_devices.show(shown, now);
        // To stop in time.
        let idle = idle.filter(|_| shown.is_some());
        due.into_iter().chain(idle).min()
    }

    /// The desktop's part of a tick: its events, the tray's clicks, the alerts when the devices
    /// changed, and the tray's menu. Returns whether anything to draw changed.
    fn tick_desktop(&mut self, devices_changed: bool) -> bool {
        let now = Instant::now();
        let clock = self.clock.now();
        self.desktop.set_clock(clock);
        let mut changed = self.desktop.poll(now);
        changed |= self.handle_tray_clicks();
        if let Some(every) = self.sound_read_every() {
            changed |= self.desktop.want_mic(now, every);
        }
        if let Some(id) = self.soundfix_shown() {
            changed |= self.desktop.want_soundfix(id, now);
        }
        if self.codec_shown().is_some() {
            changed |= self
                .desktop
                .want_codec(now, crate::desktop::codec::READ_EVERY);
        }
        self.tell_silent(now);
        let prefs = self.settings.prefs();
        if devices_changed {
            let others =
                dc_api::input_devices::for_alerts(self.input_devices.list(), self.others());
            self.desktop
                .check_alerts(&self.devices, &others, &self.tz, prefs.alerts);
            changed |= self.desktop.check_ears(&self.devices, prefs.ear, clock);
        }
        // Once a shutdown has begun the devices are no longer live: the tray shows nothing new.
        if self.closing.is_none() {
            let mics = self.tray_mics(now);
            let list = self.tray_list();
            let (scenes, clickable) = self.tray_scenes();
            let mut items = menu::items(
                &Facts {
                    devices: &self.devices,
                    write_pending: &|id| self.writes.pending(id),
                    link_request: &|id| self.link_requests.of(id),
                    mic: &|id| mics.get(&id).copied(),
                },
                &list,
                &mut self.desktop.actions,
            );
            menu::with_scenes(&mut items, scenes, clickable, &mut self.desktop.actions);
            let playing = self.actions.done().map(|d| d.name.as_str());
            menu::with_stop(&mut items, playing, &mut self.desktop.actions);
            self.add_calls_to_tray(&mut items, now);
            let face = TrayFace {
                items,
                hover: list.hover(),
                marked: prefs.tray_mark && list.any_low(),
            };
            self.desktop.sync_tray(prefs.tray, face, now);
        }
        changed
    }

    /// The shortcuts' part of a tick: carries presses on (a change for one is made here, where
    /// the writes and link requests are), keeps the keys the system accepted and the headphones
    /// last connected through the app, and puts saved keys back once the system is ready.
    fn tick_shortcuts(
        &mut self,
        writes: &[(DeviceId, Result<dc_api::WriteOutcome, ApiError>)],
        links: &[DeviceId],
    ) -> bool {
        let now = Instant::now();
        let prefs = self.settings.prefs();
        let recorded = self
            .manager
            .as_ref()
            .and_then(DeviceManager::last_connected);
        let last =
            crate::desktop::press::last_headphones(recorded, prefs.last_connected, &self.devices);
        if last != prefs.last_connected {
            self.settings.update(|p| p.last_connected = last);
        }
        self.kept_last.set(last);
        self.desktop.restore_keys(prefs.keys);
        if let Some(keys) = self.desktop.take_keys_to_save() {
            self.settings.update(|p| p.keys = keys);
        }
        if self.closing.is_some() {
            return false;
        }
        let mics = self.tray_mics(now);
        let facts = Facts {
            devices: &self.devices,
            write_pending: &|id| self.writes.pending(id),
            link_request: &|id| self.link_requests.of(id),
            mic: &|id| mics.get(&id).copied(),
        };
        let world = crate::desktop::shortcuts::World {
            facts: &facts,
            last,
            writes,
            links,
        };
        let act = self.desktop.step_shortcuts(&world, now);
        match act {
            Some(crate::desktop::shortcuts::Act::Write(id, setting)) => {
                self.request_write(id, setting)
            }
            Some(crate::desktop::shortcuts::Act::Link(id, connect)) => {
                self.request_link(id, connect)
            }
            None => false,
        }
    }

    /// Asks the desktop to choose the shortcuts' keys (Linux), from Settings.
    pub(crate) fn choose_keys(&mut self) {
        self.desktop.choose_keys();
    }

    /// Starts recording keys for `action` (Windows, macOS), from Settings.
    pub(crate) fn record_keys(&mut self, action: dc_api::desktop::shortcuts::Action) {
        self.desktop.record_keys(action);
    }

    /// Stops recording keys, from Settings.
    pub(crate) fn cancel_record(&mut self) {
        self.desktop.cancel_record();
    }

    /// The keys recorded for `action` (Windows, macOS): asks the system to bind them.
    pub(crate) fn set_keys(
        &mut self,
        action: dc_api::desktop::shortcuts::Action,
        keys: Option<dc_api::desktop::shortcuts::Keys>,
    ) {
        self.desktop.set_keys(action, keys);
    }

    /// What the Shortcuts group of Settings shows.
    pub fn keys_view(&self) -> crate::desktop::shortcuts::KeysView {
        self.desktop.keys_view()
    }

    /// The action whose keys the window records, if any.
    pub fn recording_keys(&self) -> Option<dc_api::desktop::shortcuts::Action> {
        self.desktop.recording_keys()
    }

    /// Acts on the tray's clicks, checked against the devices as they are now.
    fn handle_tray_clicks(&mut self) -> bool {
        let mut changed = false;
        let mics = self.tray_mics(Instant::now());
        for event in self.desktop.take_clicks() {
            let click = menu::click(
                event,
                &self.desktop.actions,
                &Facts {
                    devices: &self.devices,
                    write_pending: &|id| self.writes.pending(id),
                    link_request: &|id| self.link_requests.of(id),
                    mic: &|id| mics.get(&id).copied(),
                },
            );
            let Some(click) = click else {
                continue;
            };
            changed = true;
            self.act_on(click);
        }
        changed
    }

    /// Does what was clicked in the batteries beside the tray icon.
    pub(crate) fn tray_pick(&mut self, pick: Pick) {
        self.act_on(match pick {
            Pick::Device(id) => Click::Battery(id),
            Pick::Batteries => Click::Batteries,
            Pick::Open => Click::Open,
            Pick::Settings => Click::Settings,
            Pick::Quit => Click::Quit,
        });
    }

    /// Does what a click in the tray asks for.
    fn act_on(&mut self, click: Click) {
        match click {
            Click::Beside(icon) if self.wants_tray_batteries() => {
                self.asks.pending.push(WindowAsk::Batteries(icon));
            }
            Click::Open | Click::Beside(_) => self.asks.pending.push(WindowAsk::Open),
            Click::Settings => {
                self.go(Route::Settings);
                self.asks.pending.push(WindowAsk::Open);
            }
            Click::Batteries => {
                self.go(Route::Batteries);
                self.asks.pending.push(WindowAsk::Open);
            }
            Click::Battery(id) => {
                let own = self.devices.iter().any(|d| d.id == id);
                let page = (own || self.headsets.get(id).is_some())
                    .then_some(id)
                    .or_else(|| self.input_devices.page_of(id))
                    .map(Route::Device);
                self.go(page.unwrap_or(Route::Batteries));
                self.asks.pending.push(WindowAsk::Open);
            }
            Click::Device(id) => {
                self.go(Route::Device(id));
                self.asks.pending.push(WindowAsk::Open);
            }
            Click::Quit => {
                self.asks.quitting = true;
                self.asks.pending.push(WindowAsk::Quit);
            }
            Click::Write(id, setting) => {
                self.request_write(id, setting);
            }
            Click::Link(id, connect) => {
                self.request_link(id, connect);
            }
            Click::KeepMusic(id) => self.keep_from_tray(id),
            Click::StopAction => self.stop_action(),
            Click::Scene(number) => {
                if let Some(name) = self.scenes.numbered(number) {
                    let by = dc_api::scenes::By::Hand;
                    self.put_on(dc_api::scenes::Group::Scenes, &name, by, true);
                }
            }
            Click::Mute(id, mute) => {
                self.set_mic(id, crate::view::microphone::Control::Mute, mute);
            }
        }
    }

    /// What the tray asked of the window since the last call, oldest first.
    pub fn take_window_asks(&mut self) -> Vec<WindowAsk> {
        std::mem::take(&mut self.asks.pending)
    }

    /// Whether closing the window leaves the app running in the tray: the switch is on, the icon
    /// is shown, its tray is there, and nobody asked to quit or began a shutdown.
    pub fn close_keeps_running(&self) -> bool {
        self.settings.prefs().tray
            && self.desktop.keeps_running()
            && !self.asks.quitting
            && self.closing.is_none()
    }

    /// Whether the app, running with no window, must open one: the tray failed for good or went
    /// away, so it would be out of reach (gap G112(b)).
    pub fn needs_window(&self) -> bool {
        !self.settings.prefs().tray || self.desktop.needs_window()
    }

    /// The updater's part of a tick: its status, the notification of a new version, and the quit
    /// an install asks for. Returns whether anything to draw changed.
    fn tick_updates(&mut self) -> bool {
        let changed = self.updates.poll();
        // Only where a notification can be shown: otherwise the version stays untold.
        if self.settings.prefs().alerts
            && self.desktop.can_notify()
            && let Some(version) = self.updates.take_news()
        {
            self.desktop.notify(crate::view::updates::notice(version));
        }
        if let Some(restart) = self.updates.take_restart() {
            if let Restart::Relaunch(exe) = restart {
                self.relaunch = Some(exe);
            }
            self.asks.quitting = true;
            self.asks.pending.push(WindowAsk::Quit);
        }
        changed
    }

    /// What to start again after the app has ended, when an update was installed.
    pub fn relaunch(&self) -> Option<&std::path::Path> {
        self.relaunch.as_deref()
    }

    /// Whether the app looks for new versions by itself (Settings).
    pub fn automatic_updates(&self) -> bool {
        self.settings.prefs().updates
    }

    /// The update switch (Settings): applies at once.
    pub(crate) fn set_updates(&mut self, on: bool) {
        self.settings.update(|p| p.updates = on);
        self.updates.send(dc_api::update::Command::SetAutomatic(on));
    }

    /// The window closed and the app runs on in the tray. The first time, a notice says so
    /// (scene `background`).
    pub fn closed_to_tray(&mut self) {
        // G123 (c): going to the tray leaves the page, so a shown address is hidden again.
        self.shown_address = None;
        self.show_notices(false);
        self.cancel_record();
        // It leaves the Add page as a close does: scanning stops, an unconfirmed pairing is cancelled.
        if self.route == Route::AddDevice {
            self.go(Route::Home);
        }
        if !self.settings.prefs().told_background {
            self.desktop.notify(crate::desktop::notice::still_running());
            self.settings.update(|p| p.told_background = true);
        }
    }

    /// The tray switch (Settings): applies at once.
    pub(crate) fn set_tray(&mut self, on: bool) {
        self.settings.update(|p| p.tray = on);
    }

    /// Whether a click on the tray icon shows the batteries beside it (Settings); `None` where
    /// nothing can be shown there (Linux).
    pub fn tray_click(&self) -> Option<bool> {
        match self.beside_icon {
            BesideIcon::Possible => Some(self.settings.prefs().tray_click),
            BesideIcon::Impossible => None,
        }
    }

    /// The switch for that click (Settings): applies at once.
    pub(crate) fn set_tray_click(&mut self, on: bool) {
        self.settings.update(|p| p.tray_click = on);
    }

    /// Whether the window for the batteries beside the tray icon is to be there.
    pub fn wants_tray_batteries(&self) -> bool {
        self.settings.prefs().tray && self.tray_click() == Some(true)
    }

    /// Whether the tray icon is marked when a battery is low (Settings).
    pub fn tray_mark(&self) -> bool {
        self.settings.prefs().tray_mark
    }

    /// The switch for that mark (Settings): applies at once.
    pub(crate) fn set_tray_mark(&mut self, on: bool) {
        self.settings.update(|p| p.tray_mark = on);
    }

    /// The low-battery alerts switch (Settings): applies at once.
    pub(crate) fn set_alerts(&mut self, on: bool) {
        self.settings.update(|p| p.alerts = on);
    }

    /// Ear Detection's two switches: apply at once (only this app keeps them).
    pub(crate) fn set_ear(&mut self, ear: crate::prefs::EarPrefs) {
        self.settings.update(|p| p.ear = ear);
    }

    /// Ear Detection's two switches, as stored.
    pub fn ear_prefs(&self) -> crate::prefs::EarPrefs {
        self.settings.prefs().ear
    }

    /// The Ear Detection page of `device`.
    pub fn ear_page(&self, device: &DeviceSnapshot) -> crate::view::galaxy::ear::EarPage {
        let ears = self.desktop.ears();
        crate::view::galaxy::ear::ear_page(
            device,
            ears.players_here(),
            ears.outcome(device.id),
            self.settings.prefs().ear,
            &self.tz,
        )
    }

    /// The device whose page shows its microphone now (its device page, with the Microphone
    /// row, or its Microphone page), if it is connected.
    fn mic_shown(&self) -> Option<DeviceId> {
        if self.window == OnScreen::Away {
            return None;
        }
        let id = match self.route {
            Route::Device(id) | Route::Sub(id, SubPage::Microphone) => id,
            Route::Sub(_, _)
            | Route::Input(_, _)
            | Route::Check(_)
            | Route::Scenes(_)
            | Route::OneColour
            | Route::Actions(_)
            | Route::Home
            | Route::Batteries
            | Route::Settings
            | Route::AddDevice => return None,
        };
        self.devices
            .iter()
            .find(|d| d.id == id)
            .filter(|d| {
                crate::view::microphone::has_page(d)
                    && matches!(d.link, LinkState::Connected { .. })
            })
            .map(|d| d.id)
    }

    /// The device whose page shows its codec now (its device page, with the Connection row, or
    /// its Connection page), if it is connected. Only then is the sound system read for it.
    fn codec_shown(&self) -> Option<DeviceId> {
        if self.window == OnScreen::Away {
            return None;
        }
        let id = match self.route {
            Route::Device(id) | Route::Sub(id, SubPage::Connection) => id,
            Route::Sub(_, _)
            | Route::Input(_, _)
            | Route::Check(_)
            | Route::Scenes(_)
            | Route::OneColour
            | Route::Actions(_)
            | Route::Home
            | Route::Batteries
            | Route::Settings
            | Route::AddDevice => return None,
        };
        self.devices
            .iter()
            .find(|d| d.id == id)
            .filter(|d| {
                crate::view::connection::has_codec(d)
                    && matches!(d.link, LinkState::Connected { .. })
            })
            .map(|d| d.id)
    }

    /// The device whose page shows its sound correction now (its device page, with the row, or
    /// its Sound correction page), connected or not: it may be on and waiting for the headphones.
    fn soundfix_shown(&self) -> Option<DeviceId> {
        if self.window == OnScreen::Away {
            return None;
        }
        let id = match self.route {
            Route::Device(id) | Route::Sub(id, SubPage::SoundCorrection) => id,
            Route::Sub(_, _)
            | Route::Input(_, _)
            | Route::Check(_)
            | Route::Scenes(_)
            | Route::OneColour
            | Route::Actions(_)
            | Route::Home
            | Route::Batteries
            | Route::Settings
            | Route::AddDevice => return None,
        };
        self.devices
            .iter()
            .find(|d| d.id == id)
            .filter(|d| crate::view::soundfix::has_row(d))
            .map(|d| d.id)
    }

    /// How often the microphone is read now: while the window is shown on a page that shows it,
    /// or while the tray is shown with a connected headset that has the microphone line; `None`
    /// otherwise (the reads stop).
    pub fn mic_read_every(&self) -> Option<std::time::Duration> {
        if self.mic_shown().is_some() {
            return Some(crate::desktop::mic::READ_EVERY);
        }
        let headset_up = self.devices.iter().any(|d| {
            crate::view::microphone::has_page(d) && matches!(d.link, LinkState::Connected { .. })
        });
        (self.closing.is_none() && self.desktop.keeps_running() && headset_up)
            .then_some(crate::desktop::mic::TRAY_READ_EVERY)
    }

    /// The tray menu's microphone line of each device that has one.
    fn tray_mics(
        &self,
        now: Instant,
    ) -> std::collections::BTreeMap<DeviceId, crate::view::microphone::TrayMic> {
        self.devices
            .iter()
            .filter_map(|d| {
                crate::view::microphone::tray_line(d, self.desktop.mic_state(d.id, now))
                    .map(|line| (d.id, line))
            })
            .collect()
    }

    /// Tells the core whether the window is on screen: the window says so each frame, and the
    /// stretch with no window says it is not.
    pub fn set_window_shown(&mut self, shown: bool) {
        self.window = if shown {
            OnScreen::Shown
        } else {
            // A hidden or closed window has left its page: a shown address is dropped (G123
            // (c), coordinator's ruling 2026-12-06).
            self.shown_address = None;
            self.show_notices(false);
            OnScreen::Away
        };
    }

    /// Tells the core how the window stands, each frame: whether it is minimised or covered, and whether somebody did
    /// something in it since the frame before. Without it, the window counts as in use.
    pub fn set_window_use(&mut self, covered: bool, used: bool, now: Instant) {
        self.window_use.covered = covered;
        if used || self.window_use.used_at.is_none() {
            self.window_use.used_at = Some(now);
        }
    }

    /// The Microphone page of `device`.
    pub fn mic_page(&self, device: &DeviceSnapshot) -> crate::view::microphone::MicPage {
        crate::view::microphone::mic_page(device, self.desktop.mic_state(device.id, Instant::now()))
    }

    /// The line of the Microphone row of `device`'s page.
    pub fn mic_row_sub(&self, device: &DeviceSnapshot) -> &'static str {
        crate::view::microphone::row_sub(device, self.desktop.mic_state(device.id, Instant::now()))
    }

    /// The Sound correction page of `device`.
    pub fn soundfix_page(&self, device: &DeviceSnapshot) -> crate::view::soundfix::Page {
        crate::view::soundfix::page(
            device,
            self.desktop.soundfix_state(device.id, Instant::now()),
        )
    }

    /// The line of the Sound correction row of `device`'s page.
    pub fn soundfix_row_sub(&self, device: &DeviceSnapshot) -> &'static str {
        crate::view::soundfix::row_sub(
            device,
            self.desktop.soundfix_state(device.id, Instant::now()),
        )
    }

    /// Whether a sound correction change waits (its line's spinner turns).
    pub fn soundfix_write_pending(&self) -> bool {
        self.desktop.soundfix_write_pending()
    }

    /// The Sound correction switch.
    pub(crate) fn set_soundfix(&mut self, device: DeviceId, on: bool) {
        self.desktop.set_soundfix(device, on);
    }

    /// "Choose file…".
    pub(crate) fn import_profile(&mut self, device: DeviceId) {
        self.desktop.import_profile(device);
    }

    /// A profile picked under "Change…".
    pub(crate) fn use_profile(&mut self, device: DeviceId, name: String) {
        self.desktop.use_profile(device, name);
    }

    /// The Connection page's "Sound codec" group of `device`.
    pub fn codec_page(&self, device: &DeviceSnapshot) -> crate::view::connection::CodecPage {
        crate::view::connection::codec_page(
            device,
            self.desktop.codec_state(device.id, Instant::now()),
        )
    }

    /// The line of the Connection row of `device`'s page.
    pub fn codec_row_sub(&self, device: &DeviceSnapshot) -> std::borrow::Cow<'static, str> {
        crate::view::connection::row_sub(
            device,
            self.desktop.codec_state(device.id, Instant::now()),
        )
    }

    /// The Connection page's "Connected devices" and "Address" groups of `device`.
    pub fn devices_page(
        &self,
        device: &DeviceSnapshot,
    ) -> crate::view::connection::devices::DevicesPage {
        let shown = self
            .shown_address
            .filter(|(id, _)| *id == device.id)
            .map(|(_, address)| address);
        let (at, tz) = self.now();
        let now = crate::view::time::Now { at, tz };
        crate::view::connection::devices::devices_page(device, &now, shown)
    }

    /// "Show" on the Address row: asks the manager for the address the system lists the device
    /// under (no Bluetooth call, never blocks). With no manager, or a device it does not list,
    /// the row stays hidden: no address is guessed.
    pub(crate) fn show_address(&mut self, id: DeviceId) {
        self.shown_address = self
            .manager
            .as_ref()
            .and_then(|m| m.address(&id).ok())
            .map(|address| (id, address));
    }

    /// "Hide" on the Address row.
    pub(crate) fn hide_address(&mut self) {
        self.shown_address = None;
    }

    /// Whether a codec switch waits for the sound system's answer.
    pub fn codec_write_pending(&self) -> bool {
        self.desktop.codec_write_pending()
    }

    /// A codec chip or its "Try again": asks the sound system, which confirms by its read-back.
    pub(crate) fn switch_codec(&mut self, device: DeviceId, to: dc_api::desktop::codec::Offer) {
        self.desktop.switch_codec(device, to);
    }

    /// Whether a microphone change waits for the sound system's answer (its line's spinner
    /// turns).
    pub fn mic_write_pending(&self) -> bool {
        self.desktop.mic_write_pending()
    }

    /// Mute microphone or Keep music quality: asks the sound system, which confirms by its
    /// read-back.
    pub(crate) fn set_mic(
        &mut self,
        device: DeviceId,
        control: crate::view::microphone::Control,
        to: bool,
    ) {
        if !self.ask_keep(device, control, to) {
            self.desktop.set_mic(device, control, to);
        }
    }

    /// The open-at-login switch (Settings): asks the system, which confirms by its read-back.
    pub(crate) fn set_login(&mut self, on: bool) {
        self.desktop.set_login(on);
    }

    /// The tray, login and alerts rows of Settings.
    pub fn desktop_rows(
        &self,
    ) -> (
        crate::desktop::TrayRow,
        crate::desktop::LoginRow,
        crate::desktop::AlertsRow,
    ) {
        let prefs = self.settings.prefs();
        (
            self.desktop.tray_row(prefs.tray),
            self.desktop.login_row(),
            self.desktop.alerts_row(prefs.alerts),
        )
    }

    /// The reason the manager could not start, once it is known.
    pub fn boot_error(&self) -> Option<&str> {
        self.boot_error.as_deref()
    }

    /// Whether the manager is still being started.
    pub fn booting(&self) -> bool {
        self.manager.is_none() && self.boot_error.is_none() && self.closing.is_none()
    }

    /// Whether the manager has shut down: its event stream ended.
    pub fn stream_ended(&self) -> bool {
        self.stream_ended
    }

    /// The devices as of the last tick. Once the manager has shut down, or a close has begun,
    /// every one is shown as not connected.
    pub fn devices(&self) -> &[DeviceSnapshot] {
        &self.devices
    }

    /// Asks the device to change `setting` (what a screen's `Intent::Write` asks for). One
    /// request per call; refused here, with nothing sent, while the device has one outstanding
    /// (see [`Writes::request`]). Returns whether it was sent. Nothing is shown as applied: the
    /// device's snapshot says when it is pending, confirmed or not confirmed. A change that is asked
    /// about first ([`AppCore::two_devices_dialog`]) only opens the question.
    pub(crate) fn request_write(&mut self, id: DeviceId, setting: Setting) -> bool {
        !self.asks_before(id, setting) && self.write_now(id, setting)
    }

    fn write_now(&mut self, id: DeviceId, setting: Setting) -> bool {
        self.changed_by_hand(id, &dc_api::scenes::Item::Bluetooth(setting));
        self.send_write(id, setting)
    }

    /// Whether a change of the device has been asked for and not yet answered. A setting's own
    /// pending state is in the device's snapshot (`WriteState`); this is only that a request is
    /// outstanding, for a screen that must not send a second.
    pub fn write_pending(&self, id: DeviceId) -> bool {
        self.writes.pending(id)
    }

    /// The last request of the device the manager refused before it reached the device (G8),
    /// with the setting it was for. A confirmed or unconfirmed write is not a refusal.
    pub fn write_refusal(&self, id: DeviceId) -> Option<(&Setting, &ApiError)> {
        self.writes.refusal_of(id)
    }

    /// Opens the Forget dialog for the device: the device is listed (in any link state: an
    /// unpair needs no link, G7), no forget of it is pending or was answered Ok, no dialog is
    /// open and there is a manager to send it to. The confirmation (rule A4) is made here, from
    /// the device's current snapshot, and kept with the dialog; the dialog names the device and
    /// model from that snapshot only. Returns whether the dialog opened.
    pub(crate) fn open_forget(&mut self, id: DeviceId) -> bool {
        if self.dialog_open() || self.manager.is_none() || self.forgets.pending(id) {
            return false;
        }
        let Some(device) = self.devices.iter().find(|d| d.id == id) else {
            return false;
        };
        self.forget_dialog = Some((id, Confirmation::shown(device, FORGET_EFFECT)));
        true
    }

    /// The device the open Forget dialog is for, as the latest snapshot has it. `None` when no
    /// dialog is open, and when the device is gone from the list: that dialog is closed
    /// (`close_unbacked_dialog`), so it never names a device that is not listed.
    pub fn forget_dialog(&self) -> Option<&DeviceSnapshot> {
        let (id, _) = self.forget_dialog.as_ref()?;
        self.devices.iter().find(|d| d.id == *id)
    }

    /// Closes the dialog and sends nothing.
    pub(crate) fn cancel_dialog(&mut self) {
        self.forget_dialog = None;
        self.finds.cancel();
        self.music.cancel();
        self.two_devices = None;
        self.input_devices.keep_changes();
        self.headsets.cancel();
    }

    /// Closes the Forget dialog if the device it is for has left the list. Nothing is sent.
    pub(crate) fn close_unbacked_dialog(&mut self) {
        if self.forget_dialog.is_some() && self.forget_dialog().is_none() {
            self.forget_dialog = None;
        }
        self.close_two_devices();
    }

    /// Confirms the open Forget dialog: sends exactly one forget with the confirmation the dialog
    /// was opened with, then closes it. Sends nothing, and says so with `false`, when no dialog
    /// is open, when the device has left the list, or when a forget is pending or was answered
    /// Ok. The device is shown as pending from [`AppCore::forget_pending`] until the manager
    /// stops reporting it.
    pub(crate) fn confirm_forget(&mut self) -> bool {
        self.close_unbacked_dialog();
        let Some((id, confirmation)) = self.forget_dialog.take() else {
            return false;
        };
        let Some(manager) = &self.manager else {
            self.forgets.refuse(id, ApiError::NotConnected);
            return false;
        };
        self.forgets.request(manager, id, confirmation)
    }

    /// Whether a forget of the device has been asked for and not yet answered, or was answered
    /// Ok and the device is still listed (it leaves only when the manager stops reporting it).
    pub fn forget_pending(&self, id: DeviceId) -> bool {
        self.forgets.pending(id)
    }

    /// Why the device's last forget was refused (the OS refused, or the manager did), until its
    /// link changes or it is asked again.
    pub fn forget_refusal(&self, id: DeviceId) -> Option<&ApiError> {
        self.forgets.refusal(id)
    }

    /// The current time and the time zone to show it in.
    pub fn now(&self) -> (Timestamp, TimeZone) {
        (self.clock.now(), self.tz.clone())
    }

    /// The page shown.
    pub fn route(&self) -> &Route {
        &self.route
    }

    /// Goes to a page. A different page starts at the top and unscrolled (design/mock/index.html:
    /// :881); the same page is left as it is (gap G31).
    pub fn go(&mut self, route: Route) {
        self.show_notices(false);
        if route != self.route {
            if self.route == Route::AddDevice {
                self.add.leave();
            }
            if matches!(self.route, Route::Check(_)) {
                self.checks.leave();
            }
            if matches!(self.route, Route::Input(_, InputSub::Try(_))) {
                self.input_devices.leave_trial_page();
                self.checks.leave();
            }
            if matches!(self.route, Route::Sub(_, SubPage::TryIt)) {
                self.buds_trials.leave_page();
                self.headsets.trials.leave_page();
                self.checks.leave();
            }
            if self.route == Route::Scenes(ScenesPage::StartGame) {
                self.leave_started();
            }
            if matches!(self.route, Route::Scenes(_)) && !matches!(route, Route::Scenes(_)) {
                let new = self.route == Route::Scenes(ScenesPage::New);
                self.scenes.leave(new);
            }
            let of_actions = |r: &Route| matches!(r, Route::Actions(_));
            if of_actions(&self.route) && !of_actions(&route) {
                self.actions.leave_pages();
            }
            if route == Route::Actions(ActionsPage::List) {
                self.actions.look_at_leave();
            }
            self.scenes.deleting = false;
            self.scenes.adding = None;
            if self.route == Route::OneColour {
                self.leave_lights();
            }
            if route == Route::AddDevice {
                self.add.enter(self.manager.as_ref());
            }
            self.route = route;
            if route == Route::OneColour {
                self.open_lights();
            }
            if let Route::Device(id) = route {
                self.headsets.opened(id);
            }
            // Nobody sees a recording of keys on another page, and it would take the next shortcut pressed.
            self.cancel_record();
            // G123 (c): the address is hidden again once its page is left.
            self.shown_address = None;
            self.scroll_reset = true;
            self.scrolled = false;
        }
    }

    /// Opens "Check my device" for a device and checks it at once.
    pub(crate) fn open_check(&mut self, id: DeviceId) {
        self.go(Route::Check(Some(id)));
        self.start_check(Target::Device(id));
    }

    /// Opens "Report that it works" for a device: it is written from a check, which runs first.
    pub(crate) fn open_report(&mut self, id: DeviceId) {
        self.open_check(id);
        self.checks.report(true);
    }

    /// Shows "Report that it works" in the place of the check, or the check again.
    pub(crate) fn show_report(&mut self, on: bool) {
        self.checks.report(on);
        self.scroll_reset = true;
    }

    /// Checks `target`; the page of the check is open.
    pub(crate) fn start_check(&mut self, target: Target) {
        let name = match target {
            Target::Computer => "this computer's Bluetooth".to_owned(),
            Target::Device(id) => self.name_of(id).unwrap_or_else(|| "the device".to_owned()),
        };
        self.checks.ask(target, name);
        self.scroll_reset = true;
    }

    /// Saves the report of the check in the Downloads folder.
    pub(crate) fn save_check(&mut self) {
        let day = crate::view::time::day(self.clock.now(), &self.tz);
        self.checks.save(&day);
    }

    /// Does a step of "Try it": the page to go to, and a text to copy.
    pub(crate) fn apply_trial(&mut self, step: TrialIntent) -> (Option<Route>, Option<String>) {
        match step {
            TrialIntent::Copy => {
                self.checks.note_copied();
                return (None, self.input_devices.trial_report());
            }
            TrialIntent::Save => {
                self.save_trial(self.input_devices.trial_report());
            }
            TrialIntent::Device(id) => return (Some(Route::Device(id)), None),
            TrialIntent::Start(..)
            | TrialIntent::Answer(_)
            | TrialIntent::Again(_)
            | TrialIntent::PutBack
            | TrialIntent::Leave
            | TrialIntent::Close(..) => {
                self.checks.leave();
                self.input_devices.apply_trial(step);
            }
        }
        (None, None)
    }

    fn save_trial(&mut self, report: Option<String>) {
        if let Some(text) = report {
            let day = crate::view::time::day(self.clock.now(), &self.tz);
            let name = dc_api::input_devices::trial_file_name(&day);
            self.checks.save_text(text, name);
        }
    }

    /// Does a step of "Try it" on earbuds: the page to go to, and a text to copy.
    pub(crate) fn apply_buds_trial(
        &mut self,
        step: TrialIntent,
    ) -> (Option<Route>, Option<String>) {
        let report = |core: &Self| core.buds_trials.view().and_then(|v| v.report.clone());
        match step {
            TrialIntent::Copy => {
                self.checks.note_copied();
                return (None, report(self));
            }
            TrialIntent::Save => {
                let report = report(self);
                self.save_trial(report);
            }
            TrialIntent::Device(id) => return (Some(Route::Device(id)), None),
            TrialIntent::Start(..)
            | TrialIntent::Answer(_)
            | TrialIntent::Again(_)
            | TrialIntent::PutBack
            | TrialIntent::Leave
            | TrialIntent::Close(..) => {
                self.checks.leave();
                self.buds_trials.apply(self.manager.as_ref(), step);
            }
        }
        (None, None)
    }

    /// Does a step of "Try it" on a headset: the page to go to, and a text to copy.
    pub(crate) fn apply_headset_trial(
        &mut self,
        step: TrialIntent,
    ) -> (Option<Route>, Option<String>) {
        let report = |core: &Self| core.headsets.trials.view().and_then(|v| v.report.clone());
        match step {
            TrialIntent::Copy => {
                self.checks.note_copied();
                return (None, report(self));
            }
            TrialIntent::Save => {
                let report = report(self);
                self.save_trial(report);
            }
            TrialIntent::Device(id) => return (Some(Route::Device(id)), None),
            TrialIntent::Start(..)
            | TrialIntent::Answer(_)
            | TrialIntent::Again(_)
            | TrialIntent::PutBack
            | TrialIntent::Leave
            | TrialIntent::Close(..) => {
                self.checks.leave();
                self.headsets.apply_trial(step);
            }
        }
        (None, None)
    }

    /// Changes a setting that a trial opened on earbuds.
    pub(crate) fn set_opened(&mut self, id: DeviceId, value: dc_api::buds_trials::BudsValue) {
        self.buds_trials.set(self.manager.as_ref(), id, value);
    }

    /// What the pages call device `id`.
    pub(crate) fn name_of(&self, id: DeviceId) -> Option<String> {
        let device = self.devices.iter().find(|d| d.id == id);
        device
            .map(crate::view::device::display_name)
            .or_else(|| self.headsets.get(id).map(crate::view::headset::name))
            .or_else(|| {
                let input = self.input_devices.get(id);
                input.map(|s| crate::view::input::name(s))
            })
    }

    /// Applies an intent of the Add a device page to its flow, and answers the page it asks for.
    pub fn apply_add(&mut self, intent: AddIntent) -> Option<Route> {
        self.add.apply(intent, self.manager.as_ref())
    }

    /// Whether a page was shown since the last call: the shell resets the scroll then.
    pub(crate) fn take_scroll_reset(&mut self) -> bool {
        std::mem::take(&mut self.scroll_reset)
    }

    /// Whether the device page is scrolled far enough to show its name in the main bar.
    pub(crate) fn scrolled(&self) -> bool {
        self.scrolled
    }

    /// Records whether the device page is scrolled far enough to show its name.
    pub(crate) fn set_scrolled(&mut self, scrolled: bool) {
        self.scrolled = scrolled;
    }

    /// Asks the manager to close its links (rule D4), and says when the window may close.
    ///
    /// The first call sends the shutdown. It answers [`CloseStep::Close`] once the manager says
    /// every link is closed, or after two seconds, so a stuck link cannot keep the window open.
    /// With no manager (still starting, or failed) there is nothing to wait for.
    pub fn begin_close(&mut self) -> CloseStep {
        if let Some(closing) = &self.closing {
            return if closing.answer.poll().is_some() || Instant::now() >= closing.give_up_at {
                CloseStep::Close
            } else {
                CloseStep::Wait
            };
        }
        // What a game changed goes back while the devices are still connected.
        // The lights come back first: a game set them before the screen went off.
        if self.close_dark() || self.close_games() || self.close_lights() {
            return CloseStep::Wait;
        }
        // A manager that came up a moment ago must be shut down too, not dropped unseen.
        if self.poll_boot() {
            self.refresh();
        }
        // Closing the window leaves the Add page too: scanning stops, an unconfirmed pairing is
        // cancelled (q12). After `poll_boot`, which enters the page when a manager arrives, so
        // nothing re-enters it once it has left.
        if self.route == Route::AddDevice {
            self.add.leave();
        }
        let Some(manager) = self.manager.take() else {
            return CloseStep::Close;
        };
        let give_up_at = Instant::now()
            .checked_add(self.close_limit)
            .unwrap_or_else(Instant::now);
        self.closing = Some(Closing {
            answer: manager.shutdown(),
            give_up_at,
        });
        // The devices stop being live now, not when the shutdown has finished.
        self.refresh();
        CloseStep::Wait
    }

    fn poll_boot(&mut self) -> bool {
        match self.boot.poll() {
            None => false,
            Some(Ok(manager)) => {
                // Subscribe before reading, so no change falls between the two.
                self.events = Some(manager.subscribe());
                self.manager = Some(manager);
                // The page may have been opened while booting: the flow waited for the manager.
                if self.route == Route::AddDevice {
                    self.add.enter(self.manager.as_ref());
                }
                true
            }
            Some(Err(text)) => {
                self.boot_error = Some(text);
                true
            }
        }
    }

    fn drain_events(&mut self) -> bool {
        let Some(events) = self.events.as_mut() else {
            return false;
        };
        let mut changed = false;
        for _ in 0..EVENTS_PER_TICK {
            match events.try_recv() {
                Ok(DeviceEvent::Changed(_)) => changed = true,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    // The manager has shut down, or its handle is gone.
                    self.events = None;
                    self.stream_ended = true;
                    changed = true;
                    break;
                }
            }
        }
        changed
    }

    /// Reads the device list again, as a front end must treat a shut-down manager's devices.
    fn refresh(&mut self) {
        if let Some(manager) = &self.manager {
            let reported = manager.devices();
            self.real_links = reported.iter().map(|d| (d.id, d.link)).collect();
            self.devices = reported.iter().map(drawn).collect();
            for device in &mut self.devices {
                if self.link_requests.of(device.id) == Some(LinkRequest::Connecting) {
                    device.link = connecting(device.link);
                }
            }
        }
        self.add
            .set_listed(self.devices.iter().map(|d| d.id).collect());
        // After a shutdown, or while one runs, no device is live (its manager is gone). The
        // manager is not read again, so the readings are made stale here: a link that is not
        // connected never has a reading shown as current (rule A2).
        if self.stream_ended || self.closing.is_some() {
            let since = *self.not_live_since.get_or_insert_with(|| self.clock.now());
            for device in &mut self.devices {
                device.link = not_connected(device.link);
                self.real_links.insert(device.id, device.link);
                device.make_stale(since);
            }
        }
        self.expire_refusals();
        self.close_unbacked_dialog();
    }

    /// Whether the Bluetooth service of the computer stopped, or runs again: then no page says any more that it does not.
    fn follow_service(&mut self) -> bool {
        let gone = self
            .manager
            .as_ref()
            .is_some_and(DeviceManager::service_gone);
        self.link_requests.service_is_gone(gone)
    }

    /// Forgets the refusal of each device whose link is not the one it had at the last refresh
    /// (it dropped, came back, or the manager shut down). Without it a request refused as the
    /// link closed would come back as the current state on the next link.
    fn expire_refusals(&mut self) {
        for device in &self.devices {
            let real = self
                .real_links
                .get(&device.id)
                .copied()
                .unwrap_or(device.link);
            let link = match real {
                LinkState::Connected { since } => Some(since),
                LinkState::Connecting
                | LinkState::Reconnecting { .. }
                | LinkState::Lost { .. }
                | LinkState::NotConnected { .. } => None,
            };
            if self.links.insert(device.id, link) != Some(link) {
                self.link_requests.link_changed(device.id, link.is_some());
                self.writes.forget_refusal(device.id);
                self.forgets.forget_refusal(device.id);
                self.finds.link_changed(device.id);
                // BlueZ drops the link before it removes the device, so a drop is no reason
                // to offer Forget again; a new connected link is.
                if link.is_some() {
                    self.forgets.clear_forgotten(device.id);
                }
            }
        }
        // A device that left the list is no longer one to wait for.
        let listed: Vec<DeviceId> = self.devices.iter().map(|d| d.id).collect();
        self.forgets.retain_forgotten(&listed);
        self.link_requests.retain(&listed);
        let connected: Vec<DeviceId> = self
            .devices
            .iter()
            .filter(|d| matches!(d.link, LinkState::Connected { .. }))
            .map(|d| d.id)
            .collect();
        self.finds.retain(&listed, &connected);
    }

    /// When to draw again if nothing happens: while closing, when the wait runs out; otherwise
    /// at the next minute boundary (so "N min ago" moves on), never sooner than a second. The
    /// Add flow's own wake (`add_wake`, from [`AddFlow::poll`]) comes earlier when a timed state
    /// is live. It is floored at a second too, so a due wake may come up to a second late.
    fn repaint_after(&self, add_wake: Option<Duration>) -> Duration {
        if let Some(closing) = &self.closing {
            return closing.give_up_at.saturating_duration_since(Instant::now());
        }
        let minute = until_next_minute(self.clock.now());
        add_wake.map_or(minute, |w| w.max(MIN_IDLE).min(minute))
    }

    /// The time to the soonest skeleton deadline: a connected link younger than the reply deadline
    /// still shows placeholders for what it has not read, and they turn to text when it passes.
    /// One wake, not a loop (the sweep's own frames are asked for by the skeleton, not here).
    /// `None` when no skeleton was painted last frame (`painted` is 0): nothing waits then.
    pub fn skeleton_wake(&self, painted: u32) -> Option<Duration> {
        if painted == 0 {
            return None;
        }
        self.skeleton_deadline()
    }

    /// The time until the next skeleton deadline, whether or not one is on screen.
    pub fn skeleton_deadline(&self) -> Option<Duration> {
        let (at, tz) = self.now();
        let now = crate::view::time::Now { at, tz };
        self.devices
            .iter()
            .filter_map(|d| crate::view::skeleton::time_left(&d.link, &now))
            .min()
            // A millisecond past, so the check sees the deadline passed.
            .map(|left| left.saturating_add(Duration::from_millis(1)))
    }
}

/// A device as the screens draw it. One that stopped answering (`Silence::Silent`: nothing for
/// 60 s and no reply to the one status request that followed) has its link held at `Reconnecting`
/// from its last frame, so every control stays off as on a dropped link, and every reading is
/// stale as of then, so nothing shows as live or polled (rules A1, A2). The screens tell that
/// pair from a real reconnect by the silence it still carries and say "Not responding…"
/// ([`LinkView::NotResponding`](crate::view::LinkView)). Any other device is drawn as it is.
pub(crate) fn drawn(snapshot: &DeviceSnapshot) -> DeviceSnapshot {
    let mut shown = snapshot.shown();
    match (shown.silence, shown.link) {
        // Only a live link is shown as not responding.
        (Silence::Silent { last_frame }, LinkState::Connected { .. }) => {
            shown.link = LinkState::Reconnecting {
                lost_at: last_frame,
            };
        }
        // A link already Lost, Connecting, Reconnecting or not connected says what it says: the
        // verdict is dropped, so `Reconnecting` with a silence is always the silent case above
        // (the session also clears the verdict when a link drops).
        (
            Silence::Silent { .. },
            LinkState::Connecting
            | LinkState::Reconnecting { .. }
            | LinkState::Lost { .. }
            | LinkState::NotConnected { .. },
        ) => shown.silence = Silence::Answering,
        (Silence::Answering, _) => {}
    }
    shown
}

/// The link drawn while a connect asked for here waits for the OS (design/mock/index.html
/// `fView`): a lost link is drawn reconnecting from the time it was lost, one that is not
/// connected is drawn connecting; one the OS already reports otherwise is drawn as it is.
fn connecting(link: LinkState) -> LinkState {
    match link {
        LinkState::Lost { at } => LinkState::Reconnecting { lost_at: at },
        LinkState::NotConnected { .. } => LinkState::Connecting,
        LinkState::Connecting | LinkState::Connected { .. } | LinkState::Reconnecting { .. } => {
            link
        }
    }
}

/// The link of a device whose manager has shut down. The time it was last connected is kept.
fn not_connected(link: LinkState) -> LinkState {
    let last_seen = match link {
        LinkState::NotConnected { last_seen } => last_seen,
        LinkState::Connected { since } => Some(since),
        LinkState::Reconnecting { lost_at } => Some(lost_at),
        LinkState::Lost { at } => Some(at),
        LinkState::Connecting => None,
    };
    LinkState::NotConnected { last_seen }
}

/// The time to the next whole minute of `now`, or to the one after it when that is under a
/// second away.
fn until_next_minute(now: Timestamp) -> Duration {
    let into_minute = now.as_millis().rem_euclid(MINUTE_MS);
    let mut wait = MINUTE_MS.saturating_sub(into_minute);
    if u64::try_from(wait).unwrap_or(0) < u64::try_from(MIN_IDLE.as_millis()).unwrap_or(1000) {
        wait = wait.saturating_add(MINUTE_MS);
    }
    Duration::from_millis(u64::try_from(wait).unwrap_or(60_000))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use dc_api::testing::{self, ReplayOptions};
    use dc_api::{DeviceManager, ManagerConfig, Repaint};
    use dc_core::{Freshness, LinkState, Reading};
    use tokio::runtime::{Builder, Handle, Runtime};

    use super::*;
    use crate::boot::{REPLAY_ID_KEY, Source};

    // derived-upstream: BudsLink sonySocketV1.js, commit c7d169b (header of the fixture).
    const INIT: &str = include_str!("../../dc-api/tests/fixtures/xm4_init_derived.txt");

    fn noop() -> Repaint {
        Arc::new(|| {})
    }

    fn at(rfc3339: &str) -> Clock {
        let t: jiff::Timestamp = rfc3339.parse().unwrap();
        Clock::fixed(Timestamp::from_millis(t.as_millisecond()))
    }

    fn failing_core(clock: Clock) -> AppCore {
        let source = Source::Built(Box::new(|| Err("no BlueZ".to_owned())));
        AppCore::new(
            Boot::start(source, clock.clone(), noop()),
            clock,
            TimeZone::UTC,
        )
    }

    // derived-doc: coordinator ruling 2026-12-06 (dcx shortcut): `dcx shortcut connect` gets the
    // choice the app's Connect key makes, so the local connection reads the id the settings file
    // kept, before the first tick and after it.
    #[test]
    fn the_local_connection_reads_the_headphones_the_settings_file_kept() {
        let kept_id = DeviceId::from_bytes([9; 16]);
        let prefs = Prefs {
            last_connected: Some(kept_id),
            ..Prefs::default()
        };
        let kept = KeptLast::default();
        let mut core = failing_core(at("2026-11-25T14:32:00Z"))
            .with_prefs(prefs, None)
            .with_kept_last(kept.clone());
        assert_eq!((kept.reader())(), Some(kept_id));
        core.tick();
        assert_eq!((kept.reader())(), Some(kept_id));
    }

    /// A paused current-thread runtime the manager runs on; it only advances while the test
    /// drives it, so the manager never runs "in the background" of a `tick`.
    fn paused_runtime() -> Runtime {
        Builder::new_current_thread()
            .enable_time()
            .start_paused(true)
            .build()
            .unwrap()
    }

    fn drive(rt: &Runtime, ms: u64) {
        rt.block_on(async { tokio::time::sleep(Duration::from_millis(ms)).await });
    }

    fn xm4_core(handle: Handle) -> AppCore {
        xm4_core_held(handle, None)
    }

    /// [`xm4_core`] whose boot waits, on its own thread, until `held` gets a message (or its
    /// sender is dropped).
    fn xm4_core_held(handle: Handle, held: Option<std::sync::mpsc::Receiver<()>>) -> AppCore {
        let clock = at("2026-11-25T14:32:00Z");
        let manager_clock = clock.clone();
        let source = Source::Built(Box::new(move || {
            if let Some(held) = held {
                let _ = held.recv();
            }
            let transport =
                testing::recorded(INIT, ReplayOptions::default()).map_err(|e| e.to_string())?;
            Ok::<DeviceManager, String>(testing::start_on(
                &handle,
                transport,
                manager_clock,
                noop(),
                ManagerConfig::new(REPLAY_ID_KEY),
            ))
        }));
        AppCore::new(
            Boot::start(source, clock.clone(), noop()),
            clock,
            TimeZone::UTC,
        )
    }

    fn battery_72(core: &AppCore) -> bool {
        core.devices().iter().any(|d| {
            d.battery.iter().any(|p| match &p.reading {
                // derived-upstream: sonySocketV1.js:_parseBatteryStatus (11 00 48 00: 72%),
                // c7d169b, as in dc-api's tests.
                Reading::Value { value, .. } => value.percent.get() == 72,
                Reading::Error(_) | Reading::Unsupported { .. } => false,
            })
        })
    }

    /// Checks that at least one tick of an `until` took something in, so a test that relies on
    /// the ticks is not vacuous. That a tick never blocks (Task 6) is checked without a clock, by
    /// `a_tick_never_waits_for_the_boot_or_the_manager`.
    fn assert_some_tick_changed(changed: &[bool]) {
        assert!(changed.contains(&true), "no tick reported a change");
    }

    /// Drives the runtime and ticks until `done`.
    fn until(core: &mut AppCore, rt: &Runtime, done: impl Fn(&AppCore) -> bool) {
        let mut changed = Vec::new();
        for _ in 0..2000 {
            drive(rt, 50);
            changed.push(core.tick().changed);
            if done(core) {
                assert_some_tick_changed(&changed);
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("the condition never held");
    }

    // The UI thread never blocks (CLAUDE.md): `tick` marks its work as a frame, and in these
    // tests a blocking call inside a frame fails at once, with no clock (`dc_api::ui_guard`).
    #[test]
    #[should_panic(expected = "a blocking call blocks the UI thread")]
    fn a_blocking_call_in_a_frame_fails_in_these_tests() {
        let _frame = dc_api::ui_guard::Frame::enter();
        dc_api::ui_guard::may_block("a blocking call");
    }

    #[test]
    #[should_panic(expected = "no tick reported a change")]
    fn ticks_that_never_changed_prove_nothing() {
        assert_some_tick_changed(&[false, false]);
    }

    // Task 6: a tick never blocks. Checked without a clock (a time bound fails on a loaded shared
    // runner): the ticks below run while nothing they could wait for moves. The boot is held on
    // its thread, and the paused runtime, which runs the manager, is driven only between
    // `until`'s ticks. A tick that waited for the boot, a listing, an event or the shutdown would
    // never return, and the test would hang instead of passing.
    #[test]
    fn a_tick_never_waits_for_the_boot_or_the_manager() {
        let rt = paused_runtime();
        let (release, held) = std::sync::mpsc::channel();
        let mut core = xm4_core_held(rt.handle().clone(), Some(held));
        for _ in 0..100 {
            core.tick();
        }
        assert_eq!(core.devices(), [], "the boot is held");
        release.send(()).unwrap();
        until(&mut core, &rt, battery_72);
        assert_eq!(core.begin_close(), CloseStep::Wait);
        for _ in 0..100 {
            core.tick();
        }
        assert!(!core.stream_ended(), "the shutdown has not run");
        until(&mut core, &rt, AppCore::stream_ended);
    }

    #[test]
    fn events_drained_without_blocking() {
        let rt = paused_runtime();
        let mut core = xm4_core(rt.handle().clone());
        until(&mut core, &rt, battery_72);
        let xm4 = core.devices().first().unwrap();
        // derived-upstream: the fixture's `# name:` and `# model:` headers (the name is the mock's,
        // design/mock/index.html:445; the model is cfg/WH-1000XM4.js, c7d169b); the model string
        // is the table name `SONY_MODELS` gives for modalias `v054Cp0D58`.
        assert_eq!(xm4.name.as_deref(), Some("Studio Cans"));
        assert_eq!(xm4.model, Some("WH-1000XM4"));
    }

    #[test]
    fn close_waits_for_shutdown_then_closes() {
        let rt = paused_runtime();
        let mut core = xm4_core(rt.handle().clone());
        until(&mut core, &rt, battery_72);
        // The runtime is not driven between these calls, so the shutdown cannot have run.
        assert_eq!(core.begin_close(), CloseStep::Wait);
        assert_eq!(core.begin_close(), CloseStep::Wait);
        until(&mut core, &rt, AppCore::stream_ended);
        assert_eq!(core.begin_close(), CloseStep::Close);
        // Its links are closed, so the device shows as not connected, never as live.
        let xm4 = core.devices().first().unwrap();
        assert!(
            matches!(xm4.link, LinkState::NotConnected { .. }),
            "{:?}",
            xm4.link
        );
    }

    /// Every reading of `d` that holds a value, with its freshness.
    fn freshness_of_values(d: &DeviceSnapshot) -> Vec<(&'static str, Freshness)> {
        fn of<T>(name: &'static str, r: &Reading<T>, out: &mut Vec<(&'static str, Freshness)>) {
            if let Reading::Value { freshness, .. } = r {
                out.push((name, *freshness));
            }
        }
        let mut out = Vec::new();
        for part in &d.battery {
            of("battery", &part.reading, &mut out);
        }
        of("listening", &d.listening, &mut out);
        of("equalizer", &d.equalizer, &mut out);
        of("firmware", &d.firmware, &mut out);
        of("dsee", &d.dsee, &mut out);
        of("paired hosts", &d.paired_hosts, &mut out);
        out
    }

    fn assert_none_current(core: &AppCore) {
        let xm4 = core.devices().first().unwrap();
        assert!(matches!(xm4.link, LinkState::NotConnected { .. }));
        let values = freshness_of_values(xm4);
        assert!(!values.is_empty(), "the XM4 holds values to check");
        for (name, freshness) in values {
            assert!(
                matches!(freshness, Freshness::Stale { .. }),
                "{name} is {freshness:?} on a link that is not connected"
            );
        }
    }

    // Rule A2: a device that is not connected never shows its last values as live. `begin_close`
    // takes the manager, so nothing re-reads the devices; the readings must be made stale here.
    #[test]
    fn close_makes_every_reading_stale_at_once() {
        let rt = paused_runtime();
        let mut core = xm4_core(rt.handle().clone());
        until(&mut core, &rt, battery_72);
        assert!(
            freshness_of_values(core.devices().first().unwrap())
                .iter()
                .all(|(_, f)| !matches!(f, Freshness::Stale { .. })),
            "the readings are current before the close"
        );
        // The runtime is not driven: the shutdown has not run, and no event has come in.
        assert_eq!(core.begin_close(), CloseStep::Wait);
        assert_none_current(&core);
    }

    #[test]
    fn a_manager_that_shut_down_shows_no_current_reading() {
        let rt = paused_runtime();
        let mut core = xm4_core(rt.handle().clone());
        until(&mut core, &rt, battery_72);
        assert_eq!(core.begin_close(), CloseStep::Wait);
        until(&mut core, &rt, AppCore::stream_ended);
        assert_none_current(&core);
    }

    #[test]
    fn close_gives_up_after_the_limit() {
        let rt = paused_runtime();
        let mut core = xm4_core(rt.handle().clone());
        until(&mut core, &rt, battery_72);
        core.close_limit = Duration::ZERO;
        assert_eq!(core.begin_close(), CloseStep::Wait);
        // The shutdown never ran (the runtime was not driven), and the window closes anyway.
        assert_eq!(core.begin_close(), CloseStep::Close);
    }

    #[test]
    fn close_with_nothing_started_closes_at_once() {
        let mut core = failing_core(at("2026-11-25T14:32:00Z"));
        for _ in 0..1000 {
            core.tick();
            if core.boot_error().is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(core.boot_error(), Some("no BlueZ"));
        assert_eq!(core.begin_close(), CloseStep::Close);
    }

    #[test]
    fn idle_frames_schedule_next_minute() {
        // "now" is the mock's 14:32:00Z.
        let mut core = failing_core(at("2026-11-25T14:32:00Z"));
        assert_eq!(core.tick().repaint_after, Some(Duration::from_secs(60)));
        let mut core = failing_core(at("2026-11-25T14:32:30Z"));
        assert_eq!(core.tick().repaint_after, Some(Duration::from_secs(30)));
        // Less than a second to the boundary: wait for the one after, never under 1 s.
        let mut core = failing_core(at("2026-11-25T14:32:59.500Z"));
        assert_eq!(
            core.tick().repaint_after,
            Some(Duration::from_millis(60_500))
        );
        let mut core = failing_core(at("2026-11-25T14:32:58.500Z"));
        assert_eq!(
            core.tick().repaint_after,
            Some(Duration::from_millis(1_500))
        );
    }

    #[test]
    fn go_changes_the_route() {
        let mut core = failing_core(at("2026-11-25T14:32:00Z"));
        assert_eq!(*core.route(), Route::Home);
        core.go(Route::Settings);
        assert_eq!(*core.route(), Route::Settings);
    }

    // I3 (Task 3 review): the Add flow's timed states wake the frame, and closing leaves the page.
    #[test]
    fn a_live_timed_state_of_the_add_flow_sets_the_repaint() {
        let clock = at("2026-11-25T14:32:00Z");
        let mut core = failing_core(clock.clone());
        let idle = core.tick().repaint_after;
        assert_eq!(idle, Some(Duration::from_secs(60)));
        let due = Timestamp::from_millis(clock.now().as_millis() + 3_000);
        core.add.arm_for_test(due);
        assert_eq!(core.tick().repaint_after, Some(Duration::from_secs(3)));
        clock.advance(2_500);
        // Less than a second to go: the 1 s floor applies, so a due wake may come up to a second
        // late (accepted); it is never sooner than the floor.
        assert_eq!(core.tick().repaint_after, Some(MIN_IDLE));
    }

    #[test]
    fn closing_the_window_leaves_the_add_page() {
        let mut core = failing_core(at("2026-11-25T14:32:00Z"));
        core.go(Route::AddDevice);
        assert!(core.add.is_active());
        assert_eq!(core.begin_close(), CloseStep::Close);
        assert!(!core.add.is_active(), "the Add flow was not told to leave");
    }

    #[test]
    fn closing_to_the_tray_leaves_the_add_page() {
        let mut core = failing_core(at("2026-11-25T14:32:00Z"));
        core.go(Route::AddDevice);
        core.closed_to_tray();
        assert!(!core.add.is_active(), "it still scans with no window");
        assert_eq!(*core.route(), Route::Home);
    }

    // A shortcut pressed later must act, not end a recording nobody sees.
    #[test]
    fn leaving_settings_stops_recording_keys() {
        use dc_api::desktop::shortcuts::Action;
        let mut core = failing_core(at("2026-11-25T14:32:00Z"));
        core.go(Route::Settings);
        core.record_keys(Action::Mute);
        assert_eq!(core.recording_keys(), Some(Action::Mute));
        core.go(Route::Home);
        assert_eq!(core.recording_keys(), None);
        core.go(Route::Settings);
        core.record_keys(Action::Mute);
        core.closed_to_tray();
        assert_eq!(core.recording_keys(), None);
    }

    // N1 (round 2): a manager that boots during `begin_close` must not re-enter the Add flow.
    #[test]
    fn a_manager_booting_during_close_does_not_reenter_the_add_page() {
        let rt = paused_runtime();
        let handle = rt.handle().clone();
        let clock = at("2026-11-25T14:32:00Z");
        let manager_clock = clock.clone();
        // `Boot` calls this strictly after it has queued its answer, so waiting for it proves the
        // answer is there (a `Built` source never calls the repaint itself).
        let (booted_tx, booted_rx) = std::sync::mpsc::channel();
        let booted: Repaint = Arc::new(move || {
            booted_tx.send(()).ok();
        });
        let source = Source::Built(Box::new(move || {
            let transport =
                testing::recorded(INIT, ReplayOptions::default()).map_err(|e| e.to_string())?;
            let manager = testing::start_on(
                &handle,
                transport,
                manager_clock,
                noop(),
                ManagerConfig::new(REPLAY_ID_KEY),
            );
            Ok::<DeviceManager, String>(manager)
        }));
        let mut core = AppCore::new(
            Boot::start(source, clock.clone(), booted),
            clock,
            TimeZone::UTC,
        );
        // The page is opened while booting: the flow is entered with no manager.
        core.go(Route::AddDevice);
        assert!(core.add.is_active());
        // Let the boot thread finish without the core polling it, so `begin_close` is the call
        // that takes the manager in.
        booted_rx.recv_timeout(Duration::from_secs(10)).unwrap();
        assert_eq!(core.begin_close(), CloseStep::Wait);
        assert!(
            core.closing.is_some(),
            "the boot's manager was not received and shut down"
        );
        assert!(core.manager.is_none());
        assert!(
            !core.add.is_active(),
            "the Add flow was entered again by the boot"
        );
    }

    // derived-doc: owner ruling 2026-12-01 (design/mock/NOTES.md "Skeleton loading", Ends): a
    // still placeholder (reduced motion) turns to text at the reply deadline. The wake is asked
    // for only while a skeleton was painted, only for a young connected link, and never loops.
    #[test]
    fn the_skeleton_wake_needs_a_painted_skeleton_and_a_young_connected_link() {
        use dc_api::DeviceSnapshot;
        let mut core = failing_core(at("2026-11-25T14:32:00Z"));
        let now = core.now().0.as_millis();
        let mut d =
            DeviceSnapshot::not_connected(dc_core::DeviceId::from_bytes([1; 16]), None, None, None);
        d.link = LinkState::Connected {
            since: Timestamp::from_millis(now - 1_000),
        };
        core.devices = vec![d.clone()];
        let wake = core.skeleton_wake(1);
        // 4 s left, plus the millisecond past.
        assert_eq!(wake, Some(Duration::from_millis(4_001)));
        assert_eq!(core.skeleton_wake(0), None, "nothing painted, no wake");

        d.link = LinkState::Connected {
            since: Timestamp::from_millis(now - 6_000),
        };
        core.devices = vec![d.clone()];
        assert_eq!(core.skeleton_wake(1), None, "past the deadline");
        d.link = LinkState::Connecting;
        core.devices = vec![d];
        assert_eq!(
            core.skeleton_wake(1),
            None,
            "connecting has no deadline to wake for"
        );
    }

    #[test]
    fn now_is_the_clock_in_the_zone() {
        let core = failing_core(at("2026-11-25T14:32:00Z"));
        let (ts, tz) = core.now();
        let expected: jiff::Timestamp = "2026-11-25T14:32:00Z".parse().unwrap();
        assert_eq!(ts.as_millis(), expected.as_millisecond());
        assert_eq!(tz, TimeZone::UTC);
    }
}
