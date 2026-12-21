//! Devices that have the standard serial port, no vendor service, and the name of a model.

use super::*;

fn maybe(name: Option<&str>, uuids: &[Uuid128]) -> Option<&'static str> {
    let facts = DeviceFacts {
        name,
        modalias: None,
        uuids,
    };
    assert_eq!(match_soundcore(&facts), None);
    maybe_soundcore(&facts).map(|m| m.name)
}

// provenance: observed, second hand: PairFree data/soundcore/reports/A3029_03.50.txt, 0ebba78 ("Soundcore Tune", "serial port").
// derived-upstream: OpenSCQ30 tools/soundcore-device-faker/devices/a3028.toml:1-3, b9d2bab (the Life Q30). Our rule A1: the exact
// name, and no other vendor service.
#[test]
fn only_the_exact_name_with_the_serial_port_alone_is_tried() {
    let spp = [SPP_UUID];
    assert_eq!(
        maybe(Some("Soundcore Life Q30"), &spp),
        Some("Life Q30 / Q30")
    );
    assert_eq!(maybe(Some("Soundcore Tune"), &spp), Some("Life Tune"));
    for name in [
        "soundcore life q30",
        "Soundcore Life Q30 ",
        "My Soundcore Life Q30",
        "Life Q30",
        "Soundcore Life Q35",
        "1MORE PistonBuds PRO Q30",
        "",
    ] {
        assert_eq!(maybe(Some(name), &spp), None, "{name:?}");
    }
    assert_eq!(maybe(None, &spp), None);
    assert_eq!(maybe(Some("Soundcore Life Q30"), &[]), None);
    // the service of a model that is not in the table
    let other = vendor_uuid([0x39, 0x99]);
    assert_eq!(maybe(Some("Soundcore Life Q30"), &[SPP_UUID, other]), None);
}

// our rule H2: a model that does not name itself in its state could never be checked
#[test]
fn every_named_model_is_named_by_its_state() {
    for (name, id) in NAMED_ON_SERIAL_PORT {
        let model = SOUNDCORE_MODELS.iter().find(|m| m.id == id).unwrap();
        assert!(model.layout.code_in_serial, "{name}");
        assert!(model.layout.serial.is_some(), "{name}");
    }
}
