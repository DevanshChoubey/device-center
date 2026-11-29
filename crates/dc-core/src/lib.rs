//! Shared domain types for device-center.
//!
//! This crate holds the types every other crate agrees on: `Freshness`, `Reading`, `Battery`,
//! `DeviceId`, `DeviceClass` and the `Clock` (rules A1 to A4 and C1 in
//! `docs/engineering-rules.md`). It depends on no other device-center crate.

mod battery;
mod device;
mod reading;
mod time;

pub use battery::{Battery, Part, PartReading, Percent};
pub use device::{Brand, DeviceClass, DeviceId};
pub use reading::{Freshness, ReadError, Reading};
pub use time::{Clock, Timestamp};
