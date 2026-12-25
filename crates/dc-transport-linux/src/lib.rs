//! The `hidraw` report calls of Linux (`HIDIOCSFEATURE`, `HIDIOCGFEATURE`, `HIDIOCGINPUT`).
//!
//! They are `ioctl`s, which need `unsafe`; it all lives in `sys` (rule B1). Which reports may be sent is
//! not decided here: `dc-transport` calls these with a frame of a protocol's guard.

#[cfg(target_os = "linux")]
mod sys;

#[cfg(target_os = "linux")]
pub use sys::{MAX_REPORT, get_feature, get_input, set_feature};
