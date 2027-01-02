// Facts from BudsLink (https://github.com/maniacx/BudsLink), edifierBuds/, commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5, each also in frames of real devices; see
// `docs/edifier-id-audit.md`. Only numbers and layouts are taken; the code is ours.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Edifier earbuds and headphones: the batteries, the firmware version, noise control and, on some
//! models, the sound mode, the equalizer and LDAC. What a model has and how it is reached is in
//! [`catalog`]. A device whose model is not known is reached over a GATT characteristic pair on a
//! separate LE address that advertises its classic address (`docs/edifier-id-audit.md`).

pub mod catalog;
pub mod frame;
pub mod guard;
pub mod menus;
pub mod messages;
pub mod models;
pub mod scrub;
pub mod timer;
pub mod touch;
