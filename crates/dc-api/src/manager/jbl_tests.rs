//! Which paired devices the manager takes for JBL's, and how it lists them.
//!
//! derived-doc: the names are those of `docs/jbl-id-audit.md`.

use dc_core::{Brand, DeviceId, Part};
use dc_protocol::edifier::models::EDIFIER_UUID;
use dc_protocol::model::{GFPS_UUID, Uuid128};
use dc_transport::{BtAddr, PairedDevice};

use super::kind::Kind;
use crate::SettingsSupport;

fn kind(name: &str, uuids: &[Uuid128]) -> Kind {
    Kind::of(&PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 1]),
        name: Some(name.to_owned()),
        modalias: None,
        uuids: uuids.to_vec(),
        connected: true,
        identity_known: true,
    })
}

#[test]
fn a_model_of_the_table_is_recognised_by_its_name_and_keeps_its_fast_pair_service() {
    let Kind::Jbl {
        model,
        address,
        fast_pair,
    } = kind("JBL Tune Flex 2", &[GFPS_UUID])
    else {
        panic!("not JBL");
    };
    assert_eq!(model.name, "JBL Tune Flex 2");
    assert_eq!((address, fast_pair), ([2, 0, 0, 0, 0, 1], Some(GFPS_UUID)));
    // provenance: derived-doc, emperorbug46/JblTray `src/Startup.cs:35-49` (5ccf929)
    assert!(matches!(
        kind("JBL Tune Flex 2-LE", &[]),
        Kind::Jbl { model, .. } if model.name == "JBL Tune Flex 2"
    ));
    assert!(matches!(
        kind("JBL Tune Flex 2", &[]),
        Kind::Jbl {
            fast_pair: None,
            ..
        }
    ));
}

// Every other JBL model has another protocol, or none we have evidence for: it stays what it was.
#[test]
fn every_other_jbl_device_keeps_fast_pair_and_a_brand_service_wins_over_the_name() {
    for name in ["JBL Live Buds 3", "JBL Tune 770NC", "JBL Tour Pro 3", "JBL"] {
        assert_eq!(kind(name, &[GFPS_UUID]), Kind::Gfps(GFPS_UUID), "{name}");
        assert_eq!(kind(name, &[]), Kind::NotRecognised, "{name}");
    }
    assert_eq!(kind("JBL Tune Flex 2", &[EDIFIER_UUID]), Kind::Edifier);
}

#[test]
fn the_listing_names_the_model_and_what_can_be_done() {
    let id = DeviceId::from_bytes([3; 16]);
    for (name, parts, settings) in [
        ("JBL Live 770NC", 1, SettingsSupport::CliOnly),
        ("JBL Wave Buds 2", 3, SettingsSupport::CliOnly),
        ("JBL TUNE BUDS", 3, SettingsSupport::CliOnly),
        ("JBL Tune Buds 2", 3, SettingsSupport::CliOnly),
        ("JBL Tune 780NC", 1, SettingsSupport::CliOnly),
        ("JBL Tune 520BT", 1, SettingsSupport::CliOnly),
        ("JBL Wave Flex 3", 3, SettingsSupport::CliOnly),
    ] {
        let s = kind(name, &[]).snapshot(id, None, None);
        assert_eq!((s.model, s.brand), (Some(name), Some(Brand::Jbl)));
        assert_eq!((s.parts.len(), s.settings), (parts, settings), "{name}");
        assert_eq!(s.parts == [Part::Single], parts == 1);
        assert!(s.jbl.is_some() && s.gfps.is_none());
    }
}
