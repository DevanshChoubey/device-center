//! Shared domain types for device-center.
//!
//! This crate holds the types every other crate agrees on: `Freshness`, `Reading`, `Battery`,
//! `DeviceId`, `DeviceClass` and the `Clock` (rules A1 to A4 and C1 in
//! `docs/engineering-rules.md`). It depends on no other device-center crate.

mod battery;
pub mod buttons;
pub mod by_depth;
pub mod constants;
mod device;
pub mod input;
pub mod input_keys;
pub mod layers;
mod link;
pub mod macros;
pub mod more;
pub mod peripheral;
pub mod pointer;
mod reading;
mod risk;
pub mod sequence;
pub mod steps;
mod time;
mod write;

pub use battery::{Battery, Part, PartReading, Percent};
pub use device::{Brand, DeviceClass, DeviceId};
pub use link::LinkState;
pub use reading::{Freshness, ReadError, Reading};
pub use risk::{ActionRisk, SensitiveKind};
pub use time::{Clock, Timestamp};
pub use write::{WriteError, WriteState};
