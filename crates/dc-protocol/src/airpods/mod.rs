// Facts from BudsLink (https://github.com/maniacx/BudsLink), airpods/, commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5, each also in MagicPodsCore and librepods, the two
// sources BudsLink credits; see `docs/airpods-id-audit.md`. The code is ours.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Apple AirPods and Beats over the accessory protocol (AAP), an L2CAP channel: the batteries of
//! every model, and the noise control, conversational awareness and ear detection of the models that
//! have them.
//! Noise control and the settings of [`tune`] are changed.

pub mod guard;
pub mod messages;
pub mod models;
pub mod scrub;
pub mod send;
pub mod tune;
