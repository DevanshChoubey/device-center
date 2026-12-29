// Ported from BudsLink (https://github.com/maniacx/BudsLink), redmiBuds/redmiBudsSocket.js,
// redmiBuds/redmiBudsConfig.js, redmiBuds/redmiBudsAuthenticator.js and
// redmiBuds/deviceConfigs/*.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Expressions also found in Gadgetbridge (AGPL-3.0); see NOTICE.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Xiaomi and Redmi earbuds: the handshake, battery, firmware, and the settings that have a second
//! source. Everything else BudsLink reads or changes is left out (`docs/xiaomi-id-audit.md`).

pub mod auth;
pub mod evidence;
pub mod frame;
pub mod guard;
pub mod levels;
pub mod messages;
pub mod models;
pub mod scrub;
