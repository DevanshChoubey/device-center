// Facts (the serial service UUID on the classic device, the manufacturer id and the GATT
// characteristics of the LE peer) from BudsLink (https://github.com/maniacx/BudsLink),
// edifierBuds/edifierBudsDevice.js (:19-26) and edifierBuds/edifierBudsConfig.js (:60-62), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. The serial service UUID is also in wh201906/mEDIFIER
// (MIT) `Qt/comms/commrfcomm.h:22` and silverpoetry/HyperEars, the characteristics in mEDIFIER
// `Qt/comms/commble.cpp:180-190` (commit 10056b5), read 2026-12-05; see
// `docs/edifier-id-audit.md`. The code is ours.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Recognising Edifier earbuds, and where their control link is.
//!
//! The classic (audio) device lists Edifier's serial service, the only Edifier mark BlueZ shows on
//! it. The control link is not on that device: the earbuds advertise a second, LE address whose
//! manufacturer data (company [`MANUFACTURER`]) starts with the classic address, and the frames go
//! over two GATT characteristics there. BudsLink names every such device "X5 Pro", and the LE service
//! that would tell models apart is not on the classic device, so only the Bluetooth name can name the
//! model (see `super::catalog`, which also has the models reached over the serial service itself).

use crate::model::{DeviceFacts, Uuid128};

/// Edifier's serial service, listed by the classic device.
pub const EDIFIER_UUID: Uuid128 = Uuid128([
    0xed, 0xf0, 0x00, 0x00, 0xed, 0xfe, 0xdf, 0xed, 0xfe, 0xdf, 0xed, 0xfe, 0xdf, 0xed, 0xfe, 0xdf,
]);

/// The Bluetooth company id in the LE peer's manufacturer data.
pub const MANUFACTURER: u16 = 0x07E0;

/// The characteristic the device notifies frames on.
pub const NOTIFY: Uuid128 = Uuid128([
    0x48, 0x09, 0x00, 0x01, 0x1a, 0x48, 0x11, 0xe9, 0xab, 0x14, 0xd6, 0x63, 0xbd, 0x87, 0x3d, 0x93,
]);

/// The characteristic frames are written to, without response.
pub const WRITE: Uuid128 = Uuid128([
    0x48, 0x09, 0x00, 0x02, 0x1a, 0x48, 0x11, 0xe9, 0xab, 0x14, 0xd6, 0x63, 0xbd, 0x87, 0x3d, 0x93,
]);

/// Whether the device lists Edifier's serial service.
#[must_use]
pub fn is_edifier(facts: &DeviceFacts<'_>) -> bool {
    facts.uuids.contains(&EDIFIER_UUID)
}

#[cfg(test)]
mod tests {
    use super::*;

    // derived-upstream: edifierBudsDevice.js:22, :25-26 (c7d169b)
    #[test]
    fn the_uuids_are_those_of_upstream() {
        assert_eq!(
            Uuid128::parse("edf00000-edfe-dfed-fedf-edfedfedfedf"),
            Some(EDIFIER_UUID)
        );
        assert_eq!(
            Uuid128::parse("48090001-1a48-11e9-ab14-d663bd873d93"),
            Some(NOTIFY)
        );
        assert_eq!(
            Uuid128::parse("48090002-1a48-11e9-ab14-d663bd873d93"),
            Some(WRITE)
        );
    }

    #[test]
    fn only_the_serial_service_marks_an_edifier() {
        let facts = |uuids| DeviceFacts {
            name: Some("EDIFIER X5 Pro"),
            modalias: None,
            uuids,
        };
        assert!(is_edifier(&facts(&[EDIFIER_UUID])));
        assert!(!is_edifier(&facts(&[NOTIFY])));
        assert!(!is_edifier(&facts(&[])));
    }
}
