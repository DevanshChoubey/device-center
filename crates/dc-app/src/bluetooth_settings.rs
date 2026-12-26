//! Opening the operating system's Bluetooth settings (UX review P0-3, design/mock/index.html
//! `btBtn`).
//!
//! dc-api has no connect call (gap G6), so a device that is not connected, or whose link dropped,
//! gets a hand-off: the app launches the system's own Bluetooth panel and the user connects the
//! device there. Launching a local panel is not network and changes no device (rule D6).
//!
//! - Which command is run is a pure choice ([`pick`]) over the OS, the desktop and a "is this
//!   program installed" answer, so every OS is tested on any host and no test starts a process.
//! - Finding the installed program reads the file system, so it happens once on a worker thread
//!   ([`Detection::start`]); the button stays hidden until a target is found, never shown when it
//!   cannot act (G56).
//! - Starting the program and reaping it happen on a worker thread too ([`Launch::start`]); the
//!   UI thread only polls ([`Launch::poll`]). A failure is a typed [`OpenError`] with an honest
//!   sentence.

use std::ffi::OsStr;
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, TryRecvError, sync_channel};

/// The operating system the app runs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    /// Linux and the other desktop Unixes.
    Linux,
    /// Windows.
    Windows,
    /// macOS.
    MacOs,
}

impl Os {
    /// The OS this build runs on.
    pub fn current() -> Os {
        if cfg!(windows) {
            Os::Windows
        } else if cfg!(target_os = "macos") {
            Os::MacOs
        } else {
            Os::Linux
        }
    }
}

/// The desktop environment, as far as it decides which settings program exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Desktop {
    /// KDE Plasma (`XDG_CURRENT_DESKTOP` names `KDE`).
    Kde,
    /// Anything else on Linux: GNOME first, then KDE's panel if only that is installed.
    Other,
}

impl Desktop {
    /// The desktop named by `XDG_CURRENT_DESKTOP`, a colon-separated list (`ubuntu:GNOME`).
    pub fn from_xdg(value: Option<&OsStr>) -> Desktop {
        let kde = value
            .and_then(OsStr::to_str)
            .is_some_and(|v| v.split(':').any(|d| d.eq_ignore_ascii_case("KDE")));
        if kde { Desktop::Kde } else { Desktop::Other }
    }
}

/// One command that opens the Bluetooth settings: a program and its arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// The program to start.
    pub program: &'static str,
    /// Its arguments.
    pub args: &'static [&'static str],
}

/// GNOME Settings, on its Bluetooth page.
const GNOME: Target = Target {
    program: "gnome-control-center",
    args: &["bluetooth"],
};
/// KDE's system settings, on its Bluetooth module.
const KDE: Target = Target {
    program: "systemsettings",
    args: &["kcm_bluetooth"],
};
/// Windows: the `ms-settings:` page, opened as the browser is ([`crate::browser`]). It exits without an
/// error at once; the page is part of every Windows the app runs on.
const WINDOWS: Target = Target {
    program: "rundll32.exe",
    args: &["url.dll,FileProtocolHandler", "ms-settings:bluetooth"],
};
/// macOS: System Settings, on its Bluetooth pane (design/mock/NOTES.md, P0-3).
const MACOS: Target = Target {
    program: "open",
    args: &["x-apple.systempreferences:com.apple.BluetoothSettings"],
};

/// The command that opens the Bluetooth settings, or `None` when this system has none.
///
/// `installed` says whether a program is on the path; it is asked only on Linux, where the panel
/// depends on the desktop. There is no generic fallback: a command whose failure cannot be seen
/// would leave a button that cannot say it did nothing.
pub fn pick(os: Os, desktop: Desktop, installed: impl Fn(&str) -> bool) -> Option<Target> {
    match os {
        Os::Windows => Some(WINDOWS),
        Os::MacOs => Some(MACOS),
        Os::Linux => {
            let order = match desktop {
                Desktop::Kde => [KDE, GNOME],
                Desktop::Other => [GNOME, KDE],
            };
            order.into_iter().find(|t| installed(t.program))
        }
    }
}

/// Whether `program` is an executable file in one of the directories of `path`.
fn on_path(path: &OsStr, program: &str) -> bool {
    std::env::split_paths(path).any(|dir| is_executable(&dir.join(program)))
}

/// Whether `file` is a file this user can run: on Unix a file with an execute bit, elsewhere any
/// file (Windows and macOS targets are not looked up on a path).
fn is_executable(file: &std::path::Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        file.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        file.is_file()
    }
}

/// How long after the start a non-zero exit still means the panel did not open what was asked
/// for. Later, the user closed it (or the session ended it) and there is nothing to report.
const EARLY_EXIT: std::time::Duration = std::time::Duration::from_secs(5);

/// Whether an exit is a failure to open: not a success, and soon after the start.
fn failed_to_open(success: bool, after: std::time::Duration) -> bool {
    !success && after < EARLY_EXIT
}

/// Why the settings did not open.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum OpenError {
    /// The program could not be started.
    #[error("{program} could not be started ({reason})")]
    Start {
        /// The program.
        program: &'static str,
        /// The operating system's reason.
        reason: String,
    },
    /// The program started and stopped with an error.
    #[error("{program} stopped with an error ({status})")]
    Exited {
        /// The program.
        program: &'static str,
        /// How it ended, for example "exit code 1".
        status: String,
    },
    /// The worker thread could not be started.
    #[error("the system Bluetooth settings could not be opened from here ({0})")]
    Thread(String),
}

impl OpenError {
    /// The line to show: what failed, and what the user can do (rule B3).
    pub fn line(&self) -> String {
        format!("Bluetooth settings did not open: {self}. Open them from your system menu.")
    }
}

/// The target a detection found, as the app holds it.
#[derive(Debug)]
pub enum Detection {
    /// Looking, on a worker thread: no button yet.
    Pending(Receiver<Option<Target>>),
    /// Looked for: the target, or `None` when this system has none (no button).
    Done(Option<Target>),
}

impl Detection {
    /// A detection that has not run and never will (the unit tests, where no button is drawn
    /// unless the test gives a target).
    pub fn skipped() -> Detection {
        Detection::Done(None)
    }

    /// A detection that already holds `target` (a test's seam).
    pub fn found(target: Option<Target>) -> Detection {
        Detection::Done(target)
    }

    /// Looks for the target on a worker thread: reads `XDG_CURRENT_DESKTOP` and `PATH`.
    pub fn start() -> Detection {
        let (tx, rx) = sync_channel(1);
        let spawned = std::thread::Builder::new()
            .name("dc-bt-detect".to_owned())
            .spawn(move || {
                let desktop = Desktop::from_xdg(std::env::var_os("XDG_CURRENT_DESKTOP").as_deref());
                let path = std::env::var_os("PATH").unwrap_or_default();
                let target = pick(Os::current(), desktop, |p| on_path(&path, p));
                let _ = tx.send(target);
            });
        match spawned {
            Ok(_) => Detection::Pending(rx),
            // No thread: the button stays hidden, which is true.
            Err(_) => Detection::Done(None),
        }
    }

    /// Takes in the worker's answer when it has come. Never blocks.
    pub fn poll(&mut self) {
        let answer = match self {
            Detection::Pending(rx) => match rx.try_recv() {
                Ok(target) => Some(target),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(None),
            },
            Detection::Done(_) => None,
        };
        if let Some(target) = answer {
            *self = Detection::Done(target);
        }
    }

    /// The target to launch, once found.
    pub fn target(&self) -> Option<&Target> {
        match self {
            Detection::Done(target) => target.as_ref(),
            Detection::Pending(_) => None,
        }
    }
}

/// A launch in flight: the worker reports once the program has started (or failed to), and once
/// more if it then stops with an error.
#[derive(Debug)]
pub struct Launch {
    answer: Receiver<Result<(), OpenError>>,
}

impl Launch {
    /// Starts `target` on a worker thread and returns at once. The worker starts the process,
    /// reports it, and waits for it only to reap it; the UI never waits.
    pub fn start(target: &Target) -> Launch {
        let (tx, answer) = sync_channel(2);
        let (program, args) = (target.program, target.args);
        let spawned = std::thread::Builder::new()
            .name("dc-bt-open".to_owned())
            .spawn({
                let tx = tx.clone();
                move || run(program, args, &tx)
            });
        if let Err(e) = spawned {
            let _ = tx.send(Err(OpenError::Thread(e.to_string())));
        }
        Launch { answer }
    }

    /// The next thing the worker reported, if anything. Never blocks.
    pub fn poll(&self) -> Option<Result<(), OpenError>> {
        self.answer.try_recv().ok()
    }
}

/// Runs on the worker: start, report, reap.
fn run(
    program: &'static str,
    args: &'static [&'static str],
    tx: &std::sync::mpsc::SyncSender<Result<(), OpenError>>,
) {
    let mut command = if cfg!(windows) {
        Command::new(crate::browser::windows_program(program))
    } else {
        Command::new(program)
    };
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(e) => {
            let _ = tx.send(Err(OpenError::Start {
                program,
                reason: e.to_string(),
            }));
            return;
        }
    };
    let started = std::time::Instant::now();
    let _ = tx.send(Ok(()));
    // The panel stays open until the user closes it; this thread is only here so the process is
    // reaped. A non-zero exit soon after the start means it did not open what was asked for; a
    // later one is the user closing it, and is not reported.
    dc_api::ui_guard::may_block("waiting for the settings panel");
    match child.wait() {
        Ok(status) if !failed_to_open(status.success(), started.elapsed()) => {}
        Ok(status) => {
            let _ = tx.send(Err(OpenError::Exited {
                program,
                status: status.to_string(),
            }));
        }
        Err(e) => {
            let _ = tx.send(Err(OpenError::Exited {
                program,
                status: e.to_string(),
            }));
        }
    }
}

/// The app's side of the hand-off: whether the button exists, the launch in flight and the error
/// of the last one. Owned by [`AppCore`](crate::core::AppCore); every call returns at once.
#[derive(Debug)]
pub struct Handoff {
    detection: Detection,
    launch: Option<Launch>,
    /// The launch has said whether the program started. A later exit with an error is still
    /// taken in by [`Handoff::poll`], but nothing waits for it.
    started: bool,
    /// How many panels this hand-off has started.
    launches: u32,
    error: Option<OpenError>,
}

impl Handoff {
    /// A hand-off over `detection`.
    pub fn new(detection: Detection) -> Self {
        Self {
            detection,
            launch: None,
            started: false,
            launches: 0,
            error: None,
        }
    }

    /// Whether this system has a Bluetooth settings panel to open: the button is drawn only then.
    pub fn available(&self) -> bool {
        self.detection.target().is_some()
    }

    /// Whether a launch has not reported yet (the app asks for a frame soon to hear it).
    pub fn waiting(&self) -> bool {
        (self.launch.is_some() && !self.started) || matches!(self.detection, Detection::Pending(_))
    }

    /// Starts the panel (the button's click). A new attempt drops the last error. Does nothing
    /// when there is no target.
    pub fn open(&mut self) {
        // One panel at a time: a click while the last launch has not reported starts nothing.
        if self.launch.is_some() && !self.started {
            return;
        }
        self.error = None;
        self.started = false;
        if let Some(target) = self.detection.target() {
            self.launch = Some(Launch::start(target));
            self.launches = self.launches.saturating_add(1);
        }
    }

    /// Takes in what the workers reported; returns whether something changed to draw.
    pub fn poll(&mut self) -> bool {
        let was = self.available();
        self.detection.poll();
        let mut changed = was != self.available();
        if let Some(launch) = &self.launch {
            while let Some(answer) = launch.poll() {
                self.started = true;
                if let Err(error) = answer {
                    self.error = Some(error);
                    changed = true;
                }
            }
        }
        changed
    }

    /// How many panels have been started.
    pub fn launches(&self) -> u32 {
        self.launches
    }

    /// The sentence of the last failed attempt, until the next click.
    pub fn error_line(&self) -> Option<String> {
        self.error.as_ref().map(OpenError::line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // A late non-zero exit is the user closing the panel, not a failure to open it (review of
    // PR #124, minor 3).
    #[test]
    fn only_an_early_non_zero_exit_is_a_failure_to_open() {
        use std::time::Duration;
        assert!(failed_to_open(false, Duration::from_millis(300)));
        assert!(!failed_to_open(false, Duration::from_secs(60)));
        assert!(!failed_to_open(true, Duration::from_millis(300)));
    }

    #[cfg(unix)]
    #[test]
    fn a_file_without_an_execute_bit_is_not_a_program_on_the_path() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = std::env::temp_dir().join(format!("dc-bt-path-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a temp dir");
        let file = dir.join("panel");
        std::fs::write(&file, b"").expect("a file");
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).expect("mode");
        assert!(!on_path(dir.as_os_str(), "panel"));
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).expect("mode");
        assert!(on_path(dir.as_os_str(), "panel"));
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn a_click_while_a_launch_has_not_reported_starts_nothing_more() {
        let target = Target {
            program: "dc-no-such-panel",
            args: &[],
        };
        let mut handoff = Handoff::new(Detection::found(Some(target)));
        handoff.open();
        assert!(handoff.launch.is_some() && !handoff.started);
        handoff.open();
        assert_eq!(handoff.launches(), 1, "the second click started nothing");
    }

    fn only(names: &'static [&'static str]) -> impl Fn(&str) -> bool {
        move |p| names.contains(&p)
    }

    #[test]
    fn linux_gnome_opens_the_bluetooth_page_of_gnome_settings() {
        // derived-doc: docs/reviews/2026-12-01-ux-review.md P0-3 "Settings targets" (GNOME:
        // `gnome-control-center bluetooth`), read 2026-12-01.
        let t = pick(
            Os::Linux,
            Desktop::Other,
            only(&["gnome-control-center", "systemsettings"]),
        );
        assert_eq!(
            t,
            Some(Target {
                program: "gnome-control-center",
                args: &["bluetooth"]
            })
        );
    }

    #[test]
    fn linux_kde_opens_its_own_bluetooth_module_first() {
        // derived-doc: the same review, "KDE: `systemsettings kcm_bluetooth`".
        let t = pick(
            Os::Linux,
            Desktop::Kde,
            only(&["gnome-control-center", "systemsettings"]),
        )
        .expect("a target");
        assert_eq!(
            (t.program, t.args),
            ("systemsettings", &["kcm_bluetooth"][..])
        );
    }

    #[test]
    fn linux_falls_back_to_the_other_panel_and_otherwise_has_none() {
        // derived-doc: the same review, "If no target is found, hide the button."
        let kde_only = pick(Os::Linux, Desktop::Other, only(&["systemsettings"])).expect("kde");
        assert_eq!(kde_only.program, "systemsettings");
        assert_eq!(pick(Os::Linux, Desktop::Other, only(&[])), None);
        assert_eq!(pick(Os::Linux, Desktop::Kde, only(&["xdg-open"])), None);
    }

    #[test]
    fn windows_and_macos_always_have_their_target() {
        // derived-doc: the same review (`ms-settings:bluetooth`; macOS
        // `x-apple.systempreferences:com.apple.BluetoothSettings`) and design/mock/NOTES.md P0-3.
        let win = pick(Os::Windows, Desktop::Other, only(&[])).expect("windows");
        assert!(win.args.contains(&"ms-settings:bluetooth"), "{win:?}");
        // Windows in S mode has no `cmd` (Microsoft Learn, "Prepare to package a desktop
        // application", item 21, read 2026-12-25).
        assert_eq!(win.program, "rundll32.exe");
        let mac = pick(Os::MacOs, Desktop::Other, only(&[])).expect("macos");
        assert_eq!(mac.program, "open");
        assert_eq!(
            mac.args,
            &["x-apple.systempreferences:com.apple.BluetoothSettings"]
        );
    }

    #[test]
    fn the_desktop_comes_from_the_colon_separated_list() {
        assert_eq!(Desktop::from_xdg(Some(OsStr::new("KDE"))), Desktop::Kde);
        assert_eq!(
            Desktop::from_xdg(Some(OsStr::new("ubuntu:GNOME"))),
            Desktop::Other
        );
        assert_eq!(Desktop::from_xdg(None), Desktop::Other);
    }

    #[test]
    fn a_program_that_is_not_there_is_a_typed_honest_error() {
        // The worker really tries to start a program that cannot exist; nothing else runs.
        const GONE: Target = Target {
            program: "dc-no-such-bluetooth-panel",
            args: &[],
        };
        let launch = Launch::start(&GONE);
        let answer = loop {
            if let Some(a) = launch.poll() {
                break a;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        let error = answer.expect_err("cannot start");
        assert!(matches!(error, OpenError::Start { .. }), "{error:?}");
        assert!(
            error
                .line()
                .starts_with("Bluetooth settings did not open: dc-no-such-bluetooth-panel"),
            "{}",
            error.line()
        );
    }
}
