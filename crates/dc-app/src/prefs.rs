//! The app's own preferences: what the user chose in Settings that is not about a device.
//!
//! One small text file (`settings`) of `key=value` lines in the data directory the device-id key
//! lives in. It holds nothing about a device, an address or a name. The file is untrusted input
//! (rule D5): it is read at most [`MAX_BYTES`] long, an unknown key is skipped, and a value that
//! is not understood is the default, never an error and never a panic.
//!
//! Reading happens once, before the window draws its first frame, so the stored theme is the
//! first one shown. Writing never happens on the UI thread: [`PrefsWriter`] keeps one background
//! thread that writes the newest value, in order.

use std::fs::{self, File};
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::JoinHandle;

/// The file name inside the data directory.
pub const FILE: &str = "settings";
/// Only this many bytes of the file are read; a line the limit cuts through is dropped.
pub const MAX_BYTES: u64 = 4096;

/// The key of [`Appearance`] in the file.
const APPEARANCE_KEY: &str = "appearance";
/// The key of [`Prefs::tray`].
const TRAY_KEY: &str = "tray";
/// The key of [`Prefs::tray_click`].
const TRAY_CLICK_KEY: &str = "tray-click-batteries";
/// The key of [`Prefs::caps_note`].
const CAPS_NOTE_KEY: &str = "caps-lock-note";
/// The key of [`Prefs::dark_with_screen`].
const DARK_KEY: &str = "lights-off-with-screen";
/// The key of [`Prefs::tray_mark`].
const TRAY_MARK_KEY: &str = "tray-mark";
/// The key of [`Prefs::alerts`].
const ALERTS_KEY: &str = "alerts";
/// The key of [`Prefs::told_background`].
const TOLD_BACKGROUND_KEY: &str = "told-background";
/// The key of [`EarPrefs::pause`].
const EAR_PAUSE_KEY: &str = "ear-pause";
/// The key of [`EarPrefs::resume`].
const EAR_RESUME_KEY: &str = "ear-resume";
/// The keys of [`Prefs::keys`], in `Action::ALL`'s order.
const SHORTCUT_KEYS: [&str; crate::desktop::shortcuts::ACTIONS] = [
    "shortcut-next-mode",
    "shortcut-mute",
    "shortcut-connect",
    "shortcut-scene-1",
    "shortcut-scene-2",
    "shortcut-scene-3",
];
/// The key of [`Prefs::last_connected`].
const LAST_KEY: &str = "last-headphones";
/// The key of [`Prefs::updates`].
const UPDATES_KEY: &str = "updates";
/// The key of [`Prefs::chosen`].
const CHOSEN_KEY: &str = "shortcuts-chosen";

/// Which theme the app draws (Settings > General > Appearance).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Appearance {
    /// Follow the desktop's light or dark style. The default.
    #[default]
    System,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

impl Appearance {
    /// The three choices, in the order the mock draws them.
    // derived-doc: design/mock/index.html:817, commit ae45a25
    pub const ALL: [Appearance; 3] = [Appearance::System, Appearance::Light, Appearance::Dark];

    /// The label on the segmented control.
    pub fn label(self) -> &'static str {
        match self {
            Appearance::System => "System",
            Appearance::Light => "Light",
            Appearance::Dark => "Dark",
        }
    }

    /// The word kept in the settings file.
    pub fn key(self) -> &'static str {
        match self {
            Appearance::System => "system",
            Appearance::Light => "light",
            Appearance::Dark => "dark",
        }
    }

    /// The choice stored under `key`, or `None` for a word this version does not know.
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.key() == key)
    }

    /// The line under the row's title (the mock's `row-sub`).
    // derived-doc: design/mock/index.html:816, commit ae45a25
    pub fn sub(self) -> &'static str {
        match self {
            Appearance::System => "Follows your desktop's light or dark style",
            Appearance::Light => "Stays light whatever the desktop uses",
            Appearance::Dark => "Stays dark whatever the desktop uses",
        }
    }

    /// The egui preference that draws this choice. `System` resolves through egui to the
    /// operating system's theme, and to egui's fallback (dark, the app's default) when the
    /// system does not say.
    pub fn preference(self) -> egui::ThemePreference {
        match self {
            Appearance::System => egui::ThemePreference::System,
            Appearance::Light => egui::ThemePreference::Light,
            Appearance::Dark => egui::ThemePreference::Dark,
        }
    }
}

/// Makes `ctx` draw `appearance`, if it does not already. Setting a theme also tells the window,
/// so it is not repeated every frame.
pub fn apply(ctx: &egui::Context, appearance: Appearance) {
    let want = appearance.preference();
    if ctx.options(|o| o.theme_preference) != want {
        ctx.set_theme(want);
    }
}

/// Reads the stored preferences and makes `ctx` draw them, before the first frame.
///
/// This is the one read made on the UI thread: it runs before the window draws, on a file of at
/// most [`MAX_BYTES`], so the first frame is already in the stored theme.
pub fn start_up(ctx: &egui::Context, dir: Option<&Path>) -> Prefs {
    let prefs = dir.map_or_default(Prefs::load);
    apply(ctx, prefs.appearance);
    prefs
}

/// A temp file name no other save (this process's, or another instance's) uses.
fn temp_name() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    format!("{FILE}.{}.{n}.tmp", std::process::id())
}

/// Everything stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is its own switch in Settings, stored under its own key"
)]
pub struct Prefs {
    /// The theme choice.
    pub appearance: Appearance,
    /// Show in menu bar / system tray: closing the window keeps the app running there. On by
    /// default (owner, 2026-12-05: the mock's `settings` scene).
    pub tray: bool,
    /// A click on the tray icon shows the batteries beside it (Windows, macOS). Off by default: it was
    /// not tried on many computers yet (the coordinator, 2026-12-24).
    pub tray_click: bool,
    /// Mark the tray icon when a battery is low. Off by default (design/mock/tray-batteries.js
    /// `setting`, approved 2026-12-24).
    pub tray_mark: bool,
    /// Low-battery alerts. On by default (the mock's `settings` scene).
    pub alerts: bool,
    /// The one-time "still running" notice was shown (scene `background`).
    pub told_background: bool,
    /// Pause and resume music as earbuds come out and go back in.
    pub ear: EarPrefs,
    /// The shortcuts' keys the system accepted (Windows, macOS), in `Action::ALL`'s order; put
    /// back at start. On Linux the desktop keeps them.
    pub keys: crate::desktop::shortcuts::SavedKeys,
    /// The headphones last connected through the app and confirmed by the OS, by id (never an
    /// address): the target of the Connect shortcut when sound plays to no headphones.
    pub last_connected: Option<dc_core::DeviceId>,
    /// The shortcuts whose keys the person chose in the desktop's window (Linux), in `Action::ALL`'s order. GNOME gives them
    /// only to an app that asks for them again at every start.
    pub chosen: crate::desktop::shortcuts::Chosen,
    /// Say when Caps Lock goes on or off. Off by default (design/mock/key-notes.js).
    pub caps_note: bool,
    /// Lights go off with the screen. Off by default (the same).
    pub dark_with_screen: bool,
    /// Check for updates automatically. On by default (the owner asked for automatic).
    pub updates: bool,
}

/// Ear Detection's two switches (design/mock/index.html `pageFEar`, "On this computer"). They are
/// the app's, not a device's: one pair for every earbud. Both on by default (the mock's `ear`
/// scene, approved 2026-12-05).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EarPrefs {
    /// Pause when an earbud comes out.
    pub pause: bool,
    /// Resume when it goes back in (only with `pause`).
    pub resume: bool,
}

impl Default for EarPrefs {
    fn default() -> Self {
        Self {
            pause: true,
            resume: true,
        }
    }
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            appearance: Appearance::default(),
            tray: true,
            tray_click: false,
            tray_mark: false,
            alerts: true,
            told_background: false,
            ear: EarPrefs::default(),
            keys: [None; crate::desktop::shortcuts::ACTIONS],
            last_connected: None,
            chosen: crate::desktop::shortcuts::Chosen::default(),
            caps_note: false,
            dark_with_screen: false,
            updates: true,
        }
    }
}

/// A device id written as 32 lowercase hex digits; anything else is `None`.
fn device_id(value: &str) -> Option<dc_core::DeviceId> {
    let mut bytes = [0u8; 16];
    let digits = value.as_bytes();
    if digits.len() != 32 {
        return None;
    }
    for (byte, pair) in bytes.iter_mut().zip(digits.chunks(2)) {
        let pair = std::str::from_utf8(pair).ok()?;
        if !pair.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        *byte = u8::from_str_radix(pair, 16).ok()?;
    }
    Some(dc_core::DeviceId::from_bytes(bytes))
}

/// `on` or `off`; anything else is not understood.
fn switch(value: &str) -> Option<bool> {
    match value {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}

fn word(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

impl Prefs {
    /// Reads the stored text: the last line of a key wins; anything not understood is the
    /// default.
    pub fn parse(text: &str) -> Self {
        let mut prefs = Self::default();
        let defaults = Self::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim();
            match key.trim() {
                APPEARANCE_KEY => {
                    prefs.appearance = Appearance::from_key(value).unwrap_or_default();
                }
                TRAY_KEY => prefs.tray = switch(value).unwrap_or(defaults.tray),
                TRAY_CLICK_KEY => {
                    prefs.tray_click = switch(value).unwrap_or(defaults.tray_click);
                }
                TRAY_MARK_KEY => {
                    prefs.tray_mark = switch(value).unwrap_or(defaults.tray_mark);
                }
                CAPS_NOTE_KEY => prefs.caps_note = switch(value).unwrap_or_default(),
                DARK_KEY => prefs.dark_with_screen = switch(value).unwrap_or_default(),
                ALERTS_KEY => prefs.alerts = switch(value).unwrap_or(defaults.alerts),
                TOLD_BACKGROUND_KEY => {
                    prefs.told_background = switch(value).unwrap_or(defaults.told_background);
                }
                EAR_PAUSE_KEY => prefs.ear.pause = switch(value).unwrap_or(defaults.ear.pause),
                EAR_RESUME_KEY => prefs.ear.resume = switch(value).unwrap_or(defaults.ear.resume),
                LAST_KEY => prefs.last_connected = device_id(value),
                CHOSEN_KEY => prefs.chosen = crate::desktop::shortcuts::Chosen::parse(value),
                UPDATES_KEY => prefs.updates = switch(value).unwrap_or(defaults.updates),
                other => {
                    if let Some(slot) = SHORTCUT_KEYS
                        .iter()
                        .position(|k| *k == other)
                        .and_then(|i| prefs.keys.get_mut(i))
                    {
                        *slot = dc_api::desktop::shortcuts::Keys::from_text(value);
                    }
                }
            }
        }
        prefs
    }

    /// The text of the file.
    pub fn render(&self) -> String {
        // Unset keys and no headphones used yet write no line, so the file stays as it was.
        let mut lines = vec![self.render_switches()];
        // On is the default and writes no line.
        if !self.updates {
            lines.push(format!("{UPDATES_KEY}=off\n"));
        }
        // Off is the default and writes no line.
        if self.tray_click {
            lines.push(format!("{TRAY_CLICK_KEY}=on\n"));
        }
        if self.tray_mark {
            lines.push(format!("{TRAY_MARK_KEY}=on\n"));
        }
        if self.caps_note {
            lines.push(format!("{CAPS_NOTE_KEY}=on\n"));
        }
        if self.dark_with_screen {
            lines.push(format!("{DARK_KEY}=on\n"));
        }
        for (key, keys) in SHORTCUT_KEYS.iter().zip(self.keys) {
            if let Some(keys) = keys {
                lines.push(format!("{key}={}\n", keys.to_text()));
            }
        }
        let chosen = self.chosen.to_text();
        if !chosen.is_empty() {
            lines.push(format!("{CHOSEN_KEY}={chosen}\n"));
        }
        if let Some(id) = self.last_connected {
            lines.push(format!("{LAST_KEY}={id}\n"));
        }
        lines.concat()
    }

    fn render_switches(&self) -> String {
        format!(
            "{APPEARANCE_KEY}={}\n{TRAY_KEY}={}\n{ALERTS_KEY}={}\n{TOLD_BACKGROUND_KEY}={}\n\
             {EAR_PAUSE_KEY}={}\n{EAR_RESUME_KEY}={}\n",
            self.appearance.key(),
            word(self.tray),
            word(self.alerts),
            word(self.told_background),
            word(self.ear.pause),
            word(self.ear.resume),
        )
    }

    /// Reads `dir/settings`. Only the first [`MAX_BYTES`] are read, and when the file is longer
    /// than that the line the limit cuts through is dropped, so a cut never makes a different
    /// value. A missing, unreadable, not-regular (a FIFO would block the open), or not-UTF-8 file
    /// gives the defaults.
    pub fn load(dir: &Path) -> Self {
        dc_api::ui_guard::may_block("Prefs::load");
        let path = dir.join(FILE);
        if !fs::metadata(&path).is_ok_and(|m| m.is_file()) {
            return Self::default();
        }
        let mut bytes = Vec::new();
        if File::open(&path)
            .and_then(|f| f.take(MAX_BYTES).read_to_end(&mut bytes))
            .is_err()
        {
            return Self::default();
        }
        if u64::try_from(bytes.len()).is_ok_and(|n| n >= MAX_BYTES) {
            // Maybe cut: keep whole lines only.
            let whole = bytes
                .iter()
                .rposition(|b| *b == b'\n')
                .map_or(0, |i| i.saturating_add(1));
            bytes.truncate(whole);
        }
        String::from_utf8(bytes).map_or_else(|_| Self::default(), |t| Self::parse(&t))
    }

    /// Writes `dir/settings` whole: to a new file beside it, then renamed over it, so a crash
    /// leaves the old file or the new one.
    ///
    /// # Errors
    /// The I/O error of creating the directory, writing or renaming.
    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        dc_api::ui_guard::may_block("Prefs::save");
        fs::create_dir_all(dir)?;
        let temp = dir.join(temp_name());
        let mut file = File::create(&temp)?;
        file.write_all(self.render().as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, dir.join(FILE)).inspect_err(|_| {
            let _ = fs::remove_file(&temp);
        })
    }
}

/// The newest value waiting to be written, and whether the writer should stop.
#[derive(Default)]
struct Slot {
    latest: Option<Prefs>,
    closed: bool,
}

/// A background thread that writes preferences, so the UI thread never touches the disk.
/// Requests are coalesced: the thread writes the newest value, so a burst of clicks cannot land
/// out of order. Dropping the writer writes what is waiting and joins the thread.
pub struct PrefsWriter {
    shared: Arc<(Mutex<Slot>, Condvar)>,
    thread: Option<JoinHandle<()>>,
}

impl PrefsWriter {
    /// Starts the thread, writing into `dir`. If no thread can be started, writes are skipped
    /// (and said once in the log); the choice still applies for this run.
    pub fn start(dir: PathBuf) -> Self {
        let shared = Arc::new((Mutex::new(Slot::default()), Condvar::new()));
        let theirs = Arc::clone(&shared);
        let thread = std::thread::Builder::new()
            .name("dc-prefs".to_owned())
            .spawn(move || write_loop(&dir, &theirs))
            .map_err(|e| tracing::warn!("settings cannot be saved, no thread: {e}"))
            .ok();
        Self { shared, thread }
    }

    /// Asks for `prefs` to be written. Returns at once.
    pub fn save(&self, prefs: Prefs) {
        let (lock, wake) = &*self.shared;
        lock.lock().unwrap_or_else(PoisonError::into_inner).latest = Some(prefs);
        wake.notify_one();
    }
}

fn write_loop(dir: &Path, shared: &(Mutex<Slot>, Condvar)) {
    let (lock, wake) = shared;
    loop {
        let next = {
            let mut slot = lock.lock().unwrap_or_else(PoisonError::into_inner);
            loop {
                if let Some(prefs) = slot.latest.take() {
                    break Some(prefs);
                }
                if slot.closed {
                    break None;
                }
                slot = wake.wait(slot).unwrap_or_else(PoisonError::into_inner);
            }
        };
        let Some(prefs) = next else { return };
        // The path holds the user's name, so only the kind of failure is logged.
        if let Err(e) = prefs.save(dir) {
            tracing::warn!("settings were not saved: {:?}", e.kind());
        }
    }
}

impl Drop for PrefsWriter {
    fn drop(&mut self) {
        let (lock, wake) = &*self.shared;
        lock.lock().unwrap_or_else(PoisonError::into_inner).closed = true;
        wake.notify_one();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The preferences in use, and where changes to them are written (nowhere, for a core that was
/// given no directory: the tests, and a system with no data directory).
pub struct Settings {
    prefs: Prefs,
    writer: Option<PrefsWriter>,
}

impl Settings {
    /// `prefs` as read at start-up; changes are written into `dir` when there is one.
    pub fn new(prefs: Prefs, dir: Option<PathBuf>) -> Self {
        Self {
            prefs,
            writer: dir.map(PrefsWriter::start),
        }
    }

    /// The theme choice.
    pub fn appearance(&self) -> Appearance {
        self.prefs.appearance
    }

    /// Takes a new theme choice and queues it to be written. Never blocks.
    pub fn set_appearance(&mut self, appearance: Appearance) {
        self.prefs.appearance = appearance;
        self.save();
    }

    /// Everything stored, as in use now.
    pub fn prefs(&self) -> Prefs {
        self.prefs
    }

    /// Takes a change of the tray, alerts or notice values and queues it to be written. They
    /// apply at once: only this app keeps them (design/mock/NOTES.md, "Rules the drawings
    /// follow").
    pub fn update(&mut self, change: impl FnOnce(&mut Prefs)) {
        let before = self.prefs;
        change(&mut self.prefs);
        if self.prefs != before {
            self.save();
        }
    }

    fn save(&self) {
        if let Some(writer) = &self.writer {
            writer.save(self.prefs);
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self::new(Prefs::default(), None)
    }
}

#[cfg(test)]
#[expect(
    clippy::arithmetic_side_effects,
    reason = "test byte counts of a few thousand"
)]
mod tests {
    use super::*;

    #[test]
    fn the_update_switch_is_on_unless_the_file_turns_it_off() {
        assert!(Prefs::parse("").updates);
        assert!(Prefs::parse("updates=nonsense\n").updates);
        let off = Prefs {
            updates: false,
            ..Prefs::default()
        };
        assert!(off.render().contains("updates=off\n"));
        assert!(!Prefs::parse(&off.render()).updates);
        assert!(!Prefs::default().render().contains("updates"));
    }

    #[test]
    fn every_choice_round_trips_through_the_file() {
        let dir = tempfile::tempdir().unwrap();
        for appearance in Appearance::ALL {
            let prefs = Prefs {
                appearance,
                ..Prefs::default()
            };
            prefs.save(dir.path()).unwrap();
            assert_eq!(Prefs::load(dir.path()), prefs);
        }
    }

    #[test]
    fn tray_alerts_and_the_notice_round_trip_and_default_to_the_mock() {
        let dir = tempfile::tempdir().unwrap();
        // derived-doc: design/mock/index.html scene `settings` (both switches on), approved by
        // the owner 2026-12-05.
        let defaults = Prefs::load(dir.path());
        assert!(defaults.tray && defaults.alerts && !defaults.told_background);
        let prefs = Prefs {
            tray: false,
            alerts: false,
            told_background: true,
            ..Prefs::default()
        };
        prefs.save(dir.path()).unwrap();
        assert_eq!(Prefs::load(dir.path()), prefs);
        assert_eq!(
            prefs.render(),
            "appearance=system\ntray=off\nalerts=off\ntold-background=on\near-pause=on\near-resume=on\n"
        );
    }

    // observed: GNOME 51 (Ubuntu 26.10), 2026-12-25: a new session has none of them until they are asked for.
    #[test]
    fn the_shortcuts_a_linux_desktop_was_asked_for_are_kept() {
        use crate::desktop::shortcuts::Chosen;
        assert!(!Prefs::default().render().contains("shortcuts-chosen"));
        let prefs = Prefs {
            chosen: Chosen::parse("mute,scene-2"),
            ..Prefs::default()
        };
        let text = prefs.render();
        assert!(text.contains("shortcuts-chosen=mute,scene-2\n"), "{text}");
        assert_eq!(Prefs::parse(&text), prefs);
        // One of a later version is left out.
        let read = Prefs::parse("shortcuts-chosen=mute, ring,scene-2\n");
        assert_eq!(read.chosen, prefs.chosen);
    }

    // Feature 8 (coordinator 2026-12-06): the keys the system accepted on Windows and macOS, and
    // the headphones last connected through the app, as its id only (never an address).
    #[test]
    fn shortcut_keys_and_the_last_headphones_round_trip_and_start_empty() {
        use dc_api::desktop::shortcuts::Keys;
        let defaults = Prefs::default();
        assert_eq!(defaults.keys, [None; 6]);
        assert_eq!(defaults.last_connected, None);
        let id = dc_core::DeviceId::from_bytes([0xa5; 16]);
        let prefs = Prefs {
            keys: [
                Keys::from_text("ctrl+alt+n"),
                None,
                Keys::from_text("logo+f5"),
                None,
                Keys::from_text("ctrl+alt+2"),
                None,
            ],
            last_connected: Some(id),
            ..defaults
        };
        let text = prefs.render();
        assert!(
            text.contains("last-headphones=a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5\n"),
            "{text}"
        );
        assert_eq!(Prefs::parse(&text), prefs);
        // Anything not understood is "none".
        let odd = "shortcut-mute=shift+m\nshortcut-connect=ctrl+alt\nlast-headphones=zz\n";
        let read = Prefs::parse(odd);
        assert_eq!(read.keys, [None; 6]);
        assert_eq!(read.last_connected, None);
    }

    #[test]
    fn the_ear_switches_round_trip_and_default_to_the_mock() {
        let dir = tempfile::tempdir().unwrap();
        // derived-doc: design/mock/index.html `pageFEar` (`fv("ear.pause", "on")`,
        // `fv("ear.resume", "on")`), approved 2026-12-05.
        let defaults = Prefs::load(dir.path());
        assert!(defaults.ear.pause && defaults.ear.resume);
        for (pause, resume) in [(false, true), (true, false), (false, false)] {
            let prefs = Prefs {
                ear: EarPrefs { pause, resume },
                ..Prefs::default()
            };
            prefs.save(dir.path()).unwrap();
            assert_eq!(Prefs::load(dir.path()), prefs);
        }
        let prefs = Prefs::parse("ear-pause=off\near-resume=maybe\n");
        assert!(!prefs.ear.pause && prefs.ear.resume);
    }

    #[test]
    fn the_mark_on_the_tray_icon_is_off_until_it_is_turned_on() {
        let defaults = Prefs::default();
        assert!(!defaults.tray_mark);
        assert!(!defaults.render().contains(TRAY_MARK_KEY));
        let on = Prefs {
            tray_mark: true,
            ..defaults
        };
        assert_eq!(Prefs::parse(&on.render()), on);
        assert!(!Prefs::parse("tray-mark=maybe\n").tray_mark);
    }

    #[test]
    fn a_click_on_the_tray_icon_shows_the_batteries_only_once_it_is_turned_on() {
        let defaults = Prefs::default();
        assert!(!defaults.tray_click);
        assert!(!defaults.render().contains(TRAY_CLICK_KEY));
        let on = Prefs {
            tray_click: true,
            ..defaults
        };
        assert_eq!(Prefs::parse(&on.render()), on);
        assert!(!Prefs::parse("tray-click-batteries=maybe\n").tray_click);
    }

    #[test]
    fn a_switch_value_not_understood_is_its_default() {
        let prefs = Prefs::parse("tray=maybe\nalerts=\ntold-background=yes\n");
        assert_eq!(prefs, Prefs::default());
        let prefs = Prefs::parse("tray=off\ntray=on\nalerts=off\n");
        assert!(prefs.tray && !prefs.alerts);
    }

    #[test]
    fn settings_update_keeps_the_change() {
        let mut settings = Settings::default();
        settings.update(|p| p.tray = false);
        assert!(!settings.prefs().tray);
        assert_eq!(settings.appearance(), Appearance::System);
    }

    #[test]
    fn no_file_is_system() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(Prefs::load(dir.path()).appearance, Appearance::System);
        assert_eq!(
            Prefs::load(&dir.path().join("missing")).appearance,
            Appearance::System
        );
    }

    #[test]
    fn an_unknown_or_corrupt_value_is_system() {
        for text in [
            "",
            "appearance=",
            "appearance=sepia",
            "appearance=DARK",
            "appearance",
            "garbage \u{0}\u{1} = = =",
            "appearance=light\nappearance=???",
        ] {
            assert_eq!(
                Prefs::parse(text).appearance,
                Appearance::System,
                "{text:?}"
            );
        }
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(FILE), [0xff, 0xfe, 0x00, 0x80]).unwrap();
        assert_eq!(Prefs::load(dir.path()).appearance, Appearance::System);
    }

    #[test]
    fn unknown_keys_are_skipped_and_the_last_known_value_wins() {
        let text = "future=1\nappearance=dark\n  appearance = light \n";
        assert_eq!(Prefs::parse(text).appearance, Appearance::Light);
    }

    fn padded(before: usize, line: &str, tail: usize) -> String {
        // `before` bytes of comment lines, then `line`, then `tail` more bytes of comment.
        let comments = |n: usize| {
            let mut out = String::new();
            if n % 2 == 1 {
                out.push('\n');
            }
            while out.len() + 2 <= n {
                out.push_str("#\n");
            }
            out
        };
        format!("{}{line}\n{}", comments(before), comments(tail))
    }

    #[test]
    fn only_the_first_max_bytes_are_read_and_a_line_cut_by_the_limit_is_ignored() {
        let max = usize::try_from(MAX_BYTES).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let write = |text: String| fs::write(dir.path().join(FILE), text).unwrap();
        // A whole line inside the limit is read, however long the file is after it.
        write(padded(100, "appearance=light", 100_000));
        assert_eq!(Prefs::load(dir.path()).appearance, Appearance::Light);
        // A line that ends exactly at the limit is read.
        let line = "appearance=dark";
        write(padded(max - line.len() - 1, line, 100_000));
        assert_eq!(Prefs::load(dir.path()).appearance, Appearance::Dark);
        // A whole line wholly past the limit is not.
        write(padded(max + 10, "appearance=light", 100));
        assert_eq!(Prefs::load(dir.path()).appearance, Appearance::System);
        // A line the limit cuts through is not read either, even where the cut leaves a valid
        // value ("appearance=dark" cut from "appearance=darkness").
        let cut = "appearance=darkness";
        write(padded(max - "appearance=dark".len(), cut, 100));
        assert_eq!(Prefs::load(dir.path()).appearance, Appearance::System);
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_is_not_regular_is_not_opened() {
        // A directory named `settings` (a FIFO would block `open`; both are not regular files).
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join(FILE)).unwrap();
        assert_eq!(Prefs::load(dir.path()).appearance, Appearance::System);
    }

    #[test]
    fn two_saves_use_different_temp_files() {
        assert_ne!(temp_name(), temp_name());
    }

    #[test]
    fn start_up_applies_the_stored_theme_before_any_frame() {
        let dir = tempfile::tempdir().unwrap();
        for appearance in Appearance::ALL {
            Prefs {
                appearance,
                ..Prefs::default()
            }
            .save(dir.path())
            .unwrap();
            let ctx = egui::Context::default();
            let prefs = start_up(&ctx, Some(dir.path()));
            assert_eq!(prefs.appearance, appearance);
            assert_eq!(ctx.options(|o| o.theme_preference), appearance.preference());
        }
        // No data directory: System, applied.
        let ctx = egui::Context::default();
        ctx.set_theme(egui::ThemePreference::Light);
        assert_eq!(start_up(&ctx, None).appearance, Appearance::System);
        assert_eq!(
            ctx.options(|o| o.theme_preference),
            egui::ThemePreference::System
        );
    }

    #[test]
    fn the_writer_writes_the_newest_choice_before_it_is_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let writer = PrefsWriter::start(dir.path().to_owned());
        for appearance in [
            Appearance::Light,
            Appearance::Dark,
            Appearance::System,
            Appearance::Dark,
        ] {
            writer.save(Prefs {
                appearance,
                ..Prefs::default()
            });
        }
        drop(writer);
        assert_eq!(Prefs::load(dir.path()).appearance, Appearance::Dark);
    }

    #[test]
    fn settings_queue_a_choice_and_keep_it() {
        let dir = tempfile::tempdir().unwrap();
        let mut settings = Settings::new(Prefs::load(dir.path()), Some(dir.path().to_owned()));
        assert_eq!(settings.appearance(), Appearance::System);
        settings.set_appearance(Appearance::Light);
        assert_eq!(settings.appearance(), Appearance::Light);
        drop(settings);
        let again = Settings::new(Prefs::load(dir.path()), None);
        assert_eq!(again.appearance(), Appearance::Light);
    }

    #[test]
    fn apply_sets_the_egui_preference_and_the_theme() {
        let ctx = egui::Context::default();
        for (appearance, os, want) in [
            (
                Appearance::Light,
                Some(egui::Theme::Dark),
                egui::Theme::Light,
            ),
            (
                Appearance::Dark,
                Some(egui::Theme::Light),
                egui::Theme::Dark,
            ),
            (
                Appearance::System,
                Some(egui::Theme::Light),
                egui::Theme::Light,
            ),
            (
                Appearance::System,
                Some(egui::Theme::Dark),
                egui::Theme::Dark,
            ),
            // The OS does not say: egui's fallback, which is dark, the app's default.
            (Appearance::System, None, egui::Theme::Dark),
        ] {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    system_theme: os,
                    ..egui::RawInput::default()
                },
                |_| {},
            );
            output.textures_delta.clear();
            apply(&ctx, appearance);
            assert_eq!(ctx.options(|o| o.theme_preference), appearance.preference());
            assert_eq!(ctx.theme(), want, "{appearance:?} with the OS at {os:?}");
        }
    }
}
