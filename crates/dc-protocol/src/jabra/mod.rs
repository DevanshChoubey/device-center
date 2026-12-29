// Facts only (command numbers, layouts, values and captured frames) from the public projects named
// in `docs/jabra-id-audit.md`; no code is ported from them. The code is ours.

//! Jabra earbuds that speak GNP over Bluetooth's serial port: the model, the batteries, the
//! firmware version, the noise mode, the `HearThrough` level and the music equalizer.
//!
//! Real devices of five models are behind the frames, and the settings forms of the vendor's app say which setting every model
//! has (`forms`). Seven models have the same settings in Qualcomm's frames (`gaia`; `docs/jabra-id-audit.md`). The protocol of Jabra's USB dongles is not in here.

pub mod bands;
pub mod extra;
pub mod forms;
pub mod frame;
pub mod gaia;
pub mod guard;
pub mod messages;
pub mod models;
pub mod scrub;
