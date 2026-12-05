//! The local connection between `dcx` and the running app.
//!
//! Only one program can hold a device's control channel. The app that runs listens on a Unix
//! socket in the user's own runtime directory, and `dcx` asks it instead of Bluetooth. Only a
//! process of the same user can connect; both ends check that with the operating system. No
//! network port is opened (rule D6).
//!
//! What a client can ask for is the list in `wire::Call` and nothing else, through the same
//! [`DeviceManager`](crate::DeviceManager) calls as the app. A sensitive action (rule A4) needs a
//! confirmation made here for that connection, device and action.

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

/// A sensitive action that can be asked for over the connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Action {
    /// Unpairs the device from this computer.
    Forget,
}

/// What to show the user before a sensitive action (rule A4), and the code that confirms it.
/// The code works once, on the same connection, for 60 seconds.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Prepared {
    /// The device's name, if it has one.
    pub name: Option<String>,
    /// The model, if it is recognised.
    pub model: Option<String>,
    /// What the action does.
    pub effect: String,
    /// Passed to [`Client::confirm`] once the user agreed.
    pub code: [u8; 16],
}
