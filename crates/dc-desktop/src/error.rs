/// Why a desktop part did not work. The text never carries a device name or address.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DesktopError {
    /// This system has no backend for it (a build for a system the app does not ship for, or an
    /// app run that started none, such as a replay).
    #[error("not on this system yet")]
    NotOnThisSystem,
    /// There is no desktop session bus to talk to.
    #[error("no desktop session bus: {0}")]
    NoBus(String),
    /// The desktop has no service for it (no notification service, no tray host).
    #[error("the desktop has no service for this")]
    NoService,
    /// The service answered with an error, or did not answer in time.
    #[error("the desktop did not accept it: {0}")]
    Refused(String),
    /// Open at login is turned off in the system's own startup settings.
    #[error("turned off in the system's startup settings")]
    Blocked,
    /// A file could not be read or written.
    #[error("file error: {0}")]
    Io(String),
}

impl From<std::io::Error> for DesktopError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error.kind().to_string())
    }
}
