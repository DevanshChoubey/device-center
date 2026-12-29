//! Which paired devices the manager takes for Sennheiser.

use dc_protocol::model::{GFPS_UUID, OPPO_UUID, SONY_V1_UUID};
use dc_protocol::sennheiser::models::SENNHEISER_UUID;
use dc_protocol::sennheiser::nautilus::NAUTILUS_UUID;
use dc_protocol::sennheiser::older::OLDER_UUID;

use super::*;

fn device(modalias: Option<&str>, uuids: &[Uuid128]) -> PairedDevice {
    PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 7]),
        name: Some("MOMENTUM 4".to_owned()),
        modalias: modalias.map(str::to_owned),
        uuids: uuids.to_vec(),
        connected: false,
        identity_known: true,
    }
}

fn kind(uuids: &[Uuid128]) -> Kind {
    Kind::of(&device(None, uuids))
}

// derived-upstream: senhBudsDevice.js:19-22 (the service alone decides), c7d169b. Every other
// family decides first, so a device of another maker that has the service too is never opened as
// Sennheiser; Fast Pair decides after it.
#[test]
fn the_service_decides_after_every_other_family() {
    assert_eq!(kind(&[SENNHEISER_UUID]), Kind::Sennheiser);
    assert_eq!(kind(&[GFPS_UUID, SENNHEISER_UUID]), Kind::Sennheiser);
    assert!(matches!(
        kind(&[OPPO_UUID, SENNHEISER_UUID]),
        Kind::Oppo { .. }
    ));
    let sony = device(
        Some("bluetooth:v054Cp0D58d0C00"),
        &[SONY_V1_UUID, SENNHEISER_UUID],
    );
    assert!(matches!(Kind::of(&sony), Kind::SonyV1 { .. }));
    assert!(matches!(kind(&[GFPS_UUID]), Kind::Gfps(_)));
}

// derived-doc: PairFree 67877f4, docs/sennheiser/PROTOCOL.md L54: the older headphones have a service of their own, which differs in the
// last letter. They never name their model, so without a name we know nothing is opened.
#[test]
fn the_older_headphones_are_known_by_their_service_and_name() {
    let named = |name: &str, uuids: &[Uuid128]| {
        Kind::of(&PairedDevice {
            name: Some(name.to_owned()),
            ..device(None, uuids)
        })
    };
    let kind = named("HD 450BT", &[OLDER_UUID]);
    assert_eq!(kind.model_name(), Some("HD 450BT"));
    let s = kind.snapshot(dc_core::DeviceId::from_bytes([7; 16]), None, None);
    assert_eq!(s.class, Some(dc_core::DeviceClass::Headphones));
    assert_eq!(s.settings, SettingsSupport::CliOnly);
    assert!(matches!(
        session_kind(kind),
        Some(supervisor::SessionKind::Sennheiser { older: Some(_) })
    ));
    assert_eq!(named("My phones", &[OLDER_UUID]), Kind::NotRecognised);
    assert_eq!(named("HD 450BT", &[]), Kind::NotRecognised);
    // The newer service decides where both are listed.
    assert_eq!(
        named("HD 450BT", &[OLDER_UUID, SENNHEISER_UUID]),
        Kind::Sennheiser
    );
    // The Momentum 3 and PXC 550s have a third one (the same section 4.10).
    let kind = named("MOMENTUM 3", &[NAUTILUS_UUID]);
    assert_eq!(kind.model_name(), Some("Momentum 3 Wireless"));
    assert!(session_kind(kind).is_some_and(|k| k.profile()
        == dc_transport::LinkProfile::Rfcomm {
            service: NAUTILUS_UUID
        }));
    for (name, service) in [
        ("MOMENTUM 3", OLDER_UUID),
        ("HD 450BT", NAUTILUS_UUID),
        ("MOMENTUM 3 of Alice", NAUTILUS_UUID),
    ] {
        assert_eq!(named(name, &[service]), Kind::NotRecognised, "{name}");
    }
}

#[test]
fn a_listed_device_says_what_it_has() {
    let id = dc_core::DeviceId::from_bytes([7; 16]);
    let s = Kind::Sennheiser.snapshot(id, None, None);
    assert_eq!(
        (s.model, s.brand, s.class),
        (
            Some(crate::sennheiser::FAMILY_LABEL),
            Some(Brand::Sennheiser),
            None
        )
    );
    assert_eq!(
        (s.settings, s.parts),
        (SettingsSupport::ReadingsOnly, &[dc_core::Part::Single][..])
    );
    let h = s.sennheiser.unwrap();
    assert_eq!(h.noise_cancelling, Reading::Error(ReadError::NotConnected));
    assert!(matches!(s.firmware, Reading::Unsupported { .. }));
    assert!(matches!(
        session_kind(Kind::Sennheiser),
        Some(supervisor::SessionKind::Sennheiser { older: None })
    ));
}
