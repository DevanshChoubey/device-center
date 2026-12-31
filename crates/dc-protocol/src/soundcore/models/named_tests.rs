//! Devices that have the standard serial port, no vendor service, and the name of a model.

use super::*;

fn maybe(name: Option<&str>, uuids: &[Uuid128]) -> Option<&'static str> {
    let facts = DeviceFacts {
        name,
        modalias: None,
        uuids,
    };
    assert_eq!(match_soundcore(&facts), None);
    maybe_soundcore(&facts).map(|m| m.model.name)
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
    for by_name in &NAMED_ON_SERIAL_PORT {
        let name = by_name.name;
        let model = SOUNDCORE_MODELS
            .iter()
            .find(|m| m.id == by_name.model)
            .unwrap();
        assert!(model.layout.code_in_serial, "{name}");
        assert!(model.layout.serial.is_some(), "{name}");
    }
}

fn opened(name: &str, uuids: &[Uuid128]) -> Option<(&'static str, Uuid128)> {
    maybe_soundcore(&DeviceFacts {
        name: Some(name),
        modalias: None,
        uuids,
    })
    .map(|m| (m.model.name, m.profile))
}

// derived-doc: PairFree data/soundcore/devices.json `A3969` and `A3949`, 67877f4: the names; docs/soundcore/PROTOCOL.md:33-37, the
// R50i whose phone lists no vendor service. Our rule A1: the exact name.
#[test]
fn the_r50i_names_are_tried_on_the_serial_port() {
    let spp = [SPP_UUID];
    assert_eq!(
        opened("soundcore R50i VI", &spp),
        Some(("R50i VI", SPP_UUID))
    );
    for name in ["Soundcore R50i", "soundcore R50i"] {
        assert_eq!(
            opened(name, &spp),
            Some(("P20i / P25i / R50i", SPP_UUID)),
            "{name}"
        );
    }
    for name in [
        "soundcore R50i VI ",
        "Soundcore R50i VI",
        "soundcore R50i NC",
        "R50i",
        "My soundcore R50i VI",
    ] {
        assert_eq!(opened(name, &spp), None, "{name:?}");
    }
    assert_eq!(opened("soundcore R50i VI", &[]), None);
}

// our rules A1 and H2: no source names the service of the R50i VI, so a Soundcore service that no row knows is opened for its exact
// name, to ask for the state and nothing else. The service of a known model is that model's.
#[test]
fn the_r50i_vi_is_tried_on_the_vendor_service_it_lists() {
    let scheme = vendor_uuid([0x39, 0x69]);
    let other = vendor_uuid([0x39, 0x99]);
    for listed in [scheme, other] {
        let found = opened("soundcore R50i VI", &[SPP_UUID, listed]);
        assert_eq!(found, Some(("R50i VI", listed)));
        assert_eq!(opened("soundcore R50i VI", &[listed]), None);
    }
    // the one of its code goes first; of two others neither is chosen
    let found = opened("soundcore R50i VI", &[other, scheme, SPP_UUID]);
    assert_eq!(found, Some(("R50i VI", scheme)));
    let third = vendor_uuid([0x39, 0x98]);
    let found = opened("soundcore R50i VI", &[other, third, SPP_UUID]);
    assert_eq!(found, Some(("R50i VI", SPP_UUID)));
    // a service that a row knows is not a guess
    let known = vendor_uuid([0x39, 0x47]);
    assert_eq!(opened("soundcore R50i VI", &[SPP_UUID, known]), None);
    // only this name: the others still need a list with no vendor service
    assert_eq!(opened("soundcore R50i", &[SPP_UUID, other]), None);
    // another brand's device with the name of nobody
    assert_eq!(opened("WF-1000XM5", &[SPP_UUID, other]), None);
}
