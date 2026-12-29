//! The brands whose settings the page kit draws: one line per brand in `BRANDS`.
//!
//! A device for which one of them answers has its settings on its device page (`screens::kit`),
//! About under "More", and no notice that they are in `dcx`; `view::device::settings_in_app` and
//! `settings_notice` follow from here, and so do the pages the window opens.

pub mod airpods;
pub mod bose;
pub mod cambridge;
pub mod earbuds;
pub mod edifier;
pub mod fastpair;
pub mod huawei;
pub mod jabra;
pub mod jbl;
pub mod nothing;
pub mod pixel;
pub mod sennheiser;
pub mod sonyv2;
pub mod soundcore;
pub mod vivo;
pub mod xiaomi;

use dc_api::DeviceSnapshot;
use dc_core::Timestamp;
use jiff::tz::TimeZone;

use super::kit::Page;
use super::time::Now;
use crate::writes::Writes;

/// A brand's page: `None` for a device that is not its own.
type BrandPage = fn(&DeviceSnapshot, &Writes, &Now) -> Option<Page>;

/// Every brand with a kit page.
const BRANDS: [BrandPage; 16] = [
    airpods::page,
    bose::page,
    cambridge::page,
    edifier::page,
    // Before Fast Pair: a JBL device may be read over it, and its page then says why.
    jbl::page,
    fastpair::page,
    nothing::page,
    pixel::page,
    sennheiser::page,
    sonyv2::page,
    soundcore::page,
    xiaomi::page,
    vivo::page,
    huawei::page,
    jabra::page,
    earbuds::page,
];

/// The settings of `s`, or `None` for a device no brand here draws.
pub fn page(s: &DeviceSnapshot, writes: &Writes, now: &Now) -> Option<Page> {
    BRANDS.iter().find_map(|brand| brand(s, writes, now))
}

/// Whether the device's page draws its settings with the kit. A brand answers by the model alone,
/// so this holds whatever the link and the time are.
pub fn has_page(s: &DeviceSnapshot) -> bool {
    let now = Now {
        at: Timestamp::from_millis(0),
        tz: TimeZone::UTC,
    };
    page(s, &Writes::new(), &now).is_some()
}
