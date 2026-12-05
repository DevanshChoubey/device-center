// Ported from BudsLink (https://github.com/maniacx/BudsLink), googleBuds/googleBudsDevice.js
// (isGoogleBuds :18-26, the name :92, the parts :67-69) and googleBuds/googleBudsConfig.js
// (MaestroUUID :5), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Pixel Buds model entry and how a device is recognised as one.
//!
//! Upstream has no model table for this module: a device is a Pixel Buds exactly when it
//! advertises the Maestro service UUID, and every such device is named "Pixel Buds". The name and
//! modalias are never used.

use dc_core::{DeviceClass, Part};

use crate::model::{DeviceFacts, GOOGLE_MAESTRO_UUID};

/// The one Pixel Buds model entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelModel {
    /// The name shown for every device that advertises the Maestro service.
    pub name: &'static str,
    /// The kind of device.
    pub class: DeviceClass,
    /// The battery parts the buds report, in order.
    pub parts: &'static [Part],
}

/// The generic Pixel Buds entry (`googleBudsDevice.js:92`, parts `:67-69`).
pub static PIXEL_BUDS: PixelModel = PixelModel {
    name: "Pixel Buds",
    class: DeviceClass::Earbuds,
    parts: &[Part::Left, Part::Right, Part::Case],
};

/// The Pixel Buds entry for a device, if it advertises the Maestro service. The name and the
/// modalias are not used (`googleBudsDevice.js:18-26`).
#[must_use]
pub fn match_pixel(facts: &DeviceFacts<'_>) -> Option<&'static PixelModel> {
    facts
        .uuids
        .contains(&GOOGLE_MAESTRO_UUID)
        .then_some(&PIXEL_BUDS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{SPP_UUID, Uuid128};

    fn facts<'a>(
        uuids: &'a [Uuid128],
        name: Option<&'a str>,
        modalias: Option<&'a str>,
    ) -> DeviceFacts<'a> {
        DeviceFacts {
            name,
            modalias,
            uuids,
        }
    }

    // derived-upstream: googleBuds/googleBudsConfig.js:5 (MaestroUUID), c7d169b
    #[test]
    fn maestro_uuid_bytes() {
        assert_eq!(
            Some(GOOGLE_MAESTRO_UUID),
            Uuid128::parse("25e97ff7-24ce-4c4c-8951-f764a708f7b5")
        );
    }

    // derived-upstream: googleBuds/googleBudsDevice.js:18-26 (isGoogleBuds: the UUID alone), c7d169b
    #[test]
    fn maestro_uuid_matches_pixel_buds() {
        let uuids = [GOOGLE_MAESTRO_UUID];
        assert_eq!(match_pixel(&facts(&uuids, None, None)), Some(&PIXEL_BUDS));
    }

    // derived-upstream: googleBuds/googleBudsDevice.js:18-26, c7d169b: other UUIDs do not matter;
    // the Fast Pair message-stream UUID is gfpsConfig.js:4.
    #[test]
    fn maestro_with_other_uuids_matches() {
        let fast_pair = Uuid128::parse("df21fe2c-2515-4fdb-8886-f12c4d67927c").unwrap();
        let uuids = [SPP_UUID, fast_pair, GOOGLE_MAESTRO_UUID];
        assert_eq!(match_pixel(&facts(&uuids, None, None)), Some(&PIXEL_BUDS));
    }

    // derived-upstream: googleBuds/googleBudsDevice.js:18-26, c7d169b: `uuids.includes(MaestroUUID)`
    // is the only test; a name is never looked at.
    #[test]
    fn no_maestro_is_none() {
        let uuids = [SPP_UUID];
        assert_eq!(
            match_pixel(&facts(&uuids, Some("Pixel Buds Pro"), None)),
            None
        );
    }

    // derived-upstream: googleBuds/googleBudsDevice.js:92 (name 'Pixel Buds'), :67-69 (battery
    // slots 1 left, 2 right, 3 case), :62 (earbuds icon), c7d169b
    #[test]
    fn pixel_entry_is_translated() {
        assert_eq!(PIXEL_BUDS.name, "Pixel Buds");
        assert_eq!(PIXEL_BUDS.class, DeviceClass::Earbuds);
        assert_eq!(PIXEL_BUDS.parts, &[Part::Left, Part::Right, Part::Case]);
    }
}
