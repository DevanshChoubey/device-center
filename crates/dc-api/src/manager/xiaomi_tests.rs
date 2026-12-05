//! Which paired devices the manager takes for Xiaomi or Redmi earbuds.

use dc_protocol::model::{GFPS_UUID, SONY_V1_UUID};
use dc_protocol::xiaomi::models::XIAOMI_UUID;

use super::*;

fn kind(uuids: &[Uuid128]) -> Kind {
    Kind::of(&PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 6]),
        name: Some("Anything".to_owned()),
        modalias: None,
        uuids: uuids.to_vec(),
        connected: false,
        identity_known: true,
    })
}

// derived-upstream: redmiBuds/redmiBudsDevice.js (the service alone decides), c7d169b. Fast Pair
// must not decide first: a supervised device keeps its kind.
#[test]
fn the_service_decides_before_fast_pair() {
    assert_eq!(kind(&[XIAOMI_UUID]), Kind::Xiaomi);
    assert_eq!(kind(&[GFPS_UUID, XIAOMI_UUID]), Kind::Xiaomi);
    assert_eq!(kind(&[SONY_V1_UUID, XIAOMI_UUID]), Kind::Xiaomi);
    assert!(matches!(kind(&[GFPS_UUID]), Kind::Gfps(_)));
}

#[test]
fn listed_earbuds_say_what_they_have() {
    let id = dc_core::DeviceId::from_bytes([6; 16]);
    let s = Kind::Xiaomi.snapshot(id, None, None);
    assert_eq!(
        (s.model, s.brand),
        (Some(crate::xiaomi::FAMILY_LABEL), Some(Brand::Xiaomi))
    );
    assert_eq!((s.settings, s.battery.len()), (SettingsSupport::CliOnly, 3));
    let x = s.xiaomi.unwrap();
    assert_eq!(x.eq_preset, Reading::Error(ReadError::NotConnected));
    assert_eq!(s.firmware, Reading::Error(ReadError::NotConnected));
    assert!(matches!(
        session_kind(Kind::Xiaomi),
        Some(supervisor::SessionKind::Xiaomi)
    ));
}
