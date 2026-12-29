// Facts from BudsLink (https://github.com/maniacx/BudsLink), senhBuds/, commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5, each with a second source; see
// `docs/sennheiser-id-audit.md`. Only numbers and values are taken; the code is ours.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Sennheiser headphones and earbuds: the model, the batteries, noise control, and the settings each
//! model takes: seen on a real one, or on the maker's own list for it ([`rests_on`]; `docs/sennheiser-id-audit.md`).

pub mod extras;
pub mod frame;
pub mod guard;
pub mod messages;
pub mod models;
pub mod nautilus;
pub mod older;
pub mod picks;
pub mod rests_on;
pub mod scrub;
pub mod taps;
