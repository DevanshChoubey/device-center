//! The local connection between `dcx` and the running app.
//!
//! Only one program can hold a device's control channel. The app that runs listens on a Unix
//! socket in the user's own runtime directory (`place`), and `dcx` asks it instead of
//! Bluetooth. The messages, limits and shutdown order (`client`, `server`, `wire`) do not depend
//! on the system; only the listening end and the user check do. Only a
//! process of the same user can connect; both ends check that with the operating system. No
//! network port is opened (rule D6).
//!
//! What a client can ask for is the list in `wire::Call` and nothing else, through the same
//! [`DeviceManager`](crate::DeviceManager) calls as the app. Sensitive actions (rule A4) are not on it:
//! a program at the other end cannot prove that a person agreed.

#[cfg(unix)]
mod client;
#[cfg(unix)]
mod place;
#[cfg(unix)]
mod server;
#[cfg(all(test, unix))]
mod tests;
#[cfg(unix)]
mod wire;

#[cfg(not(unix))]
mod absent;

#[cfg(not(unix))]
pub use absent::{Client, Listener, claim};
#[cfg(unix)]
pub use client::Client;
#[cfg(unix)]
pub use place::{Listener, claim, claim_in};

/// Asks the app to bring its window to the front. The app sends on the channel once the window is
/// there; whoever asked stops waiting after a short time.
pub type Show = std::sync::Arc<dyn Fn(tokio::sync::oneshot::Sender<()>) + Send + Sync>;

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
