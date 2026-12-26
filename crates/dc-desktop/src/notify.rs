//! Notifications: low-battery alerts and the one-time "still running" notice.
//!
//! - Linux: `org.freedesktop.Notifications` on the session bus (`DbusNotifier`). A desktop with no
//!   such service is told apart from one that refused ([`DesktopError::NoService`]).
//! - Windows: a toast, through `notify-rust` (`ToastNotifier`), under the app's own name ([`app_id`]).
//! - macOS: `display notification`, run by `osascript` (`ScriptNotifier`). `notify-rust`'s macOS
//!   backend compiles Objective-C, which the Linux-hosted macOS check cannot build (rule D10), and
//!   the system's own API needs `unsafe` code.
//!
//! Whether the user turned notifications off for this app cannot be read on any of them (gap
//! G112): the system accepts the notice and may show nothing.

use crate::DesktopError;

pub mod app_id;

/// One notification: a bold first line and the line under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// The first line.
    pub summary: String,
    /// The line under it.
    pub body: String,
}

/// One way to show notifications. Each system has its own (see the module notes); tests use fakes.
pub trait Notifier: Send {
    /// Whether the desktop has a notification service.
    ///
    /// # Errors
    /// [`DesktopError::NoService`] when it has none, another [`DesktopError`] when it cannot tell.
    fn probe(&self) -> Result<(), DesktopError>;

    /// Shows `notice`.
    ///
    /// # Errors
    /// [`DesktopError`] when the service is missing or refused it.
    fn notify(&self, notice: &Notice) -> Result<(), DesktopError>;
}

/// A notifier that cannot work, and says why on every call (no session bus, for one).
#[cfg(target_os = "linux")]
pub(crate) struct Unavailable(pub(crate) DesktopError);

#[cfg(target_os = "linux")]
impl Notifier for Unavailable {
    fn probe(&self) -> Result<(), DesktopError> {
        Err(self.0.clone())
    }

    fn notify(&self, _notice: &Notice) -> Result<(), DesktopError> {
        Err(self.0.clone())
    }
}

#[cfg(target_os = "linux")]
pub use linux::DbusNotifier;
#[cfg(windows)]
pub use windows::ToastNotifier;

/// The program that runs the script on macOS.
pub const OSASCRIPT: &str = "/usr/bin/osascript";

/// macOS notifications: `AppleScript`'s `display notification` (Standard Additions), run by
/// [`OSASCRIPT`]. The text goes in as arguments, never into the script, so no name can change
/// what runs. Blocking: call it from the desktop thread.
#[derive(Debug, Clone, Default)]
pub struct ScriptNotifier;

impl ScriptNotifier {
    /// The arguments for `osascript` that show `notice`. A fixed first argument ends the
    /// program's options, so text that starts with `-` is never read as one.
    #[must_use]
    pub fn args(notice: &Notice) -> Vec<String> {
        [
            "-e",
            "on run argv",
            "-e",
            "display notification (item 3 of argv) with title (item 2 of argv)",
            "-e",
            "end run",
            "device-center",
        ]
        .iter()
        .map(|s| (*s).to_owned())
        .chain([notice.summary.clone(), notice.body.clone()])
        .collect()
    }
}

impl Notifier for ScriptNotifier {
    fn probe(&self) -> Result<(), DesktopError> {
        if std::path::Path::new(OSASCRIPT).is_file() {
            Ok(())
        } else {
            Err(DesktopError::NoService)
        }
    }

    fn notify(&self, notice: &Notice) -> Result<(), DesktopError> {
        let status = std::process::Command::new(OSASCRIPT)
            .args(Self::args(notice))
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()?;
        if status.success() {
            Ok(())
        } else {
            Err(DesktopError::Refused(format!(
                "osascript ended with {status}"
            )))
        }
    }
}

#[cfg(windows)]
mod windows {
    use std::path::PathBuf;

    use super::app_id::{self, WinAppIdKey};
    use super::{Notice, Notifier};
    use crate::DesktopError;

    /// Windows toasts through `notify-rust`. Blocking: call it from the desktop thread.
    #[derive(Debug, Clone, Default)]
    pub struct ToastNotifier {
        icon: Option<PathBuf>,
    }

    impl ToastNotifier {
        /// Toasts with the picture `icon`, if there is one.
        #[must_use]
        pub fn new(icon: Option<PathBuf>) -> Self {
            Self { icon }
        }

        /// The app's id once Windows knows it; `None` when it could not be told, for a toast under another name is
        /// better than none.
        fn id(&self) -> Option<&'static str> {
            match app_id::register(&WinAppIdKey, self.icon.as_deref()) {
                Ok(()) => Some(app_id::APP_ID),
                Err(error) => {
                    tracing::warn!(%error, "notifications cannot use the app's own name");
                    None
                }
            }
        }
    }

    impl Notifier for ToastNotifier {
        fn probe(&self) -> Result<(), DesktopError> {
            // Now, so Windows knows the name long before the first toast.
            let _ = self.id();
            // Windows 10 and later always have the toast service; whether this app's toasts are
            // turned off cannot be read (gap G112).
            Ok(())
        }

        fn notify(&self, notice: &Notice) -> Result<(), DesktopError> {
            let mut toast = notify_rust::Notification::new();
            toast.summary(&notice.summary).body(&notice.body);
            // Without one, `notify-rust` 4.19 sends it in PowerShell's name.
            if let Some(id) = self.id() {
                toast.app_id(id);
            }
            toast
                .show()
                .map(drop)
                .map_err(|e| DesktopError::Refused(e.to_string()))
        }
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::collections::HashMap;
    use std::time::Duration;

    use zbus::blocking::Connection;
    use zbus::zvariant::Value;

    use super::{Notice, Notifier};
    use crate::DesktopError;

    const NAME: &str = "org.freedesktop.Notifications";
    const PATH: &str = "/org/freedesktop/Notifications";
    /// A call to a service that hangs gives up after this.
    const TIMEOUT: Duration = Duration::from_secs(3);
    /// The app's name, as the notification shows it.
    const APP_NAME: &str = "Device Center";
    /// The icon the packages install.
    const ICON: &str = "device-center";

    /// `org.freedesktop.Notifications` on the session bus. Blocking: call it from a worker thread
    /// (the [`crate::service::Desktop`] thread), never from the UI thread.
    pub struct DbusNotifier {
        bus: Connection,
    }

    impl DbusNotifier {
        /// Connects to the session bus.
        ///
        /// # Errors
        /// [`DesktopError::NoBus`] when there is none.
        pub fn connect() -> Result<Self, DesktopError> {
            let bus = zbus::blocking::connection::Builder::session()
                .and_then(|b| b.method_timeout(TIMEOUT).build())
                .map_err(|e| DesktopError::NoBus(e.to_string()))?;
            Ok(Self { bus })
        }
    }

    fn error_of(error: &zbus::Error) -> DesktopError {
        if let zbus::Error::MethodError(name, _, _) = error
            && (name.as_str() == "org.freedesktop.DBus.Error.ServiceUnknown"
                || name.as_str() == "org.freedesktop.DBus.Error.NameHasNoOwner")
        {
            return DesktopError::NoService;
        }
        DesktopError::Refused(error.to_string())
    }

    impl Notifier for DbusNotifier {
        fn probe(&self) -> Result<(), DesktopError> {
            self.bus
                .call_method(Some(NAME), PATH, Some(NAME), "GetServerInformation", &())
                .map(drop)
                .map_err(|e| error_of(&e))
        }

        fn notify(&self, notice: &Notice) -> Result<(), DesktopError> {
            let actions: Vec<&str> = Vec::new();
            let hints: HashMap<&str, Value<'_>> = HashMap::new();
            // -1: the server's own time on screen.
            let body = (
                APP_NAME,
                0_u32,
                ICON,
                notice.summary.as_str(),
                notice.body.as_str(),
                actions,
                hints,
                -1_i32,
            );
            self.bus
                .call_method(Some(NAME), PATH, Some(NAME), "Notify", &body)
                .map(drop)
                .map_err(|e| error_of(&e))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_takes_the_text_as_arguments() {
        let notice = Notice {
            summary: "-Studio \"Cans\" battery is low".to_owned(),
            body: "10% left, read at 14:32.".to_owned(),
        };
        let args = ScriptNotifier::args(&notice);
        assert_eq!(args.len(), 9);
        assert_eq!(args[6], "device-center");
        assert_eq!(args[7], notice.summary);
        assert_eq!(args[8], notice.body);
        // The script is fixed: no text of the notice is in it.
        assert!(args[..6].iter().all(|a| !a.contains("Cans")));
    }
}
