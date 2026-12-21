// Ported from BudsLink (https://github.com/maniacx/BudsLink), googleBuds/googleBudsConfig.js,
// googleBudsProtocol.js, googleBudsSocket.js and googleBudsDevice.js, commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Google Pixel Buds (Maestro service) protocol, ported from BudsLink.

#[cfg(test)]
mod captures;
pub mod eq;
pub mod extra;
pub mod guard;
pub mod hdlc;
pub mod messages;
pub mod models;
pub mod proto;
pub mod rpc;
pub mod scrub;
