// Facts from BudsLink (https://github.com/maniacx/BudsLink), senhBuds/, commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5, each with a second source; see
// `docs/sennheiser-id-audit.md`. Only numbers and values are taken; the code is ours.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Sennheiser headphones and earbuds: the model, the batteries, and noise control and adaptive noise
//! cancelling on the Momentum 4. Everything else has no second source that saw it on a real device,
//! so it is left out (`docs/sennheiser-id-audit.md`).

pub mod frame;
pub mod guard;
pub mod messages;
pub mod models;
pub mod scrub;
