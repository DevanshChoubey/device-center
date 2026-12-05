//! Everything Pixel Buds specific a front end imports: the readings, the settings and the value
//! types they hold. Shared types (snapshot, `Setting`, readings) stay at the crate root.

pub use crate::pixel_snapshot::{
    AncState, EqBands, NoiseMode, PixelEqPreset, PixelReadings, PixelSetting,
};
