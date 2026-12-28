// Facts only (command numbers, layouts, values and captured frames) from the public projects named
// in `docs/jabra-id-audit.md`; no code is ported from them. The code is ours.

//! Jabra earbuds that speak GNP over Bluetooth's serial port: the model, the batteries, the
//! firmware version, the noise mode, the `HearThrough` level and the music equalizer.
//!
//! Four models have frames from real earbuds behind them, and two of those take changes. Every
//! other Jabra device is known by its name only and nothing is sent to it
//! (`docs/jabra-id-audit.md`). The protocol of Jabra's USB dongles is not in here.

pub mod extra;
pub mod frame;
pub mod guard;
pub mod messages;
pub mod models;
pub mod scrub;
