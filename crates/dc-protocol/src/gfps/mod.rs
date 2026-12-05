// Ported from BudsLink (https://github.com/maniacx/BudsLink), gfpsConfig.js, gfpsSocket.js and
// gfpsDevice.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Google Fast Pair message stream (ported from BudsLink): frame codec, messages, recognition,
//! the wire guard and the recording scrubber.
//!
//! Spec read for the layouts the port does not cover (derived-doc, 2026-11-30):
//! <https://developers.google.com/nearby/fast-pair/specifications/extensions/messagestream> and
//! <https://developers.google.com/nearby/fast-pair/specifications/extensions/deviceinformation>.

#[cfg(test)]
mod captures;
pub mod frame;
pub mod guard;
pub mod messages;
pub mod recognise;
pub mod scrub;
