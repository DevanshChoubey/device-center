//! Pure protocol codecs for device-center: bytes in, messages out.
//!
//! This crate does no I/O, has no async code, reads no clock and uses no OS crates. The
//! transport that moves the bytes lives elsewhere (rule on `Transport`, `docs/engineering-rules.md`).

pub mod address;
pub mod airpods;
pub mod bose;
pub mod buds_trial;
pub mod cambridge;
pub mod controllers;
pub mod corsair_visit;
pub mod earbuds;
pub mod edifier;
pub mod gaia;
pub mod galaxy;
pub mod gfps;
pub mod headsets;
pub mod hint;
pub mod huawei;
pub mod input;
pub mod jabra;
pub mod jbl;
pub mod model;
pub mod nothing;
pub mod oppo;
pub mod pixel;
pub mod sennheiser;
pub mod sony;
pub mod soundcore;
pub mod sources;
pub mod vivo;
pub mod wire;
pub mod xiaomi;
