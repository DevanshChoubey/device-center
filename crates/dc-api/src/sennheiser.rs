//! Sennheiser devices: the readings, the settings and the types a front end needs to show and
//! change them. Everything Sennheiser-specific is under this module; the crate root re-exports
//! only the shared types and this module.

mod snapshot;

pub use dc_protocol::sennheiser::model::{AudioMode, Form};
pub use dc_protocol::sennheiser::values::{AntiWind, AutoPowerOff, Codec, Crossfeed, Wear};
pub use snapshot::{SennheiserReadings, SennheiserSetting, eq_band_centres, eq_preset_name};

pub(crate) use snapshot::{
    FEATURE, Has, class, make_stale, parts, sennheiser_unreadable, wear_parts,
};
