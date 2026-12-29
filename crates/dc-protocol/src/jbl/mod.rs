// The numbers and layouts are facts from published control programs and captures of real JBL
// devices, named file by file in this module and in `docs/jbl-id-audit.md`. BudsLink has no JBL
// support. The code is ours.

//! JBL headphones and earbuds of the generation controlled over GATT with `AA` frames: the
//! batteries, the firmware version, noise control, the noise cancelling level, the equalizer
//! presets and, on the Live 770NC, spatial sound and the low-volume equalizer.
//!
//! The control link is a GATT characteristic pair on a separate LE address named after the
//! classic device (`docs/jbl-id-audit.md`). Only the models in [`models`] are spoken to; each
//! setting is offered only on a model where two sources agree on its bytes.

pub mod bases;
pub mod four;
pub mod frame;
pub mod guard;
pub mod messages;
pub mod models;
pub mod scrub;
