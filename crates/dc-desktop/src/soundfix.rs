//! Sound correction: this computer filters what it plays to one pair of Bluetooth headphones,
//! from an AutoEq-style profile the user imported. It is not a setting of the headphones, so
//! nothing here is confirmed by the device (rule A5 is about device writes); "on" is reported only
//! when PipeWire shows the filter linked into those headphones.
//!
//! - Linux: a PipeWire `filter-chain` in a process of our own (`pipewire -c <our file>` in
//!   `$XDG_RUNTIME_DIR`), attached to the headphones by a WirePlumber 0.5 smart filter. No file of
//!   the user's sound configuration is touched and the default output is not changed; stopping
//!   the process removes everything.
//! - Windows and macOS: not available.
//!
//! Profiles are imported only: no measurement data ships with the app, because the right to
//! redistribute it is not clear (see `docs/soundfix.md`).

mod config;
mod engine;
mod graph;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub(crate) mod picker;
mod profile;
mod response;
pub mod service;
mod store;

#[cfg(test)]
mod tests;

use crate::DesktopError;

pub use engine::{Engine, Headphones, Host, Look, Record, Status, TurnedOn};
#[cfg(target_os = "linux")]
pub use linux::PipeWireHost;
pub use profile::{Filter, FilterKind, MAX_PROFILE_BYTES, Profile, ProfileError, parse};
pub use store::{Store, name_from_file};

/// Why sound correction did not do what was asked. The text never carries an address.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SoundFixError {
    /// The sound system could not be reached or read.
    #[error("the sound system: {0}")]
    Sound(#[from] DesktopError),
    /// The profile file could not be read as one.
    #[error(transparent)]
    Profile(#[from] ProfileError),
    /// No session manager that can attach a filter to one output.
    #[error(
        "needs PipeWire with WirePlumber 0.5 or newer, which this computer's sound system does not \
         show"
    )]
    NeedsWirePlumber,
    /// `EasyEffects` already filters what this computer plays.
    #[error(
        "EasyEffects is running and already changes what you hear; close it first, or import the \
         profile into EasyEffects instead"
    )]
    EasyEffects,
    /// Correction is already on.
    #[error("sound correction is already on; turn it off first")]
    AlreadyOn,
    /// No Bluetooth headphones are connected as an output (or none with the asked name).
    #[error("no matching Bluetooth headphones are connected to this computer's sound")]
    NotConnected,
    /// More than one output fits; the caller lists them.
    #[error("more than one matching Bluetooth output: {}; name one", .0.join(", "))]
    Several(Vec<String>),
    /// PipeWire did not show the filter linked, so it was removed again.
    #[error("PipeWire did not show the correction running, so it was removed; nothing changed")]
    NotConfirmed,
    /// The filter is still listed after it was stopped.
    #[error("the correction is still listed after stopping it; log out and in to remove it")]
    StillThere,
    /// No profile with this name.
    #[error("no imported profile with that name")]
    NoProfile,
    /// A profile name that cannot be used.
    #[error("a profile name has 1 to 60 letters, digits, spaces, dots, dashes or underscores")]
    BadName,
}

/// This system's way to run the filter, or `None` where sound correction is not available
/// (Windows, macOS, and a Linux session without `XDG_RUNTIME_DIR`). Nothing is asked of the
/// system here.
#[must_use]
pub fn for_this_system() -> Option<Box<dyn Host>> {
    #[cfg(target_os = "linux")]
    {
        linux::PipeWireHost::from_env().map(|host| Box::new(host) as Box<dyn Host>)
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}
