// Ported from BudsLink (https://github.com/maniacx/BudsLink), src/lib/devices/soundcore/ (soundcoreConfig.js,
// soundcoreSocket.js, soundcoreDevice.js, deviceConfigs/*.js), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Soundcore (Anker) earbud protocol (ported from BudsLink).

#[cfg(test)]
mod captures;
pub mod eq;
pub mod frame;
pub mod guard;
pub mod messages;
pub mod models;
pub mod scrub;
