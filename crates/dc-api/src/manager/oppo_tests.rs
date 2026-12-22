//! The device manager's OPPO-family decisions: which devices are OPPO-family, how they list, and
//! that a relisting never undoes what the session learned.

use dc_core::Brand;
use dc_protocol::edifier::models::EDIFIER_UUID;
use dc_protocol::model::{
    GALAXY_MEP_UUID, GFPS_UUID, GOOGLE_MAESTRO_UUID, OPPO_SHARED_UUID, OPPO_UUID, SONY_V1_UUID,
    SPP_UUID,
};
use dc_protocol::nothing::models::NOTHING_UUID;
use dc_protocol::oppo::models::FAMILY_LABEL;
use dc_protocol::sennheiser::models::SENNHEISER_UUID;
use dc_protocol::vivo::models::VIVO_UUID;
use dc_protocol::xiaomi::models::XIAOMI_UUID;

use std::sync::Arc;

use tokio::runtime::Handle;
use tokio::task::JoinSet;

use super::*;

fn device(uuids: Vec<Uuid128>, name: &str, addr: u8) -> PairedDevice {
    PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, addr]),
        name: Some(name.to_owned()),
        modalias: None,
        uuids,
        connected: false,
        identity_known: true,
    }
}

// derived-upstream: opoBudsSocket.js (the RFCOMM service UUID 0000079a-d102-11e1-9b23-00025b00a5a5
// identifies the family; the model comes from the product id reply), c7d169b
#[test]
fn oppo_uuid_lists_as_family() {
    let d = device(vec![SPP_UUID, OPPO_UUID], "Earbuds", 5);
    let Kind::Oppo { profile } = Kind::of(&d) else {
        panic!("not OPPO: {:?}", Kind::of(&d));
    };
    assert_eq!(profile, OPPO_UUID);
    let s = Kind::of(&d).snapshot(dc_core::DeviceId::from_bytes([5; 16]), d.name.clone(), None);
    assert_eq!(s.model, Some(FAMILY_LABEL));
    assert_eq!(s.brand, None);
    assert_eq!(s.settings, SettingsSupport::CliOnly);
    assert!(s.oppo.is_some());
    assert!(s.galaxy.is_none());
    assert!(matches!(s.listening, Reading::Unsupported { .. }));
    assert!(matches!(s.paired_hosts, Reading::Unsupported { .. }));
    assert_eq!(s.parts.len(), 0);
    assert_eq!(s.brand, None::<Brand>);
}

// derived-upstream: enhancedDeviceSupportManager.js:103-180 (the Galaxy detector is asked before
// the OPPO one), c7d169b
#[test]
fn galaxy_uuid_wins_over_oppo() {
    let d = device(
        vec![
            GALAXY_MEP_UUID,
            SPP_UUID,
            Uuid128::parse("d908aab5-7a90-4cbe-8641-86a553db012a").unwrap(),
            OPPO_UUID,
        ],
        "Pocket Buds",
        6,
    );
    assert!(matches!(Kind::of(&d), Kind::Galaxy(..)));
}

#[test]
fn a_sony_or_unknown_device_is_not_oppo() {
    let sony = PairedDevice {
        modalias: Some("bluetooth:v054Cp0D58d0C00".to_owned()),
        ..device(vec![SONY_V1_UUID], "Studio Cans", 7)
    };
    assert!(matches!(Kind::of(&sony), Kind::SonyV1 { .. }));
    assert_eq!(
        Kind::of(&device(vec![SPP_UUID], "Speaker", 8)),
        Kind::NotRecognised
    );
}

// Our rule A5/A1: a relisting must not undo what the session set (model, brand, parts).
#[tokio::test]
async fn relisting_keeps_session_model() {
    let d = device(vec![OPPO_UUID], "Earbuds", 9);
    let transport = Arc::new(dc_transport::RecordedTransport::new(
        d,
        dc_transport::parse("").unwrap(),
    ));
    let (manager, _task) = DeviceManager::build(
        Handle::current(),
        transport,
        Clock::system(),
        Arc::new(|| {}),
        ManagerConfig::new([0; 32]),
    );
    let mut supervisors = JoinSet::new();
    relist(&manager.shared, &mut supervisors, false, true)
        .await
        .unwrap();
    let id = manager.devices()[0].id;
    {
        let devices = manager.shared.devices();
        let entry = devices.get(&id).unwrap();
        entry.state.send_modify(|s| {
            s.model = Some("Buds Air 7");
            s.brand = Some(Brand::Realme);
            s.parts = crate::oppo::parts(crate::oppo::model_by_label(Brand::Realme, "Buds Air 7"));
        });
    }
    relist(&manager.shared, &mut supervisors, false, true)
        .await
        .unwrap();
    let s = manager.devices().remove(0);
    assert_eq!(s.model, Some("Buds Air 7"));
    assert_eq!(s.brand, Some(Brand::Realme));
    assert_eq!(s.parts.len(), 3);
    supervisors.abort_all();
}

/// The names the maker's catalog lists on the chip's shared service.
// provenance: derived-upstream: the maker's catalog as chiragverma11/melodyctl 9d15fc5
// whitelist.json copies it, the entries with `uuid` 00001107.
const ON_SHARED: [&str; 18] = [
    "OnePlus Buds",
    "OnePlus Buds Z",
    "OnePlus Buds Pro",
    "OnePlus Buds Z2",
    "OnePlus Nord Buds",
    "OnePlus Buds N",
    "OnePlus Nord Buds 2",
    "OnePlus Buds Ace",
    "OnePlus Nord Buds 2r",
    "OnePlus Buds V",
    "OnePlus BulletsWireless Z2 ANC",
    "OnePlus Bullets Wireless Z3",
    "OPPO Enco Free",
    "OPPO Enco W31",
    "OPPO Enco W51",
    "OPPO Enco Buds2 Pro",
    "OPPO Enco M31",
    "OPPO Enco M33",
];

// provenance: derived-upstream: Omega-Destroyer/PairFree 0ebba78,
// data/oneplus/reports/OPPOEncoBuds2Pro_068010_0.18.1.txt: a real Enco Buds2 Pro lists 00001107 and
// no 0000079a.
#[test]
fn the_shared_service_with_a_listed_name_is_oppo_and_opened_there() {
    for name in ON_SHARED {
        let d = device(vec![SPP_UUID, OPPO_SHARED_UUID], name, 10);
        assert_eq!(
            Kind::of(&d),
            Kind::Oppo {
                profile: OPPO_SHARED_UUID
            },
            "{name}"
        );
        // Like every brand module it wins over Fast Pair.
        let d = device(vec![GFPS_UUID, OPPO_SHARED_UUID], name, 10);
        assert_eq!(
            Kind::of(&d),
            Kind::Oppo {
                profile: OPPO_SHARED_UUID
            },
            "{name}"
        );
        // The family's own service is used where the earbuds have both.
        let d = device(vec![OPPO_SHARED_UUID, OPPO_UUID], name, 10);
        assert_eq!(Kind::of(&d), Kind::Oppo { profile: OPPO_UUID }, "{name}");
        // The name alone is nothing.
        assert_eq!(
            Kind::of(&device(vec![SPP_UUID], name, 10)),
            Kind::NotRecognised,
            "{name}"
        );
    }
}

// The service is the Bluetooth chip's: other makers' devices have it (provenance: derived-upstream:
// docs/oppo-id-audit.md, "The shared service"), so without a listed name it says nothing.
#[test]
fn the_shared_service_alone_is_not_oppo() {
    for name in [
        "Jabra Elite 85t",
        "Fairbuds",
        "MOONDROP Space Travel",
        "Studio Buds",
        "oneplus buds z2",
        "OnePlus Buds Z2 (2)",
        "Buds Z2",
        "",
        // OPPO-family models the catalog lists on the family's own service.
        "OnePlus Buds 4",
        "Realme Buds Air 7",
    ] {
        let d = device(vec![SPP_UUID, OPPO_SHARED_UUID], name, 11);
        assert!(
            !matches!(Kind::of(&d), Kind::Oppo { .. }),
            "{name}: {:?}",
            Kind::of(&d)
        );
        let d = device(vec![GFPS_UUID, OPPO_SHARED_UUID], name, 11);
        assert_eq!(Kind::of(&d), Kind::Gfps(GFPS_UUID), "{name}");
    }
    let nameless = PairedDevice {
        name: None,
        ..device(vec![OPPO_SHARED_UUID], "", 11)
    };
    assert_eq!(Kind::of(&nameless), Kind::NotRecognised);
}

// Every family with a service of its own keeps its devices when they have the chip's service too,
// even under a name of our list.
#[test]
fn another_family_with_the_shared_service_stays_itself() {
    let soundcore = dc_protocol::soundcore::models::SOUNDCORE_MODELS[0].vendor_uuid();
    for own in [
        vec![
            GALAXY_MEP_UUID,
            SPP_UUID,
            Uuid128::parse("d908aab5-7a90-4cbe-8641-86a553db012a").unwrap(),
        ],
        vec![NOTHING_UUID],
        vec![GOOGLE_MAESTRO_UUID],
        vec![SPP_UUID, soundcore],
        vec![XIAOMI_UUID],
        vec![EDIFIER_UUID],
        vec![SENNHEISER_UUID],
        vec![SPP_UUID, VIVO_UUID],
    ] {
        for name in ["Pocket Buds", "OnePlus Buds Z2"] {
            let alone = Kind::of(&device(own.clone(), name, 12));
            assert_ne!(alone, Kind::NotRecognised, "{own:?}");
            let mut both = own.clone();
            both.push(OPPO_SHARED_UUID);
            let with = Kind::of(&device(both, name, 12));
            // vivo devices of no tried model are named only after every other family.
            if !matches!(alone, Kind::VivoListed(_)) || name == "Pocket Buds" {
                assert_eq!(with, alone, "{own:?}");
            }
        }
    }
    let sony = PairedDevice {
        modalias: Some("bluetooth:v054Cp0D58d0C00".to_owned()),
        ..device(vec![SONY_V1_UUID, OPPO_SHARED_UUID], "OnePlus Buds Z2", 13)
    };
    assert!(matches!(Kind::of(&sony), Kind::SonyV1 { .. }));
}
