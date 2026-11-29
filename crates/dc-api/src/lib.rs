//! The device-center device API.
//!
//! Front ends (the CLI, later the app) import only this crate and `dc-core` (rule C1). They see
//! devices as [`DeviceSnapshot`]s and change them with [`Setting`]s; every protocol type they
//! need is re-exported here so they never import `dc-protocol` or `dc-transport`.
//!
//! One session task drives each connected device and publishes its snapshot; a write counts as
//! applied only when the device confirms it (rule A5).

mod error;
// The session is started by the device manager (Task 9); until then only tests drive it.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "sessions are started by the device manager, added next"
    )
)]
mod session;
mod snapshot;

pub use error::ApiError;
pub use snapshot::{
    DeviceSnapshot, EqPreset, Equalizer, ListeningMode, NcAsmSetting, Setting, WriteOutcome,
};
