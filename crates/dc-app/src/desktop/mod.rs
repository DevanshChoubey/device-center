//! The desktop around the app: the tray icon and its menu, low-battery alerts and the other
//! notifications, and opening at login (feature 2). The blocking work runs on the
//! `dc_api::desktop` thread; this side only sends commands and reads events, so nothing here
//! blocks the UI thread.
//!
//! [`DesktopHub`] lives in the core, so it outlives the window: closing the window to the tray
//! keeps the tray, the alerts and what they already warned about.

pub mod codec;
pub mod ear;
pub mod icon;
pub mod menu;
pub mod mic;
pub mod notice;
pub mod press;
pub mod shortcuts;
pub mod soundfix;

use std::time::{Duration, Instant};

use dc_api::DeviceSnapshot;
use dc_api::alerts::BatteryAlerts;
use dc_api::desktop::DesktopError;
use dc_api::desktop::login::LoginState;
use dc_api::desktop::notify::Notice;
use dc_api::desktop::service::{Command, Desktop, Event, TrayStatus};
use dc_api::desktop::tray::{TrayEvent, TrayIcon, TrayItem, TrayModel};
use dc_api::peripherals::Peripheral;
use jiff::tz::TimeZone;

/// The tray icon's name and tooltip.
pub const TRAY_TITLE: &str = "Device Center";
/// How long after the app starts a tray that is not there yet is looked for again: at login the
/// desktop's tray may start after the app.
const TRAY_PATIENCE: Duration = Duration::from_secs(30);
/// How often it is looked for meanwhile.
const TRAY_RETRY: Duration = Duration::from_secs(2);

/// The tray row of Settings (design/mock/index.html `fGeneral`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayRow {
    /// The switch, on or off.
    Switch(bool),
    /// "This desktop has no tray." (`tray-none`)
    NoTray,
    /// "Device Center cannot show a tray icon on this system yet." (`tray-os`)
    NotOnThisSystem,
}

/// The open-at-login row of Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginRow {
    /// Not read yet, or it could not be read: a dash, nothing guessed.
    Unknown,
    /// The switch, at what the system reports. `waiting`: a change was asked for and the system
    /// has not answered (`login-wait`). `refused`: the last change did not take (`login-failed`).
    Switch {
        /// What the system reports.
        on: bool,
        /// A change waits for the system.
        waiting: bool,
        /// The last change did not take.
        refused: bool,
    },
    /// Turned off in the system's startup settings (`login-blocked`).
    Blocked,
    /// No backend on this system yet (`login-os`).
    NotOnThisSystem,
}

/// The low-battery alerts row of Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertsRow {
    /// The switch, on or off.
    Switch(bool),
    /// "This desktop has no notification service." (`alerts-none`)
    NoService,
    /// No backend on this system yet (`alerts-os`).
    NotOnThisSystem,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Tray {
    /// Not asked for (the switch is off), or taken away.
    Off,
    /// Asked for, no answer yet.
    Starting,
    /// Shown.
    Shown,
    /// Could not be shown; looked for again at `retry` while the app is young.
    Failed {
        error: DesktopError,
        retry: Option<Instant>,
    },
}

/// What the tray shows.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TrayFace {
    /// The menu.
    pub items: Vec<TrayItem>,
    /// The hover text's lines; the app's name without any.
    pub hover: Vec<String>,
    /// The icon has the mark for a low battery.
    pub marked: bool,
}

/// A menu, with nothing to say in the hover text.
impl From<Vec<TrayItem>> for TrayFace {
    fn from(items: Vec<TrayItem>) -> Self {
        Self {
            items,
            ..Self::default()
        }
    }
}

/// What was put back since the app started: once per run.
#[derive(Debug, Clone, Copy, Default)]
struct Restored {
    /// The saved keys of the shortcuts (Windows, macOS).
    keys: bool,
    /// The keys of actions, and on Linux the shortcuts the person chose.
    actions: bool,
}

/// The app's side of the desktop.
pub struct DesktopHub {
    desktop: Desktop,
    alerts: BatteryAlerts,
    /// The menu's action numbers.
    pub(crate) actions: menu::Actions,
    notifier: Option<Result<(), DesktopError>>,
    tray: Tray,
    /// The desktop's tray went away while the icon was shown.
    host_gone: bool,
    /// The last model sent, to send only changes.
    sent: Option<TrayModel>,
    icons: Vec<TrayIcon>,
    /// The icon with the mark for a low battery.
    marked_icons: Vec<TrayIcon>,
    login: Option<Result<LoginState, DesktopError>>,
    login_asked: Option<bool>,
    login_refused: bool,
    clicks: Vec<TrayEvent>,
    /// Until when a missing tray is looked for again.
    patient_until: Instant,
    /// Pause when an earbud comes out.
    ears: ear::Ears,
    /// The headset microphone.
    mics: mic::Mics,
    /// Sound correction.
    soundfix: soundfix::SoundFixes,
    /// The global shortcuts.
    pub(crate) shortcuts: shortcuts::Shortcuts,
    restored: Restored,
    /// The headset codecs.
    codecs: codec::Codecs,
    /// The time the app's clock reads, for what a pause answer is dated with.
    clock_now: Option<dc_core::Timestamp>,
}

impl DesktopHub {
    /// The hub over `desktop`, started at `now`. [`Desktop::none`] makes every part "not on this
    /// system", which is what tests get unless they give a fake.
    pub fn new(desktop: Desktop, now: Instant) -> Self {
        Self {
            desktop,
            alerts: BatteryAlerts::default(),
            actions: menu::Actions::default(),
            notifier: None,
            tray: Tray::Off,
            host_gone: false,
            sent: None,
            icons: Vec::new(),
            marked_icons: Vec::new(),
            login: None,
            login_asked: None,
            login_refused: false,
            clicks: Vec::new(),
            patient_until: now.checked_add(TRAY_PATIENCE).unwrap_or(now),
            ears: ear::Ears::default(),
            mics: mic::Mics::default(),
            soundfix: soundfix::SoundFixes::default(),
            shortcuts: shortcuts::Shortcuts::default(),
            restored: Restored::default(),
            codecs: codec::Codecs::default(),
            clock_now: None,
        }
    }

    /// The hub with no patience for a missing tray: the first failure is final (a test of the
    /// `tray-none` row).
    #[cfg(feature = "test-seams")]
    #[must_use]
    pub fn without_patience(mut self, now: Instant) -> Self {
        self.patient_until = now;
        self
    }

    /// The pictures of the tray icon, plain and with the mark for a low battery.
    #[must_use]
    pub fn with_icons(mut self, icons: Vec<TrayIcon>, marked: Vec<TrayIcon>) -> Self {
        self.icons = icons;
        self.marked_icons = marked;
        self
    }

    /// The app's time, which dates a pause the players confirm. Set before [`DesktopHub::poll`].
    pub fn set_clock(&mut self, clock: dc_core::Timestamp) {
        self.clock_now = Some(clock);
    }

    /// Takes in the desktop's events. Returns whether anything Settings or a page shows changed.
    pub fn poll(&mut self, now: Instant) -> bool {
        let mut changed = false;
        for event in self.desktop.poll() {
            changed |= self.take(event, now);
        }
        // After the answers, so one that came in time is never given up.
        changed |= self.codecs.expire(now);
        changed |= self.mics.expire(now);
        changed |= self.soundfix.expire(now);
        changed
    }

    fn take(&mut self, event: Event, now: Instant) -> bool {
        match event {
            Event::Notifier(status) => self.notifier = Some(status),
            Event::Notified(result) => {
                // The words are never logged: they name a device.
                if let Err(error) = result {
                    tracing::warn!(%error, "a notification was not shown");
                }
                return false;
            }
            Event::Tray(status) => self.tray_status(status, now),
            Event::TrayEvent(event) => {
                match event {
                    TrayEvent::HostGone => self.host_gone = true,
                    TrayEvent::HostBack => self.host_gone = false,
                    TrayEvent::Activate
                    | TrayEvent::ActivateAt(_)
                    | TrayEvent::Action(_)
                    | TrayEvent::Choose(..) => {}
                }
                self.clicks.push(event);
            }
            Event::Login {
                asked,
                change,
                read,
            } => self.login_read(asked, &change, read),
            Event::Players(result) => self.ears.players(result),
            Event::Paused { request, result } => {
                let at = self.clock_now.unwrap_or(dc_core::Timestamp::from_millis(0));
                if let Some(notice) = self.ears.paused(&self.desktop, request, result, at) {
                    self.notify(notice);
                }
            }
            Event::Resumed { request: _, result } => {
                log_resumed(&result);
                return false;
            }
            Event::PlayerTouched(player) => {
                self.ears.touched(player);
                return false;
            }
            Event::Mic { request, result } => return self.mics.answer(request, result, now),
            Event::SoundFix(answer) => return self.soundfix.answer(*answer, now),
            Event::Shortcuts(event) => return self.shortcuts.take(event),
            Event::Output { request, result } => {
                self.shortcuts.output(request, result);
                return false;
            }
            Event::Codec { request, result } => return self.codecs.answer(request, result, now),
        }
        true
    }

    /// Takes the desktop's answer about starting at login.
    fn login_read(
        &mut self,
        asked: Option<bool>,
        change: &Result<(), DesktopError>,
        read: Result<LoginState, DesktopError>,
    ) {
        self.login_refused = match (asked, change, &read) {
            (None, _, _) => false,
            (Some(on), Ok(()), Ok(state)) => (*state == LoginState::On) != on,
            (Some(_), Err(_), _) | (Some(_), Ok(()), Err(_)) => true,
        };
        if self.login_asked == asked {
            self.login_asked = None;
        }
        self.login = Some(read);
    }

    fn tray_status(&mut self, status: TrayStatus, now: Instant) {
        self.tray = match status {
            TrayStatus::Shown => {
                self.host_gone = false;
                Tray::Shown
            }
            TrayStatus::Hidden => Tray::Off,
            TrayStatus::Failed(error) => {
                // A desktop whose tray starts after the app (at login) gets it within the
                // patience; a system with no backend, never.
                let retry = match error {
                    DesktopError::NotOnThisSystem => None,
                    DesktopError::NoBus(_)
                    | DesktopError::NoService
                    | DesktopError::Refused(_)
                    | DesktopError::Blocked
                    | DesktopError::Io(_) => now
                        .checked_add(TRAY_RETRY)
                        .filter(|at| *at < self.patient_until),
                };
                Tray::Failed { error, retry }
            }
        };
        if self.tray != Tray::Shown {
            self.sent = None;
        }
    }

    /// The tray clicks since the last call.
    pub fn take_clicks(&mut self) -> Vec<TrayEvent> {
        std::mem::take(&mut self.clicks)
    }

    /// Shows the tray with `face` when `want`, or takes it away. Sends only what changed, and
    /// looks again for a tray that was not there when its retry is due.
    pub fn sync_tray(&mut self, want: bool, face: impl Into<TrayFace>, now: Instant) {
        if !self.desktop.present() {
            return;
        }
        if !want {
            if self.tray != Tray::Off && self.desktop.send(Command::HideTray) {
                self.tray = Tray::Off;
                self.sent = None;
            }
            return;
        }
        let face = face.into();
        let marked = face.marked && !self.marked_icons.is_empty();
        let icons = if marked {
            &self.marked_icons
        } else {
            &self.icons
        };
        let model = TrayModel {
            title: TRAY_TITLE.to_owned(),
            hover: face.hover,
            items: face.items,
            icons: icons.clone(),
            marked,
        };
        let send = match &self.tray {
            Tray::Off => true,
            Tray::Starting => false,
            Tray::Shown => self.sent.as_ref() != Some(&model),
            Tray::Failed { retry, .. } => retry.is_some_and(|at| now >= at),
        };
        if send && self.desktop.send(Command::ShowTray(model.clone())) {
            if self.tray != Tray::Shown {
                self.tray = Tray::Starting;
            }
            self.sent = Some(model);
        }
    }

    /// When the hub wants to look again (a tray retry, or a codec switch or microphone change to
    /// give up), if ever.
    pub fn wake_after(&self, now: Instant) -> Option<Duration> {
        let tray = match &self.tray {
            Tray::Failed {
                retry: Some(at), ..
            } => Some(at.saturating_duration_since(now)),
            Tray::Failed { retry: None, .. } | Tray::Off | Tray::Starting | Tray::Shown => None,
        };
        [
            tray,
            self.codecs.give_up_after(now),
            self.mics.give_up_after(now),
            self.soundfix.give_up_after(now),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// Whether closing the window can leave the app running: the icon is shown and its tray is
    /// there, so the app can be opened again.
    pub fn keeps_running(&self) -> bool {
        self.tray == Tray::Shown && !self.host_gone
    }

    /// Whether the app has no way back without a window: the tray failed for good, or its tray
    /// went away (gap G112(b): the window opens again).
    pub fn needs_window(&self) -> bool {
        match &self.tray {
            Tray::Shown => self.host_gone,
            Tray::Failed { retry, .. } => retry.is_none(),
            Tray::Off => true,
            Tray::Starting => false,
        }
    }

    /// Checks the devices for low batteries and, when `on`, shows a notification for each new
    /// one. The checks run with the switch off too, so turning it on does not warn about a level
    /// passed long ago.
    /// The switch is one for the app's own devices and the `others`.
    pub fn check_alerts(
        &mut self,
        devices: &[DeviceSnapshot],
        others: &[Peripheral],
        tz: &TimeZone,
        on: bool,
    ) {
        let alerts = self.alerts.check(devices);
        let low = self.alerts.check_peripherals(others);
        if !on {
            return;
        }
        for alert in &alerts {
            if let Some(notice) = notice::low_battery(alert, devices, tz) {
                self.notify(notice);
            }
        }
        for alert in &low {
            if let Some(notice) = notice::low_peripheral(alert, others, tz) {
                self.notify(notice);
            }
        }
    }

    /// Checks the devices' earbuds: pauses when one comes out and resumes when they are back, as
    /// `prefs` allow. The checks run with the switches off too. Returns whether the Ear Detection
    /// page changed.
    pub fn check_ears(
        &mut self,
        devices: &[DeviceSnapshot],
        prefs: crate::prefs::EarPrefs,
        now: dc_core::Timestamp,
    ) -> bool {
        self.ears.check(&self.desktop, devices, prefs, now)
    }

    /// Pause when an earbud comes out, for the Ear Detection page.
    pub fn ears(&self) -> &ear::Ears {
        &self.ears
    }

    /// A page or the tray shows the microphone: reads it when due (`every` apart). Returns whether a reading
    /// went out of date.
    pub fn want_mic(&mut self, now: Instant, every: Duration) -> bool {
        self.mics.want(&self.desktop, now, every)
    }

    /// What the Microphone page of `device` shows at `now`.
    pub fn mic_state(
        &self,
        device: dc_core::DeviceId,
        now: Instant,
    ) -> crate::view::microphone::MicState<'_> {
        self.mics.state(&self.desktop, device, now)
    }

    /// The sound system's last reading, while it is current.
    pub(crate) fn mic_reading(&self, now: Instant) -> Option<&dc_api::desktop::mic::MicReading> {
        self.mics.current(now)?.as_ref().ok()
    }

    /// Whether this app has to hold Keep music quality (a Mac) with readings, on any page.
    pub(crate) fn holds_music(&self) -> bool {
        dc_api::desktop::mic::HELD_BY_THE_APP && self.mics.kept()
    }

    /// Whether a microphone change waits for the sound system's answer.
    pub fn mic_write_pending(&self) -> bool {
        self.mics.write_pending()
    }

    /// Asks the sound system to change the microphone of `device`.
    pub fn set_mic(
        &mut self,
        device: dc_core::DeviceId,
        control: crate::view::microphone::Control,
        to: bool,
    ) {
        self.mics
            .set(&self.desktop, device, control, to, Instant::now());
    }

    /// A page shows sound correction of `device`: reads it when due. Returns whether a reading
    /// went out of date.
    pub fn want_soundfix(&mut self, device: dc_core::DeviceId, now: Instant) -> bool {
        self.soundfix.want(&self.desktop, device, now)
    }

    /// What the Sound correction page of `device` shows at `now`.
    pub fn soundfix_state(
        &self,
        device: dc_core::DeviceId,
        now: Instant,
    ) -> crate::view::soundfix::State<'_> {
        self.soundfix.state(&self.desktop, device, now)
    }

    /// Whether a sound correction change waits for its answer.
    pub fn soundfix_write_pending(&self) -> bool {
        self.soundfix.write_pending()
    }

    /// Turns sound correction on or off.
    pub fn set_soundfix(&mut self, device: dc_core::DeviceId, on: bool) {
        self.soundfix.set(&self.desktop, device, on, Instant::now());
    }

    /// Opens the file chooser to import a profile.
    pub fn import_profile(&mut self, device: dc_core::DeviceId) {
        self.soundfix.choose(&self.desktop, device);
    }

    /// Uses another imported profile.
    pub fn use_profile(&mut self, device: dc_core::DeviceId, name: String) {
        self.soundfix.use_profile(&self.desktop, device, name);
    }

    /// What the Shortcuts group of Settings shows.
    pub fn keys_view(&self) -> shortcuts::KeysView {
        self.shortcuts.view(self.desktop.present())
    }

    /// Asks the desktop to choose the keys (Linux).
    pub fn choose_keys(&mut self) {
        self.shortcuts.choose(&self.desktop);
    }

    /// Starts recording keys for `action` (Windows, macOS).
    pub fn record_keys(&mut self, action: dc_api::desktop::shortcuts::Action) {
        self.shortcuts.record(action);
    }

    /// The action whose keys the window records, if any.
    pub fn recording_keys(&self) -> Option<dc_api::desktop::shortcuts::Action> {
        self.shortcuts.recording()
    }

    /// Stops recording keys.
    pub fn cancel_record(&mut self) {
        self.shortcuts.cancel_record();
    }

    /// Asks the system to bind `action` to `keys` (Windows, macOS).
    pub fn set_keys(
        &mut self,
        action: dc_api::desktop::shortcuts::Action,
        keys: Option<dc_api::desktop::shortcuts::Keys>,
    ) {
        self.shortcuts.set(&self.desktop, action, keys);
    }

    /// Puts back the saved keys once the system is ready (Windows, macOS); once per run.
    pub fn restore_keys(&mut self, saved: shortcuts::SavedKeys) {
        if !self.restored.keys && self.shortcuts.ready_own() {
            self.restored.keys = true;
            self.shortcuts.restore(&self.desktop, saved);
        }
    }

    /// Puts back the keys of actions, and the shortcuts a Linux desktop had, once the system is ready; once per run.
    pub fn restore_action_keys(
        &mut self,
        chosen: shortcuts::Chosen,
        keys: impl FnOnce() -> Vec<(dc_api::actions::ActionKey, String)>,
    ) {
        if !self.restored.actions && self.shortcuts.is_ready() {
            self.restored.actions = true;
            self.shortcuts
                .restore_actions(&self.desktop, chosen, keys());
        }
    }

    /// Whether the system has said which keys of actions this app has now.
    pub fn action_keys_are_known(&self) -> bool {
        self.restored.actions && self.shortcuts.is_settled()
    }

    /// Asks the system for the keys of actions; whether it was asked.
    pub fn ask_action_keys(&mut self, keys: Vec<(dc_api::actions::ActionKey, String)>) -> bool {
        self.shortcuts.ask_actions(&self.desktop, keys)
    }

    /// Why a button cannot have an action here.
    pub fn no_action_keys(&self) -> Option<shortcuts::NoActionKeys> {
        self.shortcuts.no_action_keys(self.desktop.present())
    }

    /// The scene shortcuts pressed since the last call, by number.
    pub(crate) fn take_scene_keys(&mut self) -> Vec<u8> {
        self.shortcuts.take_scenes()
    }

    /// The keys to keep in the settings file, once, after a change took.
    pub fn take_keys_to_save(&mut self) -> Option<shortcuts::SavedKeys> {
        self.shortcuts.take_to_save()
    }

    /// Carries shortcut presses on: reads the output, decides, and shows how each ended. Returns
    /// the change the core must make, if any.
    pub fn step_shortcuts(
        &mut self,
        world: &shortcuts::World<'_>,
        now: Instant,
    ) -> Option<shortcuts::Act> {
        let mics = &self.mics;
        let desktop = &self.desktop;
        let answer = |device, muted| mic_answer(mics, desktop, device, muted, now);
        let step = self.shortcuts.step(desktop, world, &answer, now);
        if step.read_mic {
            self.mics.want(&self.desktop, now, Duration::ZERO);
        }
        if let Some((device, mute)) = step.mute {
            self.set_mic(device, crate::view::microphone::Control::Mute, mute);
        }
        if let Some(notice) = step.notice {
            self.notify(notice);
        }
        step.act
    }

    /// A page shows the codec: reads it when due (`every` apart). Returns whether a reading went
    /// out of date.
    pub fn want_codec(&mut self, now: Instant, every: Duration) -> bool {
        self.codecs.want(&self.desktop, now, every)
    }

    /// What the Connection page of `device` shows at `now`.
    pub fn codec_state(
        &self,
        device: dc_core::DeviceId,
        now: Instant,
    ) -> crate::view::connection::CodecState<'_> {
        self.codecs.state(&self.desktop, device, now)
    }

    /// Whether a codec switch waits for the sound system's answer.
    pub fn codec_write_pending(&self) -> bool {
        self.codecs.write_pending()
    }

    /// Asks the sound system to switch the codec of `device`.
    pub fn switch_codec(&mut self, device: dc_core::DeviceId, to: dc_api::desktop::codec::Offer) {
        self.codecs
            .switch(&self.desktop, device, to, Instant::now());
    }

    /// Whether a notification would reach a notification service.
    pub(crate) fn can_notify(&self) -> bool {
        self.desktop.present() && matches!(self.notifier, Some(Ok(())))
    }

    /// Shows `notice`, if there is a desktop to show it.
    pub fn notify(&mut self, notice: Notice) {
        if self.desktop.present() && !self.desktop.send(Command::Notify(notice)) {
            tracing::warn!("a notification was dropped: the desktop thread is behind");
        }
    }

    /// Asks the system to turn opening at login on or off. One change at a time.
    pub fn set_login(&mut self, on: bool) {
        if self.login_asked.is_none() && self.desktop.send(Command::SetLogin(on)) {
            self.login_asked = Some(on);
            self.login_refused = false;
        }
    }

    /// The tray row, with the switch at `pref`.
    pub fn tray_row(&self, pref: bool) -> TrayRow {
        if !self.desktop.present() {
            return TrayRow::NotOnThisSystem;
        }
        match &self.tray {
            Tray::Failed {
                error: DesktopError::NotOnThisSystem,
                ..
            } => TrayRow::NotOnThisSystem,
            Tray::Failed { retry: None, .. } => TrayRow::NoTray,
            // Still looking: the switch stays as it is until the patience runs out.
            Tray::Failed { retry: Some(_), .. } | Tray::Off | Tray::Starting | Tray::Shown => {
                TrayRow::Switch(pref)
            }
        }
    }

    /// The open-at-login row: what the system reports.
    pub fn login_row(&self) -> LoginRow {
        if !self.desktop.present() {
            return LoginRow::NotOnThisSystem;
        }
        let waiting = self.login_asked.is_some();
        match &self.login {
            Some(Err(DesktopError::NotOnThisSystem)) => LoginRow::NotOnThisSystem,
            None | Some(Err(_)) => LoginRow::Unknown,
            Some(Ok(LoginState::Blocked)) => LoginRow::Blocked,
            Some(Ok(state)) => LoginRow::Switch {
                on: *state == LoginState::On,
                waiting,
                refused: self.login_refused && !waiting,
            },
        }
    }

    /// The alerts row, with the switch at `pref`.
    pub fn alerts_row(&self, pref: bool) -> AlertsRow {
        if !self.desktop.present() {
            return AlertsRow::NotOnThisSystem;
        }
        match &self.notifier {
            None | Some(Ok(())) => AlertsRow::Switch(pref),
            Some(Err(DesktopError::NotOnThisSystem)) => AlertsRow::NotOnThisSystem,
            Some(Err(_)) => AlertsRow::NoService,
        }
    }
}

#[cfg(test)]
mod tests;

/// For a mute a shortcut sent: `None` while the sound system has not answered; then whether it
/// read the change back.
fn mic_answer(
    mics: &mic::Mics,
    desktop: &Desktop,
    device: dc_core::DeviceId,
    muted: bool,
    now: Instant,
) -> Option<bool> {
    if mics.write_pending() {
        return None;
    }
    let state = mics.state(desktop, device, now);
    if state.not_confirmed.is_some() {
        return Some(false);
    }
    Some(matches!(
        state.reading,
        Some(Ok(reading)) if reading.headsets.get(&device).is_some_and(|h| h.muted == muted)
    ))
}

/// Logs what a resume did (counts only: a player is never named).
fn log_resumed(result: &Result<dc_api::desktop::player::ResumeReport, DesktopError>) {
    match result {
        Ok(report) => tracing::debug!(
            resumed = report.resumed,
            skipped = report.skipped,
            "players resumed"
        ),
        Err(error) => tracing::warn!(%error, "the players could not be resumed"),
    }
}
