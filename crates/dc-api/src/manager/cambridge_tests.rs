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

// provenance: derived-upstream: the names are in PairFree data/identify.json:398-443 (0ebba78).
// Another model gets no session, and its Fast Pair readings come first.
#[test]
fn another_melomania_is_named_and_never_opened() {
    let uuids = [&[SPP_UUID][..], &QUALCOMM_UUIDS].concat();
    let id = dc_core::DeviceId::from_bytes([5; 16]);
    for (name, parts) in [("Melomania Touch", 3), ("Melomania 1+", 3)] {
        let k = kind(Some(name), &uuids);
        assert!(matches!(k, Kind::CambridgeOther(_)), "{name}: {k:?}");
        assert!(session_kind(k).is_none());
        let s = k.snapshot(id, None, None);
        assert_eq!((s.model, s.battery.len()), (Some(name), parts));
        assert_eq!(s.settings, SettingsSupport::NotSupported);
        for part in &s.battery {
            assert!(matches!(part.reading, Reading::Unsupported { .. }));
        }
    }
    assert!(matches!(
        kind(Some("Melomania M100"), &[SPP_UUID, GFPS_UUID]),
        Kind::Gfps(_)
    ));
}

// derived-doc: Melomania Connect 2.6.0 LocalConfig via PairFree 0ebba78, data/cambridge/devices.json.
#[test]
fn connect_requires_the_service_fingerprint_and_keeps_the_canonical_model() {
    let uuids = [&[SPP_UUID][..], &QUALCOMM_UUIDS].concat();
    let id = dc_core::DeviceId::from_bytes([5; 16]);
    for (name, parts) in [
        ("Melomania A100 SE", 3),
        ("Melomania M100", 3),
        ("Melomania P100", 1),
        ("Melomania P100 SE", 1),
        ("Melomania X100", 3),
    ] {
        let k = kind(Some(name), &uuids);
        assert!(matches!(k, Kind::CambridgeConnect(_)));
        assert!(session_kind(k).is_some());
        let s = k.snapshot(id, None, None);
        assert_eq!((s.model, s.battery.len()), (Some(name), parts));
        assert_eq!(s.settings, SettingsSupport::CliOnly);
        assert!(session_kind(kind(Some(name), &[SPP_UUID])).is_none());
    }
    assert_eq!(
        kind(Some("Melomania T100"), &uuids),
        kind(Some("Melomania M100"), &uuids)
    );
}
