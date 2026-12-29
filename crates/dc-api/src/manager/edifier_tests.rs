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
    assert!(
        matches!(session, supervisor::SessionKind::Edifier { model } if model.name == crate::edifier::FAMILY_LABEL)
    );
    assert_eq!(
        session.profile(),
        LinkProfile::Gatt {
            claim: dc_protocol::address::AddressClaim::Starts(MANUFACTURER),
            service: None,
            notify: NOTIFY,
            write: WRITE,
            asides: &[],
            discover: true,
        }
    );
}

fn named(name: &str) -> Kind {
    Kind::of(&PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 7]),
        name: Some(name.to_owned()),
        modalias: None,
        uuids: vec![EDIFIER_UUID],
        connected: false,
        identity_known: true,
    })
}

// provenance: derived-doc: the names and links are those of `dc_protocol::edifier::catalog`, whose
// entries name their sources.
#[test]
fn a_known_name_names_the_model_and_its_link() {
    let id = dc_core::DeviceId::from_bytes([7; 16]);
    for (name, model, parts, settings, serial) in [
        (
            "EDIFIER W820NB",
            "W820NB",
            1,
            SettingsSupport::CliOnly,
            true,
        ),
        (
            "EDIFIER Atom Max",
            "Atom Max",
            1,
            SettingsSupport::CliOnly,
            false,
        ),
        (
            "EDIFIER NeoBuds Pro 3",
            "NeoBuds Pro 3",
            3,
            SettingsSupport::CliOnly,
            true,
        ),
        (
            "EDIFIER WH700NB Pro",
            "WH700NB Pro",
            3,
            SettingsSupport::CliOnly,
            false,
        ),
        // the maker's list: the serial service, and one battery
        (
            "EDIFIER WH950NB",
            "WH950NB",
            1,
            SettingsSupport::ReadingsOnly,
            true,
        ),
        (
            "EDIFIER X3 Pro",
            "X3 Pro",
            3,
            SettingsSupport::ReadingsOnly,
            true,
        ),
    ] {
        let kind = named(name);
        let s = kind.snapshot(id, None, None);
        assert_eq!((s.model, s.brand), (Some(model), Some(Brand::Edifier)));
        assert_eq!((s.battery.len(), s.settings), (parts, settings), "{name}");
        let profile = session_kind(kind).unwrap().profile();
        let service = EDIFIER_UUID;
        assert_eq!(profile == LinkProfile::Rfcomm { service }, serial, "{name}");
        assert_eq!(
            matches!(profile, LinkProfile::Gatt { .. }),
            !serial,
            "{name}"
        );
    }
    assert_eq!(named("EDIFIER W820NB Max"), Kind::Edifier);
}
