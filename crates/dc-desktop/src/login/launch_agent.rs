//! Open at login on macOS: a per-user `LaunchAgent` (launchd.plist(5)), which launchd starts at
//! the next login with `RunAtLoad`.
//!
//! The switch shows what the file says. `Disabled` set to true (a documented launchd.plist key)
//! is [`LoginState::Blocked`]. The Login Items switch in macOS 13's System Settings is kept by the
//! system, not in the file, and cannot be read here (gap G112).

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use super::{LoginItem, LoginState, TRAY_ARG, write_whole};
use crate::DesktopError;

/// The agent's label, and its file's name without `.plist`: the bundle identifier
/// (`packaging/macos/Info.plist`).
pub const LAUNCH_AGENT_LABEL: &str = "io.github.devanshchoubey.device-center";

/// `$HOME/Library/LaunchAgents`, or `None` when `home` is not an absolute path.
#[must_use]
pub fn launch_agents_dir(home: Option<&OsStr>) -> Option<PathBuf> {
    home.map(PathBuf::from)
        .filter(|h| h.is_absolute())
        .map(|h| h.join("Library").join("LaunchAgents"))
}

/// A `LaunchAgent` in `dir` that runs `program`.
#[derive(Debug, Clone)]
pub struct LaunchAgent {
    dir: PathBuf,
    program: PathBuf,
}

impl LaunchAgent {
    /// The agent for `program` in the folder `dir`. Nothing is read or written yet.
    #[must_use]
    pub fn new(dir: PathBuf, program: PathBuf) -> Self {
        Self { dir, program }
    }

    fn path(&self) -> PathBuf {
        self.dir.join(format!("{LAUNCH_AGENT_LABEL}.plist"))
    }

    /// The file's text.
    ///
    /// # Errors
    /// [`DesktopError::Io`] when the program's path is not UTF-8.
    pub fn plist(&self) -> Result<String, DesktopError> {
        let program = xml_text(&self.program)?;
        Ok(format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
             \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
             <plist version=\"1.0\">\n<dict>\n\
             \t<key>Label</key>\n\t<string>{LAUNCH_AGENT_LABEL}</string>\n\
             \t<key>ProgramArguments</key>\n\t<array>\n\
             \t\t<string>{program}</string>\n\t\t<string>{TRAY_ARG}</string>\n\t</array>\n\
             \t<key>RunAtLoad</key>\n\t<true/>\n\
             </dict>\n</plist>\n"
        ))
    }
}

impl LoginItem for LaunchAgent {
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
            let text = self.plist()?;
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

/// `Disabled` followed by `<true/>` turns the agent off; anything else leaves it on.
fn state_of(text: &str) -> LoginState {
    let disabled = text
        .split("<key>Disabled</key>")
        .nth(1)
        .is_some_and(|rest| rest.trim_start().starts_with("<true/>"));
    if disabled {
        LoginState::Blocked
    } else {
        LoginState::On
    }
}

/// The path as XML text: `&`, `<` and `>` escaped.
fn xml_text(path: &Path) -> Result<String, DesktopError> {
    let Some(text) = path.to_str() else {
        return Err(DesktopError::Io(
            "the program's path is not UTF-8".to_owned(),
        ));
    };
    Ok(text
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;"))
}
