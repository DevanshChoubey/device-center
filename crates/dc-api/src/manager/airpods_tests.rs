//! Which paired devices the manager takes for AirPods and Beats.

use dc_protocol::airpods::models::{AAP_PSM, AIRPODS_MODELS, AIRPODS_UUID};
use dc_protocol::model::{GFPS_UUID, SONY_V1_UUID};
use dc_transport::LinkProfile;

use super::*;

fn device(modalias: Option<&str>, uuids: &[Uuid128]) -> PairedDevice {
    PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 7]),
        name: Some("Beats Studio Buds".to_owned()),
        modalias: modalias.map(str::to_owned),
        uuids: uuids.to_vec(),
        connected: false,
        identity_known: true,
    }
}

// derived-upstream: airpodsDevice.js:21-44 (the service, then vendor 004C and the product id),
// c7d169b; the product id 2011 is also MagicPodsCore AapModelIds.h:30.
#[test]
fn the_service_and_an_apple_product_id_decide_before_fast_pair() {
    let beats = device(
        Some("bluetooth:v004Cp2011d0001"),
        &[GFPS_UUID, AIRPODS_UUID],
    );
    assert!(matches!(Kind::of(&beats), Kind::Airpods(m) if m.name == "Beats Studio Buds"));
    let pending = device(None, &[GFPS_UUID, AIRPODS_UUID]);
    assert_eq!(Kind::of(&pending), Kind::NeedsModalias);
}

#[test]
fn an_unknown_product_or_vendor_is_left_to_the_other_families() {
    // provenance: derived-upstream, no source lists the product id 20FF: not ours, so Fast Pair
    // takes it.
    let unknown = device(
        Some("bluetooth:v004Cp20ffd0001"),
        &[GFPS_UUID, AIRPODS_UUID],
    );
    assert!(matches!(Kind::of(&unknown), Kind::Gfps(_)));
    let alone = device(Some("bluetooth:v004Cp20ffd0001"), &[AIRPODS_UUID]);
    assert_eq!(Kind::of(&alone), Kind::NotRecognised);
    let sony = device(
        Some("bluetooth:v054Cp0D58d0C00"),
        &[SONY_V1_UUID, AIRPODS_UUID],
    );
    assert!(matches!(Kind::of(&sony), Kind::SonyV1 { .. }));
}

// provenance: derived-upstream, MagicPodsCore AapModelIds.h:39 and CAPod Beats360.kt:66. Its noise
// control is in feature lists only, so the reason must not say that it has none.
#[test]
fn beats_360_is_ours_and_its_noise_control_is_not_read() {
    let beats = device(
        Some("bluetooth:v004Cp2038d0001"),
        &[GFPS_UUID, AIRPODS_UUID],
    );
    let Kind::Airpods(model) = Kind::of(&beats) else {
        panic!("not taken for Beats");
    };
    assert_eq!(model.name, "Beats 360");
    let s = Kind::Airpods(model).snapshot(dc_core::DeviceId::from_bytes([7; 16]), None, None);
    assert_eq!(s.settings, SettingsSupport::ReadingsOnly);
    let a = s.airpods.unwrap();
    assert_eq!(
        a.noise_control,
        Reading::Unsupported {
            reason: "how Beats 360 reports and changes its noise control is not confirmed"
                .to_owned()
        }
    );
    assert_eq!(
        a.ear_detection,
        Reading::Unsupported {
            reason: "Beats 360 is not known to report ear detection".to_owned()
        }
    );
}

#[test]
fn a_listed_device_says_what_it_has_and_opens_over_l2cap() {
    let id = dc_core::DeviceId::from_bytes([7; 16]);
    let pro = AIRPODS_MODELS
        .iter()
        .find(|m| m.name == "AirPods Pro")
        .unwrap();
    let s = Kind::Airpods(pro).snapshot(id, None, None);
    assert_eq!(
        (s.model, s.brand, s.class),
        (
            Some("AirPods Pro"),
            Some(Brand::Apple),
            Some(dc_core::DeviceClass::Earbuds)
        )
    );
    assert_eq!(s.settings, SettingsSupport::CliOnly);
    assert_eq!(s.parts.len(), 3);
    let a = s.airpods.unwrap();
    assert_eq!(a.noise_control, Reading::Error(ReadError::NotConnected));
    assert!(matches!(
        a.conversational_awareness,
        Reading::Unsupported { .. }
    ));
    assert!(matches!(s.firmware, Reading::Unsupported { .. }));
    let session = session_kind(Kind::Airpods(pro)).unwrap();
    assert_eq!(session.profile(), LinkProfile::L2cap { psm: AAP_PSM });
}
