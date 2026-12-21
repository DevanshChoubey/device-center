// Ported from BudsLink (https://github.com/maniacx/BudsLink), nothingBuds/nothingBudsConfig.js,
// nothingBuds/nothingBudsDevice.js, nothingBuds/nothingBudsSocket.js and
// nothingBuds/deviceConfigs/*.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Nothing and CMF earbuds, headphones and neckband protocol (ported from BudsLink).

pub mod custom_eq;
pub mod frame;
pub mod gesture;
pub mod guard;
pub mod hosts;
pub mod message;
pub mod models;
pub mod scrub;
