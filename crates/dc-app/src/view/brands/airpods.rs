//! The settings of AirPods and Beats devices on their device page. No page yet: the notice that the
//! settings are in `dcx` stays.

use dc_api::DeviceSnapshot;

use crate::view::kit::Page;
use crate::view::time::Now;
use crate::writes::Writes;

/// The settings of `s`, or `None` for a device this module does not draw. See [`crate::view::kit`].
pub fn page(_s: &DeviceSnapshot, _writes: &Writes, _now: &Now) -> Option<Page> {
    None
}
