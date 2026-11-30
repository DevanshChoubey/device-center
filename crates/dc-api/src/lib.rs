//! The device-center device API.
//!
//! Front ends (the CLI, later the app) import only this crate and `dc-core` (rule C1). They start
//! a [`DeviceManager`], read devices as [`DeviceSnapshot`]s, change them with [`Setting`]s and get
//! answers as [`Ticket`]s; every protocol type they need is re-exported here so they never import
//! `dc-protocol` or `dc-transport`.
//!
//! One session task drives each connected device and publishes its snapshot; a write counts as
//! applied only when the device confirms it (rule A5).

mod bose_snapshot;
mod confirm;
mod device_id;
mod error;
mod events;
pub mod frames;
mod galaxy_snapshot;
mod manager;
mod pairing;
mod scan;
mod session;
mod snapshot;
#[cfg(feature = "testing")]
pub mod testing;
mod ticket;

pub use confirm::{Confirmation, FORGET_EFFECT, PAIR_EFFECT, PairConfirmation};
pub use device_id::{ID_KEY_FILE, load_or_create_id_key};
pub use error::ApiError;
pub use events::DeviceEvent;
pub use manager::{DEFAULT_BACKOFF_MS, DeviceManager, ManagerConfig, SYSTEM_START_TIMEOUT};
pub use pairing::{
    Answer, CancelReason, CodeKind, LISTED_WITHIN, PAIR_TIMEOUT, PairDone, PairFailure, PairView,
    Pairing, Prompt, Recognition,
};
pub use scan::{AdapterView, Hint, NearbyRow, Scan, ScanView, Support, likely_model_by_name};
pub use snapshot::{
    AmbientCustom, AnrMode, AudioMode, AutoPowerOff, BoseEqPreset, BoseReadings, BoseSetting, Cnc,
    ConversationTimeout, CycleSet, DeviceSnapshot, EqBand, EqPreset, Equalizer, GalaxyEq,
    GalaxyReadings, GalaxySetting, Language, ListeningMode, NcAsmSetting, NoiseControl, NoiseCycle,
    PairedHost, PowerOffTime, Setting, SettingsSupport, Sidetone, SpatialMode,
    Speak2ChatSensitivity, Speak2ChatTimeout, SpeakToChatConfig, TouchAction, TouchHold,
    VoicePrompts, WearState, WriteOutcome, bose_eq_preset_gains,
};
pub use ticket::{Repaint, Ticket};
