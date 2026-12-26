//! Opening a program, a file or an address for an action. No shell is ever between: a program and what it is started with
//! are handed to the system as separate values.
//!
//! The person's own system opens files and addresses (`xdg-open`, `open`, or Windows' own handler), each as one value. A batch
//! file of Windows is refused: its lines and arguments are read by a command line. Nothing here logs what is opened.

use std::ffi::{OsStr, OsString};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use crate::DesktopError;
use crate::sandbox::{FLATPAK_INFO, in_flatpak};

/// What to open.
#[derive(Clone, PartialEq, Eq)]
pub enum Target {
    /// An installed program, by the id of its entry ([`crate::programs`]).
    Installed(String),
    /// A program, by its name or path, with what it is started with.
    Program(String, Vec<String>),
    /// A file, by its full path.
    File(String),
    /// An address.
    Address(String),
}

/// Why it was not opened. Never what.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum OpenError {
    /// There is no such program or file.
    #[error("there is no such program or file")]
    NotFound,
    /// The person may not start it.
    #[error("the system does not allow it")]
    NotAllowed,
    /// It is a batch file.
    #[error("a command line would read it")]
    CommandLine,
    /// The app runs in a sandbox, where the programs of the computer are out of reach.
    #[error("the app runs in a sandbox")]
    Sandbox,
    /// Something else.
    #[error("the system could not open it")]
    Failed,
}

impl From<std::io::Error> for OpenError {
    fn from(error: std::io::Error) -> Self {
        if error.kind() == ErrorKind::NotFound {
            Self::NotFound
        } else if error.kind() == ErrorKind::PermissionDenied {
            Self::NotAllowed
        } else {
            tracing::debug!(kind = ?error.kind(), "an action did not open anything");
            Self::Failed
        }
    }
}

/// How long the system's own opener may take to say that it failed. One that still runs then has done its work: some stay
/// until the window is closed.
const LIMIT: Duration = Duration::from_secs(5);
const LOOK: Duration = Duration::from_millis(50);

/// A program with its arguments, before it is started.
#[derive(PartialEq, Eq)]
pub(crate) struct Call {
    pub(crate) program: OsString,
    pub(crate) args: Vec<OsString>,
    /// It is the system's opener: it ends soon, and says whether it worked.
    pub(crate) opener: bool,
    /// Where it is started; `None` for the person's own folder.
    pub(crate) folder: Option<PathBuf>,
}

fn read_by_a_command_line(path: &str) -> bool {
    let end = Path::new(path.trim_end_matches([' ', '.'])).extension();
    let end = end.and_then(OsStr::to_str).unwrap_or_default();
    ["bat", "cmd"].iter().any(|e| end.eq_ignore_ascii_case(e))
}

pub(crate) fn opener(what: &str) -> Call {
    if cfg!(windows) {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        Call {
            program: Path::new(&root).join("System32\\rundll32.exe").into(),
            args: vec!["url.dll,FileProtocolHandler".into(), what.into()],
            opener: true,
            folder: None,
        }
    } else {
        let program = if cfg!(target_os = "macos") {
            "/usr/bin/open"
        } else {
            "xdg-open"
        };
        Call {
            program: program.into(),
            args: vec![what.into()],
            opener: true,
            folder: None,
        }
    }
}

fn call(target: &Target) -> Result<Call, OpenError> {
    match target {
        Target::Program(path, _) | Target::File(path) if read_by_a_command_line(path) => {
            Err(OpenError::CommandLine)
        }
        Target::Installed(id) => crate::programs::call(id),
        // Only the programs of the sandbox could be started, and they are none of the person's.
        Target::Program(..) if in_flatpak(Path::new(FLATPAK_INFO)) => Err(OpenError::Sandbox),
        Target::Program(program, args) => {
            // An app of a Mac is a folder, which only the system's opener starts.
            let bundle = Path::new(program)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("app"));
            let own = args.iter().map(OsString::from);
            Ok(if cfg!(target_os = "macos") && bundle {
                let before = ["-a", program, "--args"].map(OsString::from);
                Call {
                    program: "/usr/bin/open".into(),
                    args: before.into_iter().chain(own).collect(),
                    opener: true,
                    folder: None,
                }
            } else {
                Call {
                    program: program.into(),
                    args: own.collect(),
                    opener: false,
                    folder: None,
                }
            })
        }
        Target::File(path) => {
            // A path that is whole is never taken for an option.
            if !Path::new(path).is_absolute() {
                return Err(OpenError::NotFound);
            }
            std::fs::metadata(path)?;
            Ok(opener(path))
        }
        Target::Address(address) => {
            let lower = address.to_ascii_lowercase();
            let known = ["https://", "http://", "mailto:"];
            if known.iter().any(|s| lower.starts_with(s)) {
                Ok(opener(address))
            } else {
                Err(OpenError::NotAllowed)
            }
        }
    }
}

fn command(call: &Call) -> Command {
    let mut command = Command::new(&call.program);
    command
        .args(&call.args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let folder = call.folder.clone().or_else(std::env::home_dir);
    if let Some(folder) = folder.filter(|f| f.is_dir()) {
        command.current_dir(folder);
    }
    #[cfg(unix)]
    {
        // It lives on when this app is ended from a terminal.
        use std::os::unix::process::CommandExt as _;
        command.process_group(0);
    }
    command
}

/// Whether a path is on another computer. Windows signs in there with the person's name as soon as it looks, so a path from a
/// file is not looked at.
#[must_use]
pub fn is_on_a_network(path: &str) -> bool {
    let is_slash = |c: char| c == '/' || c == '\\';
    let mut signs = path.trim_start().chars();
    // `\\server\x`, `\\?\UNC\server\x` and `\\.\UNC\server\x` start with two, in any mix; `\??\UNC\server\x` with one. Paths of this
    // computer can be written like that too, and are not looked at either.
    signs.next().is_some_and(is_slash) && signs.next().is_some_and(|c| is_slash(c) || c == '?')
}

/// The ends of files that a system runs when they are opened, on any system: a list of actions can come from another.
const RUN: &[&str] = &[
    "action",
    "app",
    "appimage",
    "appinstaller",
    "applescript",
    "application",
    "appref-ms",
    "appx",
    "appxbundle",
    "bash",
    "bat",
    "chm",
    "cmd",
    "com",
    "command",
    "cpl",
    "csh",
    "deb",
    "desktop",
    "diagcab",
    "exe",
    "fileloc",
    "flatpakref",
    "flatpakrepo",
    "gadget",
    "hta",
    "inetloc",
    "inf",
    "jar",
    "jnlp",
    "js",
    "jse",
    "ksh",
    "lnk",
    "mobileconfig",
    "msc",
    "msi",
    "msix",
    "msixbundle",
    "msp",
    "mst",
    "pif",
    "pkg",
    "pl",
    "ps1",
    "psc1",
    "psm1",
    "py",
    "pyw",
    "pyz",
    "rb",
    "reg",
    "rpm",
    "run",
    "scf",
    "scpt",
    "scr",
    "settingcontent-ms",
    "sh",
    "snap",
    "terminal",
    "tool",
    "url",
    "vb",
    "vbe",
    "vbs",
    "webloc",
    "workflow",
    "ws",
    "wsc",
    "wsf",
    "wsh",
    "xbap",
    "zsh",
];

/// Whether a file is a program by its name. Nothing is looked at.
#[must_use]
pub fn is_a_program(path: &str) -> bool {
    // Windows leaves these out at the end.
    let name = path.trim_end_matches([' ', '.']);
    let name = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let end = name.rsplit_once('.').map(|(_, end)| end);
    end.is_some_and(|end| RUN.iter().any(|r| end.eq_ignore_ascii_case(r)))
}

/// Whether opening a file can run it: by its name, or because the person may run it. A path on another computer is not looked
/// at. It reads the disk: not for the UI thread.
#[must_use]
pub fn may_run(path: &str) -> bool {
    is_a_program(path) || (!is_on_a_network(path) && has_the_right(Path::new(path)))
}

#[cfg(unix)]
fn has_the_right(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt as _;
    let about = std::fs::metadata(path);
    about.is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn has_the_right(_: &Path) -> bool {
    false
}

/// Whether there is a program of this name or path, as far as that can be told without starting it. One on another computer is
/// not looked for, and not called missing. It reads folders: not for the UI thread.
#[must_use]
pub fn is_there(program: &str) -> bool {
    if is_on_a_network(program) {
        return true;
    }
    let path = Path::new(program);
    if path.components().count() > 1 {
        return path.exists();
    }
    let ends: &[&str] = if cfg!(windows) { &["", ".exe"] } else { &[""] };
    let folders = std::env::var_os("PATH").unwrap_or_default();
    let has = |folder: &Path| {
        let mut files = ends.iter().map(|e| folder.join(format!("{program}{e}")));
        files.any(|f| f.is_file())
    };
    !program.is_empty() && std::env::split_paths(&folders).any(|f| has(&f))
}

/// Whether this system's own window for choosing a file can be used here.
pub const CAN_CHOOSE: bool = cfg!(target_os = "linux");

/// Has the person choose a file in the desktop's own window, for as long as they take. `None`: closed without one.
///
/// # Errors
/// [`DesktopError`] when there is no such window.
pub fn choose_file() -> Result<Option<PathBuf>, DesktopError> {
    #[cfg(target_os = "linux")]
    return crate::soundfix::picker::choose_file("Choose the file to open");
    #[cfg(not(target_os = "linux"))]
    Err(DesktopError::NotOnThisSystem)
}

/// Opens `target`. For the system's opener it can take some seconds: not for the UI thread.
///
/// # Errors
/// [`OpenError`]. That a program was started does not say that its window came up.
pub fn open(target: &Target) -> Result<(), OpenError> {
    let call = call(target)?;
    let mut child = command(&call).spawn()?;
    if call.opener {
        let began = Instant::now();
        while began.elapsed() < LIMIT {
            match child.try_wait()? {
                Some(status) if status.success() => return Ok(()),
                Some(_) => return Err(OpenError::Failed),
                None => std::thread::sleep(LOOK),
            }
        }
    }
    reap(child);
    Ok(())
}

/// Waits for its end on a thread, so that it does not stay as a zombie.
fn reap(mut child: Child) {
    let thread = std::thread::Builder::new().name("dc-action-end".to_owned());
    // Without a thread it is reaped when the app ends.
    let _thread = thread.spawn(move || child.wait());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(name: &str, args: &[&str]) -> Target {
        Target::Program(
            name.to_owned(),
            args.iter().map(|a| (*a).to_owned()).collect(),
        )
    }

    #[test]
    fn a_program_gets_its_arguments_as_they_are() {
        let args = ["a b", "; rm -rf ~", "$(x)", "%PATH%", "\"", "--", ""];
        let call = call(&program("nautilus", &args)).ok().unwrap();
        let command = command(&call);
        assert_eq!(command.get_program(), "nautilus");
        assert_eq!(command.get_args().collect::<Vec<_>>(), args);
    }

    #[test]
    fn a_batch_file_is_refused() {
        for name in ["C:\\a.bat", "C:\\a.CMD", "C:\\a.bat. ", "a.cmd"] {
            assert_eq!(open(&program(name, &["x"])), Err(OpenError::CommandLine));
            let file = Target::File(name.to_owned());
            assert_eq!(open(&file), Err(OpenError::CommandLine));
        }
    }

    #[test]
    fn an_address_or_a_file_can_never_be_an_option_of_the_opener() {
        for wrong in ["--help", "file:///etc/passwd", "javascript:x", ""] {
            let address = Target::Address(wrong.to_owned());
            assert_eq!(open(&address), Err(OpenError::NotAllowed), "{wrong}");
        }
        for wrong in ["--help", "a.txt", ""] {
            let file = Target::File(wrong.to_owned());
            assert_eq!(open(&file), Err(OpenError::NotFound), "{wrong}");
        }
        let address = "https://example.org/?a=1&b=$(x)";
        let call = call(&Target::Address(address.to_owned())).ok().unwrap();
        assert_eq!(call.args.last().unwrap(), address);
    }

    #[test]
    fn what_is_not_there_is_said() {
        assert!(!is_there("no-such-program-of-device-center") && !is_there(""));
        assert!(is_there(std::env::current_exe().unwrap().to_str().unwrap()));
        #[cfg(unix)]
        assert!(is_there("touch"));
        let missing = program("no-such-program-of-device-center", &[]);
        assert_eq!(open(&missing), Err(OpenError::NotFound));
    }

    /// On Windows a look at such a path signs in at that computer.
    #[test]
    fn a_path_on_another_computer_is_not_looked_at() {
        for path in [
            "\\\\server\\x.exe",
            "//server/x",
            "\\/server\\x",
            "\\\\?\\UNC\\server\\x",
        ] {
            assert!(is_on_a_network(path) && is_there(path), "{path}");
        }
        for path in [
            "\\??\\UNC\\server\\x",
            "//./UNC/server/x",
            "\\/?/UNC/server/x",
            "/??/UNC/x",
            " \\\\server\\x",
        ] {
            assert!(is_on_a_network(path) && is_there(path), "{path}");
        }
        assert!(!is_on_a_network("/srv/x") && !is_on_a_network("C:\\x") && !is_on_a_network(""));
    }

    #[cfg(unix)]
    #[test]
    fn a_file_with_the_right_to_run_is_a_program() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tool");
        std::fs::write(&path, "x").unwrap();
        let name = path.to_str().unwrap();
        assert!(!may_run(name) && !may_run(dir.path().to_str().unwrap()));
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert!(may_run(name) && !may_run("/no/such/file"));
        // Here this is the same file. On Windows such a path is one on another computer, and nobody looks at it.
        assert!(!may_run(&format!("/{name}")));
    }

    // No shell: the signs reach the program as they are, and nothing else is run.
    #[cfg(unix)]
    #[test]
    fn a_started_program_is_the_one_that_was_asked_for() {
        let dir = tempfile::tempdir().unwrap();
        let made = dir.path().join("a; touch b");
        let made = made.to_str().unwrap();
        assert_eq!(open(&program("touch", &[made])), Ok(()));
        let began = Instant::now();
        while !Path::new(made).exists() && began.elapsed() < Duration::from_mins(2) {
            std::thread::sleep(LOOK);
        }
        let names = std::fs::read_dir(dir.path()).unwrap();
        let names: Vec<_> = names.map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names, ["a; touch b"]);
    }
}
