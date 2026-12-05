//! Notifications: low-battery alerts and the one-time "still running" notice.
//!
//! Linux: `org.freedesktop.Notifications` on the session bus ([`DbusNotifier`]). A desktop with no
//! such service is told apart from one that refused ([`DesktopError::NoService`]). Whether the user
//! turned notifications off for this app cannot be read on Linux (gap G111): the service accepts
//! the call and shows nothing.

use crate::DesktopError;

/// One notification: a bold first line and the line under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// The first line.
    pub summary: String,
    /// The line under it.
    pub body: String,
}

/// One way to show notifications. The real one is [`DbusNotifier`]; tests use fakes.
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
pub(crate) struct Unavailable(pub(crate) DesktopError);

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
