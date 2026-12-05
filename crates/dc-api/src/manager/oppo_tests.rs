//! The device manager's OPPO-family decisions: which devices are OPPO-family, how they list, and
//! that a relisting never undoes what the session learned.

use dc_core::Brand;
use dc_protocol::model::{GALAXY_MEP_UUID, OPPO_UUID, SONY_V1_UUID, SPP_UUID};
use dc_protocol::oppo::models::FAMILY_LABEL;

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
