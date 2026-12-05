//! Which paired devices the manager takes for a Melomania A100.

use dc_protocol::cambridge::models::QUALCOMM_UUIDS;
use dc_protocol::model::{GFPS_UUID, SPP_UUID};

use super::*;

fn kind(name: Option<&str>, uuids: &[Uuid128]) -> Kind {
    Kind::of(&PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 5]),
        name: name.map(str::to_owned),
        modalias: None,
        uuids: uuids.to_vec(),
        connected: false,
        identity_known: true,
    })
}

// derived-upstream: cambridgeBudsDevice.js:55-73 (services, then the name; without a name the check
// waits), c7d169b. The Fast Pair service must not decide first: a supervised device keeps its kind.
#[test]
fn the_name_decides_and_fast_pair_waits_for_it() {
    let uuids = [&[SPP_UUID, GFPS_UUID][..], &QUALCOMM_UUIDS].concat();
    assert_eq!(kind(Some("Melomania A100"), &uuids), Kind::Cambridge);
    assert_eq!(kind(None, &uuids), Kind::NeedsModalias);
    assert!(matches!(kind(Some("Pocket Buds"), &uuids), Kind::Gfps(_)));
}

#[test]
fn a_listed_a100_says_what_it_has() {
    let id = dc_core::DeviceId::from_bytes([5; 16]);
    let s = Kind::Cambridge.snapshot(id, None, None);
    assert_eq!(
        (s.model, s.brand),
        (Some("Melomania A100"), Some(Brand::CambridgeAudio))
    );
    assert_eq!((s.settings, s.battery.len()), (SettingsSupport::CliOnly, 3));
    let c = s.cambridge.unwrap();
    assert!(matches!(c.noise_control, Reading::Unsupported { .. }));
    assert_eq!(c.mono, Reading::Error(ReadError::NotConnected));
    assert!(matches!(s.firmware, Reading::Unsupported { .. }));
}
