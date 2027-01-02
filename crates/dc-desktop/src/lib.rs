//! The desktop around the device-center app: a tray icon and its menu, notifications, opening at
//! login, and pausing the media players of the computer.
//!
//! Headless: no UI crate (rule C2). Front ends reach it only through `dc_api::desktop` (rule C1).
//! Every call that can block (D-Bus, files, the registry) runs on the [`service::Desktop`] thread, never on the
//! caller's: the app sends [`service::Command`]s and reads [`service::Event`]s.
//!
//! - Linux: `StatusNotifierItem` tray (`ksni`), `org.freedesktop.Notifications`, XDG autostart,
//!   MPRIS players.
//! - Windows: `tray-icon`, toasts (`notify-rust`), the user's `Run` key (`winreg`), the system
//!   media sessions (`windows`).
//! - macOS: `tray-icon`, `display notification` through `osascript`, a `LaunchAgent`; no player
//!   control (see [`player`]).
//!
//! The Windows and macOS tray lives on the app's main thread ([`tray::MainTray`]); everything
//! else runs on the desktop thread.
//!
//! Nothing here logs a device name or address: notification and menu text are never logged.

pub mod ambient;
#[cfg(target_os = "linux")]
mod bus;
pub mod caps;
pub mod codec;
mod error;
#[cfg(feature = "fake")]
pub mod fake;
pub mod front;
pub mod games;
pub mod login;
pub mod mic;
pub mod notify;
pub mod open;
pub mod output;
pub mod player;
pub mod polled;
pub mod power;
pub mod programs;
pub mod running;
pub mod sandbox;
pub mod screen;
pub mod service;
pub mod session;
pub mod shortcuts;
pub mod soundfix;
pub mod tray;
pub mod typing;
#[cfg(target_os = "linux")]
mod xdp;

pub use error::DesktopError;
