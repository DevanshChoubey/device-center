// Ported from BudsLink (https://github.com/maniacx/BudsLink), cambridgeBuds/cambridgeBudsSocket.js,
// cambridgeBuds/cambridgeBudsConfig.js, cambridgeBuds/cambridgeBudsDevice.js and
// cambridgeBuds/deviceConfigs/MelomaniaA100.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Cambridge Audio Melomania A100: noise control, mono and the battery message. Everything else
//! upstream reads or changes has one source, so it is left out (`docs/cambridge-id-audit.md`).

pub mod frame;
pub mod guard;
pub mod messages;
pub mod models;
pub mod scrub;
