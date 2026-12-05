//! The desktop around the device-center app: a tray icon and its menu, notifications, and opening
//! at login.
//!
//! Headless: no UI crate (rule C2). Front ends reach it only through `dc_api::desktop` (rule C1).
//! Every call that can block (D-Bus, files) runs on the [`service::Desktop`] thread, never on the
//! caller's: the app sends [`service::Command`]s and reads [`service::Event`]s.
//!
//! Linux has backends (`StatusNotifierItem` tray, `org.freedesktop.Notifications`, XDG autostart).
//! Windows and macOS have none yet and report [`DesktopError::NotOnThisSystem`] (coordinator
//! ruling C, 2026-12-05).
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
