//! Open at login on Windows: a value under the user's `Run` key
//! (`HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run`, "Run and `RunOnce` Registry
//! Keys", Microsoft Learn), which Windows runs at sign-in.
//!
//! The switch shows whether the value is there. Task Manager's Startup tab can turn an entry off
//! without removing it; where it keeps that is not documented, so it is not read (gap G112).

use std::path::{Path, PathBuf};

use super::{LoginItem, LoginState, TRAY_ARG};
use crate::DesktopError;

/// The key, under `HKEY_CURRENT_USER`.
pub const RUN_KEY_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// The value's name.
pub const RUN_VALUE: &str = "Device Center";

/// The app's value under the `Run` key. The real one is `WinRunKey` (Windows); tests use fakes.
pub trait RunKey: Send {
    /// The value's text, or `None` when there is none.
    ///
    /// # Errors
    /// [`DesktopError::Io`] when the key cannot be read.
    fn get(&self) -> Result<Option<String>, DesktopError>;

    /// Writes the value.
    ///
    /// # Errors
    /// [`DesktopError::Io`] when the key cannot be written.
    fn put(&self, command: &str) -> Result<(), DesktopError>;

    /// Removes the value; one that is not there is no error.
    ///
    /// # Errors
    /// [`DesktopError::Io`] when the key cannot be written.
    fn delete(&self) -> Result<(), DesktopError>;
}

/// Open at login through `key`, starting `program`.
#[derive(Debug, Clone)]
pub struct RunKeyLogin<K> {
    key: K,
    program: PathBuf,
}

impl<K: RunKey> RunKeyLogin<K> {
    /// Open at login for `program`, through `key`. Nothing is read or written yet.
    #[must_use]
    pub fn new(key: K, program: PathBuf) -> Self {
        Self { key, program }
    }
}

/// The value's text: the program in quotes (a path with a space would otherwise be cut), then
/// [`TRAY_ARG`].
///
/// # Errors
/// [`DesktopError::Io`] when the path is not UTF-8 or holds a `"` or a line break.
pub fn run_command(program: &Path) -> Result<String, DesktopError> {
    let Some(text) = program.to_str() else {
        return Err(DesktopError::Io(
            "the program's path is not UTF-8".to_owned(),
        ));
    };
    if text.contains(['"', '\n', '\r']) {
        return Err(DesktopError::Io(
            "the program's path cannot be quoted".to_owned(),
        ));
    }
    Ok(format!("\"{text}\" {TRAY_ARG}"))
}

impl<K: RunKey> LoginItem for RunKeyLogin<K> {
    fn read(&self) -> Result<LoginState, DesktopError> {
        Ok(match self.key.get()? {
            Some(_) => LoginState::On,
            None => LoginState::Off,
        })
    }

    fn set(&self, on: bool) -> Result<(), DesktopError> {
        if on {
            self.key.put(&run_command(&self.program)?)
        } else {
            self.key.delete()
        }
    }
}

#[cfg(windows)]
pub use windows::WinRunKey;

#[cfg(windows)]
mod windows {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE};

    use super::{RUN_KEY_PATH, RUN_VALUE, RunKey};
    use crate::DesktopError;

    /// The real `Run` key of the signed-in user.
    #[derive(Debug, Clone, Copy, Default)]
    pub struct WinRunKey;

    fn key(flags: u32) -> std::io::Result<RegKey> {
        RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(RUN_KEY_PATH, flags)
    }

    impl RunKey for WinRunKey {
        fn get(&self) -> Result<Option<String>, DesktopError> {
            match key(KEY_QUERY_VALUE).and_then(|k| k.get_value::<String, _>(RUN_VALUE)) {
                Ok(value) => Ok(Some(value)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(e.into()),
            }
        }

        fn put(&self, command: &str) -> Result<(), DesktopError> {
            let (run, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN_KEY_PATH)?;
            run.set_value(RUN_VALUE, &command)?;
            Ok(())
        }

        fn delete(&self) -> Result<(), DesktopError> {
            match key(KEY_SET_VALUE).and_then(|k| k.delete_value(RUN_VALUE)) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(e.into()),
            }
        }
    }
}
