//! `device-center --log <LEVEL>` and the render log file.
//!
//! Two sinks, both fed by the same `tracing` events:
//!
//! - `--log <LEVEL>` writes diagnostics to stderr, off by default, as `dcx --log`: device-center's
//!   own targets at the level asked for, and the rendering stack's own messages, so a window that
//!   stops drawing says why. Those crates log through `log`, which is bridged into `tracing` here.
//!   Every other crate stays out: bluer and zbus log object paths that hold Bluetooth addresses,
//!   accesskit trees carry widget labels (device names), and egui itself is not needed (rule D7).
//! - Every launch, with or without `--log`, writes the render-health lines (what became of each
//!   frame, see [`crate::render_health`]) to a small file, [`RENDER_LOG_FILE`], so a freeze that
//!   nobody saw is still on disk. The file keeps only those lines and the renderer's warnings
//!   ([`file_filter`]), and it is capped ([`RotatingFile`]).

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tracing_subscriber::filter::{LevelFilter, Targets};
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::layer::SubscriberExt as _;
use tracing_subscriber::util::SubscriberInitExt as _;
use tracing_subscriber::{Layer as _, fmt};

use crate::args::LogLevel;

/// The target of the render-health lines: the module path of [`crate::render_health`].
pub const RENDER_TARGET: &str = "dc_app::render_health";

/// device-center's own targets beyond [`dc_api::LOG_TARGETS`]: the app. Its events name no
/// device; their `%error` fields are `DesktopError`s, whose text never carries a device name or
/// address (dc-desktop's contract).
pub const APP_TARGETS: &[&str] = &["dc_app"];

/// The rendering stack's targets and the most each may show. Each one was read for what it
/// logs at that level: GPU adapters, surfaces, window-system errors and eframe's window life,
/// never a Bluetooth address, a device name or text the user typed.
///
/// - `egui_wgpu` (debug): adapters, surface creation and recreation, zero-size windows.
/// - `eframe` (debug): window creation (its title is the fixed "Device Center"), close and exit.
/// - `wgpu`, `wgpu_core`, `wgpu_hal` (warn): surface configure, acquire and present errors, and
///   Vulkan validation messages, whose object names are egui's own labels. Their debug output
///   is per frame ("Suboptimal present"), so it is left out.
/// - `winit` (warn): Wayland and X11 protocol errors and unsupported requests.
/// - `egui_winit` (error only): clipboard failures. Its warnings are left out: one prints the
///   input method's text in full, which can be a pairing passkey being typed.
pub const RENDER_TARGETS: &[(&str, LevelFilter)] = &[
    ("egui_wgpu", LevelFilter::DEBUG),
    ("eframe", LevelFilter::DEBUG),
    ("wgpu", LevelFilter::WARN),
    ("wgpu_core", LevelFilter::WARN),
    ("wgpu_hal", LevelFilter::WARN),
    ("winit", LevelFilter::WARN),
    ("egui_winit", LevelFilter::ERROR),
];

/// The file the render log is written to, in the platform's log folder (see
/// [`render_log_path_from`]).
pub const RENDER_LOG_FILE: &str = "render.log";

/// The most one render log file holds. When a write would pass it, the file moves to
/// `render.log.1` (replacing the one there), so the two together stay near 2 MiB.
pub const RENDER_LOG_CAP: u64 = 1024 * 1024;

/// The operating systems whose log folder is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    /// Linux, and the other Unix systems that use its folders.
    Linux,
    /// macOS.
    MacOs,
    /// Windows.
    Windows,
}

impl Platform {
    /// The system this build runs on.
    #[must_use]
    pub fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else {
            Self::Linux
        }
    }
}

/// Where the render log goes on `platform`, with the environment read through `var`: Linux
/// `$XDG_STATE_HOME` (or `~/.local/state`), macOS `~/Library/Logs`, Windows `%LOCALAPPDATA%`,
/// each in a `device-center` folder. `None` when the folder cannot be found (no home directory
/// is set, or the variable is not an absolute path).
pub fn render_log_path_from(
    platform: Platform,
    var: impl Fn(&str) -> Option<OsString>,
) -> Option<PathBuf> {
    let var = |name: &str| var(name).map(PathBuf::from).filter(|p| p.is_absolute());
    let folder = match platform {
        Platform::Linux => {
            var("XDG_STATE_HOME").or_else(|| var("HOME").map(|h| h.join(".local").join("state")))?
        }
        Platform::MacOs => var("HOME")?.join("Library").join("Logs"),
        Platform::Windows => var("LOCALAPPDATA")?,
    };
    Some(folder.join("device-center").join(RENDER_LOG_FILE))
}

/// Where the render log file is on this system, if there is such a place.
pub fn render_log_path() -> Option<PathBuf> {
    render_log_path_from(Platform::current(), |name| std::env::var_os(name))
}

/// What the render log file keeps: the render-health lines at info and above, and each of
/// [`RENDER_TARGETS`] at warn or its own cap, whichever shows less. Nothing from device-center's
/// other crates or from the Bluetooth stack, so no device name or address reaches the file.
pub fn file_filter() -> Targets {
    RENDER_TARGETS.iter().fold(
        Targets::new().with_target(RENDER_TARGET, LevelFilter::INFO),
        |t, (target, cap)| t.with_target(*target, LevelFilter::WARN.min(*cap)),
    )
}

/// The level filter of `level`.
fn level_filter(level: LogLevel) -> LevelFilter {
    match level {
        LogLevel::Error => LevelFilter::ERROR,
        LogLevel::Warn => LevelFilter::WARN,
        LogLevel::Info => LevelFilter::INFO,
        LogLevel::Debug => LevelFilter::DEBUG,
    }
}

/// The `log` level filter of `level`.
fn log_filter(level: LogLevel) -> log::LevelFilter {
    match level {
        LogLevel::Error => log::LevelFilter::Error,
        LogLevel::Warn => log::LevelFilter::Warn,
        LogLevel::Info => log::LevelFilter::Info,
        LogLevel::Debug => log::LevelFilter::Debug,
    }
}

/// The filter `--log` uses: device-center's own targets at `level`, and each of
/// [`RENDER_TARGETS`] at `level` or its own cap, whichever shows less. Nothing else.
pub fn filter(level: LogLevel) -> Targets {
    let level = level_filter(level);
    let own = dc_api::LOG_TARGETS
        .iter()
        .chain(APP_TARGETS)
        .fold(Targets::new(), |t, target| t.with_target(*target, level));
    RENDER_TARGETS.iter().fold(own, |t, (target, cap)| {
        t.with_target(*target, level.min(*cap))
    })
}

/// A log file that keeps itself under its cap. A write that would pass the cap moves the file to
/// `<name>.1` (replacing the one there) and starts a new file, so at most two exist. Each event
/// is appended as one piece (whole lines), and an I/O error drops that line: logging never panics
/// and never reaches the UI as an error. Clones share the file.
#[derive(Clone)]
pub struct RotatingFile(Arc<Shared>);

/// The file and its state, shared by the clones.
struct Shared {
    path: PathBuf,
    cap: u64,
    state: Mutex<State>,
}

/// The open file (`None` after a failed write, or while it cannot be opened) and its size.
#[derive(Default)]
struct State {
    file: Option<File>,
    size: u64,
}

impl RotatingFile {
    /// Opens the file at `path` for appending, creating its folder. A file left by an earlier run
    /// that is already at `cap` is moved aside first, so a new run starts small and the last
    /// run's lines stay in `<name>.1`.
    ///
    /// # Errors
    /// The folder or the file cannot be created or opened.
    pub fn open(path: PathBuf, cap: u64) -> io::Result<Self> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let shared = Shared {
            path,
            cap,
            state: Mutex::new(State::default()),
        };
        {
            let mut state = shared.locked();
            let existing = fs::metadata(&shared.path).map_or(0, |m| m.len());
            if existing >= cap {
                shared.rotate(&mut state)?;
            } else {
                shared.reopen(&mut state)?;
            }
        }
        Ok(Self(Arc::new(shared)))
    }
}

impl Shared {
    fn locked(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Opens the file for appending and reads its size.
    fn reopen(&self, state: &mut State) -> io::Result<()> {
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        state.size = file.metadata().map_or(0, |m| m.len());
        state.file = Some(file);
        Ok(())
    }

    /// Moves the file to `<name>.1` and starts a new one. When the move fails the old file is
    /// removed instead, so the size stays capped.
    fn rotate(&self, state: &mut State) -> io::Result<()> {
        state.file = None;
        if fs::rename(&self.path, older_path(&self.path)).is_err() {
            let _ = fs::remove_file(&self.path);
        }
        self.reopen(state)
    }

    /// Appends `bytes` as one piece, rotating first when they would pass the cap.
    fn append(&self, bytes: &[u8]) {
        let mut guard = self.locked();
        let state: &mut State = &mut guard;
        let len = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        if state.file.is_none() && self.reopen(state).is_err() {
            return;
        }
        if state.size > 0
            && state.size.saturating_add(len) > self.cap
            && self.rotate(state).is_err()
        {
            return;
        }
        let Some(file) = state.file.as_mut() else {
            return;
        };
        if file.write_all(bytes).is_ok() {
            state.size = state.size.saturating_add(len);
        } else {
            state.file = None;
        }
    }
}

/// `<path>.1`: where a full file is moved.
fn older_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".1");
    PathBuf::from(name)
}

/// One event's bytes, appended to the file when the writer is dropped.
pub struct Line {
    shared: Arc<Shared>,
    buf: Vec<u8>,
}

impl io::Write for Line {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.buf.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Drop for Line {
    fn drop(&mut self) {
        if !self.buf.is_empty() {
            self.shared.append(&self.buf);
        }
    }
}

impl<'a> MakeWriter<'a> for RotatingFile {
    type Writer = Line;

    fn make_writer(&'a self) -> Line {
        Line {
            shared: Arc::clone(&self.0),
            buf: Vec::new(),
        }
    }
}

/// The render log file at [`render_log_path`], or `None` when it cannot be opened (the app then
/// runs without one).
pub fn open_render_file() -> Option<RotatingFile> {
    RotatingFile::open(render_log_path()?, RENDER_LOG_CAP).ok()
}

/// The first line of a run, so separate runs can be told apart in the file.
#[must_use]
pub fn session_line() -> String {
    format!(
        "render log: device-center {} started",
        env!("CARGO_PKG_VERSION")
    )
}

/// The line written for a panic: where it happened and on which thread. The panic's message is
/// left out, since a message can name a device.
#[must_use]
pub fn panic_line(file: &str, line: u32, thread: &str) -> String {
    format!("panic at {file}:{line} on thread {thread}; the message is left out")
}

/// Chains a panic hook that writes [`panic_line`] to the render-health target, then runs the
/// previous hook.
fn note_panics() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let (file, line) = info
            .location()
            .map_or(("unknown", 0), |at| (at.file(), at.line()));
        let thread = std::thread::current();
        let name = thread.name().unwrap_or("unnamed");
        tracing::error!(target: RENDER_TARGET, "{}", panic_line(file, line, name));
        previous(info);
    }));
}

/// Starts the logs of this run: the render log file (when it can be opened) and, with `--log`,
/// stderr at `level`. Bridges `log` records into `tracing` at least at warn, which the file
/// needs. Writes the session line and the panic note. Does nothing when a subscriber is already
/// installed.
pub fn install(level: Option<LogLevel>) {
    let stderr = level.map(|level| {
        fmt::layer()
            .with_ansi(false)
            .with_writer(io::stderr)
            .with_filter(filter(level))
    });
    let file = open_render_file().map(|file| {
        fmt::layer()
            .with_ansi(false)
            .with_writer(file)
            .with_filter(file_filter())
    });
    if tracing_subscriber::registry()
        .with(stderr)
        .with(file)
        .try_init()
        .is_ok()
    {
        let max = level.map_or(log::LevelFilter::Warn, |level| {
            log_filter(level).max(log::LevelFilter::Warn)
        });
        // Fails only when another `log` logger is installed; then its records are not ours.
        let _ = tracing_log::LogTracer::builder().with_max_level(max).init();
        note_panics();
        tracing::info!(target: RENDER_TARGET, "{}", session_line());
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    /// A writer that collects what the log layer writes.
    #[derive(Clone, Default)]
    struct Capture(Arc<Mutex<Vec<u8>>>);

    impl io::Write for Capture {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            if let Ok(mut inner) = self.0.lock() {
                inner.extend_from_slice(buf);
            }
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// Runs `f` under the `--log` subscriber at `level` and returns what it wrote.
    fn captured(level: LogLevel, f: impl FnOnce()) -> String {
        let capture = Capture::default();
        let layer = fmt::layer()
            .with_ansi(false)
            .with_writer({
                let capture = capture.clone();
                move || capture.clone()
            })
            .with_filter(filter(level));
        tracing::subscriber::with_default(tracing_subscriber::registry().with(layer), f);
        let bytes = capture.0.lock().map_or_else(|_| Vec::new(), |b| b.clone());
        String::from_utf8(bytes).unwrap_or_default()
    }

    /// A `log` record sent through the same bridge `install` uses.
    fn log_record(level: log::Level, target: &str, text: &str) {
        let args = format_args!("{text}");
        let record = log::Record::builder()
            .level(level)
            .target(target)
            .args(args)
            .build();
        let _ = tracing_log::format_trace(&record);
    }

    const PATH: &str = "/org/bluez/hci0/dev_AA_BB_CC_DD_EE_FF";

    #[test]
    fn third_party_records_that_can_carry_addresses_or_names_are_dropped() {
        let text = captured(LogLevel::Debug, || {
            for target in [
                "bluer",
                "zbus",
                "ksni",
                "accesskit_unix",
                "accesskit_winit",
                "egui",
                "btleplug",
            ] {
                log_record(
                    log::Level::Error,
                    target,
                    &format!("{target} object {PATH}"),
                );
                tracing::error!(target: "zbus", "zbus tracing object {PATH}");
            }
        });
        assert!(!text.contains("AA_BB_CC_DD_EE_FF"), "{text}");
        assert!(!text.contains("object"), "{text}");
    }

    #[test]
    fn egui_winit_warnings_stay_out_and_its_errors_come_through() {
        let text = captured(LogLevel::Debug, || {
            log_record(
                log::Level::Warn,
                "egui_winit",
                "ignoring Preedit(\"123456\")'s range because it is invalid",
            );
            log_record(
                log::Level::Error,
                "egui_winit::clipboard",
                "arboard copy/cut error: no clipboard",
            );
        });
        assert!(!text.contains("123456"), "{text}");
        assert!(text.contains("arboard copy/cut error"), "{text}");
    }

    #[test]
    fn the_rendering_stack_comes_through_the_bridge() {
        let text = captured(LogLevel::Debug, || {
            log_record(
                log::Level::Error,
                "wgpu_core::present",
                "acquire error: timeout",
            );
            log_record(log::Level::Debug, "egui_wgpu", "wgpu adapter: RTX");
            log_record(
                log::Level::Error,
                "egui_wgpu::winit",
                "Failed to recreate surface",
            );
            log_record(
                log::Level::Debug,
                "eframe::native::run",
                "eframe window closed",
            );
            tracing::error!(target: "winit::platform_impl", "Error dispatching event loop");
            tracing::info!(target: "dc_app::render_health", "render: first frame drawn");
            tracing::info!(target: "dc_api", "own event");
        });
        for line in [
            "acquire error: timeout",
            "wgpu adapter: RTX",
            "Failed to recreate surface",
            "eframe window closed",
            "Error dispatching event loop",
            "render: first frame drawn",
            "own event",
        ] {
            assert!(text.contains(line), "{line} missing from {text}");
        }
    }

    #[test]
    fn per_frame_gpu_debug_output_stays_out() {
        let text = captured(LogLevel::Debug, || {
            log_record(
                log::Level::Debug,
                "wgpu_hal::vulkan::swapchain",
                "Suboptimal present of frame 2",
            );
            log_record(log::Level::Info, "wgpu_core::device", "created a buffer");
        });
        assert!(text.is_empty(), "{text}");
    }

    #[test]
    fn the_level_asked_for_caps_every_target() {
        let text = captured(LogLevel::Warn, || {
            log_record(log::Level::Debug, "egui_wgpu", "wgpu adapter: RTX");
            tracing::info!(target: "dc_app", "info line");
            tracing::warn!(target: "dc_app", "warn line");
            log_record(log::Level::Warn, "wgpu_hal", "validation warning");
        });
        assert!(!text.contains("wgpu adapter"), "{text}");
        assert!(!text.contains("info line"), "{text}");
        assert!(text.contains("warn line"), "{text}");
        assert!(text.contains("validation warning"), "{text}");
        let text = captured(LogLevel::Error, || {
            log_record(log::Level::Warn, "wgpu_hal", "validation warning");
        });
        assert!(text.is_empty(), "{text}");
    }

    /// What the file layer writes for `f`, through a real [`RotatingFile`] in a temp directory.
    fn written_to_file(f: impl FnOnce()) -> String {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join(RENDER_LOG_FILE);
        let file = RotatingFile::open(path.clone(), RENDER_LOG_CAP).expect("open");
        let layer = fmt::layer()
            .with_ansi(false)
            .with_writer(file)
            .with_filter(file_filter());
        tracing::subscriber::with_default(tracing_subscriber::registry().with(layer), f);
        std::fs::read_to_string(path).unwrap_or_default()
    }

    #[test]
    fn the_file_keeps_render_health_at_info_and_above() {
        let text = written_to_file(|| {
            tracing::debug!(target: RENDER_TARGET, "render: debug note");
            tracing::info!(target: RENDER_TARGET, "render: first frame drawn");
            tracing::warn!(target: RENDER_TARGET, "render: stalled");
        });
        assert!(!text.contains("debug note"), "{text}");
        assert!(text.contains("first frame drawn"), "{text}");
        assert!(text.contains("render: stalled"), "{text}");
    }

    #[test]
    fn the_file_takes_the_renderer_only_at_warn_or_its_cap() {
        let text = written_to_file(|| {
            log_record(log::Level::Debug, "egui_wgpu", "wgpu adapter: RTX");
            log_record(log::Level::Warn, "egui_wgpu", "surface warning");
            log_record(
                log::Level::Error,
                "egui_winit::clipboard",
                "arboard copy/cut error: no clipboard",
            );
            log_record(
                log::Level::Warn,
                "egui_winit",
                "ignoring Preedit(\"123456\")'s range",
            );
            log_record(
                log::Level::Debug,
                "eframe::native::run",
                "eframe window closed",
            );
        });
        assert!(!text.contains("wgpu adapter"), "{text}");
        assert!(text.contains("surface warning"), "{text}");
        assert!(text.contains("arboard copy/cut error"), "{text}");
        assert!(!text.contains("123456"), "{text}");
        assert!(!text.contains("window closed"), "{text}");
    }

    #[test]
    fn the_file_takes_no_device_or_bluetooth_records() {
        let text = written_to_file(|| {
            tracing::info!(target: "dc_api", "own event");
            tracing::info!(target: "dc_app", "app info");
            log_record(log::Level::Info, "bluer", &format!("bluer object {PATH}"));
            tracing::warn!(target: "zbus", "zbus object {PATH}");
        });
        assert!(text.is_empty(), "{text}");
    }

    /// Environment variables for the path tests.
    fn vars<'a>(pairs: &'a [(&'a str, PathBuf)]) -> impl Fn(&str) -> Option<OsString> + 'a {
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.as_os_str().to_owned())
        }
    }

    #[test]
    fn the_render_log_sits_in_each_systems_state_or_logs_folder() {
        // Absolute on every system, so the Windows build passes too.
        let root = std::env::temp_dir();
        let (state, home, local) = (root.join("state"), root.join("home"), root.join("local"));
        let folder = Path::new("device-center").join(RENDER_LOG_FILE);
        assert_eq!(
            render_log_path_from(
                Platform::Linux,
                vars(&[("XDG_STATE_HOME", state.clone()), ("HOME", home.clone())])
            ),
            Some(state.join(&folder)),
        );
        assert_eq!(
            render_log_path_from(Platform::Linux, vars(&[("HOME", home.clone())])),
            Some(home.join(".local").join("state").join(&folder)),
        );
        assert_eq!(
            render_log_path_from(
                Platform::Linux,
                vars(&[
                    ("XDG_STATE_HOME", PathBuf::from("relative")),
                    ("HOME", home.clone())
                ])
            ),
            Some(home.join(".local").join("state").join(&folder)),
        );
        assert_eq!(
            render_log_path_from(Platform::MacOs, vars(&[("HOME", home.clone())])),
            Some(home.join("Library").join("Logs").join(&folder)),
        );
        assert_eq!(
            render_log_path_from(Platform::Windows, vars(&[("LOCALAPPDATA", local.clone())])),
            Some(local.join(&folder)),
        );
    }

    #[test]
    fn no_home_or_local_appdata_means_no_render_log() {
        assert_eq!(render_log_path_from(Platform::Linux, vars(&[])), None);
        assert_eq!(render_log_path_from(Platform::MacOs, vars(&[])), None);
        assert_eq!(render_log_path_from(Platform::Windows, vars(&[])), None);
    }

    /// Writes `text` through the writer a layer would use.
    fn write_line(file: &RotatingFile, text: &str) {
        let mut line = file.make_writer();
        let _ = line.write_all(text.as_bytes());
    }

    #[test]
    fn writing_past_the_cap_rotates_and_only_two_files_exist() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("logs").join(RENDER_LOG_FILE);
        let file = RotatingFile::open(path.clone(), 64).expect("open");
        write_line(&file, &format!("{}\n", "a".repeat(40)));
        write_line(&file, &format!("{}\n", "b".repeat(40)));
        write_line(&file, &format!("{}\n", "c".repeat(40)));
        let newest = std::fs::read_to_string(&path).expect("render.log");
        let older =
            std::fs::read_to_string(path.with_file_name("render.log.1")).expect("render.log.1");
        assert_eq!(newest, format!("{}\n", "c".repeat(40)));
        assert_eq!(older, format!("{}\n", "b".repeat(40)));
        let entries = std::fs::read_dir(path.parent().expect("parent"))
            .expect("dir")
            .count();
        assert_eq!(entries, 2);
    }

    #[test]
    fn an_oversized_file_from_an_earlier_run_is_moved_aside_at_start() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join(RENDER_LOG_FILE);
        std::fs::write(&path, "x".repeat(100)).expect("seed");
        let file = RotatingFile::open(path.clone(), 64).expect("open");
        write_line(&file, "new run\n");
        assert_eq!(
            std::fs::read_to_string(&path).expect("render.log"),
            "new run\n"
        );
        assert_eq!(
            std::fs::read_to_string(path.with_file_name("render.log.1")).expect("render.log.1"),
            "x".repeat(100)
        );
    }

    #[test]
    fn a_file_that_cannot_be_created_is_an_error_not_a_panic() {
        let dir = tempfile::tempdir().expect("temp dir");
        let blocker = dir.path().join("not-a-folder");
        std::fs::write(&blocker, "file").expect("seed");
        assert!(RotatingFile::open(blocker.join(RENDER_LOG_FILE), RENDER_LOG_CAP).is_err());
    }

    #[test]
    fn the_session_and_panic_lines_name_no_device_or_payload() {
        assert_eq!(
            session_line(),
            format!(
                "render log: device-center {} started",
                env!("CARGO_PKG_VERSION")
            )
        );
        assert_eq!(
            panic_line("crates/dc-app/src/lib.rs", 42, "main"),
            "panic at crates/dc-app/src/lib.rs:42 on thread main; the message is left out"
        );
    }
}
