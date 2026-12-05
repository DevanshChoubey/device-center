//! The desktop around the device-center app: a tray icon and its menu, notifications, and opening
//! at login.
//!
//! Headless: no UI crate (rule C2). Front ends reach it only through `dc_api::desktop` (rule C1).
//! Every call that can block (D-Bus, files, the registry) runs on the [`service::Desktop`] thread, never on the
//! caller's: the app sends [`service::Command`]s and reads [`service::Event`]s.
//!
//! - Linux: `StatusNotifierItem` tray (`ksni`), `org.freedesktop.Notifications`, XDG autostart.
//! - Windows: `tray-icon`, toasts (`notify-rust`), the user's `Run` key (`winreg`).
//! - macOS: `tray-icon`, `display notification` through `osascript`, a `LaunchAgent`.
//!
//! The Windows and macOS tray lives on the app's main thread ([`tray::MainTray`]); everything
//! else runs on the desktop thread.
//!
//! Nothing here logs a device name or address: notification and menu text are never logged.

mod error;
#[cfg(feature = "fake")]
pub mod fake;
pub mod login;
pub mod notify;
pub mod service;
pub mod tray;

pub use error::DesktopError;
