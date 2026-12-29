//! Which paired devices the manager takes for Jabra, and which of them it talks to.

use dc_protocol::model::{GFPS_UUID, SPP_UUID};

use super::*;

fn kind(name: &str, uuids: &[Uuid128]) -> Kind {
    Kind::of(&PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 7]),
        name: Some(name.to_owned()),
        modalias: None,
        uuids: uuids.to_vec(),
        connected: false,
        identity_known: true,
    })
}

fn jabra(kind: Kind) -> Option<&'static str> {
    if let Kind::Jabra(model) = kind {
        Some(model.name)
    } else {
        None
    }
}

// provenance: docs/jabra-id-audit.md, "Models"
#[test]
fn a_readable_model_wins_over_fast_pair_and_one_known_by_name_does_not() {
    let name = "Jabra Elite 8 Active";
    assert_eq!(jabra(kind(name, &[SPP_UUID])), Some(name));
    assert_eq!(jabra(kind(name, &[SPP_UUID, GFPS_UUID])), Some(name));
    // Fast Pair reads the batteries of a model nothing else is known about.
    let name = "Jabra Elite 5";
    assert_eq!(jabra(kind(name, &[SPP_UUID])), Some(name));
    assert!(matches!(
        kind(name, &[SPP_UUID, GFPS_UUID]),
        Kind::Gfps(GFPS_UUID)
    ));
    // Only possibly a Jabra: never opened as one.
    assert_eq!(
        kind("Elite 8 Active of Alice", &[SPP_UUID]),
        Kind::NotRecognised
    );
}

#[test]
fn without_the_serial_port_or_answers_there_is_no_session() {
    let session = |name, uuids: &[Uuid128]| kind(name, uuids).session().is_some();
    assert!(session("Jabra Elite 10", &[SPP_UUID]));
    assert!(session("Jabra Elite 7 Active", &[SPP_UUID]));
    assert!(session("Jabra Evolve2 85", &[SPP_UUID]));
    assert!(!session("Jabra Elite 3", &[SPP_UUID]));
}

#[test]
fn a_listed_device_says_what_it_has() {
    let id = dc_core::DeviceId::from_bytes([7; 16]);
    let listed = |name: &str| kind(name, &[SPP_UUID]).snapshot(id, None, None);
    let s = listed("Jabra Elite 8 Active");
    assert_eq!(
        (s.model, s.brand, s.settings, s.battery.len()),
        (
            Some("Jabra Elite 8 Active"),
            Some(Brand::Jabra),
            SettingsSupport::CliOnly,
            3
        )
    );
    let s = listed("Jabra Evolve2 85");
    assert_eq!(
        (s.class, s.settings, s.battery.len()),
        (
            Some(dc_core::DeviceClass::Headphones),
            SettingsSupport::CliOnly,
            1
        )
    );
    let s = listed("Jabra Elite 5");
    assert_eq!(
        (s.class, s.settings, s.battery.len()),
        (
            Some(dc_core::DeviceClass::Earbuds),
            SettingsSupport::NotSupported,
            3
        )
    );
    assert!(matches!(s.battery[0].reading, Reading::Unsupported { .. }));
}
