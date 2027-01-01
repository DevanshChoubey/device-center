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
    }
    // the one of its code goes first; of two others neither is chosen
    let found = opened("soundcore R50i VI", &[other, scheme, SPP_UUID]);
    assert_eq!(found, Some(("R50i VI", scheme)));
    let third = vendor_uuid([0x39, 0x98]);
    let found = opened("soundcore R50i VI", &[other, third, SPP_UUID]);
    assert_eq!(found, Some(("R50i VI", SPP_UUID)));
    // a service of another layout is that model's
    let known = vendor_uuid([0x39, 0x47]);
    assert_eq!(opened("soundcore R50i VI", &[SPP_UUID, known]), None);
    // the R50i the same
    for name in ["Soundcore R50i", "soundcore R50i"] {
        let found = opened(name, &[SPP_UUID, other]);
        assert_eq!(found, Some(("P20i / P25i / R50i", other)), "{name}");
    }
    // another brand's device with the name of nobody
    assert_eq!(opened("WF-1000XM5", &[SPP_UUID, other]), None);
}

// our rule A1: for the R50i VI's exact name a service of the P20i or the A20i, which have its layout, does not decide the model:
// the state's serial number does. Any other name is decided by its service as before.
#[test]
fn a_shared_service_leaves_the_r50i_vi_to_its_state() {
    for code in [[0x39, 0x49], [0x39, 0x48]] {
        let listed = vendor_uuid(code);
        assert_eq!(
            opened("soundcore R50i VI", &[SPP_UUID, listed]),
            Some(("R50i VI", listed))
        );
    }
    // the P25i's and the R50i's own services
    for code in [[0x39, 0x4a], [0x39, 0x4b]] {
        let listed = vendor_uuid(code);
        assert_eq!(
            opened("soundcore R50i VI", &[SPP_UUID, listed]),
            Some(("R50i VI", listed))
        );
        let facts = DeviceFacts {
            name: Some("soundcore P20i"),
            modalias: None,
            uuids: &[SPP_UUID, listed],
        };
        assert_eq!(
            match_soundcore(&facts).map(|m| m.model.id),
            Some(SoundcoreModelId::P20i)
        );
    }
}

// our rule H2: a state picks its row among those whose layout it has, each of which is named by its serial number.
#[test]
fn the_rows_a_state_of_the_r50i_vi_may_name() {
    let names = |id| {
        let model = SOUNDCORE_MODELS.iter().find(|m| m.id == id).unwrap();
        let rows = rows_a_state_may_name(model);
        assert!(rows.iter().all(|m| m.layout.code_in_serial));
        rows.iter().map(|m| m.name).collect::<Vec<_>>()
    };
    assert_eq!(
        names(SoundcoreModelId::R50iVi),
        ["R50i VI", "P20i / P25i / R50i", "A20i"]
    );
    assert_eq!(names(SoundcoreModelId::LifeQ30), ["Life Q30 / Q30"]);
}

// observed: the owner's pair, Linux, 2026-12-31: a `soundcore R50i VI` whose serial number starts with 3948, in a state of
// 88 bytes, firmware 18.46 (captures/a3969_18.46_one_earbud.txt). derived-doc: 3969, the maker's code for the model (PairFree data/soundcore/devices.json
// `A3969`, 67877f4).
#[test]
fn a_serial_number_of_3948_or_3969_names_the_r50i_vi() {
    let row = |id| SOUNDCORE_MODELS.iter().find(|m| m.id == id).unwrap();
    let (vi, a20i) = (row(SoundcoreModelId::R50iVi), row(SoundcoreModelId::A20i));
    let body = |code: &[u8; 4]| {
        let mut body = vec![0; vi.layout.body_len];
        body[16..20].copy_from_slice(code);
        body
    };
    assert!(vi.is_named_by_serial(&body(b"3948")));
    assert!(vi.is_named_by_serial(&body(b"3969")));
    assert!(vi.names_another(&body(b"3949")));
    assert!(a20i.is_named_by_serial(&body(b"3948")));
    assert!(a20i.names_another(&body(b"3969")));
}

// our rule: only the R50i names are asked before Fast Pair is used.
#[test]
fn only_the_r50i_names_are_asked_before_fast_pair() {
    for name in ["soundcore R50i VI", "soundcore R50i", "Soundcore R50i"] {
        assert!(asked_before_fast_pair(Some(name)), "{name}");
    }
    for name in [Some("Soundcore Life Q30"), Some("Soundcore Tune"), None] {
        assert!(!asked_before_fast_pair(name), "{name:?}");
    }
}

// our rule A1: without the serial port, an R50i name is tried on the one Soundcore service that no row knows, when that is all
// the vendor services it lists. Any other name, a known service, two services or none are not tried.
#[test]
fn an_r50i_name_without_the_serial_port_is_tried_on_its_one_unknown_service() {
    let listed = vendor_uuid([0x39, 0x99]);
    for (name, model) in [
        ("soundcore R50i VI", "R50i VI"),
        ("soundcore R50i", "P20i / P25i / R50i"),
        ("Soundcore R50i", "P20i / P25i / R50i"),
    ] {
        assert_eq!(opened(name, &[listed]), Some((model, listed)), "{name}");
        assert_eq!(opened(name, &[listed, vendor_uuid([0x39, 0x98])]), None);
        assert_eq!(opened(name, &[listed, vendor_uuid([0x39, 0x4b])]), None);
        assert_eq!(opened(name, &[vendor_uuid([0x39, 0x4b])]), None);
        assert_eq!(opened(name, &[]), None);
    }
    for name in ["Soundcore Life Q30", "Soundcore Tune", "soundcore P20i"] {
        assert_eq!(opened(name, &[listed]), None, "{name}");
    }
}
