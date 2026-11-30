//! The device manager's Galaxy Buds decisions: which devices are Galaxy, and that the manager
//! and the frame tap agree.

use std::sync::Arc;

use dc_protocol::galaxy::models::GalaxyModelId;
use dc_protocol::model::{GALAXY_LEGACY_UUID, GALAXY_MEP_UUID, SPP_UUID, Uuid128};
use dc_transport::{PairedDevice, Transport};

use super::*;

fn galaxy_facts_device(uuids: Vec<Uuid128>, name: &str, addr: u8) -> PairedDevice {
    PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, addr]),
        name: Some(name.to_owned()),
        modalias: None,
        uuids,
        connected: true,
        identity_known: true,
    }
}

// derived-upstream: galaxyBudsConfig.js:78-80 and galaxyBudsDetector.js (MEP + SPP + colour id
// 0x012A is a Buds Pro; no modalias is read), c7d169b
fn pro_uuids() -> Vec<Uuid128> {
    vec![
        GALAXY_MEP_UUID,
        SPP_UUID,
        Uuid128::parse("d908aab5-7a90-4cbe-8641-86a553db012a").unwrap(),
    ]
}

#[test]
fn galaxy_without_modalias_is_kind_galaxy() {
    let device = galaxy_facts_device(pro_uuids(), "Pocket Buds", 5);
    let Kind::Galaxy(model, profile) = Kind::of(&device) else {
        panic!("not Galaxy: {:?}", Kind::of(&device));
    };
    assert_eq!(model.id, GalaxyModelId::BudsPro);
    assert_eq!(profile, SPP_UUID);
}

// The decision "is this a Galaxy device" is made once, from the same facts, for the manager
// (which opens the link) and the tap (which picks the recording scrubber): a device can never
// be opened as Galaxy and recorded as Sony, or the reverse. Carried from the Task 4 review.
#[tokio::test]
async fn the_manager_and_the_tap_agree_on_which_devices_are_galaxy() {
    // (device, is Galaxy): our rule (one decision, two readers)
    let devices = [
        (galaxy_facts_device(pro_uuids(), "Pocket Buds", 5), true),
        // the original Buds on the legacy profile
        (
            galaxy_facts_device(vec![GALAXY_MEP_UUID, GALAXY_LEGACY_UUID], "Pocket Buds", 6),
            true,
        ),
        // a device that advertises both a Sony and a Galaxy UUID is Galaxy to both
        (
            galaxy_facts_device(
                [vec![dc_protocol::model::SONY_V1_UUID], pro_uuids()].concat(),
                "Studio Cans",
                7,
            ),
            true,
        ),
        // Galaxy UUIDs but no model: neither
        (
            galaxy_facts_device(vec![GALAXY_MEP_UUID, SPP_UUID], "Studio Cans", 8),
            false,
        ),
        // a Sony device: neither
        (
            PairedDevice {
                modalias: Some("bluetooth:v054Cp0D58d0C00".to_owned()),
                ..galaxy_facts_device(vec![dc_protocol::model::SONY_V1_UUID], "Studio Cans", 9)
            },
            false,
        ),
        (galaxy_facts_device(Vec::new(), "Studio Cans", 10), false),
    ];
    for (device, galaxy) in devices {
        let transport = Arc::new(dc_transport::RecordedTransport::new(
            device.clone(),
            dc_transport::parse("").unwrap(),
        ));
        let tap = Tap::new(transport, FrameSink::masked(|_| {}), [0; 32]);
        tap.paired_devices().await.unwrap();
        assert_eq!(
            matches!(Kind::of(&device), Kind::Galaxy(..)),
            galaxy,
            "Kind::of, uuids {:?}",
            device.uuids.len()
        );
        assert_eq!(
            tap.chooses_galaxy(device.addr),
            galaxy,
            "the tap, uuids {:?}",
            device.uuids.len()
        );
    }
}
