//! Open at login: an XDG autostart entry (Linux), a `Run` key value (Windows,
//! [`RunKeyLogin`]) or a `LaunchAgent` (macOS, [`LaunchAgent`]).
//!
//! The switch shows what the system reports, read back from the file after every change: a change
//! counts only once the read-back agrees (rule A5's spirit for the operating system). The entry
//! starts the app with [`TRAY_ARG`], in the tray with no window.
//!
//! "Turned off in your system's startup settings": desktops turn an entry off without deleting it,
//! with `Hidden=true` (the XDG Autostart spec) or `X-GNOME-Autostart-enabled=false` (GNOME's
//! startup settings). Then the app changes nothing and says so ([`LoginState::Blocked`]).
//!
//! Nothing here reads the environment or the running executable: the caller gives the folder and
//! the program (so tests use temp dirs, and never the user's `~/.config/autostart`).

use std::ffi::OsStr;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::DesktopError;

mod launch_agent;
mod run_key;

pub use launch_agent::{LAUNCH_AGENT_LABEL, LaunchAgent, launch_agents_dir};
#[cfg(windows)]
pub use run_key::WinRunKey;
pub use run_key::{RUN_KEY_PATH, RUN_VALUE, RunKey, RunKeyLogin, run_command};

/// The argument that starts the app in the tray, with no window.
pub const TRAY_ARG: &str = "--tray";

/// The entry's file name in the autostart folder.
pub const AUTOSTART_FILE: &str = "device-center.desktop";

/// Whether the app opens at login, as the system reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginState {
    /// The entry is there and turned on.
    On,
    /// There is no entry.
    Off,
    /// The entry is there and the system's startup settings turned it off.
    Blocked,
}

/// One way to open the app at login. The real one is [`XdgAutostart`]; tests use fakes.
pub trait LoginItem: Send {
    /// What the system reports now.
    ///
    /// # Errors
    /// [`DesktopError`] when it cannot be read.
    fn read(&self) -> Result<LoginState, DesktopError>;

    /// Turns opening at login on or off. The caller reads it back to know what happened.
    ///
    /// # Errors
    /// [`DesktopError::Blocked`] when the system's startup settings turned it off, or another
    /// [`DesktopError`] when the change cannot be made.
    fn set(&self, on: bool) -> Result<(), DesktopError>;
}

/// The XDG autostart folder: `$XDG_CONFIG_HOME/autostart`, or `$HOME/.config/autostart`. The
/// caller passes the two variables; a relative value is ignored, as the XDG Base Directory spec
/// says. `None` when neither gives an absolute path.
#[must_use]
pub fn autostart_dir(config_home: Option<&OsStr>, home: Option<&OsStr>) -> Option<PathBuf> {
    let absolute = |v: Option<&OsStr>| v.map(PathBuf::from).filter(|p| p.is_absolute());
    absolute(config_home)
        .or_else(|| absolute(home).map(|h| h.join(".config")))
        .map(|c| c.join("autostart"))
}

/// An autostart entry in `dir` that runs `program`.
#[derive(Debug, Clone)]
pub struct XdgAutostart {
    dir: PathBuf,
    program: PathBuf,
}

impl XdgAutostart {
    /// The entry for `program` in the autostart folder `dir`. Nothing is read or written yet.
    #[must_use]
    pub fn new(dir: PathBuf, program: PathBuf) -> Self {
        Self { dir, program }
    }

    fn path(&self) -> PathBuf {
        self.dir.join(AUTOSTART_FILE)
    }

    /// The file's text.
    ///
    /// # Errors
    /// [`DesktopError::Io`] when the program's path cannot be written in an `Exec` key (it is not
    /// UTF-8, or has a line break in it).
    pub fn entry(&self) -> Result<String, DesktopError> {
        let exec = exec_arg(&self.program)?;
        Ok(format!(
            "[Desktop Entry]\nType=Application\nName=Device Center\n\
             Comment=Starts Device Center in the tray, with no window\n\
             Exec={exec} {TRAY_ARG}\nIcon=device-center\nTerminal=false\n\
             X-GNOME-Autostart-enabled=true\n"
        ))
    }
}

impl LoginItem for XdgAutostart {
    fn read(&self) -> Result<LoginState, DesktopError> {
        match std::fs::read_to_string(self.path()) {
            Ok(text) => Ok(state_of(&text)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(LoginState::Off),
            Err(e) => Err(e.into()),
        }
    }

    fn set(&self, on: bool) -> Result<(), DesktopError> {
        match self.read()? {
            LoginState::Blocked => return Err(DesktopError::Blocked),
            LoginState::On | LoginState::Off => {}
        }
        if on {
            let text = self.entry()?;
            std::fs::create_dir_all(&self.dir)?;
            write_whole(&self.path(), &text)
        } else {
            match std::fs::remove_file(self.path()) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(e.into()),
            }
        }
    }
}

/// Writes the file next to its place and renames it in, so a reader never sees half of it.
fn write_whole(path: &Path, text: &str) -> Result<(), DesktopError> {
    let mut temp = path.as_os_str().to_owned();
    temp.push(".new");
    let temp = PathBuf::from(temp);
    let mut file = std::fs::File::create(&temp)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// How the entry's keys turn it on or off. Only the `[Desktop Entry]` group counts.
fn state_of(text: &str) -> LoginState {
    let mut in_entry = false;
    let mut off = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match (key.trim(), value.trim()) {
            ("Hidden", "true") | ("X-GNOME-Autostart-enabled", "false") => off = true,
            _ => {}
        }
    }
    if off {
        LoginState::Blocked
    } else {
        LoginState::On
    }
}

/// The characters that make an `Exec` argument need quotes (Desktop Entry spec, "The Exec key").
const RESERVED: &[char] = &[
    ' ', '\t', '"', '\'', '\\', '>', '<', '~', '|', '&', ';', '$', '*', '?', '#', '(', ')', '`',
];

/// The program as the first word of an `Exec` key: quoted when it has a reserved character, as
/// the Desktop Entry spec ("The Exec key") says, then escaped as a string value (a backslash is
/// written twice), and `%` doubled so it is no field code.
fn exec_arg(program: &Path) -> Result<String, DesktopError> {
    let Some(text) = program.to_str() else {
        return Err(DesktopError::Io(
            "the program's path is not UTF-8".to_owned(),
        ));
    };
    if text.contains(['\n', '\r']) {
        return Err(DesktopError::Io(
            "the program's path has a line break".to_owned(),
        ));
    }
    let arg = if text.contains(RESERVED) {
        let mut quoted = String::from("\"");
        for c in text.chars() {
            if matches!(c, '"' | '`' | '$' | '\\') {
                quoted.push('\\');
            }
            quoted.push(c);
        }
        quoted.push('"');
        quoted
    } else {
        text.to_owned()
    };
    Ok(arg.replace('\\', "\\\\").replace('%', "%%"))
}

/// What the app reads from its environment for [`for_this_system`]; nothing here reads it.
#[derive(Debug, Clone, Default)]
pub struct LoginEnv {
    /// The program to start: the running executable, or an `AppImage`'s own file.
    pub program: Option<PathBuf>,
    /// `$XDG_CONFIG_HOME` (Linux).
    pub xdg_config_home: Option<std::ffi::OsString>,
    /// `$HOME` (Linux, macOS).
    pub home: Option<std::ffi::OsString>,
    /// Whether the app runs in a Flatpak sandbox ([`crate::sandbox::in_flatpak`]).
    pub sandboxed: bool,
}

/// This system's way to open at login: an XDG autostart entry (Linux), the `Run` key (Windows),
/// a `LaunchAgent` (macOS). `None` when the program or the folder is not known, and where the system
/// would never read the entry: in a Flatpak sandbox, whose autostart folder is its own, and in a
/// Windows app package, whose writes to the registry are.
#[must_use]
pub fn for_this_system(env: &LoginEnv) -> Option<Box<dyn LoginItem>> {
    if env.sandboxed {
        return None;
    }
    let program = env.program.clone()?;
    if crate::sandbox::in_app_package(&program) {
        return None;
    }
    #[cfg(windows)]
    {
        Some(Box::new(RunKeyLogin::new(WinRunKey, program)))
    }
    #[cfg(target_os = "macos")]
    {
        let dir = launch_agents_dir(env.home.as_deref())?;
        Some(Box::new(LaunchAgent::new(dir, program)))
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let dir = autostart_dir(env.xdg_config_home.as_deref(), env.home.as_deref())?;
        Some(Box::new(XdgAutostart::new(dir, program)))
    }
}

#[cfg(test)]
mod tests;
