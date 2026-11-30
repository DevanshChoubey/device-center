// Ported from BudsLink (https://github.com/maniacx/BudsLink), cambridgeBuds/cambridgeBudsConfig.js, cambridgeBuds/cambridgeBudsDevice.js, cambridgeBuds/cambridgeBudsSocket.js, cambridgeBuds/deviceConfigs/MelomaniaA100.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Cambridge Audio (Melomania) protocol, ported from BudsLink: GAIA frames over the serial
//! profile, with Qualcomm and Cambridge vendor commands.

pub mod frame;
pub mod messages;
pub mod models;
pub mod touch;
pub mod values;
