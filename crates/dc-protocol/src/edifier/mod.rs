// Facts from BudsLink (https://github.com/maniacx/BudsLink), edifierBuds/, commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5, each also in frames of real devices; see
// `docs/edifier-id-audit.md`. Only numbers and layouts are taken; the code is ours.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Edifier earbuds that are controlled over Bluetooth LE: the batteries, the firmware version and
//! noise control. The link is a GATT characteristic pair on a separate LE address that advertises
//! the earbuds' classic address (`docs/edifier-id-audit.md`).

pub mod frame;
pub mod guard;
pub mod messages;
pub mod models;
pub mod scrub;
