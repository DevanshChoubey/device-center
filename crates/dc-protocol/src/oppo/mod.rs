// Ported from BudsLink (https://github.com/maniacx/BudsLink), opoBuds/opoBudsConfig.js,
// opoBuds/opoBudsSocket.js, opoBuds/opoBudsDevice.js and opoBuds/deviceConfigs/*.js, commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The OPPO-family earbuds protocol (`OnePlus` and Realme earbuds), ported from BudsLink.

pub mod answer;
pub mod bass;
pub mod bitmap;
pub mod custom_eq;
pub mod frame;
pub mod gestures;
pub mod guard;
pub mod hosts;
pub mod init;
mod json;
pub mod messages;
pub mod models;
#[cfg(test)]
mod owner_frames_tests;
pub mod scrub;
