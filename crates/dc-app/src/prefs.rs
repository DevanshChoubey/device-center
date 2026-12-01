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
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::JoinHandle;

/// The file name inside the data directory.
pub const FILE: &str = "settings";
/// A settings file longer than this is read only up to here; the rest is ignored.
pub const MAX_BYTES: u64 = 4096;

/// The key of [`Appearance`] in the file.
const APPEARANCE_KEY: &str = "appearance";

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

/// Everything stored.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Prefs {
    /// The theme choice.
    pub appearance: Appearance,
}

impl Prefs {
    /// Reads the stored text: the last `appearance` line wins; anything not understood is the
    /// default.
    pub fn parse(text: &str) -> Self {
        let mut prefs = Self::default();
        for line in text.lines() {
            if let Some((key, value)) = line.split_once('=')
                && key.trim() == APPEARANCE_KEY
            {
                prefs.appearance = Appearance::from_key(value.trim()).unwrap_or_default();
            }
        }
        prefs
    }

    /// The text of the file.
    pub fn render(&self) -> String {
        format!("{APPEARANCE_KEY}={}\n", self.appearance.key())
    }

    /// Reads `dir/settings`. A missing, unreadable, over-long or not-UTF-8 file gives the
    /// defaults.
    pub fn load(dir: &Path) -> Self {
        let mut bytes = Vec::new();
        let read =
            File::open(dir.join(FILE)).and_then(|f| f.take(MAX_BYTES).read_to_end(&mut bytes));
        match (read, String::from_utf8(bytes)) {
            (Ok(_), Ok(text)) => Self::parse(&text),
            _ => Self::default(),
        }
    }

    /// Writes `dir/settings` whole: to a new file beside it, then renamed over it, so a crash
    /// leaves the old file or the new one.
    ///
    /// # Errors
    /// The I/O error of creating the directory, writing or renaming.
    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        fs::create_dir_all(dir)?;
        let temp = dir.join(format!("{FILE}.tmp"));
        let mut file = File::create(&temp)?;
        file.write_all(self.render().as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, dir.join(FILE))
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
mod tests {
    use super::*;

    #[test]
    fn every_choice_round_trips_through_the_file() {
        let dir = tempfile::tempdir().unwrap();
        for appearance in Appearance::ALL {
            let prefs = Prefs { appearance };
            prefs.save(dir.path()).unwrap();
            assert_eq!(Prefs::load(dir.path()), prefs);
        }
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

    #[test]
    fn a_value_past_the_size_limit_is_not_read() {
        let dir = tempfile::tempdir().unwrap();
        let text = format!("{}appearance=dark\n", "#".repeat(5000));
        fs::write(dir.path().join(FILE), text).unwrap();
        assert_eq!(Prefs::load(dir.path()).appearance, Appearance::System);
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
            writer.save(Prefs { appearance });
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
