//! Which paired devices the manager takes for Edifier earbuds, and how it opens them.

use dc_protocol::edifier::models::{EDIFIER_UUID, MANUFACTURER, NOTIFY, WRITE};
use dc_protocol::model::{GFPS_UUID, SONY_V1_UUID};
use dc_protocol::xiaomi::models::XIAOMI_UUID;
use dc_transport::LinkProfile;

use super::*;

fn kind(uuids: &[Uuid128]) -> Kind {
    Kind::of(&PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 7]),
        name: Some("Anything".to_owned()),
        modalias: None,
        uuids: uuids.to_vec(),
        connected: false,
        identity_known: true,
    })
}

// derived-upstream: edifierBudsDevice.js:19-22 (c7d169b), detection keys off the serial service on
// the classic device; the X5 Pro log of BudsLink pull request 76 (`runtime.log` line 5, 2026-08-17)
// shows BudsLink making that device an Edifier one, so the X5 Pro lists it. Fast Pair and the Sony UUID must not decide first; a family
// matched earlier (Xiaomi) still wins.
#[test]
fn the_serial_service_decides_before_fast_pair() {
    assert_eq!(kind(&[EDIFIER_UUID]), Kind::Edifier);
    assert_eq!(kind(&[GFPS_UUID, EDIFIER_UUID]), Kind::Edifier);
    assert_eq!(kind(&[SONY_V1_UUID, EDIFIER_UUID]), Kind::Edifier);
    assert_eq!(kind(&[XIAOMI_UUID, EDIFIER_UUID]), Kind::Xiaomi);
}

#[test]
fn listed_earbuds_say_what_they_have_and_open_over_gatt() {
    let id = dc_core::DeviceId::from_bytes([7; 16]);
    let s = Kind::Edifier.snapshot(id, None, None);
    assert_eq!(
        (s.model, s.brand),
        (Some(crate::edifier::FAMILY_LABEL), Some(Brand::Edifier))
    );
    assert_eq!((s.settings, s.battery.len()), (SettingsSupport::CliOnly, 3));
    let e = s.edifier.unwrap();
    assert_eq!(e.noise_control, Reading::Error(ReadError::NotConnected));
    assert_eq!(s.firmware, Reading::Error(ReadError::NotConnected));
    let session = session_kind(Kind::Edifier).unwrap();
    assert!(matches!(session, supervisor::SessionKind::Edifier));
    assert_eq!(
        session.profile(),
        LinkProfile::Gatt {
            manufacturer: MANUFACTURER,
            notify: NOTIFY,
            write: WRITE,
            discover: true,
        }
    );
}
