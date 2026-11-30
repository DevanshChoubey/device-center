//! The device-center device API.
//!
//! Front ends (the CLI, later the app) import only this crate and `dc-core` (rule C1). They start
//! a [`DeviceManager`], read devices as [`DeviceSnapshot`]s, change them with [`Setting`]s and get
//! answers as [`Ticket`]s; every protocol type they need is re-exported here so they never import
//! `dc-protocol` or `dc-transport`.
//!
//! One session task drives each connected device and publishes its snapshot; a write counts as
//! applied only when the device confirms it (rule A5).

mod confirm;
mod device_id;
mod error;
mod events;
pub mod frames;
mod manager;
mod session;
mod snapshot;
#[cfg(feature = "testing")]
pub mod testing;
mod ticket;

/// The `tracing` targets of device-center's own crates that `dc --log` may show. No third-party
/// crate belongs here: bluer and zbus log object paths that hold addresses (D7). The front ends
/// import only `dc-api` (rule C1), so the list lives here.
pub const LOG_TARGETS: &[&str] = &[
    "dc_api",
    "dc_transport",
    "dc_transport_windows",
    "dc_transport_macos",
    "dc_protocol",
    "dc_cli",
];

pub use confirm::{Confirmation, FORGET_EFFECT};
pub use device_id::{ID_KEY_FILE, load_or_create_id_key};
pub use error::ApiError;
pub use events::DeviceEvent;
pub use manager::{
    DEFAULT_BACKOFF_MS, DeviceManager, EVENTS_CLOSED_HINT, ManagerConfig, REFUSAL_RETRY_HINT,
    SYSTEM_START_TIMEOUT,
};
pub use snapshot::{
    AutoPowerOff, DeviceSnapshot, EqPreset, Equalizer, ListeningMode, NcAsmSetting, PairedHost,
    PowerOffTime, Setting, Speak2ChatSensitivity, Speak2ChatTimeout, SpeakToChatConfig,
    WriteOutcome,
};
pub use ticket::{Repaint, Ticket};
