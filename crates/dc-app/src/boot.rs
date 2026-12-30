//! Starting the device manager off the UI thread.
//!
//! `DeviceManager::start_system` blocks for up to ten seconds when BlueZ is slow or down, and a
//! fixture is a file read, so both happen on one boot thread. The UI polls the result with
//! [`Boot::poll`], which never blocks, and is woken by the repaint callback when it is ready.

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};

use dc_api::control::{Kept, Listener, Show};
use dc_api::{DeviceManager, ManagerConfig, Repaint, load_or_create_id_key};
use dc_core::{Clock, DeviceId};

/// The device-id key of a replayed session. Replay never touches the data directory, so ids
/// come from this fixed key and the same fixture always shows the same ids.
pub const REPLAY_ID_KEY: [u8; 32] = [0; 32];

/// The headphones the app keeps as used last (`Prefs::last_connected`), shared with the local
/// connection: its answer to `dcx shortcut connect` is the choice the app's own Connect key makes
/// (`dc_api::last_headphones` of the manager's value and this one).
#[derive(Debug, Clone, Default)]
pub struct KeptLast(Arc<Mutex<Option<DeviceId>>>);

impl KeptLast {
    /// Holding `kept`, as read from the settings file.
    pub fn new(kept: Option<DeviceId>) -> Self {
        Self(Arc::new(Mutex::new(kept)))
    }

    /// Keeps `last` (the core, each time the settings file's value is set).
    pub fn set(&self, last: Option<DeviceId>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = last;
    }

    /// What the local connection reads.
    pub fn reader(&self) -> Kept {
        let cell = Arc::clone(&self.0);
        Arc::new(move || *cell.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// Where the devices come from.
pub enum Source {
    /// The operating system's Bluetooth stack. With a listener, `dcx` can ask this app; the
    /// callback brings the window to the front, and `Kept` is the headphones kept as used last.
    System(Option<(Listener, Show, Kept)>),
    /// Recorded sessions, one fixture file per device.
    #[cfg(feature = "replay")]
    Replay(Vec<PathBuf>),
    /// A manager built by the caller, on a runtime the caller drives (the unit tests and the
    /// kittest rig in `tests/rig`).
    #[cfg(any(test, feature = "test-seams"))]
    Built(Box<dyn FnOnce() -> Result<DeviceManager, String> + Send>),
}

/// Finds the data directory on the boot thread (system source only).
type DataDir = Box<dyn FnOnce() -> Result<PathBuf, String> + Send>;

/// The directory the device-id key lives in: `XDG_DATA_HOME` (or `~/.local/share`) on Linux,
/// as `dcx` does.
fn data_dir_from(var: impl Fn(&str) -> Option<OsString>) -> Result<PathBuf, String> {
    let var = |name: &str| var(name).map(PathBuf::from).filter(|p| p.is_absolute());
    let base = if cfg!(windows) {
        var("APPDATA")
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|h| h.join("Library").join("Application Support"))
    } else {
        var("XDG_DATA_HOME").or_else(|| var("HOME").map(|h| h.join(".local").join("share")))
    };
    base.map(|b| b.join("device-center")).ok_or_else(|| {
        "device-center cannot find your data directory to keep the device-id key in (set HOME)"
            .to_owned()
    })
}

/// The directory the app keeps its files in (the device-id key, the settings).
///
/// # Errors
/// A sentence saying the directory cannot be found (no home directory is set).
pub fn system_data_dir() -> Result<PathBuf, String> {
    data_dir_from(|name| std::env::var_os(name))
}

/// A manager being started on its own thread.
pub struct Boot {
    answer: Receiver<Result<DeviceManager, String>>,
    done: bool,
}

impl Boot {
    /// Starts the manager on a new thread and returns at once; `repaint` is called when it is
    /// ready or has failed.
    pub fn start(source: Source, clock: Clock, repaint: Repaint) -> Boot {
        Self::start_in(source, clock, repaint, Box::new(system_data_dir))
    }

    fn start_in(source: Source, clock: Clock, repaint: Repaint, data_dir: DataDir) -> Boot {
        let (tx, answer) = sync_channel(1);
        let failed = tx.clone();
        let wake = Arc::clone(&repaint);
        let thread = std::thread::Builder::new()
            .name("dc-boot".to_owned())
            .spawn(move || {
                // If the UI is gone the answer is dropped, and dropping a manager closes its links.
                let _ = tx.send(build(source, clock, repaint, data_dir));
                wake();
            });
        if let Err(e) = thread {
            let _ = failed.send(Err(format!("device-center could not start a thread: {e}")));
        }
        Boot {
            answer,
            done: false,
        }
    }

    /// The outcome once the thread has finished, and `None` before that and after it was
    /// returned once. Never blocks.
    pub fn poll(&mut self) -> Option<Result<DeviceManager, String>> {
        if self.done {
            return None;
        }
        match self.answer.try_recv() {
            Ok(answer) => {
                self.done = true;
                Some(answer)
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.done = true;
                Some(Err(
                    "device-center's start-up thread ended without an answer".to_owned(),
                ))
            }
        }
    }
}

/// Runs on the boot thread.
fn build(
    source: Source,
    clock: Clock,
    repaint: Repaint,
    data_dir: DataDir,
) -> Result<DeviceManager, String> {
    match source {
        Source::System(control) => {
            let dir = data_dir()?;
            let key = load_or_create_id_key(&dir).map_err(|e| e.to_string())?;
            // When this fails the listener is dropped: the app holds no device, so `dcx` is free
            // to use Bluetooth itself.
            let config = ManagerConfig {
                apple_link_dir: Some(dir.clone()),
                ..ManagerConfig::new(key)
            };
            let manager = DeviceManager::start_system(clock, repaint, config)
                .map_err(|e| format!("device-center could not start: {e}"))?;
            manager.keep_trials_in(&dir);
            if let Some((listener, show, kept)) = control {
                manager.serve_with(listener, show, kept);
            }
            Ok(manager)
        }
        #[cfg(feature = "replay")]
        Source::Replay(paths) => replay(&paths, clock, repaint),
        #[cfg(any(test, feature = "test-seams"))]
        Source::Built(make) => make(),
    }
}

/// A manager over recorded sessions. The fixtures are read here, not on the UI thread.
#[cfg(feature = "replay")]
fn replay(paths: &[PathBuf], clock: Clock, repaint: Repaint) -> Result<DeviceManager, String> {
    use dc_api::testing::{self, ReplayOptions};
    let mut texts = Vec::with_capacity(paths.len());
    for path in paths {
        dc_api::ui_guard::may_block("reading a recording");
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("Cannot read the fixture {}: {e}", path.display()))?;
        texts.push(text);
    }
    let devices: Vec<(&str, ReplayOptions)> = texts
        .iter()
        .map(|t| (t.as_str(), ReplayOptions::default()))
        .collect();
    let transport = testing::recorded_many(&devices).map_err(|e| e.to_string())?;
    // A replayed Xiaomi session must send the recorded handshake challenge.
    let config = ManagerConfig {
        xiaomi_challenge: texts.iter().find_map(|t| testing::replay_challenge(t)),
        ..ManagerConfig::new(REPLAY_ID_KEY)
    };
    DeviceManager::start(transport, clock, repaint, config)
        .map_err(|e| format!("device-center could not start: {e}"))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    use dc_api::ManagerConfig;
    use dc_api::testing::{self, ReplayOptions};
    use dc_core::Timestamp;

    use super::*;

    // derived-upstream: BudsLink sonySocketV1.js, commit c7d169b (header of the fixture).
    const INIT: &str = include_str!("../../dc-api/tests/fixtures/xm4_init_derived.txt");
    const INIT_PATH: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../dc-api/tests/fixtures/xm4_init_derived.txt"
    );

    fn noop() -> Repaint {
        Arc::new(|| {})
    }

    fn clock() -> Clock {
        Clock::fixed(Timestamp::from_millis(0))
    }

    fn manager() -> Result<DeviceManager, String> {
        let transport =
            testing::recorded(INIT, ReplayOptions::default()).map_err(|e| e.to_string())?;
        DeviceManager::start(
            transport,
            clock(),
            noop(),
            ManagerConfig::new(REPLAY_ID_KEY),
        )
        .map_err(|e| e.to_string())
    }

    /// Polls until the boot answers (a hang guard of 10 s, not a measurement).
    fn await_boot(boot: &mut Boot) -> Result<DeviceManager, String> {
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(10) {
            if let Some(answer) = boot.poll() {
                return answer;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        Err("boot did not answer".to_owned())
    }

    /// `poll` does no boot work and never waits for the boot thread: while the boot is held
    /// (by a gate only this test opens), every `poll` answers "not yet" at once. Measured by
    /// construction, not by a clock: a `poll` that waited for the boot would get the gate's
    /// give-up error instead of `None`, so a loaded machine cannot change the outcome.
    #[test]
    fn boot_never_blocks_a_frame() {
        let (open, gate) = std::sync::mpsc::channel::<()>();
        let source = Source::Built(Box::new(move || {
            // Held until the test has polled; the bound only turns a hang into a failure.
            gate.recv_timeout(Duration::from_secs(30))
                .map_err(|_| "the gate was never opened: a poll waited for the boot".to_owned())?;
            manager()
        }));
        let mut boot = Boot::start(source, clock(), noop());
        for _ in 0..1000 {
            assert!(boot.poll().is_none(), "the held boot answered");
        }
        assert!(open.send(()).is_ok());
        let answer = await_boot(&mut boot);
        assert!(answer.is_ok(), "{:?}", answer.err());
        assert!(boot.poll().is_none(), "the answer is returned once");
    }

    #[test]
    fn boot_error_is_reported() {
        let source = Source::Built(Box::new(|| Err("BlueZ is not running".to_owned())));
        let mut boot = Boot::start(source, clock(), noop());
        let answer = await_boot(&mut boot);
        assert_eq!(answer.err(), Some("BlueZ is not running".to_owned()));
    }

    #[test]
    fn boot_wakes_the_ui_when_done() {
        let woken = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&woken);
        let repaint: Repaint = Arc::new(move || flag.store(true, Ordering::SeqCst));
        let source = Source::Built(Box::new(|| Err("x".to_owned())));
        let mut boot = Boot::start(source, clock(), repaint);
        let _ = await_boot(&mut boot);
        assert!(woken.load(Ordering::SeqCst));
    }

    #[cfg(feature = "replay")]
    #[test]
    fn replay_does_not_touch_data_dir() {
        // The data directory the system source would use is given by `XDG_DATA_HOME`; the test
        // hands the boot thread that directory (a temp dir) and checks it is never asked for it.
        let dir = tempfile::tempdir().unwrap();
        let asked = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&asked);
        let base = dir.path().to_path_buf();
        let data_dir = Box::new(move || {
            flag.store(true, Ordering::SeqCst);
            Ok(base)
        });
        let mut boot = Boot::start_in(
            Source::Replay(vec![PathBuf::from(INIT_PATH)]),
            clock(),
            noop(),
            data_dir,
        );
        let answer = await_boot(&mut boot);
        assert!(answer.is_ok(), "{:?}", answer.err());
        assert!(!asked.load(Ordering::SeqCst));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[cfg(feature = "replay")]
    #[test]
    fn replay_of_a_missing_file_is_an_error() {
        let source = Source::Replay(vec![PathBuf::from("/nonexistent/fixture.txt")]);
        let mut boot = Boot::start(source, clock(), noop());
        let answer = await_boot(&mut boot);
        assert!(answer.is_err());
    }

    // The data directory follows each platform's convention, so each platform tests its own.
    #[cfg(not(any(windows, target_os = "macos")))]
    #[test]
    fn data_dir_follows_xdg_data_home() {
        let env = |name: &str| match name {
            "XDG_DATA_HOME" => Some("/x/data".into()),
            "HOME" => Some("/home/u".into()),
            _ => None,
        };
        assert_eq!(
            data_dir_from(env),
            Ok(PathBuf::from("/x/data/device-center"))
        );
        let home_only = |name: &str| (name == "HOME").then(|| "/home/u".into());
        assert_eq!(
            data_dir_from(home_only),
            Ok(PathBuf::from("/home/u/.local/share/device-center"))
        );
        assert!(data_dir_from(|_: &str| None).is_err());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn data_dir_is_under_application_support() {
        let env = |name: &str| (name == "HOME").then(|| "/Users/u".into());
        assert_eq!(
            data_dir_from(env),
            Ok(PathBuf::from(
                "/Users/u/Library/Application Support/device-center"
            ))
        );
        assert!(data_dir_from(|_: &str| None).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn data_dir_is_under_appdata() {
        let env = |name: &str| (name == "APPDATA").then(|| r"C:\Users\u\AppData\Roaming".into());
        assert_eq!(
            data_dir_from(env),
            Ok(PathBuf::from(r"C:\Users\u\AppData\Roaming").join("device-center"))
        );
        assert!(data_dir_from(|_: &str| None).is_err());
    }
}
