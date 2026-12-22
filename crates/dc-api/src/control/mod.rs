//! The local connection between `dcx` and the running app.
//!
//! Only one program can hold a device's control channel. The app that runs listens, on a Unix
//! socket in the user's own runtime directory (`place`) or on Windows a named pipe only this
//! logon session may open (`pipe`), and `dcx` asks it instead of Bluetooth. The messages, limits and shutdown order (`client`, `server`, `wire`) do not depend
//! on the system; only the listening end and the user check do. Only a
//! process of the same user can connect; both ends check that with the operating system. No
//! network port is opened (rule D6).
//!
//! What a client can ask for is the list in `wire::Call` and nothing else, through the same
//! [`DeviceManager`](crate::DeviceManager) calls as the app. Sensitive actions (rule A4) are not on it:
//! a program at the other end cannot prove that a person agreed.

#[cfg(any(unix, windows))]
mod client;
#[cfg(any(windows, test))]
mod opening;
#[cfg(windows)]
mod pipe;
#[cfg(all(test, windows))]
mod pipe_tests;
#[cfg(unix)]
mod place;
#[cfg(any(unix, windows))]
mod server;
#[cfg(all(test, unix))]
mod tests;
#[cfg(any(unix, windows))]
mod wire;

#[cfg(not(any(unix, windows)))]
mod absent;

#[cfg(not(any(unix, windows)))]
pub use absent::{Client, Listener, claim};
#[cfg(any(unix, windows))]
pub use client::Client;
#[cfg(windows)]
pub use pipe::{Listener, claim};
#[cfg(unix)]
pub(crate) use place::base;
#[cfg(target_os = "linux")]
pub(crate) use place::{DIR, SOCKET};
#[cfg(unix)]
pub use place::{Listener, claim, claim_in};

/// Asks the app to bring its window to the front. The app sends on the channel once the window is
/// there; whoever asked stops waiting after a short time.
pub type Show = std::sync::Arc<dyn Fn(tokio::sync::oneshot::Sender<()>) + Send + Sync>;

/// The headphones the app kept as last connected through it, from before this run (its settings
/// file). The app's answer to `dcx shortcut connect` is
/// [`last_headphones`](crate::last_headphones) of the manager's
/// [`last_connected`](crate::DeviceManager::last_connected) and this: the choice its own Connect
/// key makes.
pub type Kept = std::sync::Arc<dyn Fn() -> Option<dc_core::DeviceId> + Send + Sync>;

/// Asking a running app failed. `dcx` then reports it and does not go around the app.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ControlError {
    /// The app does not answer.
    #[error("Device Center is running but does not answer. Close it and try again.")]
    NotAnswering,
    /// The app is another version, which speaks another language.
    #[error(
        "Device Center {app} is running, but this is version {}. Close the app, then open the \
         new version or try again.",
        env!("CARGO_PKG_VERSION")
    )]
    OtherVersion {
        /// The app's version.
        app: String,
    },
    /// The socket belongs to another user, or others can write to it.
    #[error("The connection to Device Center is not safe to use: {0}.")]
    Unsafe(String),
}

/// What came of asking to be the one running app.
#[derive(Debug)]
pub enum Claim {
    /// This is the only running app; `dcx` can be answered with the listener.
    Only(Listener),
    /// Another app is running.
    AnotherRuns,
    /// There is no safe place to listen, so `dcx` cannot reach this app; why.
    NoPlace(String),
}
